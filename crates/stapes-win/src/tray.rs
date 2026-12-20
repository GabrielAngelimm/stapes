//! The notification-area (tray) icon.
//!
//! Runs on its own thread with a hidden window, the way the Windows shell
//! expects. The icon shows whether a game is protected, opens the panel on a
//! left click, and offers a small menu on a right click.
//!
//! The window is a top-level one that is never shown, not a message-only one:
//! only top-level windows hear that Explorer restarted (the icon has to be added
//! again), that the taskbar changed, and that someone outside wants the program
//! closed.

use core::ffi::c_void;
use core::mem::size_of;
use std::cell::RefCell;
use std::io;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, ENDSESSION_CLOSEAPP,
    FindWindowW, GetCursorPos, GetMessageW, HICON, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR,
    LoadImageW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, SetTimer,
    TPM_BOTTOMALIGN, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WM_SETTINGCHANGE, WM_SYSCOMMAND, WM_TIMER, WNDCLASSW,
};
use windows_core::{PCWSTR, w};

/// What the icon shows. The footplate of the mark carries the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    /// No game is being managed.
    Idle,
    /// A game is being held at its gain (yellow footplate).
    Protecting,
}

impl TrayState {
    const ALL: [Self; 2] = [Self::Idle, Self::Protecting];

    /// What the icon says when the mouse rests on it.
    const fn tooltip(self) -> &'static str {
        match self {
            Self::Idle => "Stapes",
            Self::Protecting => "Stapes protegendo um jogo",
        }
    }
}

/// Something the player did with the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left click: show the panel.
    Open,
    /// "Abrir o Stapes" in the menu: show the main window.
    OpenWindow,
    /// "Sair e devolver os volumes" in the menu, or a request from outside to close.
    Quit,
}

/// The drawing of each state.
#[derive(Debug, Clone, Copy)]
pub struct TrayIcons {
    /// Shown in [`TrayState::Idle`].
    pub idle: ThemedIcon,
    /// Shown in [`TrayState::Protecting`].
    pub protecting: ThemedIcon,
}

/// One drawing in the colors of each taskbar: ids of icon resources in this executable.
#[derive(Debug, Clone, Copy)]
pub struct ThemedIcon {
    /// For a dark taskbar.
    pub on_dark: u16,
    /// For a light taskbar.
    pub on_light: u16,
}

/// Class of the hidden window. The installer closes Stapes by it, so it never changes.
const WINDOW_CLASS: PCWSTR = w!("StapesTrayWindow");

const WM_TRAY: u32 = WM_APP + 1;
const WM_SET_STATE: u32 = WM_APP + 2;
const WM_REMOVE: u32 = WM_APP + 3;
const MENU_OPEN: usize = 1;
const MENU_QUIT: usize = 2;

/// Timer that tries to show the icon again.
const RETRY_TIMER: usize = 1;
/// How long the shell gets between tries, in milliseconds.
const RETRY_EVERY: u32 = 2_000;

/// Whether a Stapes in this Windows session has its tray icon up.
#[must_use]
pub fn is_present() -> bool {
    // SAFETY: a lookup by a static, null-terminated class name.
    unsafe { FindWindowW(WINDOW_CLASS, None) }.is_ok()
}

/// The live tray icon. Dropping it removes the icon and ends its thread.
pub struct Tray {
    window: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// Shows the icon in the notification area, starting in [`TrayState::Idle`]. Right after
    /// sign-in the taskbar may not be ready yet: the icon then appears as soon as it is.
    ///
    /// `on_event` runs on the tray thread; keep it quick (send to a channel).
    ///
    /// # Errors
    ///
    /// Fails if the window cannot be created or an icon is not in the executable.
    pub fn spawn(
        icons: TrayIcons,
        on_event: impl Fn(TrayEvent) + Send + 'static,
    ) -> io::Result<Self> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = thread::spawn(move || match create(icons, Box::new(on_event)) {
            Ok(window) => {
                let _ = ready_tx.send(Ok(window.0 as isize));
                show(window);
                pump();
            }
            Err(error) => {
                let _ = ready_tx.send(Err(error));
            }
        });
        let window = ready_rx
            .recv()
            .map_err(|_| io::Error::other("the tray thread stopped before showing the icon"))??;
        Ok(Self {
            window,
            thread: Some(thread),
        })
    }

    /// Changes the icon to show `state`.
    pub fn set_state(&self, state: TrayState) {
        post(self.window, WM_SET_STATE, state as usize);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        post(self.window, WM_REMOVE, 0);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the window procedure needs. Lives on the tray thread only.
struct Context {
    icons: TrayIcons,
    state: TrayState,
    on_event: Box<dyn Fn(TrayEvent)>,
    /// The message Explorer broadcasts when it has a new, empty taskbar.
    taskbar_created: u32,
}

thread_local! {
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

fn create(icons: TrayIcons, on_event: Box<dyn Fn(TrayEvent)>) -> io::Result<HWND> {
    // SAFETY: the handle of our own executable, which stays loaded.
    let instance = unsafe { GetModuleHandleW(None) }?;
    let window_class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        lpszClassName: WINDOW_CLASS,
        ..Default::default()
    };
    // SAFETY: the structure is initialized, lives through the call, and points at a static
    // name. A zero return (registered already, by an earlier tray) is harmless.
    let _ = unsafe { RegisterClassW(&raw const window_class) };
    // SAFETY: a top-level window, never shown, of the class registered above. Until there is
    // a context, its procedure leaves every message to Windows.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            WINDOW_CLASS,
            w!("Stapes"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }?;
    for icon in [icons.idle, icons.protecting] {
        Icon::load(icon, window)?;
    }
    // SAFETY: a static, null-terminated name.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    CONTEXT.set(Some(Context {
        icons,
        state: TrayState::Idle,
        on_event,
        taskbar_created,
    }));
    Ok(window)
}

/// A loaded icon.
struct Icon(HICON);

impl Icon {
    /// Loads the drawing for the taskbar as it is now, in the size it is shown at.
    fn load(icon: ThemedIcon, window: HWND) -> Result<Self, windows_core::Error> {
        let id = if taskbar_is_light() {
            icon.on_light
        } else {
            icon.on_dark
        };
        // SAFETY: plain queries, about a window of this thread and about the system. The
        // window sits on the main screen, which is also where the icons are.
        let (width, height) = unsafe {
            let dpi = GetDpiForWindow(window);
            (
                GetSystemMetricsForDpi(SM_CXSMICON, dpi),
                GetSystemMetricsForDpi(SM_CYSMICON, dpi),
            )
        };
        // SAFETY: a resource of our own executable. Windows takes a pointer this small for
        // the resource's id and never follows it.
        let handle = unsafe {
            LoadImageW(
                Some(GetModuleHandleW(None)?.into()),
                PCWSTR(core::ptr::without_provenance(usize::from(id))),
                IMAGE_ICON,
                width,
                height,
                LR_DEFAULTCOLOR,
            )
        }?;
        Ok(Self(HICON(handle.0)))
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: loaded by `Icon::load`, not shared, and destroyed only here.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// Whether the taskbar is light (Settings, Personalization, Colors). It is dark unless the
/// player chose otherwise.
fn taskbar_is_light() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|value| value == 1)
}

/// Puts the icon on the taskbar, or updates the one there. If the shell does not take it (it
/// is still starting, or busy), tries again in a moment.
fn show(window: HWND) {
    let is_shown = notify(window, NIM_MODIFY) || notify(window, NIM_ADD);
    // SAFETY: a timer of this thread's own window, without a callback. Setting it again only
    // restarts it, and killing one that is not running does nothing.
    unsafe {
        if is_shown {
            let _ = KillTimer(Some(window), RETRY_TIMER);
        } else {
            SetTimer(Some(window), RETRY_TIMER, RETRY_EVERY, None);
        }
    }
}

/// Tells the shell about the icon in its current state. Returns whether the shell agreed.
fn notify(window: HWND, message: NOTIFY_ICON_MESSAGE) -> bool {
    let Some((state, icon)) = CONTEXT.with_borrow(|context| {
        let context = context.as_ref()?;
        let icon = match context.state {
            TrayState::Idle => context.icons.idle,
            TrayState::Protecting => context.icons.protecting,
        };
        Some((context.state, Icon::load(icon, window).ok()?))
    }) else {
        return false;
    };
    let mut data = NOTIFYICONDATAW {
        cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon.0,
        ..Default::default()
    };
    // Shorter than `szTip`, so the zeros after it end the text.
    for (slot, unit) in data.szTip.iter_mut().zip(state.tooltip().encode_utf16()) {
        *slot = unit;
    }
    // SAFETY: `data` is initialized and has its own size. The shell copies it, icon included,
    // before the call returns.
    unsafe { Shell_NotifyIconW(message, &raw const data) }.as_bool()
}

fn emit(event: TrayEvent) {
    CONTEXT.with_borrow(|context| {
        if let Some(context) = context {
            (context.on_event)(event);
        }
    });
}

/// The player asked for a window. Windows lets only the process that received the click bring
/// one to the front: hand that right on, so the interface (another process) can show its own
/// focused, and the panel hides again when the player clicks elsewhere.
fn open(event: TrayEvent) {
    // SAFETY: a plain call. It fails only when this process has no such right to give, and
    // then the window simply opens without focus.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    emit(event);
}

fn show_menu(window: HWND) {
    // SAFETY: a popup menu built, shown and destroyed on this thread, with static texts.
    // `CONTEXT` is not borrowed, since `TrackPopupMenu` runs the window procedure until the
    // menu closes. The menu only closes on a click elsewhere if the window is in front, and
    // the next one only stays open if a message comes after this one: Windows documents both.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, w!("Abrir o Stapes"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Sair e devolver os volumes"));
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&raw mut cursor);
        let _ = SetForegroundWindow(window);
        let _ = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
            cursor.x,
            cursor.y,
            None,
            window,
            None,
        );
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(taskbar_created) =
        CONTEXT.with_borrow(|context| context.as_ref().map(|context| context.taskbar_created))
    else {
        // Being created, or already removed.
        if message == WM_DESTROY {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
        }
        // SAFETY: default handling, with the arguments Windows gave.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    };
    match message {
        // The low word is the mouse message.
        WM_TRAY => match u32::try_from(lparam.0 & 0xFFFF).unwrap_or(0) {
            WM_LBUTTONUP => open(TrayEvent::Open),
            WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(window),
            _ => {}
        },
        WM_COMMAND => match wparam.0 & 0xFFFF {
            MENU_OPEN => open(TrayEvent::OpenWindow),
            MENU_QUIT => emit(TrayEvent::Quit),
            _ => {}
        },
        WM_SET_STATE => {
            let state = TrayState::ALL.get(wparam.0).copied();
            CONTEXT.with_borrow_mut(|context| {
                if let (Some(context), Some(state)) = (context, state) {
                    context.state = state;
                }
            });
            show(window);
        }
        // A light taskbar, another scale or another screen asks for another icon, and the
        // timer for one more try.
        WM_SETTINGCHANGE | WM_DPICHANGED | WM_DISPLAYCHANGE | WM_TIMER => show(window),
        // An installer or `taskkill` asked the program to close: leave as from the menu, with
        // every volume given back.
        WM_CLOSE => emit(TrayEvent::Quit),
        // Alt+F4 right after the menu closed, with this window still in front. The player was
        // closing another one.
        WM_SYSCOMMAND => {}
        // So did an update, by way of the Restart Manager. When the player signs out instead,
        // the games are closing too and their volumes stay: that is how they start next time.
        WM_ENDSESSION => {
            let is_update = u32::try_from(lparam.0).unwrap_or(0) & ENDSESSION_CLOSEAPP != 0;
            if wparam.0 != 0 && is_update {
                emit(TrayEvent::Quit);
            }
        }
        WM_REMOVE => {
            notify(window, NIM_DELETE);
            CONTEXT.set(None);
            // SAFETY: the window made by `create`, destroyed once and on its own thread.
            let _ = unsafe { DestroyWindow(window) };
        }
        other if other == taskbar_created => show(window),
        // SAFETY: default handling, with the arguments Windows gave.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn pump() {
    let mut message = MSG::default();
    // SAFETY: the standard message loop of the thread that made the window.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.as_bool() {
        // SAFETY: dispatches a message this thread just received.
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

fn post(window: isize, message: u32, wparam: usize) {
    // SAFETY: only leaves a message in the tray thread's queue. If the window is gone, the
    // call fails and nothing happens.
    let _ = unsafe {
        PostMessageW(
            Some(HWND(window as *mut c_void)),
            message,
            WPARAM(wparam),
            LPARAM(0),
        )
    };
}

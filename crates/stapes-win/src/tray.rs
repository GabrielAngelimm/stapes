//! The notification-area (tray) icon.
//!
//! Runs on its own thread with a hidden window, the way the Windows shell
//! expects. The icon shows one of three states, opens the panel on a left click,
//! and offers a small menu on a right click.
//!
//! The window is a top-level one that is never shown, not a message-only one:
//! only top-level windows hear that Explorer restarted (the icon has to be added
//! again) and that someone outside wants the program closed.

use core::ffi::c_void;
use core::mem::size_of;
use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetMessageW, GetSystemMetrics, HICON, IMAGE_ICON, LR_LOADFROMFILE, LoadImageW, MF_SEPARATOR,
    MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RIGHTALIGN,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};
use windows_core::{HSTRING, PCWSTR, w};

/// What the icon shows. The footplate of the mark carries the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    /// No game is being managed.
    Idle,
    /// A game is being held at its gain (yellow footplate).
    Protecting,
    /// Protection is paused (dimmed mark).
    Paused,
}

impl TrayState {
    const fn index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Protecting => 1,
            Self::Paused => 2,
        }
    }

    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Protecting,
            2 => Self::Paused,
            _ => Self::Idle,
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

/// The `.ico` files for each state, at the small-icon size.
#[derive(Debug, Clone)]
pub struct TrayIcons {
    /// Shown in [`TrayState::Idle`].
    pub idle: PathBuf,
    /// Shown in [`TrayState::Protecting`].
    pub protecting: PathBuf,
    /// Shown in [`TrayState::Paused`].
    pub paused: PathBuf,
}

const WM_TRAY: u32 = WM_APP + 1;
const WM_SET_STATE: u32 = WM_APP + 2;
const WM_REMOVE: u32 = WM_APP + 3;
const MENU_OPEN: usize = 1;
const MENU_QUIT: usize = 2;
const TOOLTIP: &str = "Stapes";

/// The live tray icon. Dropping it removes the icon and ends its thread.
pub struct Tray {
    window: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// Shows the icon in the notification area, starting in [`TrayState::Idle`].
    ///
    /// `on_event` runs on the tray thread; keep it quick (send to a channel).
    ///
    /// # Errors
    ///
    /// Fails if the icons cannot be loaded or the shell refuses the icon.
    pub fn spawn(
        icons: TrayIcons,
        on_event: impl Fn(TrayEvent) + Send + 'static,
    ) -> io::Result<Self> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = thread::spawn(move || match create(&icons, Box::new(on_event)) {
            Ok(window) => {
                let _ = ready_tx.send(Ok(window.0 as isize));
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
        post(self.window, WM_SET_STATE, state.index());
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

/// Per-thread state the window procedure needs. Lives on the tray thread only.
struct Context {
    icons: [HICON; 3],
    state: TrayState,
    on_event: Box<dyn Fn(TrayEvent)>,
    taskbar_created: u32,
}

thread_local! {
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

fn create(icons: &TrayIcons, on_event: Box<dyn Fn(TrayEvent)>) -> io::Result<HWND> {
    // SAFETY: querying the handle of our own executable.
    let instance = unsafe { GetModuleHandleW(None) }.map_err(to_io)?;
    let class = w!("StapesTrayWindow");
    let window_class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        lpszClassName: class,
        ..Default::default()
    };
    // SAFETY: the class struct is fully initialized and outlives the call. A zero return
    // (already registered by an earlier tray in this process) is harmless.
    let _ = unsafe { RegisterClassW(&raw const window_class) };
    // SAFETY: a top-level window, never shown, of the class registered above.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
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
    }
    .map_err(to_io)?;

    let loaded = [
        load_icon(&icons.idle)?,
        load_icon(&icons.protecting)?,
        load_icon(&icons.paused)?,
    ];
    // SAFETY: registering a well-known shell message name.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    CONTEXT.with(|context| {
        *context.borrow_mut() = Some(Context {
            icons: loaded,
            state: TrayState::Idle,
            on_event,
            taskbar_created,
        });
    });
    if !notify(window, NIM_ADD) {
        return Err(io::Error::other("the shell refused the tray icon"));
    }
    Ok(window)
}

fn load_icon(path: &std::path::Path) -> io::Result<HICON> {
    // SAFETY: plain metric queries.
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON)) };
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: loads an icon file by path; the handle is destroyed when the tray closes.
    let handle = unsafe { LoadImageW(None, &name, IMAGE_ICON, width, height, LR_LOADFROMFILE) }
        .map_err(to_io)?;
    Ok(HICON(handle.0))
}

/// Adds, updates or removes the icon with the current state. Returns whether the shell agreed.
fn notify(window: HWND, message: NOTIFY_ICON_MESSAGE) -> bool {
    let icon = CONTEXT.with(|context| context.borrow().as_ref().map(|c| c.icons[c.state.index()]));
    let Some(icon) = icon else {
        return false;
    };
    let mut data = NOTIFYICONDATAW {
        cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    for (slot, unit) in data.szTip.iter_mut().zip(TOOLTIP.encode_utf16()) {
        *slot = unit;
    }
    // SAFETY: `data` is a fully initialized NOTIFYICONDATAW with a correct cbSize.
    unsafe { Shell_NotifyIconW(message, &raw const data) }.as_bool()
}

fn emit(event: TrayEvent) {
    CONTEXT.with(|context| {
        if let Some(context) = context.borrow().as_ref() {
            (context.on_event)(event);
        }
    });
}

/// The player asked for the panel. Windows lets only the process that received the click
/// bring a window to the front: hand that right on, so the interface (another process) can
/// show its panel focused, and the panel hides again when the player clicks elsewhere.
fn open(event: TrayEvent) {
    // SAFETY: a plain Win32 call with no pointers. It fails only when this process has no
    // foreground right to give, and then the panel simply opens without focus.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    emit(event);
}

fn show_menu(window: HWND) {
    // SAFETY: a popup menu built, shown and destroyed on this thread. SetForegroundWindow is
    // required so the menu closes when the player clicks elsewhere.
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
        let _ = DestroyMenu(menu);
    }
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_created = CONTEXT.with(|c| c.borrow().as_ref().map_or(0, |c| c.taskbar_created));
    match message {
        WM_TRAY => {
            // With the default icon version, the low word of lparam is the mouse message.
            match u32::try_from(lparam.0 & 0xFFFF).unwrap_or(0) {
                WM_LBUTTONUP => open(TrayEvent::Open),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(window),
                _ => {}
            }
            LRESULT(0)
        }
        WM_SET_STATE => {
            CONTEXT.with(|context| {
                if let Some(context) = context.borrow_mut().as_mut() {
                    context.state = TrayState::from_index(wparam.0);
                }
            });
            notify(window, NIM_MODIFY);
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                MENU_OPEN => open(TrayEvent::OpenWindow),
                MENU_QUIT => emit(TrayEvent::Quit),
                _ => {}
            }
            LRESULT(0)
        }
        // An installer or `taskkill` asked the program to close: leave as from the menu, with
        // every volume given back.
        WM_CLOSE => {
            emit(TrayEvent::Quit);
            LRESULT(0)
        }
        WM_REMOVE => {
            notify(window, NIM_DELETE);
            if let Some(context) = CONTEXT.with(|c| c.borrow_mut().take()) {
                for icon in context.icons {
                    // SAFETY: each icon was loaded by `load_icon` and is destroyed once.
                    let _ = unsafe { DestroyIcon(icon) };
                }
            }
            // SAFETY: destroys the window created by `create`, on its own thread.
            let _ = unsafe { DestroyWindow(window) };
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // Explorer restarted: the taskbar forgot every icon, so add ours back.
        other if other != 0 && other == taskbar_created => {
            notify(window, NIM_ADD);
            LRESULT(0)
        }
        // SAFETY: default handling for every other message.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn pump() {
    let mut message = MSG::default();
    // SAFETY: the standard message loop for this thread's window.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.as_bool() {
        // SAFETY: dispatching a message this thread just received.
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

fn post(window: isize, message: u32, wparam: usize) {
    // SAFETY: posting to a window owned by the tray thread; a stale handle only makes the
    // call fail.
    let _ = unsafe {
        PostMessageW(
            Some(HWND(window as *mut c_void)),
            message,
            WPARAM(wparam),
            LPARAM(0),
        )
    };
}

fn to_io(error: windows_core::Error) -> io::Error {
    io::Error::other(error)
}

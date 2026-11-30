use core::marker::PhantomData;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::error::{AudioError, Context};

/// Keeps the current thread in the COM multithreaded apartment while alive.
///
/// Not `Send`: COM initialization belongs to the thread that made it.
#[derive(Debug)]
pub struct Com {
    _thread_bound: PhantomData<*const ()>,
}

impl Com {
    /// Joins the multithreaded apartment on the current thread.
    ///
    /// # Errors
    ///
    /// Fails if the thread already joined a single-threaded apartment.
    pub fn init_mta() -> Result<Self, AudioError> {
        // SAFETY: called once per guard; the matching CoUninitialize runs in Drop on the same
        // thread, because the guard cannot leave the thread (it is not Send).
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .context("CoInitializeEx")?;
        Ok(Self {
            _thread_bound: PhantomData,
        })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful CoInitializeEx made by `init_mta` on this thread.
        unsafe { CoUninitialize() };
    }
}

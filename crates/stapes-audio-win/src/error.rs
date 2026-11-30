use thiserror::Error;

/// Why a Windows audio call failed.
#[derive(Debug, Error)]
pub enum AudioError {
    /// A COM or WASAPI call returned an error.
    #[error("Windows audio call `{call}` failed: {source}")]
    Windows {
        /// The API that failed, for the log.
        call: &'static str,
        /// The underlying error, with its HRESULT.
        #[source]
        source: windows_core::Error,
    },
    /// An asynchronous call did not finish in time.
    #[error("Windows audio call `{call}` did not finish in time")]
    Timeout {
        /// The API that timed out.
        call: &'static str,
    },
    /// Windows reported success but returned nothing.
    #[error("Windows returned no {what}")]
    Missing {
        /// What was expected.
        what: &'static str,
    },
}

/// Adds the name of the failing call to a Windows error.
pub(crate) trait Context<T> {
    fn context(self, call: &'static str) -> Result<T, AudioError>;
}

impl<T> Context<T> for windows_core::Result<T> {
    fn context(self, call: &'static str) -> Result<T, AudioError> {
        self.map_err(|source| AudioError::Windows { call, source })
    }
}

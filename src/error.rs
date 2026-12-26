use std::fmt;

/// An error from a Windows API call. `Display` prints the system message, falling back to the
/// hexadecimal error code if the message is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    code: i32,
    message: String,
}

/// The result type returned by [`WindowBuilder::run`](crate::WindowBuilder::run). The error type
/// defaults to [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            write!(f, "Windows error {:#010x}", self.code as u32)
        } else {
            f.write_str(&self.message)
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(error: windows::core::Error) -> Self {
        Self {
            code: error.code().0,
            message: error.message().trim_end().to_owned(),
        }
    }
}

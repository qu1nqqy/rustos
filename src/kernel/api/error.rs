use crate::kernel::fs::FsError;
use core::fmt;

/// Ошибки `kapi`: ошибки файловой системы и самих дескрипторов
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Fs(FsError),
    // EBADF: дескриптор не открыт или открыт не для этой операции
    BadFd,
    /// EMFILE: у процесса кончились дескрипторы
    TooManyFiles,
}

impl From<FsError> for Error {
    fn from(error: FsError) -> Error {
        Error::Fs(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Fs(error) => error.fmt(f),
            Error::BadFd => write!(f, "Bad file descriptor"),
            Error::TooManyFiles => write!(f, "Too many open files"),
        }
    }
}

pub type Result<T> = core::result::Result<T, Error>;

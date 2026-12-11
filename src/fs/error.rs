use core::fmt;

/// Ошибки файловой системы. Каждая соответствует коду errno в Linux
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    NotFound,
    NotDir,
    IsDir,
    Exists,
    NotEmpty,
    Invalid,
    NameTooLong,
    NotPermitted,
    Loop,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let message = match self {
            FsError::NotFound => "No such file or directory",
            FsError::NotDir => "Not a directory",
            FsError::IsDir => "Is a directory",
            FsError::Exists => "File exists",
            FsError::NotEmpty => "Directory not empty",
            FsError::Invalid => "Invalid argument",
            FsError::NameTooLong => "File name too long",
            FsError::NotPermitted => "Operation not permitted",
            FsError::Loop => "Too many levels of symbolic links",
        };
        f.write_str(message)
    }
}

/// `Result` с ошибкой файловой системы
pub type Result<T> = core::result::Result<T, FsError>;

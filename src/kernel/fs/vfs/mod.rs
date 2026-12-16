mod error;
mod filesystem;
mod inode;
pub mod path;
mod resolve;

pub use error::{FsError, Result};
pub use filesystem::Filesystem;
pub use inode::{Kind, Stat};
pub use resolve::MAX_SYMLINKS;

// номер inode. уникален для удобства и подсказок по типизации
pub type Ino = u64;
// номер корневого каталога
pub const ROOT: Ino = 1;
// максимальная длина имени в каталоге, в байтах
pub const MAX_NAME_LEN: usize = 255;

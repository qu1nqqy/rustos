mod error;
mod filesystem;
mod inode;
mod resolve;

pub mod path;

use lazy_static::lazy_static;
use spin::Mutex;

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
/// Домашний каталог пользователя
pub const HOME: &str = "/home/user";
/// Каталоги, которые есть по умолчанию
pub const STANDARD_DIRS: &[&str] = &[
    "/etc", "/home", HOME, "/root", "/tmp", "/usr", "/usr/bin", "/var", "/var/log",
];

lazy_static! {
    pub static ref FS: Mutex<Filesystem> = Mutex::new(standard_tree());
}

pub fn standard_tree() -> Filesystem {
    let mut fs = Filesystem::new(crate::time::now);
    for path in STANDARD_DIRS {
        let (dir, name) = fs.resolve_parent(ROOT, path).expect("parent exists");
        fs.mkdir(dir, name).expect("standard directory");
    }
    fs
}

#[cfg(test)]
mod tests;

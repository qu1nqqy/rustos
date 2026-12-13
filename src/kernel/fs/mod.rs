mod procfs;
mod rootfs;
pub mod vfs;

use alloc::vec;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use spin::Mutex;

pub use rootfs::{OS_RELEASE, STANDARD_DIRS, STANDARD_FILES, STANDARD_SYMLINKS, standard_tree};
pub use vfs::{Filesystem, FsError, Ino, Kind, MAX_NAME_LEN, MAX_SYMLINKS, ROOT, Result, Stat};

/// Домашний каталог пользователя
pub const HOME: &str = "/home/user";
lazy_static! {
    pub static ref FS: Mutex<Filesystem> = Mutex::new(standard_tree());
}

pub fn read_file(fs: &Filesystem, path: &str) -> Result<Vec<u8>> {
    let file = fs.resolve(ROOT, path, true)?;
    if let Some(content) = fs.snapshot(file)? {
        return Ok(content);
    }
    let mut content = vec![0; fs.stat(file)?.size];
    let count = fs.read(file, 0, &mut content)?;
    content.truncate(count);
    Ok(content)
}

#[cfg(test)]
mod tests;

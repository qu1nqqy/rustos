mod error;
mod filesystem;
mod inode;
mod resolve;

mod procfs;

pub mod path;

use alloc::vec;
use alloc::vec::Vec;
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
/// Символические ссылки, которые есть по умолчанию
pub const STANDARD_SYMLINKS: &[(&str, &str)] = &[("/bin", "usr/bin")];
/// Содержимое `/etc/os-release`
pub const OS_RELEASE: &str = concat!(
    "NAME=\"",
    env!("CARGO_PKG_NAME"),
    "\"\n",
    "VERSION=\"",
    env!("CARGO_PKG_VERSION"),
    "\"\n",
    "ID=",
    env!("CARGO_PKG_NAME"),
    "\n",
    "PRETTY_NAME=\"",
    env!("CARGO_PKG_NAME"),
    " ",
    env!("CARGO_PKG_VERSION"),
    "\"\n",
);
// TODO: добавить rootfs/etc/issue и включить его как /etc/issue в стандартное дерево
// TODO: генерировать список из rootfs/ в build.rs, чтобы не перечислять файлы вручную
pub const STANDARD_FILES: &[(&str, &[u8])] = &[
    ("/etc/hostname", include_bytes!("../rootfs/etc/hostname")),
    ("/etc/motd", include_bytes!("../rootfs/etc/motd")),
    ("/etc/os-release", OS_RELEASE.as_bytes()),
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
    for (path, target) in STANDARD_SYMLINKS {
        let (dir, name) = fs.resolve_parent(ROOT, path).expect("parent exists");
        fs.symlink(dir, name, target).expect("standard symlink");
    }
    for (path, content) in STANDARD_FILES {
        let (dir, name) = fs.resolve_parent(ROOT, path).expect("parent exists");
        let file = fs.create(dir, name).expect("standard file");
        fs.write(file, 0, content).expect("standard file content");
    }
    procfs::mount(&mut fs).expect("mount procfs");
    fs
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

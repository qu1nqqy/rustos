use super::{Filesystem, HOME, ROOT, procfs};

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
    "VERSION_ID=",
    env!("CARGO_PKG_VERSION"),
    "\n",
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
    (
        "/etc/hostname",
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/rootfs/etc/hostname")),
    ),
    (
        "/etc/motd",
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/rootfs/etc/motd")),
    ),
    ("/etc/os-release", OS_RELEASE.as_bytes()),
];
pub fn standard_tree() -> Filesystem {
    let mut fs = Filesystem::new(crate::kernel::time::now);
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

use super::files::modify::{cp::copy, rm::remove_tree};
use crate::kernel::api::{self, Error, Flags, FsError};

#[test_case]
fn recursive_copy_and_remove_preserve_links() {
    api::mkdir_all("/tmp/ch11/source/child").unwrap();
    api::touch("/tmp/ch11/source/child/file").unwrap();
    api::symlink("/etc", "/tmp/ch11/source/link").unwrap();
    assert!(copy("/tmp/ch11/source", "/tmp/ch11/source/nested", true).is_err());
    copy("/tmp/ch11/source", "/tmp/ch11/copy", true).unwrap();
    assert_eq!(api::readlink("/tmp/ch11/copy/link").unwrap(), "/etc");
    assert!(api::stat("/tmp/ch11/copy/child/file").is_ok());
    remove_tree("/tmp/ch11").unwrap();
    assert!(api::stat("/etc/hostname").is_ok());
}

#[test_case]
fn moving_directory_updates_parent_and_preserves_inode() {
    api::mkdir_all("/tmp/ch11-move/a/child").unwrap();
    api::mkdir("/tmp/ch11-move/b").unwrap();
    let original = api::stat("/tmp/ch11-move/a/child").unwrap().ino;
    assert!(api::rename("/tmp/ch11-move/a", "/tmp/ch11-move/a/child/sub").is_err());
    api::rename("/tmp/ch11-move/a/child", "/tmp/ch11-move/b/child").unwrap();
    assert_eq!(api::stat("/tmp/ch11-move/b/child").unwrap().ino, original);
    assert_eq!(
        api::stat("/tmp/ch11-move/b/child/.."),
        api::stat("/tmp/ch11-move/b")
    );
    remove_tree("/tmp/ch11-move").unwrap();
}

#[test_case]
fn touch_and_rename_preserve_open_file() {
    let source = "/tmp/ch11-open";
    let target = "/tmp/ch11-renamed";
    api::touch(source).unwrap();
    let fd = api::open(source, Flags::READ | Flags::WRITE).unwrap();
    api::write_all(fd, b"before").unwrap();
    let ino = api::fstat(fd).unwrap().ino;

    api::touch(source).unwrap();
    api::rename(source, target).unwrap();
    assert_eq!(api::stat(source), Err(Error::Fs(FsError::NotFound)));
    assert_eq!(api::stat(target).unwrap().ino, ino);
    assert_eq!(api::read_to_end(target).unwrap(), b"before");

    api::write_all(fd, b" after").unwrap();
    api::close(fd).unwrap();
    assert_eq!(api::read_to_end(target).unwrap(), b"before after");
    api::unlink(target).unwrap();
}

use super::*;

#[test_case]
fn recursive_copy_and_remove_preserve_links() {
    kapi::mkdir_all("/tmp/ch11/source/child").unwrap();
    kapi::touch("/tmp/ch11/source/child/file").unwrap();
    kapi::symlink("/etc", "/tmp/ch11/source/link").unwrap();
    assert!(copy("/tmp/ch11/source", "/tmp/ch11/source/nested", true).is_err());
    copy("/tmp/ch11/source", "/tmp/ch11/copy", true).unwrap();
    assert_eq!(kapi::readlink("/tmp/ch11/copy/link").unwrap(), "/etc");
    assert!(kapi::stat("/tmp/ch11/copy/child/file").is_ok());
    remove_tree("/tmp/ch11").unwrap();
    assert!(kapi::stat("/etc/hostname").is_ok());
}

#[test_case]
fn moving_directory_updates_parent_and_preserves_inode() {
    kapi::mkdir_all("/tmp/ch11-move/a/child").unwrap();
    kapi::mkdir("/tmp/ch11-move/b").unwrap();
    let original = kapi::stat("/tmp/ch11-move/a/child").unwrap().ino;
    assert!(kapi::rename("/tmp/ch11-move/a", "/tmp/ch11-move/a/child/sub").is_err());
    kapi::rename("/tmp/ch11-move/a/child", "/tmp/ch11-move/b/child").unwrap();
    assert_eq!(kapi::stat("/tmp/ch11-move/b/child").unwrap().ino, original);
    assert_eq!(
        kapi::stat("/tmp/ch11-move/b/child/.."),
        kapi::stat("/tmp/ch11-move/b")
    );
    remove_tree("/tmp/ch11-move").unwrap();
}

#[test_case]
fn touch_and_rename_preserve_open_file() {
    let source = "/tmp/ch11-open";
    let target = "/tmp/ch11-renamed";
    kapi::touch(source).unwrap();
    let fd = kapi::open(source, Flags::READ | Flags::WRITE).unwrap();
    kapi::write_all(fd, b"before").unwrap();
    let ino = kapi::fstat(fd).unwrap().ino;

    kapi::touch(source).unwrap();
    kapi::rename(source, target).unwrap();
    assert_eq!(kapi::stat(source), Err(Error::Fs(FsError::NotFound)));
    assert_eq!(kapi::stat(target).unwrap().ino, ino);
    assert_eq!(kapi::read_to_end(target).unwrap(), b"before");

    kapi::write_all(fd, b" after").unwrap();
    kapi::close(fd).unwrap();
    assert_eq!(kapi::read_to_end(target).unwrap(), b"before after");
    kapi::unlink(target).unwrap();
}

use super::vfs::path;
use super::*;
use alloc::string::ToString;

#[test_case]
fn test_error_messages_like_strerror() {
    let cases = [
        (FsError::NotFound, "No such file or directory"),
        (FsError::NotDir, "Not a directory"),
        (FsError::IsDir, "Is a directory"),
        (FsError::Exists, "File exists"),
        (FsError::NotEmpty, "Directory not empty"),
        (FsError::Invalid, "Invalid argument"),
        (FsError::NameTooLong, "File name too long"),
        (FsError::NotPermitted, "Operation not permitted"),
        (FsError::Loop, "Too many levels of symbolic links"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

#[test_case]
fn test_root_is_first_inode() {
    let fs = Filesystem::new(|| 0);
    assert_eq!(fs.stat(ROOT).unwrap().ino, ROOT);
    assert_eq!(fs.inode_count(), 1);
}

#[test_case]
fn test_standard_tree() {
    let fs = standard_tree();
    for path in STANDARD_DIRS {
        let dir = fs.resolve(ROOT, path, true).expect(path);
        assert_eq!(fs.stat(dir).unwrap().kind, Kind::Dir, "{}", path);
        assert_eq!(fs.path_of(dir).unwrap(), *path);
    }
    let proc = fs.resolve(ROOT, "/proc", true).unwrap();
    let proc_entries = fs.read_dir(proc).unwrap();
    assert_eq!(proc_entries.len(), 5);
    let process = fs.resolve(proc, "1", true).unwrap();
    let process_entries = fs.read_dir(process).unwrap();
    assert_eq!(process_entries.len(), 1);
    let expected = 2
        + STANDARD_DIRS.len()
        + STANDARD_SYMLINKS.len()
        + STANDARD_FILES.len()
        + proc_entries.len()
        + process_entries.len();
    assert_eq!(fs.inode_count(), expected);
}

#[test_case]
fn test_standard_files_content() {
    let fs = standard_tree();
    for (path, content) in STANDARD_FILES {
        let file = fs.resolve(ROOT, path, true).expect(path);
        assert_eq!(fs.stat(file).unwrap().kind, Kind::File, "{}", path);
        assert_eq!(read_file(&fs, path).unwrap(), *content, "{}", path);
    }
}

#[test_case]
fn test_hostname() {
    let fs = standard_tree();
    assert_eq!(read_file(&fs, "/etc/hostname").unwrap(), b"rustos\n");
}

#[test_case]
fn test_motd_is_ascii() {
    // экран VGA показывает только ASCII (кодовая страница 437)
    let fs = standard_tree();
    let motd = read_file(&fs, "/etc/motd").unwrap();
    assert!(!motd.is_empty());
    assert!(motd.is_ascii());
    assert!(motd.ends_with(b"\n"));
}

#[test_case]
fn test_os_release() {
    let lines: alloc::vec::Vec<&str> = OS_RELEASE.lines().collect();
    assert_eq!(
        lines,
        [
            "NAME=\"rustos\"",
            concat!("VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
            concat!("VERSION_ID=", env!("CARGO_PKG_VERSION")),
            "ID=rustos",
            concat!("PRETTY_NAME=\"rustos ", env!("CARGO_PKG_VERSION"), "\""),
        ]
    );
    assert!(OS_RELEASE.ends_with('\n'));
}

#[test_case]
fn test_bin_is_symlink_to_usr_bin() {
    let fs = standard_tree();
    let bin = fs.resolve(ROOT, "/bin", false).unwrap();
    assert_eq!(fs.stat(bin).unwrap().kind, Kind::Symlink);
    assert_eq!(fs.read_link(bin), Ok("usr/bin"));
    let usr_bin = fs.resolve(ROOT, "/usr/bin", true).unwrap();
    assert_eq!(fs.resolve(ROOT, "/bin", true), Ok(usr_bin));
    assert_eq!(fs.resolve(ROOT, "/bin/", false), Ok(usr_bin));
}

#[test_case]
fn test_standard_symlinks_resolve() {
    let fs = standard_tree();
    for (path, _) in STANDARD_SYMLINKS {
        assert!(fs.resolve(ROOT, path, true).is_ok(), "{} is dangling", path);
    }
}

#[test_case]
fn test_standard_tree_times() {
    crate::kernel::time::set_time(1_793_095_200);
    let fs = standard_tree();
    let file = fs.resolve(ROOT, "/etc/hostname", true).unwrap();
    assert_eq!(fs.stat(file).unwrap().mtime, 1_793_095_200);
}

#[test_case]
fn test_read_file_errors() {
    let fs = standard_tree();
    assert_eq!(read_file(&fs, "/etc/nope"), Err(FsError::NotFound));
    assert_eq!(read_file(&fs, "/etc"), Err(FsError::IsDir));
    assert_eq!(read_file(&fs, "/etc/hostname/x"), Err(FsError::NotDir));
}

#[test_case]
fn test_read_file_empty_and_through_symlink() {
    let mut fs = standard_tree();
    let tmp = fs.resolve(ROOT, "/tmp", true).unwrap();
    fs.create(tmp, "empty").unwrap();
    fs.symlink(tmp, "host", "/etc/hostname").unwrap();
    assert_eq!(read_file(&fs, "/tmp/empty").unwrap(), b"");
    assert_eq!(read_file(&fs, "/tmp/host").unwrap(), b"rustos\n");
}

#[test_case]
fn test_home_is_standard_dir() {
    assert!(STANDARD_DIRS.contains(&HOME));
    let fs = FS.lock();
    let home = fs.resolve(ROOT, HOME, true).unwrap();
    assert_eq!(fs.stat(home).unwrap().kind, Kind::Dir);
}

#[test_case]
fn test_standard_dirs_parents_first() {
    for (i, path) in STANDARD_DIRS.iter().enumerate() {
        let (parent, _) = path::split_last(path);
        assert!(
            parent == "/" || STANDARD_DIRS[..i].contains(&parent),
            "{} before its parent",
            path
        );
    }
}

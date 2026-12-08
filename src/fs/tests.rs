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
    // корень и все стандартные каталоги, больше ничего
    assert_eq!(fs.inode_count(), STANDARD_DIRS.len() + 1);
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

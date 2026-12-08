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

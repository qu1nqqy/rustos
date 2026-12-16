// Только то, что не трогает глобальный процесс: функции kapi с CURRENT
// проверяются в tests/kapi.rs

use super::*;
use crate::kernel::fs::FsError;
use alloc::string::ToString;

#[test_case]
fn test_error_messages() {
    assert_eq!(Error::BadFd.to_string(), "Bad file descriptor");
    assert_eq!(Error::TooManyFiles.to_string(), "Too many open files");
    assert_eq!(
        Error::Fs(FsError::NotFound).to_string(),
        "No such file or directory"
    );
}

#[test_case]
fn test_error_from_fs_error() {
    fn fails() -> Result<()> {
        Err(FsError::Exists)?;
        Ok(())
    }
    assert_eq!(fails(), Err(Error::Fs(FsError::Exists)));
    assert_eq!(Error::from(FsError::Loop), Error::Fs(FsError::Loop));
}

#[test_case]
fn test_flags() {
    let flags = Flags::WRITE | Flags::CREATE;
    assert!(flags.contains(Flags::WRITE));
    assert!(flags.contains(Flags::CREATE));
    assert!(flags.contains(Flags::WRITE | Flags::CREATE));
    assert!(!flags.contains(Flags::READ));
    assert!(!flags.contains(Flags::WRITE | Flags::TRUNCATE));
}

#[test_case]
fn test_flags_distinct() {
    let all = [
        Flags::READ,
        Flags::WRITE,
        Flags::CREATE,
        Flags::TRUNCATE,
        Flags::APPEND,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(!a.contains(*b) && !b.contains(*a));
        }
    }
}

#[test_case]
fn test_standard_fds() {
    assert_eq!((STDIN, STDOUT, STDERR), (0, 1, 2));
}

#[test_case]
fn proc_files_are_readable_but_cannot_be_opened_for_writing() {
    let data = read_to_end("/proc/cpuinfo").unwrap();
    assert!(data.starts_with(b"processor\t: 0\nvendor_id\t: "));
    let memory = read_to_end("/proc/meminfo").unwrap();
    assert_eq!(
        memory,
        alloc::format!(
            "MemTotal: {} kB\n",
            crate::kernel::memory::usable_bytes() / 1024
        )
        .as_bytes()
    );
    assert!(open("/proc/uptime", Flags::WRITE).is_err());
    let fd = open("/proc/uptime", Flags::READ).unwrap();
    let mut byte = [0];
    assert_eq!(read(fd, &mut byte).unwrap(), 1);
    assert!(byte[0].is_ascii_digit());
    while read(fd, &mut byte).unwrap() != 0 {}
    assert_eq!(byte, [b'\n']);
    close(fd).unwrap();
}

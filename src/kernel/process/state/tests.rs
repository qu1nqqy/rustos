use super::*;
use crate::kernel::fs::{FsError::*, ROOT};
use alloc::vec;

/// Файловая система для тестов: `/etc/hostname`, `/tmp`, `/home`.
/// Процесс начинает в `/tmp`
fn setup() -> (Filesystem, Process) {
    let mut fs = Filesystem::new(|| 0);
    let etc = fs.mkdir(ROOT, "etc").unwrap();
    let hostname = fs.create(etc, "hostname").unwrap();
    fs.write(hostname, 0, b"rustos\n").unwrap();
    let tmp = fs.mkdir(ROOT, "tmp").unwrap();
    fs.mkdir(ROOT, "home").unwrap();
    (fs, Process::new(tmp))
}

fn read_all(process: &mut Process, fs: &Filesystem, fd: Fd) -> Vec<u8> {
    let mut content = Vec::new();
    let mut buf = [0; 3];
    loop {
        let count = process.read(fs, fd, &mut buf).unwrap();
        if count == 0 {
            return content;
        }
        content.extend_from_slice(&buf[..count]);
    }
}

fn file_content(fs: &Filesystem, path: &str) -> Vec<u8> {
    crate::kernel::fs::read_file(fs, path).unwrap()
}

const RW: Flags = Flags(Flags::READ.0 | Flags::WRITE.0);

// процесс

#[test_case]
fn test_new_process_has_standard_fds() {
    let (_, process) = setup();
    assert_eq!(process.open_count(), 3);
}

#[test_case]
fn test_chdir_and_getcwd() {
    let (fs, mut process) = setup();
    assert_eq!(process.getcwd(&fs).unwrap(), "/tmp");
    process.chdir(&fs, "../etc").unwrap();
    assert_eq!(process.getcwd(&fs).unwrap(), "/etc");
    process.chdir(&fs, "/").unwrap();
    assert_eq!(process.cwd(), ROOT);
}

#[test_case]
fn test_chdir_errors_keep_cwd() {
    let (fs, mut process) = setup();
    assert_eq!(process.chdir(&fs, "/nope"), Err(Error::Fs(NotFound)));
    assert_eq!(process.chdir(&fs, "/etc/hostname"), Err(Error::Fs(NotDir)));
    assert_eq!(process.getcwd(&fs).unwrap(), "/tmp");
}

#[test_case]
fn test_getcwd_of_removed_directory() {
    let (mut fs, mut process) = setup();
    process.chdir(&fs, "/home").unwrap();
    fs.rmdir(ROOT, "home").unwrap();
    assert_eq!(process.getcwd(&fs), Err(Error::Fs(NotFound)));
}

// открытие

#[test_case]
fn test_open_existing() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    assert_eq!(fd, 3);
    assert_eq!(read_all(&mut process, &fs, fd), b"rustos\n");
}

#[test_case]
fn test_open_relative_to_cwd() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "../etc/hostname", Flags::READ)
        .unwrap();
    assert_eq!(read_all(&mut process, &fs, fd), b"rustos\n");
}

#[test_case]
fn test_open_missing() {
    let (mut fs, mut process) = setup();
    assert_eq!(
        process.open(&mut fs, "nope", Flags::READ),
        Err(Error::Fs(NotFound))
    );
    assert_eq!(
        process.open(&mut fs, "nope", Flags::WRITE),
        Err(Error::Fs(NotFound))
    );
    assert_eq!(process.open_count(), 3);
}

#[test_case]
fn test_open_create() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "new.txt", Flags::WRITE | Flags::CREATE)
        .unwrap();
    process.write(&mut fs, fd, b"hello").unwrap();
    assert_eq!(file_content(&fs, "/tmp/new.txt"), b"hello");
}

#[test_case]
fn test_open_create_existing_keeps_content() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "/etc/hostname", Flags::READ | Flags::CREATE)
        .unwrap();
    assert_eq!(read_all(&mut process, &fs, fd), b"rustos\n");
}

#[test_case]
fn test_open_create_in_missing_directory() {
    let (mut fs, mut process) = setup();
    assert_eq!(
        process.open(&mut fs, "/nope/new", Flags::WRITE | Flags::CREATE),
        Err(Error::Fs(NotFound))
    );
}

#[test_case]
fn test_open_without_read_or_write() {
    let (mut fs, mut process) = setup();
    assert_eq!(
        process.open(&mut fs, "/etc/hostname", Flags::CREATE),
        Err(Error::Fs(Invalid))
    );
}

#[test_case]
fn test_open_truncate() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "/etc/hostname", Flags::WRITE | Flags::TRUNCATE)
        .unwrap();
    assert_eq!(file_content(&fs, "/etc/hostname"), b"");
    process.write(&mut fs, fd, b"new").unwrap();
    assert_eq!(file_content(&fs, "/etc/hostname"), b"new");
}

#[test_case]
fn test_truncate_needs_write() {
    let (mut fs, mut process) = setup();
    process
        .open(&mut fs, "/etc/hostname", Flags::READ | Flags::TRUNCATE)
        .unwrap();
    assert_eq!(file_content(&fs, "/etc/hostname"), b"rustos\n");
}

#[test_case]
fn test_open_directory() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc", Flags::READ).unwrap();
    let mut buf = [0; 4];
    assert_eq!(process.read(&fs, fd, &mut buf), Err(Error::Fs(IsDir)));
    assert_eq!(
        process.open(&mut fs, "/etc", Flags::WRITE),
        Err(Error::Fs(IsDir))
    );
}

#[test_case]
fn test_open_follows_symlink() {
    let (mut fs, mut process) = setup();
    process.symlink(&mut fs, "/etc/hostname", "host").unwrap();
    let fd = process.open(&mut fs, "host", Flags::READ).unwrap();
    assert_eq!(read_all(&mut process, &fs, fd), b"rustos\n");
}

// дескрипторы

#[test_case]
fn test_lowest_free_fd() {
    let (mut fs, mut process) = setup();
    let a = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let b = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let c = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    assert_eq!((a, b, c), (3, 4, 5));
    process.close(&mut fs, b).unwrap();
    assert_eq!(process.open(&mut fs, "/etc", Flags::READ), Ok(4));
    assert_eq!(process.open(&mut fs, "/etc", Flags::READ), Ok(6));
}

#[test_case]
fn test_closed_standard_fd_reused() {
    let (mut fs, mut process) = setup();
    process.close(&mut fs, STDIN).unwrap();
    assert_eq!(
        process.open(&mut fs, "/etc/hostname", Flags::READ),
        Ok(STDIN)
    );
}

#[test_case]
fn test_too_many_files() {
    let (mut fs, mut process) = setup();
    for _ in 3..MAX_FDS {
        process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    }
    assert_eq!(process.open_count(), MAX_FDS);
    assert_eq!(
        process.open(&mut fs, "/etc/hostname", Flags::READ),
        Err(Error::TooManyFiles)
    );
    // без свободного номера файл не создаётся и не обрезается
    assert_eq!(
        process.open(&mut fs, "new", Flags::WRITE | Flags::CREATE),
        Err(Error::TooManyFiles)
    );
    assert!(fs.resolve(process.cwd(), "new", true).is_err());
    assert_eq!(
        process.open(&mut fs, "/etc/hostname", Flags::WRITE | Flags::TRUNCATE),
        Err(Error::TooManyFiles)
    );
    assert_eq!(file_content(&fs, "/etc/hostname"), b"rustos\n");
    process.close(&mut fs, 10).unwrap();
    assert_eq!(process.open(&mut fs, "/etc/hostname", Flags::READ), Ok(10));
}

#[test_case]
fn test_close_errors() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    process.close(&mut fs, fd).unwrap();
    assert_eq!(process.close(&mut fs, fd), Err(Error::BadFd));
    assert_eq!(process.close(&mut fs, 100), Err(Error::BadFd));
    let mut buf = [0; 4];
    assert_eq!(process.read(&fs, fd, &mut buf), Err(Error::BadFd));
    assert_eq!(process.write(&mut fs, fd, b"x"), Err(Error::BadFd));
    assert_eq!(process.fstat(&fs, fd), Err(Error::BadFd));
}

#[test_case]
fn test_unlinked_file_readable_until_close() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let ino = process.fstat(&fs, fd).unwrap().ino;
    process.unlink(&mut fs, "/etc/hostname").unwrap();
    assert_eq!(read_all(&mut process, &fs, fd), b"rustos\n");
    assert_eq!(process.fstat(&fs, fd).unwrap().nlink, 0);
    process.close(&mut fs, fd).unwrap();
    assert_eq!(fs.stat(ino), Err(NotFound));
}

// чтение и запись

#[test_case]
fn test_read_advances_offset() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let mut buf = [0; 4];
    assert_eq!(process.read(&fs, fd, &mut buf), Ok(4));
    assert_eq!(&buf, b"rust");
    assert_eq!(process.read(&fs, fd, &mut buf), Ok(3));
    assert_eq!(&buf[..3], b"os\n");
    assert_eq!(process.read(&fs, fd, &mut buf), Ok(0));
}

#[test_case]
fn test_two_fds_have_own_offsets() {
    let (mut fs, mut process) = setup();
    let a = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let b = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let mut buf = [0; 4];
    process.read(&fs, a, &mut buf).unwrap();
    assert_eq!(read_all(&mut process, &fs, b), b"rustos\n");
    assert_eq!(read_all(&mut process, &fs, a), b"os\n");
}

#[test_case]
fn test_write_advances_offset() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "f", Flags::WRITE | Flags::CREATE)
        .unwrap();
    process.write(&mut fs, fd, b"ab").unwrap();
    process.write(&mut fs, fd, b"cd").unwrap();
    assert_eq!(file_content(&fs, "/tmp/f"), b"abcd");
}

#[test_case]
fn test_write_overwrites_from_start() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "/etc/hostname", Flags::WRITE)
        .unwrap();
    process.write(&mut fs, fd, b"RU").unwrap();
    assert_eq!(file_content(&fs, "/etc/hostname"), b"RUstos\n");
}

#[test_case]
fn test_append() {
    let (mut fs, mut process) = setup();
    let fd = process
        .open(&mut fs, "/etc/hostname", Flags::WRITE | Flags::APPEND)
        .unwrap();
    process.write(&mut fs, fd, b"one\n").unwrap();
    // кто-то другой дописал файл: APPEND всё равно пишет в конец
    let other = process
        .open(&mut fs, "/etc/hostname", Flags::WRITE)
        .unwrap();
    process.write(&mut fs, other, b"R").unwrap();
    let ino = process.fstat(&fs, fd).unwrap().ino;
    let size = fs.stat(ino).unwrap().size;
    fs.write(ino, size, b"two\n").unwrap();
    process.write(&mut fs, fd, b"three\n").unwrap();
    assert_eq!(
        file_content(&fs, "/etc/hostname"),
        b"Rustos\none\ntwo\nthree\n"
    );
}

#[test_case]
fn test_read_and_write_one_fd() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", RW).unwrap();
    let mut buf = [0; 4];
    process.read(&fs, fd, &mut buf).unwrap();
    // позиция общая: запись продолжает с того места, где кончилось чтение
    process.write(&mut fs, fd, b"OS").unwrap();
    assert_eq!(file_content(&fs, "/etc/hostname"), b"rustOS\n");
}

#[test_case]
fn test_wrong_direction_is_bad_fd() {
    let (mut fs, mut process) = setup();
    let read_only = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let write_only = process
        .open(&mut fs, "/etc/hostname", Flags::WRITE)
        .unwrap();
    let mut buf = [0; 4];
    assert_eq!(process.write(&mut fs, read_only, b"x"), Err(Error::BadFd));
    assert_eq!(process.read(&fs, write_only, &mut buf), Err(Error::BadFd));
    assert_eq!(file_content(&fs, "/etc/hostname"), b"rustos\n");
}

#[test_case]
fn test_terminal_fds() {
    let (mut fs, mut process) = setup();
    let mut buf = [0; 4];
    assert_eq!(process.read(&fs, STDIN, &mut buf), Ok(0));
    assert_eq!(process.write(&mut fs, STDOUT, b""), Ok(0));
    assert_eq!(process.fstat(&fs, STDOUT), Err(Error::Fs(Invalid)));
    process.close(&mut fs, STDERR).unwrap();
    assert_eq!(process.write(&mut fs, STDERR, b"x"), Err(Error::BadFd));
}

// метаданные

#[test_case]
fn test_stat_and_lstat() {
    let (mut fs, process) = setup();
    process.symlink(&mut fs, "/etc/hostname", "host").unwrap();
    let stat = process.stat(&fs, "host", true).unwrap();
    assert_eq!((stat.kind, stat.size), (Kind::File, 7));
    let lstat = process.stat(&fs, "host", false).unwrap();
    assert_eq!(
        (lstat.kind, lstat.size),
        (Kind::Symlink, "/etc/hostname".len())
    );
    assert_eq!(process.stat(&fs, "nope", true), Err(Error::Fs(NotFound)));
}

#[test_case]
fn test_fstat() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    assert_eq!(
        process.fstat(&fs, fd),
        Ok(process.stat(&fs, "/etc/hostname", true).unwrap())
    );
}

// каталоги и ссылки

#[test_case]
fn test_read_dir() {
    let (mut fs, mut process) = setup();
    process.mkdir(&mut fs, "dir").unwrap();
    process.symlink(&mut fs, "dir", "link").unwrap();
    let fd = process
        .open(&mut fs, "file", Flags::WRITE | Flags::CREATE)
        .unwrap();
    process.close(&mut fs, fd).unwrap();
    let entries = process.read_dir(&fs, ".").unwrap();
    let summary: Vec<(&str, Kind)> = entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.kind))
        .collect();
    assert_eq!(
        summary,
        [
            ("dir", Kind::Dir),
            ("file", Kind::File),
            ("link", Kind::Symlink)
        ]
    );
    assert_eq!(entries[0].ino, process.stat(&fs, "dir", true).unwrap().ino);
}

#[test_case]
fn test_read_dir_through_symlink_and_errors() {
    let (mut fs, process) = setup();
    process.symlink(&mut fs, "/etc", "etc").unwrap();
    let names: Vec<String> = process
        .read_dir(&fs, "etc")
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["hostname"]);
    assert_eq!(
        process.read_dir(&fs, "/etc/hostname"),
        Err(Error::Fs(NotDir))
    );
    assert_eq!(process.read_dir(&fs, "/nope"), Err(Error::Fs(NotFound)));
}

#[test_case]
fn test_mkdir_and_rmdir() {
    let (mut fs, process) = setup();
    process.mkdir(&mut fs, "a").unwrap();
    process.mkdir(&mut fs, "a/b").unwrap();
    assert_eq!(process.mkdir(&mut fs, "a"), Err(Error::Fs(Exists)));
    assert_eq!(process.mkdir(&mut fs, "x/y"), Err(Error::Fs(NotFound)));
    assert_eq!(process.rmdir(&mut fs, "a"), Err(Error::Fs(NotEmpty)));
    process.rmdir(&mut fs, "a/b/").unwrap();
    process.rmdir(&mut fs, "a").unwrap();
    assert_eq!(process.stat(&fs, "a", true), Err(Error::Fs(NotFound)));
}

#[test_case]
fn test_unlink() {
    let (mut fs, process) = setup();
    process.unlink(&mut fs, "/etc/hostname").unwrap();
    assert_eq!(
        process.stat(&fs, "/etc/hostname", true),
        Err(Error::Fs(NotFound))
    );
    assert_eq!(process.unlink(&mut fs, "/etc"), Err(Error::Fs(IsDir)));
}

#[test_case]
fn test_unlink_symlink_not_target() {
    let (mut fs, process) = setup();
    process.symlink(&mut fs, "/etc/hostname", "host").unwrap();
    process.unlink(&mut fs, "host").unwrap();
    assert!(process.stat(&fs, "/etc/hostname", true).is_ok());
}

#[test_case]
fn test_hard_link() {
    let (mut fs, process) = setup();
    process.link(&mut fs, "/etc/hostname", "copy").unwrap();
    let original = process.stat(&fs, "/etc/hostname", true).unwrap();
    let copy = process.stat(&fs, "copy", true).unwrap();
    assert_eq!(original.ino, copy.ino);
    assert_eq!(copy.nlink, 2);
    assert_eq!(
        process.link(&mut fs, "/etc", "etc"),
        Err(Error::Fs(NotPermitted))
    );
    assert_eq!(
        process.link(&mut fs, "/nope", "x"),
        Err(Error::Fs(NotFound))
    );
}

#[test_case]
fn test_hard_link_to_symlink_links_symlink() {
    let (mut fs, process) = setup();
    process.symlink(&mut fs, "/etc", "etc").unwrap();
    // ссылка на каталог через символическую ссылку - всё равно не каталог
    process.link(&mut fs, "etc", "etc2").unwrap();
    assert_eq!(process.readlink(&fs, "etc2").unwrap(), "/etc");
}

#[test_case]
fn test_symlink_and_readlink() {
    let (mut fs, process) = setup();
    process.symlink(&mut fs, "../etc/hostname", "host").unwrap();
    assert_eq!(process.readlink(&fs, "host").unwrap(), "../etc/hostname");
    assert_eq!(
        process.readlink(&fs, "/etc/hostname"),
        Err(Error::Fs(Invalid))
    );
    assert_eq!(
        process.symlink(&mut fs, "x", "host"),
        Err(Error::Fs(Exists))
    );
}

#[test_case]
fn test_operations_relative_to_cwd() {
    let (mut fs, mut process) = setup();
    process.chdir(&fs, "/home").unwrap();
    process.mkdir(&mut fs, "user").unwrap();
    process.chdir(&fs, "user").unwrap();
    let fd = process
        .open(&mut fs, "notes", Flags::WRITE | Flags::CREATE)
        .unwrap();
    process.write(&mut fs, fd, b"hi").unwrap();
    assert_eq!(file_content(&fs, "/home/user/notes"), b"hi");
    assert_eq!(process.getcwd(&fs).unwrap(), "/home/user");
}

#[test_case]
fn test_buffer_bigger_than_file() {
    let (mut fs, mut process) = setup();
    let fd = process.open(&mut fs, "/etc/hostname", Flags::READ).unwrap();
    let mut buf = vec![0; 100];
    assert_eq!(process.read(&fs, fd, &mut buf), Ok(7));
}

#[test_case]
fn generated_file_keeps_its_snapshot_until_close() {
    use core::sync::atomic::{AtomicU8, Ordering};
    static VALUE: AtomicU8 = AtomicU8::new(b'a');

    let (mut fs, mut process) = setup();
    fs.generated(process.cwd(), "snapshot", || {
        vec![VALUE.load(Ordering::Relaxed); 5]
    })
    .unwrap();

    let first = process.open(&mut fs, "snapshot", Flags::READ).unwrap();
    let mut byte = [0];
    assert_eq!(process.read(&fs, first, &mut byte).unwrap(), 1);
    assert_eq!(byte, [b'a']);
    VALUE.store(b'b', Ordering::Relaxed);

    let second = process.open(&mut fs, "snapshot", Flags::READ).unwrap();
    assert_eq!(read_all(&mut process, &fs, first), b"aaaa");
    assert_eq!(read_all(&mut process, &fs, second), b"bbbbb");
    process.close(&mut fs, first).unwrap();
    process.close(&mut fs, second).unwrap();
}

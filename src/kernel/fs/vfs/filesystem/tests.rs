use super::*;
use crate::kernel::fs::FsError::*;
use alloc::vec;
use core::sync::atomic::{AtomicI64, Ordering};

// часы для временных меток: тест сам решает, который сейчас час.
// Тесты выполняются по очереди, поэтому общие часы друг другу не мешают
static NOW: AtomicI64 = AtomicI64::new(0);

fn clock() -> i64 {
    NOW.load(Ordering::Relaxed)
}

fn set_now(now: i64) {
    NOW.store(now, Ordering::Relaxed);
}

fn new_fs() -> Filesystem {
    set_now(1000);
    Filesystem::new(clock)
}

fn names(fs: &Filesystem, dir: Ino) -> Vec<String> {
    fs.read_dir(dir)
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

fn content(fs: &Filesystem, ino: Ino) -> Vec<u8> {
    let mut buf = vec![0; fs.stat(ino).unwrap().size];
    let count = fs.read(ino, 0, &mut buf).unwrap();
    assert_eq!(count, buf.len());
    buf
}

// корень

#[test_case]
fn test_new_root() {
    let fs = new_fs();
    let root = fs.stat(ROOT).unwrap();
    assert_eq!(root.kind, Kind::Dir);
    assert_eq!(root.size, 0);
    assert_eq!(root.nlink, 2);
    assert_eq!((root.mtime, root.ctime), (1000, 1000));
    assert!(fs.read_dir(ROOT).unwrap().is_empty());
}

#[test_case]
fn test_root_dot_and_dotdot() {
    let fs = new_fs();
    assert_eq!(fs.lookup(ROOT, "."), Ok(ROOT));
    assert_eq!(fs.lookup(ROOT, ".."), Ok(ROOT));
}

#[test_case]
fn test_stat_missing_inode() {
    let fs = new_fs();
    assert_eq!(fs.stat(999), Err(NotFound));
}

// создание

#[test_case]
fn test_create_file() {
    let mut fs = new_fs();
    set_now(2000);
    let file = fs.create(ROOT, "a.txt").unwrap();
    assert_ne!(file, ROOT);
    let stat = fs.stat(file).unwrap();
    assert_eq!(stat.ino, file);
    assert_eq!(stat.kind, Kind::File);
    assert_eq!(stat.size, 0);
    assert_eq!(stat.nlink, 1);
    assert_eq!((stat.mtime, stat.ctime), (2000, 2000));
    assert_eq!(fs.lookup(ROOT, "a.txt"), Ok(file));
    assert_eq!(fs.inode_count(), 2);
}

#[test_case]
fn test_create_updates_directory_times() {
    let mut fs = new_fs();
    set_now(2000);
    fs.create(ROOT, "a").unwrap();
    let root = fs.stat(ROOT).unwrap();
    assert_eq!((root.mtime, root.ctime), (2000, 2000));
    assert_eq!(root.size, 1);
}

#[test_case]
fn test_inode_numbers_unique_and_not_reused() {
    let mut fs = new_fs();
    let a = fs.create(ROOT, "a").unwrap();
    fs.unlink(ROOT, "a").unwrap();
    let b = fs.create(ROOT, "b").unwrap();
    let c = fs.mkdir(ROOT, "c").unwrap();
    assert!(a != b && b != c && a != c);
}

#[test_case]
fn test_create_existing_name() {
    let mut fs = new_fs();
    fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.create(ROOT, "a"), Err(Exists));
    assert_eq!(fs.mkdir(ROOT, "a"), Err(Exists));
    assert_eq!(fs.symlink(ROOT, "a", "b"), Err(Exists));
    assert_eq!(fs.inode_count(), 2);
}

#[test_case]
fn test_create_dot_names() {
    let mut fs = new_fs();
    assert_eq!(fs.create(ROOT, "."), Err(Exists));
    assert_eq!(fs.mkdir(ROOT, ".."), Err(Exists));
    assert_eq!(fs.inode_count(), 1);
}

#[test_case]
fn test_create_bad_names() {
    let mut fs = new_fs();
    assert_eq!(fs.create(ROOT, ""), Err(Invalid));
    assert_eq!(fs.create(ROOT, "a/b"), Err(Invalid));
    let long = "x".repeat(MAX_NAME_LEN + 1);
    assert_eq!(fs.create(ROOT, &long), Err(NameTooLong));
    let longest = "x".repeat(MAX_NAME_LEN);
    assert!(fs.create(ROOT, &longest).is_ok());
}

#[test_case]
fn test_unusual_names_allowed() {
    let mut fs = new_fs();
    for name in ["...", ".hidden", "with space", "файл", "-n"] {
        let ino = fs.create(ROOT, name).unwrap();
        assert_eq!(fs.lookup(ROOT, name), Ok(ino));
    }
}

#[test_case]
fn test_create_in_file_or_missing_dir() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.create(file, "b"), Err(NotDir));
    assert_eq!(fs.mkdir(999, "b"), Err(NotFound));
    assert_eq!(fs.inode_count(), 2);
}

// каталоги

#[test_case]
fn test_mkdir() {
    let mut fs = new_fs();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    let stat = fs.stat(dir).unwrap();
    assert_eq!(stat.kind, Kind::Dir);
    assert_eq!(stat.nlink, 2);
    assert_eq!(fs.lookup(dir, "."), Ok(dir));
    assert_eq!(fs.lookup(dir, ".."), Ok(ROOT));
    // `..` нового каталога ссылается на корень
    assert_eq!(fs.stat(ROOT).unwrap().nlink, 3);
}

#[test_case]
fn test_nested_directories() {
    let mut fs = new_fs();
    let a = fs.mkdir(ROOT, "a").unwrap();
    let b = fs.mkdir(a, "b").unwrap();
    let file = fs.create(b, "file").unwrap();
    assert_eq!(fs.lookup(ROOT, "a"), Ok(a));
    assert_eq!(fs.lookup(a, "b"), Ok(b));
    assert_eq!(fs.lookup(b, "file"), Ok(file));
    assert_eq!(fs.lookup(b, ".."), Ok(a));
    assert_eq!(fs.lookup(a, ".."), Ok(ROOT));
    // имена в разных каталогах не мешают друг другу
    assert!(fs.create(ROOT, "file").is_ok());
}

#[test_case]
fn test_dir_nlink_counts_subdirectories() {
    let mut fs = new_fs();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    fs.mkdir(dir, "a").unwrap();
    fs.mkdir(dir, "b").unwrap();
    fs.create(dir, "file").unwrap();
    // запись в корне, своя `.` и `..` двух подкаталогов; файлы не считаются
    assert_eq!(fs.stat(dir).unwrap().nlink, 4);
    fs.rmdir(dir, "a").unwrap();
    assert_eq!(fs.stat(dir).unwrap().nlink, 3);
}

#[test_case]
fn test_read_dir_sorted() {
    let mut fs = new_fs();
    for name in ["c", "a", "B", "b"] {
        fs.create(ROOT, name).unwrap();
    }
    // BTreeMap хранит ключи по порядку байтов: заглавные раньше строчных
    assert_eq!(names(&fs, ROOT), ["B", "a", "b", "c"]);
}

#[test_case]
fn test_read_dir_returns_inodes() {
    let mut fs = new_fs();
    let a = fs.create(ROOT, "a").unwrap();
    let b = fs.mkdir(ROOT, "b").unwrap();
    assert_eq!(
        fs.read_dir(ROOT).unwrap(),
        [(String::from("a"), a), (String::from("b"), b)]
    );
}

#[test_case]
fn test_lookup_errors() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.lookup(ROOT, "missing"), Err(NotFound));
    assert_eq!(fs.lookup(file, "x"), Err(NotDir));
    assert_eq!(fs.lookup(file, "."), Err(NotDir));
    assert_eq!(fs.read_dir(file), Err(NotDir));
    assert_eq!(fs.lookup(999, "x"), Err(NotFound));
}

// чтение и запись

#[test_case]
fn test_write_and_read() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.write(file, 0, b"hello"), Ok(5));
    assert_eq!(fs.stat(file).unwrap().size, 5);
    assert_eq!(content(&fs, file), b"hello");
}

#[test_case]
fn test_read_from_offset() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"hello world").unwrap();
    let mut buf = [0; 5];
    assert_eq!(fs.read(file, 6, &mut buf), Ok(5));
    assert_eq!(&buf, b"world");
}

#[test_case]
fn test_read_short_and_past_end() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"abc").unwrap();
    let mut buf = [0; 10];
    assert_eq!(fs.read(file, 1, &mut buf), Ok(2));
    assert_eq!(&buf[..2], b"bc");
    assert_eq!(fs.read(file, 3, &mut buf), Ok(0));
    assert_eq!(fs.read(file, 100, &mut buf), Ok(0));
}

#[test_case]
fn test_read_into_empty_buffer() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"abc").unwrap();
    assert_eq!(fs.read(file, 0, &mut []), Ok(0));
}

#[test_case]
fn test_overwrite_middle() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"hello world").unwrap();
    fs.write(file, 6, b"WOR").unwrap();
    assert_eq!(content(&fs, file), b"hello WORld");
}

#[test_case]
fn test_append_at_end() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"ab").unwrap();
    fs.write(file, 2, b"cd").unwrap();
    assert_eq!(content(&fs, file), b"abcd");
}

#[test_case]
fn test_write_past_end_fills_zeros() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"ab").unwrap();
    fs.write(file, 4, b"cd").unwrap();
    assert_eq!(content(&fs, file), b"ab\0\0cd");
}

#[test_case]
fn test_write_updates_times() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    set_now(3000);
    fs.write(file, 0, b"x").unwrap();
    let stat = fs.stat(file).unwrap();
    assert_eq!((stat.mtime, stat.ctime), (3000, 3000));
    // содержимое каталога не изменилось
    assert_eq!(fs.stat(ROOT).unwrap().mtime, 1000);
}

#[test_case]
fn test_truncate() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"hello").unwrap();
    set_now(4000);
    fs.truncate(file, 2).unwrap();
    assert_eq!(content(&fs, file), b"he");
    assert_eq!(fs.stat(file).unwrap().mtime, 4000);
    fs.truncate(file, 4).unwrap();
    assert_eq!(content(&fs, file), b"he\0\0");
    fs.truncate(file, 0).unwrap();
    assert_eq!(fs.stat(file).unwrap().size, 0);
}

#[test_case]
fn test_data_operations_on_directory() {
    let mut fs = new_fs();
    let mut buf = [0; 4];
    assert_eq!(fs.read(ROOT, 0, &mut buf), Err(IsDir));
    assert_eq!(fs.write(ROOT, 0, b"x"), Err(IsDir));
    assert_eq!(fs.truncate(ROOT, 0), Err(IsDir));
    assert_eq!(fs.read_link(ROOT), Err(Invalid));
}

#[test_case]
fn test_data_operations_on_missing_inode() {
    let mut fs = new_fs();
    let mut buf = [0; 4];
    assert_eq!(fs.read(999, 0, &mut buf), Err(NotFound));
    assert_eq!(fs.write(999, 0, b"x"), Err(NotFound));
    assert_eq!(fs.truncate(999, 0), Err(NotFound));
    assert_eq!(fs.read_link(999), Err(NotFound));
}

// символические ссылки

#[test_case]
fn test_symlink() {
    let mut fs = new_fs();
    let link = fs.symlink(ROOT, "link", "/etc/hostname").unwrap();
    let stat = fs.stat(link).unwrap();
    assert_eq!(stat.kind, Kind::Symlink);
    assert_eq!(stat.size, "/etc/hostname".len());
    assert_eq!(stat.nlink, 1);
    assert_eq!(fs.read_link(link), Ok("/etc/hostname"));
}

#[test_case]
fn test_symlink_target_not_checked() {
    let mut fs = new_fs();
    // ссылка на несуществующий путь - нормальная, «висячая» ссылка
    assert!(fs.symlink(ROOT, "dangling", "nowhere/at/all").is_ok());
    assert_eq!(fs.symlink(ROOT, "empty", ""), Err(NotFound));
}

#[test_case]
fn test_symlink_is_not_a_file() {
    let mut fs = new_fs();
    let link = fs.symlink(ROOT, "link", "a").unwrap();
    let mut buf = [0; 4];
    assert_eq!(fs.read(link, 0, &mut buf), Err(Invalid));
    assert_eq!(fs.write(link, 0, b"x"), Err(Invalid));
    assert_eq!(fs.truncate(link, 0), Err(Invalid));
    assert_eq!(fs.lookup(link, "x"), Err(NotDir));
}

#[test_case]
fn test_read_link_of_file() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.read_link(file), Err(Invalid));
}

// жёсткие ссылки

#[test_case]
fn test_hard_link() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    set_now(5000);
    fs.link(dir, "b", file).unwrap();
    assert_eq!(fs.lookup(dir, "b"), Ok(file));
    let stat = fs.stat(file).unwrap();
    assert_eq!(stat.nlink, 2);
    // число ссылок - метаданные: меняется ctime, но не mtime
    assert_eq!((stat.mtime, stat.ctime), (1000, 5000));
    assert_eq!(fs.stat(dir).unwrap().mtime, 5000);
}

#[test_case]
fn test_hard_link_shares_content() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.link(ROOT, "b", file).unwrap();
    let b = fs.lookup(ROOT, "b").unwrap();
    fs.write(b, 0, b"shared").unwrap();
    assert_eq!(content(&fs, file), b"shared");
}

#[test_case]
fn test_hard_link_to_directory_not_permitted() {
    let mut fs = new_fs();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    assert_eq!(fs.link(ROOT, "alias", dir), Err(NotPermitted));
    assert_eq!(fs.link(ROOT, "root", ROOT), Err(NotPermitted));
    assert_eq!(fs.stat(dir).unwrap().nlink, 2);
}

#[test_case]
fn test_hard_link_to_symlink() {
    let mut fs = new_fs();
    let link = fs.symlink(ROOT, "link", "a").unwrap();
    fs.link(ROOT, "link2", link).unwrap();
    assert_eq!(fs.stat(link).unwrap().nlink, 2);
}

#[test_case]
fn test_hard_link_errors() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.link(ROOT, "a", file), Err(Exists));
    assert_eq!(fs.link(ROOT, "", file), Err(Invalid));
    assert_eq!(fs.link(file, "b", file), Err(NotDir));
    assert_eq!(fs.link(ROOT, "b", 999), Err(NotFound));
    assert_eq!(fs.stat(file).unwrap().nlink, 1);
}

// удаление

#[test_case]
fn test_unlink_file() {
    let mut fs = new_fs();
    fs.create(ROOT, "a").unwrap();
    set_now(6000);
    fs.unlink(ROOT, "a").unwrap();
    assert_eq!(fs.lookup(ROOT, "a"), Err(NotFound));
    assert_eq!(fs.inode_count(), 1);
    assert_eq!(fs.stat(ROOT).unwrap().mtime, 6000);
}

#[test_case]
fn test_unlink_one_of_two_names() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"data").unwrap();
    fs.link(ROOT, "b", file).unwrap();
    set_now(7000);
    fs.unlink(ROOT, "a").unwrap();
    // inode жив, пока есть хотя бы одно имя
    assert_eq!(fs.lookup(ROOT, "b"), Ok(file));
    let stat = fs.stat(file).unwrap();
    assert_eq!(stat.nlink, 1);
    assert_eq!(stat.ctime, 7000);
    assert_eq!(content(&fs, file), b"data");
    fs.unlink(ROOT, "b").unwrap();
    assert_eq!(fs.stat(file), Err(NotFound));
    assert_eq!(fs.inode_count(), 1);
}

#[test_case]
fn test_unlink_symlink_keeps_target() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.symlink(ROOT, "link", "a").unwrap();
    fs.unlink(ROOT, "link").unwrap();
    assert_eq!(fs.lookup(ROOT, "a"), Ok(file));
    assert_eq!(fs.lookup(ROOT, "link"), Err(NotFound));
}

#[test_case]
fn test_unlink_errors() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.mkdir(ROOT, "dir").unwrap();
    assert_eq!(fs.unlink(ROOT, "missing"), Err(NotFound));
    assert_eq!(fs.unlink(ROOT, "dir"), Err(IsDir));
    assert_eq!(fs.unlink(ROOT, "."), Err(Invalid));
    assert_eq!(fs.unlink(ROOT, ".."), Err(Invalid));
    assert_eq!(fs.unlink(ROOT, ""), Err(Invalid));
    assert_eq!(fs.unlink(file, "x"), Err(NotDir));
    assert_eq!(fs.inode_count(), 3);
}

#[test_case]
fn test_rmdir() {
    let mut fs = new_fs();
    fs.mkdir(ROOT, "dir").unwrap();
    set_now(8000);
    fs.rmdir(ROOT, "dir").unwrap();
    assert_eq!(fs.lookup(ROOT, "dir"), Err(NotFound));
    let root = fs.stat(ROOT).unwrap();
    assert_eq!(root.nlink, 2);
    assert_eq!(root.mtime, 8000);
    assert_eq!(fs.inode_count(), 1);
}

#[test_case]
fn test_rmdir_not_empty() {
    let mut fs = new_fs();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    fs.create(dir, "file").unwrap();
    assert_eq!(fs.rmdir(ROOT, "dir"), Err(NotEmpty));
    fs.unlink(dir, "file").unwrap();
    assert_eq!(fs.rmdir(ROOT, "dir"), Ok(()));
}

#[test_case]
fn test_rmdir_errors() {
    let mut fs = new_fs();
    fs.create(ROOT, "file").unwrap();
    fs.symlink(ROOT, "link", "/").unwrap();
    assert_eq!(fs.rmdir(ROOT, "missing"), Err(NotFound));
    assert_eq!(fs.rmdir(ROOT, "file"), Err(NotDir));
    assert_eq!(fs.rmdir(ROOT, "link"), Err(NotDir));
    assert_eq!(fs.rmdir(ROOT, "."), Err(Invalid));
    assert_eq!(fs.rmdir(ROOT, ".."), Err(Invalid));
    assert_eq!(fs.inode_count(), 3);
}

#[test_case]
fn test_check_name() {
    assert_eq!(check_name("a"), Ok(()));
    assert_eq!(check_name("."), Ok(()));
    assert_eq!(check_name(""), Err(Invalid));
    assert_eq!(check_name("/"), Err(Invalid));
    assert_eq!(check_name("a/b"), Err(Invalid));
    // длина в байтах: кириллица занимает по два
    assert_eq!(check_name(&"я".repeat(127)), Ok(()));
    assert_eq!(check_name(&"я".repeat(128)), Err(NameTooLong));
}

// открытые inode

#[test_case]
fn test_unlinked_open_file_stays() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.write(file, 0, b"still here").unwrap();
    fs.retain(file).unwrap();
    fs.unlink(ROOT, "a").unwrap();
    // имени нет, но открытый файл можно дочитать
    assert_eq!(fs.lookup(ROOT, "a"), Err(NotFound));
    assert_eq!(fs.stat(file).unwrap().nlink, 0);
    assert_eq!(content(&fs, file), b"still here");
    fs.release(file).unwrap();
    assert_eq!(fs.stat(file), Err(NotFound));
    assert_eq!(fs.inode_count(), 1);
}

#[test_case]
fn test_release_keeps_file_with_names() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.retain(file).unwrap();
    fs.release(file).unwrap();
    assert_eq!(fs.lookup(ROOT, "a"), Ok(file));
}

#[test_case]
fn test_retain_counts() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    fs.retain(file).unwrap();
    fs.retain(file).unwrap();
    fs.unlink(ROOT, "a").unwrap();
    fs.release(file).unwrap();
    assert!(fs.stat(file).is_ok());
    fs.release(file).unwrap();
    assert_eq!(fs.stat(file), Err(NotFound));
}

#[test_case]
fn test_release_errors() {
    let mut fs = new_fs();
    let file = fs.create(ROOT, "a").unwrap();
    assert_eq!(fs.release(file), Err(Invalid));
    assert_eq!(fs.release(999), Err(NotFound));
    assert_eq!(fs.retain(999), Err(NotFound));
    assert_eq!(fs.lookup(ROOT, "a"), Ok(file));
}

#[test_case]
fn test_removed_open_directory_stays() {
    let mut fs = new_fs();
    let dir = fs.mkdir(ROOT, "dir").unwrap();
    fs.retain(dir).unwrap();
    fs.rmdir(ROOT, "dir").unwrap();
    assert_eq!(fs.stat(dir).unwrap().nlink, 0);
    assert_eq!(fs.stat(ROOT).unwrap().nlink, 2);
    fs.release(dir).unwrap();
    assert_eq!(fs.stat(dir), Err(NotFound));
}

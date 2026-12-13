#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustos::test_runner)]
#![reexport_test_harness_main = "test_main"]

// kapi с настоящими глобальными процессом и файловой системой. Подробные
// проверки - в unit-тестах Process; здесь - что обёртки работают вместе.
// Состояние общее для всех тестов: каждый тест работает в своём каталоге в /tmp

extern crate alloc;

mod common;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rustos::kernel::api::{self, Error, Flags};
use rustos::kernel::fs::{FsError, Kind};

entry_point!(test_kernel_main);

fn test_kernel_main(boot_info: &'static BootInfo) -> ! {
    rustos::init();
    common::init_heap(boot_info);

    test_main();
    rustos::kernel::arch::x86_64::hlt_loop();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustos::test_panic_handler(info)
}

/// Создаёт каталог `/tmp/name` и переходит в него
fn enter(name: &str) {
    api::chdir("/tmp").unwrap();
    api::mkdir(name).unwrap();
    api::chdir(name).unwrap();
}

#[test_case]
fn test_standard_tree_visible() {
    assert_eq!(api::read_to_end("/etc/hostname").unwrap(), b"rustos\n");
    assert_eq!(api::stat("/bin").unwrap().kind, Kind::Dir);
    assert_eq!(api::lstat("/bin").unwrap().kind, Kind::Symlink);
    assert_eq!(api::readlink("/bin").unwrap(), "usr/bin");
}

#[test_case]
fn test_write_then_read() {
    enter("write");
    let fd = api::open("notes", Flags::WRITE | Flags::CREATE).unwrap();
    api::write_all(fd, b"first line\n").unwrap();
    api::close(fd).unwrap();
    let fd = api::open("notes", Flags::WRITE | Flags::APPEND).unwrap();
    api::write_all(fd, b"second line\n").unwrap();
    assert_eq!(api::fstat(fd).unwrap().size, 23);
    api::close(fd).unwrap();
    assert_eq!(
        api::read_to_end("/tmp/write/notes").unwrap(),
        b"first line\nsecond line\n"
    );
}

#[test_case]
fn test_read_to_end_bigger_than_buffer() {
    enter("big");
    let data: alloc::vec::Vec<u8> = (0..2000).map(|i| (i % 251) as u8).collect();
    let fd = api::open("big", Flags::WRITE | Flags::CREATE).unwrap();
    api::write_all(fd, &data).unwrap();
    api::close(fd).unwrap();
    assert_eq!(api::read_to_end("big").unwrap(), data);
}

#[test_case]
fn test_read_to_end_closes_fd() {
    let fd = api::open("/etc/hostname", Flags::READ).unwrap();
    api::close(fd).unwrap();
    api::read_to_end("/etc/hostname").unwrap();
    assert_eq!(api::read_to_end("/nope"), Err(Error::Fs(FsError::NotFound)));
    assert_eq!(api::read_to_end("/etc"), Err(Error::Fs(FsError::IsDir)));
    // дескрипторы, открытые внутри read_to_end, закрыты: номер тот же
    assert_eq!(api::open("/etc/hostname", Flags::READ), Ok(fd));
    api::close(fd).unwrap();
}

#[test_case]
fn test_directories_and_links() {
    enter("links");
    api::mkdir("dir").unwrap();
    let fd = api::open("dir/file", Flags::WRITE | Flags::CREATE).unwrap();
    api::close(fd).unwrap();
    api::link("dir/file", "hard").unwrap();
    api::symlink("dir/file", "soft").unwrap();
    assert_eq!(api::stat("hard").unwrap().nlink, 2);
    assert_eq!(
        api::stat("soft").unwrap().ino,
        api::stat("hard").unwrap().ino
    );
    let names: alloc::vec::Vec<_> = api::read_dir(".")
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.kind))
        .collect();
    assert_eq!(
        names,
        [
            ("dir".into(), Kind::Dir),
            ("hard".into(), Kind::File),
            ("soft".into(), Kind::Symlink),
        ]
    );
    assert_eq!(
        api::link("dir", "dir2"),
        Err(Error::Fs(FsError::NotPermitted))
    );
    assert_eq!(api::rmdir("dir"), Err(Error::Fs(FsError::NotEmpty)));
    api::unlink("dir/file").unwrap();
    api::rmdir("dir").unwrap();
    assert_eq!(api::stat("hard").unwrap().nlink, 1);
    assert_eq!(api::stat("soft"), Err(Error::Fs(FsError::NotFound)));
}

#[test_case]
fn test_bad_fd() {
    let mut buf = [0; 4];
    assert_eq!(api::read(1000, &mut buf), Err(Error::BadFd));
    assert_eq!(api::write(1000, b"x"), Err(Error::BadFd));
    assert_eq!(api::close(1000), Err(Error::BadFd));
}

#[test_case]
fn test_stdout_goes_to_console() {
    assert_eq!(api::write(api::STDOUT, b"kapi stdout\n"), Ok(12));
    api::write_all(api::STDERR, b"kapi stderr\n").unwrap();
}

#[test_case]
fn test_chdir_and_getcwd() {
    api::chdir("/usr/bin").unwrap();
    api::chdir("../..").unwrap();
    assert_eq!(api::getcwd().unwrap(), "/");
    api::chdir("/bin").unwrap();
    // путь без символических ссылок
    assert_eq!(api::getcwd().unwrap(), "/usr/bin");
    assert_eq!(api::chdir("/etc/hostname"), Err(Error::Fs(FsError::NotDir)));
    assert_eq!(api::getcwd().unwrap(), "/usr/bin");
}

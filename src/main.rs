#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustos::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use alloc::string::String;
use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rustos::kernel::arch::x86_64::power;
use rustos::kernel::fs;
use rustos::kernel::memory::heap;
use rustos::kernel::memory::paging::{self, BootInfoFrameAllocator};
use rustos::kernel::task::{Task, executor::Executor};
use rustos::kernel::terminal::tty::Tty;
use rustos::userland::shell::Shell;
use rustos::{print, println};
use x86_64::VirtAddr;

// entry_point! проверяет сигнатуру kernel_main и сам объявляет _start,
// через который bootloader передаёт BootInfo
entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    // дублируем вывод в serial: с -serial stdio он попадает в терминал хоста
    rustos::kernel::terminal::console::enable_serial();
    rustos::init();

    rustos::kernel::memory::record_memory_map(&boot_info.memory_map);
    let phys_mem_offset = VirtAddr::new(boot_info.physical_memory_offset);
    let mut mapper = unsafe { paging::init(phys_mem_offset) };
    let mut frame_allocator = unsafe { BootInfoFrameAllocator::init(&boot_info.memory_map) };

    heap::init_heap(&mut mapper, &mut frame_allocator).expect("heap initialization failed");

    #[cfg(test)]
    test_main();

    println!("rustos {}", env!("CARGO_PKG_VERSION"));
    print_motd();

    // TODO: вывести, сколько тиков прошло от начала kernel_main до этого места.
    // Почему почти всегда 0 или 1?
    let mut executor = Executor::new();
    executor.spawn(Task::new(shell()));
    executor.run();
}

async fn shell() {
    let mut shell = Shell::new(Tty::new());
    shell.run().await;
    println!("exit");
    power::poweroff();
}

fn print_motd() {
    let motd = fs::read_file(&fs::FS.lock(), "/etc/motd");
    if let Ok(motd) = motd {
        print!("{}", String::from_utf8_lossy(&motd));
    }
}

/// This function is called on panic.
#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("{}", info);
    rustos::kernel::arch::x86_64::hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustos::test_panic_handler(info)
}

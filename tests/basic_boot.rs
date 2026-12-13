#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustos::test_runner)]
#![reexport_test_harness_main = "test_main"]

use core::panic::PanicInfo;
use rustos::println;

#[unsafe(no_mangle)] // don't mangle the name of this function
pub extern "C" fn _start() -> ! {
    test_main();

    rustos::kernel::arch::x86_64::hlt_loop()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustos::test_panic_handler(info)
}

#[test_case]
fn test_println() {
    println!("test_println output");
}

#[test_case]
fn test_serial_println() {
    rustos::serial_println!("test_serial_println output");
}

#[test_case]
fn test_vga_writer_available() {
    // WRITER инициализируется лениво, первая блокировка не должна паниковать
    let _writer = rustos::kernel::drivers::display::vga::WRITER.lock();
}

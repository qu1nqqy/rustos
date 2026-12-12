use super::{Filesystem, ROOT, Result};
use alloc::format;
use alloc::vec::Vec;

pub(super) fn mount(fs: &mut Filesystem) -> Result<()> {
    let proc = fs.mkdir(ROOT, "proc")?;
    fs.generated(proc, "cpuinfo", cpuinfo)?;
    fs.generated(proc, "meminfo", meminfo)?;
    fs.generated(proc, "uptime", uptime)?;
    Ok(())
}

fn cpuinfo() -> Vec<u8> {
    let vendor = crate::arch::x86_64::cpu::vendor();
    let vendor = core::str::from_utf8(&vendor).unwrap_or("unknown");
    format!("processor\t: 0\nvendor_id\t: {vendor}\n").into_bytes()
}

fn meminfo() -> Vec<u8> {
    format!("MemTotal: {} kB\n", crate::mm::usable_bytes() / 1024).into_bytes()
}

fn uptime() -> Vec<u8> {
    let time = crate::time::uptime();
    format!("{}.{:02}\n", time.as_secs(), time.subsec_millis() / 10).into_bytes()
}

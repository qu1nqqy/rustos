use super::{Filesystem, ROOT, Result};
use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;

pub(super) fn mount(fs: &mut Filesystem) -> Result<()> {
    let proc = fs.mkdir(ROOT, "proc")?;
    fs.generated(proc, "cpuinfo", cpuinfo)?;
    fs.generated(proc, "meminfo", meminfo)?;
    fs.generated(proc, "uptime", uptime)?;
    for process in crate::kernel::process::TABLE {
        let dir = fs.mkdir(proc, &process.pid.to_string())?;
        let status = format!("Name:\t{}\nPid:\t{}\n", process.name, process.pid);
        let file = fs.create(dir, "status")?;
        fs.write(file, 0, status.as_bytes())?;
    }
    // TODO: разрешать /proc/self по PID вызывающего процесса, когда процессов станет несколько
    fs.symlink(proc, "self", &crate::kernel::process::SHELL.pid.to_string())?;
    Ok(())
}

fn cpuinfo() -> Vec<u8> {
    let vendor = crate::kernel::arch::x86_64::cpu::vendor();
    let vendor = core::str::from_utf8(&vendor).unwrap_or("unknown");
    format!("processor\t: 0\nvendor_id\t: {vendor}\n").into_bytes()
}

fn meminfo() -> Vec<u8> {
    format!(
        "MemTotal: {} kB\n",
        crate::kernel::memory::usable_bytes() / 1024
    )
    .into_bytes()
}

fn uptime() -> Vec<u8> {
    let time = crate::kernel::time::uptime();
    format!("{}.{:02}\n", time.as_secs(), time.subsec_millis() / 10).into_bytes()
}

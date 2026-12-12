// Интерфейс ядра для программ, похожий на POSIX

mod error;
mod process;

use crate::fs::{self, Filesystem};
pub use crate::fs::{FsError, Ino, Kind, Stat};
pub use crate::proc::Pid;
use alloc::string::String;
use alloc::vec::Vec;
pub use error::{Error, Result};
use lazy_static::lazy_static;
pub use process::{DirEntry, Fd, Flags, MAX_FDS, Process, STDERR, STDIN, STDOUT};
use spin::Mutex;

lazy_static! {
    static ref CURRENT: Mutex<Process> = Mutex::new(Process::new(fs::ROOT));
}

fn with<T>(f: impl FnOnce(&mut Process, &mut Filesystem) -> Result<T>) -> Result<T> {
    let mut process = CURRENT.lock();
    let mut fs = fs::FS.lock();
    f(&mut process, &mut fs)
}

pub struct SystemInfo {
    pub name: &'static str,
    pub release: &'static str,
    pub machine: &'static str,
}

pub fn system_info() -> SystemInfo {
    SystemInfo {
        name: env!("CARGO_PKG_NAME"),
        release: env!("CARGO_PKG_VERSION"),
        machine: "x86_64",
    }
}

pub fn getpid() -> Pid {
    CURRENT.lock().pid()
}

pub fn open(path: &str, flags: Flags) -> Result<Fd> {
    with(|process, fs| process.open(fs, path, flags))
}

pub fn close(fd: Fd) -> Result<()> {
    with(|process, fs| process.close(fs, fd))
}

pub fn read(fd: Fd, buf: &mut [u8]) -> Result<usize> {
    with(|process, fs| process.read(fs, fd, buf))
}

pub fn write(fd: Fd, data: &[u8]) -> Result<usize> {
    with(|process, fs| process.write(fs, fd, data))
}

pub fn stat(path: &str) -> Result<Stat> {
    with(|process, fs| process.stat(fs, path, true))
}

pub fn lstat(path: &str) -> Result<Stat> {
    with(|process, fs| process.stat(fs, path, false))
}

pub fn fstat(fd: Fd) -> Result<Stat> {
    with(|process, fs| process.fstat(fs, fd))
}

pub fn read_dir(path: &str) -> Result<Vec<DirEntry>> {
    with(|process, fs| process.read_dir(fs, path))
}

pub fn mkdir(path: &str) -> Result<()> {
    with(|process, fs| process.mkdir(fs, path))
}

pub fn rmdir(path: &str) -> Result<()> {
    with(|process, fs| process.rmdir(fs, path))
}

pub fn unlink(path: &str) -> Result<()> {
    with(|process, fs| process.unlink(fs, path))
}

pub fn link(existing: &str, new: &str) -> Result<()> {
    with(|process, fs| process.link(fs, existing, new))
}

pub fn symlink(target: &str, path: &str) -> Result<()> {
    with(|process, fs| process.symlink(fs, target, path))
}

pub fn readlink(path: &str) -> Result<String> {
    with(|process, fs| process.readlink(fs, path))
}

pub fn rename(old: &str, new: &str) -> Result<()> {
    with(|process, fs| {
        let (from, old) = fs.resolve_parent(process.cwd(), old)?;
        let (to, new) = fs.resolve_parent(process.cwd(), new)?;
        Ok(fs.rename(from, old, to, new)?)
    })
}

pub fn touch(path: &str) -> Result<()> {
    with(|process, fs| {
        match fs.resolve(process.cwd(), path, true) {
            Ok(ino) => fs.touch(ino)?,
            Err(FsError::NotFound) => {
                let (dir, name) = fs.resolve_parent(process.cwd(), path)?;
                fs.create(dir, name)?;
            }
            Err(error) => return Err(error.into()),
        }
        Ok(())
    })
}

pub fn mkdir_all(path: &str) -> Result<()> {
    with(|process, fs| {
        if path.is_empty() {
            return Err(FsError::NotFound.into());
        }
        for (index, _) in path
            .match_indices('/')
            .chain(core::iter::once((path.len(), "")))
        {
            let prefix = &path[..index];
            if prefix.trim_matches('/').is_empty() {
                continue;
            }
            match fs.resolve(process.cwd(), prefix, true) {
                Ok(ino) if fs.stat(ino)?.kind == Kind::Dir => {}
                Ok(_) => return Err(FsError::NotDir.into()),
                Err(FsError::NotFound) => process.mkdir(fs, prefix.trim_end_matches('/'))?,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    })
}

pub fn chdir(path: &str) -> Result<()> {
    with(|process, fs| process.chdir(fs, path))
}

pub fn getcwd() -> Result<String> {
    with(|process, fs| process.getcwd(fs))
}

pub fn read_to_end(path: &str) -> Result<Vec<u8>> {
    let fd = open(path, Flags::READ)?;
    let mut content = Vec::new();
    let mut buf = [0; 512];
    let result = loop {
        match read(fd, &mut buf) {
            Ok(0) => break Ok(content),
            Ok(count) => content.extend_from_slice(&buf[..count]),
            Err(error) => break Err(error),
        }
    };
    close(fd)?;
    result
}

pub fn write_all(fd: Fd, mut data: &[u8]) -> Result<()> {
    while !data.is_empty() {
        let count = write(fd, data)?;
        if count == 0 {
            return Err(fs::FsError::Invalid.into());
        }
        data = &data[count..];
    }
    Ok(())
}

#[cfg(test)]
mod tests;

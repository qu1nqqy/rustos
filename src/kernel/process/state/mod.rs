use crate::kernel::api::{Error, Result};
use crate::kernel::fs::{Filesystem, FsError, Ino, Kind, Stat};
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::BitOr;

/// Файловый дескриптор: номер открытого файла в таблице процесса
pub type Fd = usize;

/// Стандартные ввод, вывод и вывод ошибок. Открыты всегда и ведут в терминал
pub const STDIN: Fd = 0;
pub const STDOUT: Fd = 1;
pub const STDERR: Fd = 2;

/// Сколько файлов процесс может держать открытым одновременно
pub const MAX_FDS: usize = 64;

/// Как открыть файл
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags(u32);

impl Flags {
    /// Открыть для чтения
    pub const READ: Flags = Flags(1 << 0);
    /// Открыть для записи
    pub const WRITE: Flags = Flags(1 << 1);
    /// Создать файл
    // TODO: добавить EXCLUSIVE и возвращать Exists для CREATE | EXCLUSIVE, если имя занято
    pub const CREATE: Flags = Flags(1 << 2);
    /// Обрезать файл до нуля при открытии на запись
    pub const TRUNCATE: Flags = Flags(1 << 3);
    /// Писать всегда в конец файла
    pub const APPEND: Flags = Flags(1 << 4);

    /// Есть ли среди флагов все из `other`
    pub fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Flags {
    type Output = Flags;

    fn bitor(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }
}

/// Запись каталога
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub ino: Ino,
    pub kind: Kind,
}

/// На что указывает дескриптор
enum Handle {
    Terminal,
    // TODO: для dup хранить общую позицию в записи открытого файла, на которую ссылаются оба fd
    File {
        ino: Ino,
        offset: usize,
        flags: Flags,
        snapshot: Option<Vec<u8>>,
    },
}

/// То, что ядро знает о процессе: текущий каталог и открытые файлы
///
/// Методы получают файловую систему параметром, поэтому
/// процесс можно проверить тестами на мок-файловой системе
pub struct Process {
    pid: crate::kernel::process::Pid,
    cwd: Ino,
    files: Vec<Option<Handle>>,
}

impl Process {
    /// процесс с текущим каталогом `cwd` и открытыми std...
    pub fn new(cwd: Ino) -> Process {
        let mut files = Vec::new();
        for _ in [STDIN, STDOUT, STDERR] {
            files.push(Some(Handle::Terminal));
        }
        Process {
            pid: crate::kernel::process::SHELL.pid,
            cwd,
            files,
        }
    }

    pub fn pid(&self) -> crate::kernel::process::Pid {
        self.pid
    }

    pub fn cwd(&self) -> Ino {
        self.cwd
    }

    /// сколько дескрипторов открыто
    pub fn open_count(&self) -> usize {
        self.files.iter().filter(|handle| handle.is_some()).count()
    }

    pub fn chdir(&mut self, fs: &Filesystem, path: &str) -> Result<()> {
        let dir = fs.resolve(self.cwd, path, true)?;
        if fs.stat(dir)?.kind != Kind::Dir {
            return Err(FsError::NotDir.into());
        }
        self.cwd = dir;
        Ok(())
    }

    pub fn getcwd(&self, fs: &Filesystem) -> Result<String> {
        Ok(fs.path_of(self.cwd)?)
    }

    /// Открывает файл и возвращает наименьший свободный номер дескриптора
    pub fn open(&mut self, fs: &mut Filesystem, path: &str, flags: Flags) -> Result<Fd> {
        if !flags.contains(Flags::READ) && !flags.contains(Flags::WRITE) {
            return Err(FsError::Invalid.into());
        }

        let fd = self.free_fd()?;
        let file = match fs.resolve(self.cwd, path, true) {
            Ok(file) => file,
            Err(FsError::NotFound) if flags.contains(Flags::CREATE) => {
                // TODO: для висячей ссылки создавать файл по пути её цели
                let (dir, name) = fs.resolve_parent(self.cwd, path)?;
                fs.create(dir, name)?
            }
            Err(error) => return Err(error.into()),
        };
        if fs.stat(file)?.kind == Kind::Dir && flags.contains(Flags::WRITE) {
            return Err(FsError::IsDir.into());
        }
        if flags.contains(Flags::WRITE) && fs.is_generated(file)? {
            return Err(FsError::NotPermitted.into());
        }
        if flags.contains(Flags::WRITE | Flags::TRUNCATE) {
            fs.truncate(file, 0)?;
        }
        fs.retain(file)?;
        let handle = Handle::File {
            ino: file,
            offset: 0,
            flags,
            snapshot: fs.snapshot(file)?,
        };
        if fd == self.files.len() {
            self.files.push(Some(handle));
        } else {
            self.files[fd] = Some(handle);
        }
        Ok(fd)
    }

    fn free_fd(&self) -> Result<Fd> {
        match self.files.iter().position(|handle| handle.is_none()) {
            Some(fd) => Ok(fd),
            None if self.files.len() < MAX_FDS => Ok(self.files.len()),
            None => Err(Error::TooManyFiles),
        }
    }

    pub fn close(&mut self, fs: &mut Filesystem, fd: Fd) -> Result<()> {
        let handle = self.files.get_mut(fd).and_then(Option::take);
        match handle {
            None => Err(Error::BadFd),
            Some(Handle::Terminal) => Ok(()),
            Some(Handle::File { ino, .. }) => Ok(fs.release(ino)?),
        }
    }

    fn handle(&self, fd: Fd) -> Result<&Handle> {
        self.files
            .get(fd)
            .and_then(Option::as_ref)
            .ok_or(Error::BadFd)
    }

    fn handle_mut(&mut self, fd: Fd) -> Result<&mut Handle> {
        self.files
            .get_mut(fd)
            .and_then(Option::as_mut)
            .ok_or(Error::BadFd)
    }

    // TODO: добавить lseek для смены позиции, включая смещение за конец файла
    pub fn read(&mut self, fs: &Filesystem, fd: Fd, buf: &mut [u8]) -> Result<usize> {
        match self.handle_mut(fd)? {
            // TODO: связать чтение дескриптора терминала с Tty, когда kapi поддержит асинхронный ввод
            Handle::Terminal => Ok(0),
            Handle::File {
                ino,
                offset,
                flags,
                snapshot,
            } => {
                if !flags.contains(Flags::READ) {
                    return Err(Error::BadFd);
                }
                let count = if let Some(bytes) = snapshot {
                    let count = buf.len().min(bytes.len() - *offset);
                    buf[..count].copy_from_slice(&bytes[*offset..*offset + count]);
                    count
                } else {
                    fs.read(*ino, *offset, buf)?
                };
                *offset += count;
                Ok(count)
            }
        }
    }

    pub fn write(&mut self, fs: &mut Filesystem, fd: Fd, data: &[u8]) -> Result<usize> {
        match self.handle_mut(fd)? {
            Handle::Terminal => {
                crate::print!("{}", String::from_utf8_lossy(data));
                Ok(data.len())
            }
            Handle::File {
                ino, offset, flags, ..
            } => {
                if !flags.contains(Flags::WRITE) {
                    return Err(Error::BadFd);
                }
                if flags.contains(Flags::APPEND) {
                    *offset = fs.stat(*ino)?.size;
                }
                let count = fs.write(*ino, *offset, data)?;
                *offset += count;
                Ok(count)
            }
        }
    }

    /// Метаданные по пути
    pub fn stat(&self, fs: &Filesystem, path: &str, follow: bool) -> Result<Stat> {
        let ino = fs.resolve(self.cwd, path, follow)?;
        Ok(fs.stat(ino)?)
    }

    pub fn fstat(&self, fs: &Filesystem, fd: Fd) -> Result<Stat> {
        match self.handle(fd)? {
            Handle::Terminal => Err(FsError::Invalid.into()),
            Handle::File { ino, .. } => Ok(fs.stat(*ino)?),
        }
    }

    pub fn read_dir(&self, fs: &Filesystem, path: &str) -> Result<Vec<DirEntry>> {
        let dir = fs.resolve(self.cwd, path, true)?;
        let mut entries = Vec::new();
        for (name, ino) in fs.read_dir(dir)? {
            let kind = fs.stat(ino)?.kind;
            entries.push(DirEntry { name, ino, kind });
        }
        Ok(entries)
    }

    pub fn mkdir(&self, fs: &mut Filesystem, path: &str) -> Result<()> {
        let (dir, name) = fs.resolve_parent(self.cwd, path)?;
        fs.mkdir(dir, name)?;
        Ok(())
    }

    pub fn rmdir(&self, fs: &mut Filesystem, path: &str) -> Result<()> {
        let (dir, name) = fs.resolve_parent(self.cwd, path)?;
        Ok(fs.rmdir(dir, name)?)
    }

    pub fn unlink(&self, fs: &mut Filesystem, path: &str) -> Result<()> {
        let (dir, name) = fs.resolve_parent(self.cwd, path)?;
        Ok(fs.unlink(dir, name)?)
    }

    /// Жесткая ссылка `new` на `existing`
    pub fn link(&self, fs: &mut Filesystem, existing: &str, new: &str) -> Result<()> {
        let target = fs.resolve(self.cwd, existing, false)?;
        let (dir, name) = fs.resolve_parent(self.cwd, new)?;
        Ok(fs.link(dir, name, target)?)
    }

    /// Символическая ссылка `path`, которая указывает на `target`
    pub fn symlink(&self, fs: &mut Filesystem, target: &str, path: &str) -> Result<()> {
        let (dir, name) = fs.resolve_parent(self.cwd, path)?;
        fs.symlink(dir, name, target)?;
        Ok(())
    }

    pub fn readlink(&self, fs: &Filesystem, path: &str) -> Result<String> {
        let link = fs.resolve(self.cwd, path, false)?;
        Ok(String::from(fs.read_link(link)?))
    }
}

#[cfg(test)]
mod tests;

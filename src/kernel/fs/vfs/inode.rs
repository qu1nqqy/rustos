use super::Ino;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// Типы inode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
}

/// Содержимое inode
pub enum Data {
    /// Байты файла
    File(Vec<u8>),
    /// Виртуальный файл
    Generated(fn() -> Vec<u8>),
    /// Записи каталога
    Dir {
        entries: BTreeMap<String, Ino>,
        parent: Ino,
    },
    /// Путь, на который указывает ссылка
    Symlink(String),
}

pub struct Inode {
    pub data: Data,
    /// Сколько имен ссылается на inode
    pub nlink: u32,
    /// Сколько раз inode открыт через файловые дескрипторы
    pub open: u32,
    /// Время изменения содержимого
    pub mtime: i64,
    /// Время изменения метаданных
    pub ctime: i64,
}

/// Метаданные inode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub ino: Ino,
    pub kind: Kind,
    pub size: usize,
    pub nlink: u32,
    pub mtime: i64,
    pub ctime: i64,
}

impl Inode {
    pub fn kind(&self) -> Kind {
        match self.data {
            Data::File(_) | Data::Generated(_) => Kind::File,
            Data::Dir { .. } => Kind::Dir,
            Data::Symlink(_) => Kind::Symlink,
        }
    }

    pub fn size(&self) -> usize {
        match &self.data {
            Data::File(data) => data.len(),
            Data::Generated(_) => 0,
            // TODO: посчитать размер записей ext2 с заголовками и выравниванием
            Data::Dir { entries, .. } => entries.len(),
            Data::Symlink(target) => target.len(),
        }
    }

    pub fn modified(&mut self, now: i64) {
        self.mtime = now;
        self.ctime = now;
    }
}

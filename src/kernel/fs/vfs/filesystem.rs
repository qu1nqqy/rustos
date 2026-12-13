use super::inode::{Data, Inode, Kind, Stat};
use super::{FsError, Ino, MAX_NAME_LEN, ROOT, Result};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// Файловая система в памяти: таблица inode и операции над ними.
pub struct Filesystem {
    inodes: BTreeMap<Ino, Inode>,
    next_ino: Ino,
    // TODO: ограничить общий объём файловой системы и возвращать NoSpace
    clock: fn() -> i64,
}

impl Filesystem {
    /// Файловая система с пустым корневым каталогом
    pub fn new(clock: fn() -> i64) -> Filesystem {
        let mut fs = Filesystem {
            inodes: BTreeMap::new(),
            next_ino: ROOT,
            clock,
        };
        // родитель - сам корень, `cd ..` никуда не ведет
        let root = fs.alloc(Data::Dir {
            entries: BTreeMap::new(),
            parent: ROOT,
        });
        debug_assert_eq!(root, ROOT);
        fs
    }

    /// Сколько inode сейчас существует
    pub fn inode_count(&self) -> usize {
        self.inodes.len()
    }

    /// Создает inode без имени
    fn alloc(&mut self, data: Data) -> Ino {
        let nlink = match data {
            Data::Dir { .. } => 2,
            _ => 1,
        };
        let now = (self.clock)();
        let ino = self.next_ino;
        self.next_ino += 1;
        let inode = Inode {
            data,
            nlink,
            open: 0,
            mtime: now,
            ctime: now,
        };
        self.inodes.insert(ino, inode);
        ino
    }

    fn inode(&self, ino: Ino) -> Result<&Inode> {
        self.inodes.get(&ino).ok_or(FsError::NotFound)
    }

    fn inode_mut(&mut self, ino: Ino) -> Result<&mut Inode> {
        self.inodes.get_mut(&ino).ok_or(FsError::NotFound)
    }

    fn entries(&self, dir: Ino) -> Result<&BTreeMap<String, Ino>> {
        match &self.inode(dir)?.data {
            Data::Dir { entries, .. } => Ok(entries),
            _ => Err(FsError::NotDir),
        }
    }

    pub fn stat(&self, ino: Ino) -> Result<Stat> {
        let inode = self.inode(ino)?;
        Ok(Stat {
            ino,
            kind: inode.kind(),
            size: inode.size(),
            nlink: inode.nlink,
            mtime: inode.mtime,
            ctime: inode.ctime,
        })
    }

    pub fn lookup(&self, dir: Ino, name: &str) -> Result<Ino> {
        let Data::Dir { entries, parent } = &self.inode(dir)?.data else {
            return Err(FsError::NotDir);
        };
        match name {
            "." => Ok(dir),
            ".." => Ok(*parent),
            _ => entries.get(name).copied().ok_or(FsError::NotFound),
        }
    }

    pub fn read_dir(&self, dir: Ino) -> Result<Vec<(String, Ino)>> {
        let entries = self.entries(dir)?;
        Ok(entries
            .iter()
            .map(|(name, &ino)| (name.clone(), ino))
            .collect())
    }

    pub fn create(&mut self, dir: Ino, name: &str) -> Result<Ino> {
        self.add(dir, name, Data::File(Vec::new()))
    }

    pub fn generated(&mut self, dir: Ino, name: &str, render: fn() -> Vec<u8>) -> Result<Ino> {
        self.add(dir, name, Data::Generated(render))
    }

    pub fn snapshot(&self, ino: Ino) -> Result<Option<Vec<u8>>> {
        Ok(match self.inode(ino)?.data {
            Data::Generated(render) => Some(render()),
            _ => None,
        })
    }

    pub fn is_generated(&self, ino: Ino) -> Result<bool> {
        Ok(matches!(self.inode(ino)?.data, Data::Generated(_)))
    }

    pub fn mkdir(&mut self, dir: Ino, name: &str) -> Result<Ino> {
        let data = Data::Dir {
            entries: BTreeMap::new(),
            parent: dir,
        };
        let ino = self.add(dir, name, data)?;
        self.inode_mut(dir)?.nlink += 1;
        Ok(ino)
    }

    pub fn symlink(&mut self, dir: Ino, name: &str, target: &str) -> Result<Ino> {
        if target.is_empty() {
            return Err(FsError::NotFound);
        }
        self.add(dir, name, Data::Symlink(String::from(target)))
    }

    pub fn link(&mut self, dir: Ino, name: &str, target: Ino) -> Result<()> {
        if self.inode(target)?.kind() == Kind::Dir {
            return Err(FsError::NotPermitted);
        }
        self.check_new_name(dir, name)?;
        self.insert_entry(dir, name, target);
        let now = (self.clock)();
        let inode = self.inode_mut(target)?;
        inode.nlink += 1;
        inode.ctime = now;
        Ok(())
    }

    pub fn rename(&mut self, from: Ino, old: &str, to: Ino, new: &str) -> Result<()> {
        let ino = self.existing_entry(from, old)?;
        check_name(new)?;
        if matches!(new, "." | "..") {
            return Err(FsError::Invalid);
        }
        let replaced = self.entries(to)?.get(new).copied();
        if replaced == Some(ino) {
            return Ok(());
        }
        let is_dir = self.inode(ino)?.kind() == Kind::Dir;
        if is_dir {
            let mut ancestor = to;
            loop {
                if ancestor == ino {
                    return Err(FsError::Invalid);
                }
                let parent = self.lookup(ancestor, "..")?;
                if parent == ancestor {
                    break;
                }
                ancestor = parent;
            }
        }
        if let Some(target) = replaced {
            match (is_dir, self.inode(target)?.kind()) {
                (true, Kind::Dir) => self.rmdir(to, new)?,
                (true, _) => return Err(FsError::NotDir),
                (false, Kind::Dir) => return Err(FsError::IsDir),
                (false, _) => self.unlink(to, new)?,
            }
        }
        self.remove_entry(from, old);
        self.insert_entry(to, new, ino);
        if is_dir && from != to {
            self.inode_mut(from)?.nlink -= 1;
            self.inode_mut(to)?.nlink += 1;
            if let Data::Dir { parent, .. } = &mut self.inode_mut(ino)?.data {
                *parent = to;
            }
        }
        let now = (self.clock)();
        self.inode_mut(ino)?.ctime = now;
        Ok(())
    }

    // TODO: добавить set_times для touch -d, обновляя ctime текущим временем
    pub fn touch(&mut self, ino: Ino) -> Result<()> {
        let now = (self.clock)();
        self.inode_mut(ino)?.modified(now);
        Ok(())
    }

    pub fn unlink(&mut self, dir: Ino, name: &str) -> Result<()> {
        let ino = self.existing_entry(dir, name)?;
        if self.inode(ino)?.kind() == Kind::Dir {
            return Err(FsError::IsDir);
        }
        self.remove_entry(dir, name);
        let now = (self.clock)();
        let inode = self.inode_mut(ino)?;
        inode.nlink -= 1;
        inode.ctime = now;
        self.free_if_unused(ino);
        Ok(())
    }

    pub fn rmdir(&mut self, dir: Ino, name: &str) -> Result<()> {
        let ino = self.existing_entry(dir, name)?;
        if !self.entries(ino)?.is_empty() {
            return Err(FsError::NotEmpty);
        }
        self.remove_entry(dir, name);
        self.inode_mut(dir)?.nlink -= 1;
        self.inode_mut(ino)?.nlink = 0;
        self.free_if_unused(ino);
        Ok(())
    }

    pub fn retain(&mut self, ino: Ino) -> Result<()> {
        self.inode_mut(ino)?.open += 1;
        Ok(())
    }

    pub fn release(&mut self, ino: Ino) -> Result<()> {
        let inode = self.inode_mut(ino)?;
        inode.open = inode.open.checked_sub(1).ok_or(FsError::Invalid)?;
        self.free_if_unused(ino);
        Ok(())
    }

    fn free_if_unused(&mut self, ino: Ino) {
        let unused = self
            .inodes
            .get(&ino)
            .is_some_and(|inode| inode.nlink == 0 && inode.open == 0);
        if unused {
            self.inodes.remove(&ino);
        }
    }

    // TODO: добавить atime и проверить, как &mut self повлияет на чтение
    pub fn read(&self, ino: Ino, offset: usize, buf: &mut [u8]) -> Result<usize> {
        let generated;
        let content = match &self.inode(ino)?.data {
            Data::File(content) => content,
            Data::Generated(render) => {
                generated = render();
                &generated
            }
            Data::Dir { .. } => return Err(FsError::IsDir),
            Data::Symlink(_) => return Err(FsError::Invalid),
        };
        if offset > content.len() {
            return Ok(0);
        }
        let count = buf.len().min(content.len() - offset);
        buf[..count].copy_from_slice(&content[offset..offset + count]);
        Ok(count)
    }

    pub fn write(&mut self, ino: Ino, offset: usize, data: &[u8]) -> Result<usize> {
        let now = (self.clock)();
        let inode = self.inode_mut(ino)?;
        let content = match &mut inode.data {
            Data::File(content) => content,
            Data::Generated(_) => return Err(FsError::NotPermitted),
            Data::Dir { .. } => return Err(FsError::IsDir),
            Data::Symlink(_) => return Err(FsError::Invalid),
        };
        let end = offset + data.len();
        if content.len() < end {
            content.resize(end, 0);
        }
        content[offset..end].copy_from_slice(data);
        inode.modified(now);
        Ok(data.len())
    }

    pub fn truncate(&mut self, ino: Ino, len: usize) -> Result<()> {
        let now = (self.clock)();
        let inode = self.inode_mut(ino)?;
        match &mut inode.data {
            Data::File(content) => content.resize(len, 0),
            Data::Generated(_) => return Err(FsError::NotPermitted),
            Data::Dir { .. } => return Err(FsError::IsDir),
            Data::Symlink(_) => return Err(FsError::Invalid),
        }
        inode.modified(now);
        Ok(())
    }

    pub fn read_link(&self, ino: Ino) -> Result<&str> {
        match &self.inode(ino)?.data {
            Data::Symlink(target) => Ok(target),
            _ => Err(FsError::Invalid),
        }
    }

    fn add(&mut self, dir: Ino, name: &str, data: Data) -> Result<Ino> {
        self.check_new_name(dir, name)?;
        let ino = self.alloc(data);
        self.insert_entry(dir, name, ino);
        Ok(ino)
    }

    fn check_new_name(&self, dir: Ino, name: &str) -> Result<()> {
        check_name(name)?;
        let entries = self.entries(dir)?;
        if name == "." || name == ".." || entries.contains_key(name) {
            return Err(FsError::Exists);
        }
        Ok(())
    }

    fn existing_entry(&self, dir: Ino, name: &str) -> Result<Ino> {
        check_name(name)?;
        if name == "." || name == ".." {
            return Err(FsError::Invalid);
        }
        self.entries(dir)?
            .get(name)
            .copied()
            .ok_or(FsError::NotFound)
    }

    fn insert_entry(&mut self, dir: Ino, name: &str, ino: Ino) {
        let now = (self.clock)();
        let inode = self.inodes.get_mut(&dir).expect("directory exists");
        if let Data::Dir { entries, .. } = &mut inode.data {
            entries.insert(String::from(name), ino);
        }
        inode.modified(now);
    }

    fn remove_entry(&mut self, dir: Ino, name: &str) {
        let now = (self.clock)();
        let inode = self.inodes.get_mut(&dir).expect("directory exists");
        if let Data::Dir { entries, .. } = &mut inode.data {
            entries.remove(name);
        }
        inode.modified(now);
    }
}

pub fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || name.contains('/') {
        return Err(FsError::Invalid);
    }
    if name.len() > MAX_NAME_LEN {
        return Err(FsError::NameTooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

use super::path::{components, is_absolute, split_last};
use super::{Filesystem, FsError, Ino, Kind, ROOT, Result};
use alloc::string::String;
use alloc::vec::Vec;

/// Сколько символических ссылок можно пройти при разборе одного пути
pub const MAX_SYMLINKS: u32 = 40;

impl Filesystem {
    pub fn resolve(&self, cwd: Ino, path: &str, follow: bool) -> Result<Ino> {
        let mut symlinks_left = MAX_SYMLINKS;
        self.walk(cwd, path, follow, &mut symlinks_left)
    }

    fn walk(&self, cwd: Ino, path: &str, follow: bool, symlinks_left: &mut u32) -> Result<Ino> {
        if path.is_empty() {
            return Err(FsError::NotFound);
        }
        let follow = follow || path.ends_with('/');
        let mut current = if is_absolute(path) { ROOT } else { cwd };
        let mut names = components(path).peekable();
        while let Some(name) = names.next() {
            let dir = current;
            current = self.lookup(dir, name)?;
            let last = names.peek().is_none();
            if self.stat(current)?.kind == Kind::Symlink && (follow || !last) {
                if *symlinks_left == 0 {
                    return Err(FsError::Loop);
                }
                *symlinks_left -= 1;
                // относительная ссылка отсчитывается от каталога, где она лежит
                let target = self.read_link(current)?;
                current = self.walk(dir, target, true, symlinks_left)?;
            }
        }
        if path.ends_with('/') && self.stat(current)?.kind != Kind::Dir {
            return Err(FsError::NotDir);
        }
        Ok(current)
    }

    pub fn resolve_parent<'p>(&self, cwd: Ino, path: &'p str) -> Result<(Ino, &'p str)> {
        if path.is_empty() {
            return Err(FsError::NotFound);
        }
        let (parent, name) = split_last(path);
        if name.is_empty() {
            return Err(FsError::Invalid);
        }
        let dir = if parent.is_empty() {
            cwd
        } else {
            self.resolve(cwd, parent, true)?
        };
        if self.stat(dir)?.kind != Kind::Dir {
            return Err(FsError::NotDir);
        }
        Ok((dir, name))
    }

    // TODO: добавить realpath для файлов и каталогов, учитывая, что у файла нет ..
    pub fn path_of(&self, dir: Ino) -> Result<String> {
        let mut names = Vec::new();
        let mut current = dir;
        while current != ROOT {
            let parent = self.lookup(current, "..")?;
            let (name, _) = self
                .read_dir(parent)?
                .into_iter()
                .find(|&(_, ino)| ino == current)
                .ok_or(FsError::NotFound)?;
            names.push(name);
            current = parent;
        }
        if names.is_empty() {
            return Ok(String::from("/"));
        }
        let mut path = String::new();
        for name in names.iter().rev() {
            path.push('/');
            path.push_str(name);
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests;

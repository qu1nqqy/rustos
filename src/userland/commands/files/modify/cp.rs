use super::destination;
use crate::kernel::api::{self, Error, Flags, FsError, Ino, Kind};
use crate::userland::commands::{flag, joined, operation, usage};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use core::fmt::Write;

pub(in crate::userland::commands) fn cp(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let (recursive, args) = flag(args, "-r");
    let [source, target] = args else {
        return usage("cp", out);
    };
    let result = destination(source, target).and_then(|target| copy(source, &target, recursive));
    operation("cp", source, result, out)
}

// TODO: при рекурсивном копировании сохранять жёсткие ссылки между записями дерева
pub(in crate::userland::commands) fn copy(
    source: &str,
    target: &str,
    recursive: bool,
) -> api::Result<()> {
    let info = api::lstat(source)?;
    if info.kind == Kind::Dir {
        if !recursive {
            return Err(FsError::IsDir.into());
        }
        check_copy_target(target, info.ino)?;
    }
    let mut pending = alloc::vec![(String::from(source), String::from(target), info.kind)];
    while let Some((source, target, kind)) = pending.pop() {
        match kind {
            Kind::Dir => {
                match api::mkdir(&target) {
                    Err(Error::Fs(FsError::Exists)) if api::lstat(&target)?.kind == Kind::Dir => {}
                    result => result?,
                }
                for entry in api::read_dir(&source)? {
                    pending.push((
                        joined(&source, &entry.name),
                        joined(&target, &entry.name),
                        entry.kind,
                    ));
                }
            }
            Kind::Symlink => api::symlink(&api::readlink(&source)?, &target)?,
            Kind::File => copy_file(&source, &target)?,
        }
    }
    Ok(())
}

fn check_copy_target(path: &str, source: Ino) -> api::Result<()> {
    if api::stat(path).is_ok_and(|info| info.ino == source) {
        return Err(FsError::Invalid.into());
    }
    let parent = match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/",
        Some((parent, _)) => parent,
        None => ".",
    };
    let mut parent = String::from(parent);
    loop {
        let current = api::stat(&parent)?;
        if current.ino == source {
            return Err(FsError::Invalid.into());
        }
        parent = joined(&parent, "..");
        if api::stat(&parent)?.ino == current.ino {
            return Ok(());
        }
    }
}

fn copy_file(source: &str, target: &str) -> api::Result<()> {
    let input = api::open(source, Flags::READ)?;
    let result = (|| {
        if let Ok(target) = api::stat(target)
            && target.ino == api::fstat(input)?.ino
        {
            return Err(FsError::Invalid.into());
        }
        let output = api::open(target, Flags::WRITE | Flags::CREATE | Flags::TRUNCATE)?;
        let result = (|| {
            let mut buffer = [0; 512];
            loop {
                let count = api::read(input, &mut buffer)?;
                if count == 0 {
                    return Ok(());
                }
                api::write_all(output, &buffer[..count])?;
            }
        })();
        result.and(api::close(output))
    })();
    result.and(api::close(input))
}

use crate::kernel::api::{self, FsError, Kind};
use crate::userland::commands::{each, flag, joined, operation};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use core::fmt::Write;

pub(in crate::userland::commands) fn rm(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let (recursive, paths) = flag(args, "-r");
    each("rm", paths, out, |path, out| {
        let result = if recursive {
            remove_tree(path)
        } else {
            api::unlink(path)
        };
        operation("rm", path, result, out)
    })
}

pub(in crate::userland::commands) fn remove_tree(path: &str) -> api::Result<()> {
    let path = path.trim_end_matches('/');
    let info = api::lstat(path)?;
    if info.kind != Kind::Dir {
        return api::unlink(path);
    }
    if matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
        return Err(FsError::Invalid.into());
    }
    let mut pending = alloc::vec![(String::from(path), false)];
    while let Some((path, visited)) = pending.pop() {
        if visited {
            api::rmdir(&path)?;
        } else {
            let entries = api::read_dir(&path)?;
            pending.push((path.clone(), true));
            for entry in entries {
                let child = joined(&path, &entry.name);
                if entry.kind == Kind::Dir {
                    pending.push((child, false));
                } else {
                    api::unlink(&child)?;
                }
            }
        }
    }
    Ok(())
}

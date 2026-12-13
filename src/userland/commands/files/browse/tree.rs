use crate::kernel::api::{self, Kind};
use crate::userland::commands::{joined, report, usage};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

pub(in crate::userland::commands) fn tree(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let path = match args {
        [] => ".",
        [path] => path,
        _ => return usage("tree", out),
    };
    let mut pending = Vec::from([(String::from(path), String::from(path), 0)]);
    let mut status = 0;
    while let Some((path, name, depth)) = pending.pop() {
        writeln!(out, "{:indent$}{name}", "", indent = depth * 2)?;
        match api::lstat(&path) {
            Ok(info) if info.kind == Kind::Dir => match api::read_dir(&path) {
                Ok(entries) => pending.extend(
                    entries
                        .into_iter()
                        .rev()
                        .map(|entry| (joined(&path, &entry.name), entry.name, depth + 1)),
                ),
                Err(error) => status = report("tree", &path, error, out)?,
            },
            Ok(_) => {}
            Err(error) => status = report("tree", &path, error, out)?,
        }
    }
    Ok(status)
}

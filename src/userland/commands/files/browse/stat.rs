use crate::kernel::api::{self, Stat};
use crate::userland::commands::{each, report};
use crate::userland::shell::{CommandResult, Shell};
use core::fmt::Write;

pub(in crate::userland::commands) fn stat(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    each("stat", args, out, |path, out| match api::lstat(path) {
        Ok(Stat {
            ino,
            kind,
            size,
            nlink,
            mtime,
            ctime,
        }) => {
            writeln!(
                out,
                "{path}: {kind:?}, inode {ino}, size {size}, links {nlink}"
            )?;
            writeln!(out, "mtime: {mtime}, ctime: {ctime}")?;
            Ok(0)
        }
        Err(error) => report("stat", path, error, out),
    })
}

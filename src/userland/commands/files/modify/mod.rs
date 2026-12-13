pub(in crate::userland::commands) mod cp;
pub(in crate::userland::commands) mod rm;

use crate::kernel::api::{self, Error, FsError, Kind};
use crate::userland::commands::{each, flag, joined, operation, usage};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use core::fmt::Write;

pub(in crate::userland::commands) fn mkdir(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let (parents, paths) = flag(args, "-p");
    each("mkdir", paths, out, |path, out| {
        let result = if parents {
            api::mkdir_all(path)
        } else {
            api::mkdir(path)
        };
        operation("mkdir", path, result, out)
    })
}

pub(in crate::userland::commands) fn touch(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    each("touch", args, out, |path, out| {
        operation("touch", path, api::touch(path), out)
    })
}

pub(in crate::userland::commands) fn rmdir(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    each("rmdir", args, out, |path, out| {
        operation("rmdir", path, api::rmdir(path), out)
    })
}

fn destination(source: &str, target: &str) -> api::Result<String> {
    match api::stat(target) {
        Ok(info) if info.kind == Kind::Dir => {
            let name = source
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("");
            if name.is_empty() {
                return Err(FsError::Invalid.into());
            }
            Ok(joined(target, name))
        }
        Ok(_) | Err(Error::Fs(FsError::NotFound)) => Ok(String::from(target)),
        Err(error) => Err(error),
    }
}

pub(in crate::userland::commands) fn mv(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let [source, target] = args else {
        return usage("mv", out);
    };
    let result = destination(source, target).and_then(|target| api::rename(source, &target));
    operation("mv", source, result, out)
}

pub(in crate::userland::commands) fn ln(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let (symbolic, args) = flag(args, "-s");
    let [source, target] = args else {
        return usage("ln", out);
    };
    let result = destination(source, target).and_then(|target| {
        if symbolic {
            api::symlink(source, &target)
        } else {
            api::link(source, &target)
        }
    });
    operation("ln", target, result, out)
}

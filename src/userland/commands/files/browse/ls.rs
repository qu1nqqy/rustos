use crate::kernel::api::{self, Error, FsError, Kind};
use crate::userland::commands::{each, joined, report, usage};
use crate::userland::shell::{CommandResult, Shell};
use core::fmt::Write;

pub(in crate::userland::commands) fn ls(
    _shell: &mut Shell,
    mut args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let (mut all, mut long) = (false, false);
    while let Some((&first, rest)) = args.split_first() {
        if first == "--" {
            args = rest;
            break;
        }
        if !first.starts_with("-") || first == "-" {
            break;
        }
        for option in first[1..].chars() {
            match option {
                'a' => all = true,
                'l' => long = true,
                _ => return usage("ls", out),
            }
        }
        args = rest;
    }
    let paths = if args.is_empty() { &["."][..] } else { args };
    each("ls", paths, out, |path, out| {
        let entries = match api::read_dir(path) {
            Ok(entries) => entries,
            Err(Error::Fs(FsError::NotDir)) => return list_entry(path, path, long, out),
            Err(error) => return report("ls", path, error, out),
        };
        if paths.len() > 1 {
            writeln!(out, "{path}:")?;
        }
        let mut status = 0;
        if all {
            for name in [".", ".."] {
                status = status.max(list_entry(&joined(path, name), name, long, out)?);
            }
        }
        for entry in entries {
            if all || !entry.name.starts_with('.') {
                status = status.max(list_entry(
                    &joined(path, &entry.name),
                    &entry.name,
                    long,
                    out,
                )?);
            }
        }
        Ok(status)
    })
}

fn list_entry(path: &str, name: &str, long: bool, out: &mut dyn Write) -> CommandResult {
    if long {
        let info = match api::lstat(path) {
            Ok(info) => info,
            Err(error) => return report("ls", path, error, out),
        };
        let kind = match info.kind {
            Kind::Dir => 'd',
            Kind::File => '-',
            Kind::Symlink => 'l',
        };
        let date = crate::kernel::time::DateTime::from_unix(
            info.mtime + crate::kernel::time::LOCAL.offset_seconds,
        );
        write!(
            out,
            "{kind} {:>3} {:>6} {:04}-{:02}-{:02} {:02}:{:02} ",
            info.nlink, info.size, date.year, date.month, date.day, date.hour, date.minute,
        )?;
        if info.kind == Kind::Symlink {
            let target = match api::readlink(path) {
                Ok(target) => target,
                Err(error) => return report("ls", path, error, out),
            };
            writeln!(out, "{name} -> {target}")?;
            return Ok(0);
        }
    } else if let Err(error) = api::lstat(path) {
        return report("ls", path, error, out);
    }
    writeln!(out, "{name}")?;
    Ok(0)
}

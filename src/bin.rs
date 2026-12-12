mod text;

use crate::kapi::{self, Error, Flags, FsError, Ino, Kind, Stat};
use crate::shell::{Command, CommandResult, Run, STATUS_USAGE, Shell};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

macro_rules! commands {
    ($($name:ident => $help:literal),+ $(,)?) => {
        pub const COMMANDS: &[Command] = &[
            $(Command { name: stringify!($name),
            help: $help,
            run: Run::Sync($name)
            }),+
        ];
    };
}

commands! {
    ls => "ls [-al] [PATH...]",
    mkdir => "mkdir [-p] PATH...",
    touch => "touch PATH...",
    cat => "cat PATH...",
    rm => "rm [-r] PATH...",
    rmdir => "rmdir PATH...",
    mv => "mv SOURCE TARGET",
    cp => "cp [-r] SOURCE TARGET",
    ln => "ln [-s] TARGET LINK",
    stat => "stat PATH...",
    tree => "tree [PATH]",
    man => "man COMMAND",
    find => "find [PATH] [-name PATTERN]",
    uname => "uname [-a | -s | -r | -m]"
}

use text::{find, man};

pub(crate) fn commands() -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().chain(text::FILTERS)
}

fn usage(name: &str, out: &mut dyn Write) -> CommandResult {
    writeln!(
        out,
        "usage: {}",
        commands().find(|cmd| cmd.name == name).unwrap().help
    )?;
    Ok(STATUS_USAGE)
}

fn report(
    name: &str,
    path: &str,
    error: impl core::fmt::Display,
    out: &mut dyn Write,
) -> CommandResult {
    writeln!(out, "{name}: {path}: {error}")?;
    Ok(1)
}

fn each(
    name: &str,
    paths: &[&str],
    out: &mut dyn Write,
    mut run: impl FnMut(&str, &mut dyn Write) -> CommandResult,
) -> CommandResult {
    if paths.is_empty() {
        return usage(name, out);
    }
    let mut status = 0;
    for path in paths {
        status = status.max(run(path, out)?);
    }
    Ok(status)
}

fn operation(
    name: &str,
    path: &str,
    result: kapi::Result<()>,
    out: &mut dyn Write,
) -> CommandResult {
    match result {
        Ok(()) => Ok(0),
        Err(error) => report(name, path, error, out),
    }
}

fn joined(dir: &str, name: &str) -> String {
    format!("{}/{name}", dir.trim_end_matches('/'))
}

fn flag<'a>(args: &'a [&'a str], flag: &str) -> (bool, &'a [&'a str]) {
    match args.split_first() {
        Some((&first, rest)) if first == flag => (true, rest),
        Some((&"--", rest)) => (false, rest),
        _ => (false, args),
    }
}

fn ls(_shell: &mut Shell, mut args: &[&str], out: &mut dyn Write) -> CommandResult {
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
        let entries = match kapi::read_dir(path) {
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
        let info = match kapi::lstat(path) {
            Ok(info) => info,
            Err(error) => return report("ls", path, error, out),
        };
        let kind = match info.kind {
            Kind::Dir => 'd',
            Kind::File => '-',
            Kind::Symlink => 'l',
        };
        let date = crate::time::DateTime::from_unix(info.mtime + crate::time::LOCAL.offset_seconds);
        write!(
            out,
            "{kind} {:>3} {:>6} {:04}-{:02}-{:02} {:02}:{:02} ",
            info.nlink, info.size, date.year, date.month, date.day, date.hour, date.minute,
        )?;
        if info.kind == Kind::Symlink {
            let target = match kapi::readlink(path) {
                Ok(target) => target,
                Err(error) => return report("ls", path, error, out),
            };
            writeln!(out, "{name} -> {target}")?;
            return Ok(0);
        }
    } else if let Err(error) = kapi::lstat(path) {
        return report("ls", path, error, out);
    }
    writeln!(out, "{name}")?;
    Ok(0)
}

fn mkdir(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let (parents, paths) = flag(args, "-p");
    each("mkdir", paths, out, |path, out| {
        let result = if parents {
            kapi::mkdir_all(path)
        } else {
            kapi::mkdir(path)
        };
        operation("mkdir", path, result, out)
    })
}

fn touch(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    each("touch", args, out, |path, out| {
        operation("touch", path, kapi::touch(path), out)
    })
}

fn cat(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    each("cat", args, out, |path, out| {
        match kapi::read_to_end(path) {
            Ok(bytes) => {
                out.write_str(&String::from_utf8_lossy(&bytes))?;
                Ok(0)
            }
            Err(error) => report("cat", path, error, out),
        }
    })
}

fn rmdir(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    each("rmdir", args, out, |path, out| {
        operation("rmdir", path, kapi::rmdir(path), out)
    })
}

fn rm(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let (recursive, paths) = flag(args, "-r");
    each("rm", paths, out, |path, out| {
        let result = if recursive {
            remove_tree(path)
        } else {
            kapi::unlink(path)
        };
        operation("rm", path, result, out)
    })
}

fn remove_tree(path: &str) -> kapi::Result<()> {
    let path = path.trim_end_matches('/');
    let info = kapi::lstat(path)?;
    if info.kind != Kind::Dir {
        return kapi::unlink(path);
    }
    if matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
        return Err(FsError::Invalid.into());
    }
    let mut pending = alloc::vec![(String::from(path), false)];
    while let Some((path, visited)) = pending.pop() {
        if visited {
            kapi::rmdir(&path)?;
        } else {
            let entries = kapi::read_dir(&path)?;
            pending.push((path.clone(), true));
            for entry in entries {
                let child = joined(&path, &entry.name);
                if entry.kind == Kind::Dir {
                    pending.push((child, false));
                } else {
                    kapi::unlink(&child)?;
                }
            }
        }
    }
    Ok(())
}

fn destination(source: &str, target: &str) -> kapi::Result<String> {
    match kapi::stat(target) {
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

fn mv(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let [source, target] = args else {
        return usage("mv", out);
    };
    let result = destination(source, target).and_then(|target| kapi::rename(source, &target));
    operation("mv", source, result, out)
}

fn cp(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let (recursive, args) = flag(args, "-r");
    let [source, target] = args else {
        return usage("cp", out);
    };
    let result = destination(source, target).and_then(|target| copy(source, &target, recursive));
    operation("cp", source, result, out)
}

// TODO: при рекурсивном копировании сохранять жёсткие ссылки между записями дерева
fn copy(source: &str, target: &str, recursive: bool) -> kapi::Result<()> {
    let info = kapi::lstat(source)?;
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
                match kapi::mkdir(&target) {
                    Err(Error::Fs(FsError::Exists)) if kapi::lstat(&target)?.kind == Kind::Dir => {}
                    result => result?,
                }
                for entry in kapi::read_dir(&source)? {
                    pending.push((
                        joined(&source, &entry.name),
                        joined(&target, &entry.name),
                        entry.kind,
                    ));
                }
            }
            Kind::Symlink => kapi::symlink(&kapi::readlink(&source)?, &target)?,
            Kind::File => copy_file(&source, &target)?,
        }
    }
    Ok(())
}

fn check_copy_target(path: &str, source: Ino) -> kapi::Result<()> {
    if kapi::stat(path).is_ok_and(|info| info.ino == source) {
        return Err(FsError::Invalid.into());
    }
    let parent = match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/",
        Some((parent, _)) => parent,
        None => ".",
    };
    let mut parent = String::from(parent);
    loop {
        let current = kapi::stat(&parent)?;
        if current.ino == source {
            return Err(FsError::Invalid.into());
        }
        parent = joined(&parent, "..");
        if kapi::stat(&parent)?.ino == current.ino {
            return Ok(());
        }
    }
}

fn copy_file(source: &str, target: &str) -> kapi::Result<()> {
    let input = kapi::open(source, Flags::READ)?;
    let result = (|| {
        if let Ok(target) = kapi::stat(target)
            && target.ino == kapi::fstat(input)?.ino
        {
            return Err(FsError::Invalid.into());
        }
        let output = kapi::open(target, Flags::WRITE | Flags::CREATE | Flags::TRUNCATE)?;
        let result = (|| {
            let mut buffer = [0; 512];
            loop {
                let count = kapi::read(input, &mut buffer)?;
                if count == 0 {
                    return Ok(());
                }
                kapi::write_all(output, &buffer[..count])?;
            }
        })();
        result.and(kapi::close(output))
    })();
    result.and(kapi::close(input))
}

fn ln(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let (symbolic, args) = flag(args, "-s");
    let [source, target] = args else {
        return usage("ln", out);
    };
    let result = destination(source, target).and_then(|target| {
        if symbolic {
            kapi::symlink(source, &target)
        } else {
            kapi::link(source, &target)
        }
    });
    operation("ln", target, result, out)
}

fn stat(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    each("stat", args, out, |path, out| match kapi::lstat(path) {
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

fn tree(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let path = match args {
        [] => ".",
        [path] => path,
        _ => return usage("tree", out),
    };
    let mut pending = Vec::from([(String::from(path), String::from(path), 0)]);
    let mut status = 0;
    while let Some((path, name, depth)) = pending.pop() {
        writeln!(out, "{:indent$}{name}", "", indent = depth * 2)?;
        match kapi::lstat(&path) {
            Ok(info) if info.kind == Kind::Dir => match kapi::read_dir(&path) {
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

// TODO: поддержать несколько коротких флагов в одном вызове, включая группировку вроде -rm
fn uname(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let info = kapi::system_info();
    match args {
        [] | ["-s"] => writeln!(out, "{}", info.name)?,
        ["-r"] => writeln!(out, "{}", info.release)?,
        ["-m"] => writeln!(out, "{}", info.machine)?,
        ["-a"] => writeln!(out, "{} {} {}", info.name, info.release, info.machine)?,
        _ => return usage("uname", out),
    }
    Ok(0)
}

#[cfg(test)]
mod tests;

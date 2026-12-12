use super::{joined, report, usage};
use crate::kapi::{self, Kind};
use crate::shell::{Command, CommandFuture, CommandResult, Run, Shell};
use alloc::boxed::Box;
use alloc::string::String;
use core::fmt::Write;

pub(super) const FILTERS: &[Command] = &[
    Command {
        name: "grep",
        help: "grep PATTERN [FILE]",
        run: Run::Async(grep),
    },
    Command {
        name: "head",
        help: "head [-n COUNT] [FILE]",
        run: Run::Async(head),
    },
    Command {
        name: "tail",
        help: "tail [-n COUNT] [FILE]",
        run: Run::Async(tail),
    },
    Command {
        name: "wc",
        help: "wc [FILE]",
        run: Run::Async(wc),
    },
];

pub(super) fn man(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let [name] = args else {
        return usage("man", out);
    };
    let Some(command) = crate::shell::command(name) else {
        return report("man", name, "no manual entry", out);
    };
    if let Some(page) = page(name) {
        out.write_str(page)?;
    } else {
        writeln!(
            out,
            "NAME\n    {}\n\nDESCRIPTION\n    {}",
            command.name, command.help
        )?;
    }
    Ok(0)
}

fn page(name: &str) -> Option<&'static str> {
    match name {
        "cat" => Some(include_str!("../../../rootfs/man/cat.txt")),
        "grep" => Some(include_str!("../../../rootfs/man/grep.txt")),
        "find" => Some(include_str!("../../../rootfs/man/find.txt")),
        _ => None,
    }
}

async fn input(
    shell: &mut Shell,
    name: &str,
    path: Option<&str>,
) -> Result<alloc::vec::Vec<u8>, CommandResult> {
    match path {
        None | Some("-") => shell.read_input().await.map_err(Ok),
        Some(path) => kapi::read_to_end(path).map_err(|error| {
            crate::println!("{name}: {path}: {error}");
            Ok(1)
        }),
    }
}

// TODO: добавить режим регулярных выражений и сохранить буквальный поиск отдельным флагом
fn grep<'a>(
    shell: &'a mut Shell,
    args: &'a [&'a str],
    out: &'a mut dyn Write,
) -> CommandFuture<'a> {
    Box::pin(async move {
        let (pattern, path) = match args {
            [pattern] => (*pattern, None),
            [pattern, path] => (*pattern, Some(*path)),
            _ => return usage("grep", out),
        };
        let bytes = match input(shell, "grep", path).await {
            Ok(bytes) => bytes,
            Err(status) => return status,
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut status = 1;
        for line in text.split_inclusive('\n') {
            if line.trim_end_matches('\n').contains(pattern) {
                out.write_str(line)?;
                status = 0;
            }
        }
        Ok(status)
    })
}

fn head<'a>(
    shell: &'a mut Shell,
    args: &'a [&'a str],
    out: &'a mut dyn Write,
) -> CommandFuture<'a> {
    Box::pin(edges(shell, args, out, false))
}

fn tail<'a>(
    shell: &'a mut Shell,
    args: &'a [&'a str],
    out: &'a mut dyn Write,
) -> CommandFuture<'a> {
    Box::pin(edges(shell, args, out, true))
}

async fn edges(
    shell: &mut Shell,
    mut args: &[&str],
    out: &mut dyn Write,
    tail: bool,
) -> CommandResult {
    let name = if tail { "tail" } else { "head" };
    let mut count = 10;
    if let ["-n", n, rest @ ..] = args {
        let Ok(parsed) = n.parse::<usize>() else {
            return usage(name, out);
        };
        count = parsed;
        args = rest;
    } else if args == ["-n"] {
        return usage(name, out);
    }
    let path = match args {
        [] => None,
        [path] => Some(*path),
        _ => return usage(name, out),
    };
    let bytes = match input(shell, name, path).await {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines = text.split_inclusive('\n');
    if tail {
        let skip = lines.clone().count().saturating_sub(count);
        for line in lines.skip(skip) {
            out.write_str(line)?;
        }
    } else {
        for line in lines.take(count) {
            out.write_str(line)?;
        }
    }
    Ok(0)
}

fn wc<'a>(shell: &'a mut Shell, args: &'a [&'a str], out: &'a mut dyn Write) -> CommandFuture<'a> {
    Box::pin(async move {
        let path = match args {
            [] => None,
            [path] => Some(*path),
            _ => return usage("wc", out),
        };
        let bytes = match input(shell, "wc", path).await {
            Ok(bytes) => bytes,
            Err(status) => return status,
        };
        let lines = bytes.iter().filter(|&&byte| byte == b'\n').count();
        let words = String::from_utf8_lossy(&bytes).split_whitespace().count();
        writeln!(out, "{lines} {words} {}", bytes.len())?;
        Ok(0)
    })
}

fn glob(name: &str, pattern: &str) -> bool {
    let mut name = name;
    let mut pattern = pattern;
    let mut star = None;
    while let Some(ch) = name.chars().next() {
        match pattern.chars().next() {
            Some('*') => {
                pattern = &pattern[1..];
                star = Some((name, pattern));
            }
            Some(expected) if expected == '?' || expected == ch => {
                pattern = &pattern[expected.len_utf8()..];
                name = &name[ch.len_utf8()..];
            }
            _ => {
                let Some((retry, suffix)) = star else {
                    return false;
                };
                let Some(next) = retry.chars().next() else {
                    return false;
                };
                name = &retry[next.len_utf8()..];
                pattern = suffix;
                star = Some((name, pattern));
            }
        }
    }
    pattern.chars().all(|ch| ch == '*')
}

pub(super) fn find(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let (path, pattern) = match args {
        [] => (".", "*"),
        ["-name", pattern] => (".", *pattern),
        [path] if *path != "-name" => (*path, "*"),
        [path, "-name", pattern] => (*path, *pattern),
        _ => return usage("find", out),
    };
    let mut pending = alloc::vec![String::from(path)];
    let mut status = 0;
    while let Some(path) = pending.pop() {
        let info = match kapi::lstat(&path) {
            Ok(info) => info,
            Err(error) => {
                status = report("find", &path, error, out)?;
                continue;
            }
        };
        let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if glob(name, pattern) {
            writeln!(out, "{path}")?;
        }
        if info.kind == Kind::Dir {
            match kapi::read_dir(&path) {
                Ok(entries) => pending.extend(
                    entries
                        .into_iter()
                        .rev()
                        .map(|entry| joined(&path, &entry.name)),
                ),
                Err(error) => status = report("find", &path, error, out)?,
            }
        }
    }
    Ok(status)
}

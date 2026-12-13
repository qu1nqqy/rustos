pub(super) mod cat;

use super::usage;
use crate::kernel::api;
use crate::userland::shell::{Command, CommandFuture, CommandResult, Run, Shell};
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

async fn input(
    shell: &mut Shell,
    name: &str,
    path: Option<&str>,
) -> Result<alloc::vec::Vec<u8>, CommandResult> {
    match path {
        None | Some("-") => shell.read_input().await.map_err(Ok),
        Some(path) => api::read_to_end(path).map_err(|error| {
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

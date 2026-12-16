use crate::kernel::api::{self, Kind};
use crate::userland::commands::{joined, report, usage};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use core::fmt::Write;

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

pub(in crate::userland::commands) fn find(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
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
        let info = match api::lstat(&path) {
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
            match api::read_dir(&path) {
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

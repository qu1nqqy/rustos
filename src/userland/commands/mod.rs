mod files;
mod help;
mod system;
mod text;

use crate::kernel::api;
use crate::userland::shell::{Command, CommandResult, Run, STATUS_USAGE};
use alloc::format;
use alloc::string::String;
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

use files::browse::{find::find, ls::ls, stat::stat, tree::tree};
use files::modify::{cp::cp, ln, mkdir, mv, rm::rm, rmdir, touch};
use help::man;
use system::uname;
use text::cat::cat;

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
    result: api::Result<()>,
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

#[cfg(test)]
mod tests;

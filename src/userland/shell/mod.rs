mod builtins;
mod execute;
mod parse;
mod streams;

pub(crate) use builtins::find as command;
pub use builtins::{COMMANDS, Command, CommandFuture, Run};
pub use parse::{ParseError, expand_tilde, split};

use crate::kernel::api;
use crate::kernel::fs;
use crate::kernel::terminal::console::Console;
use crate::kernel::terminal::tty::{ReadLine, Tty};
use alloc::{format, string::String};
use core::fmt;

pub const STATUS_NOT_FOUND: i32 = 127;
pub const STATUS_INTERRUPTED: i32 = 130;
pub const STATUS_USAGE: i32 = 2;

pub struct Shell {
    tty: Tty,
    status: i32,
    exit_requested: bool,
    oldpwd: String,
    input: Option<streams::Input>,
}

impl Shell {
    pub fn new(tty: Tty) -> Self {
        let _ = api::chdir(fs::HOME);
        Shell {
            tty,
            status: 0,
            exit_requested: false,
            oldpwd: String::from(fs::HOME),
            input: None,
        }
    }

    pub async fn run(&mut self) {
        let hostname = api::read_to_end("/etc/hostname")
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        let hostname = hostname
            .as_deref()
            .and_then(|text| text.split_whitespace().next())
            .unwrap_or(env!("CARGO_PKG_NAME"));

        while !self.exit_requested {
            let prompt = Self::prompt(hostname);
            match self.tty.read_line(&prompt).await {
                ReadLine::Line(line) => {
                    self.status = self.execute(&line, &mut Console).await;
                }
                ReadLine::Interrupted => self.status = STATUS_INTERRUPTED,
                ReadLine::Eof => break,
            }
        }
    }

    fn prompt(hostname: &str) -> String {
        let cwd = api::getcwd().unwrap_or_else(|_| String::from("?"));
        let path = if cwd == fs::HOME {
            String::from("~")
        } else if let Some(subpath) = cwd
            .strip_prefix(fs::HOME)
            .filter(|path| path.starts_with('/'))
        {
            format!("~{subpath}")
        } else {
            cwd
        };

        // оставляем место для команды даже при длинном имени хоста и пути
        let host_end = hostname
            .char_indices()
            .nth(16)
            .map_or(hostname.len(), |(index, _)| index);
        let path_start = path
            .char_indices()
            .rev()
            .nth(19)
            .map_or(0, |(index, _)| index);
        let shortened = if path_start == 0 { "" } else { "..." };
        format!(
            "{}:{shortened}{}$ ",
            &hostname[..host_end],
            &path[path_start..]
        )
    }

    pub fn status(&self) -> i32 {
        self.status
    }

    pub fn history(&self) -> &[String] {
        self.tty.history()
    }

    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    pub fn into_tty(self) -> Tty {
        self.tty
    }

    fn request_exit(&mut self) {
        self.exit_requested = true
    }
}

pub type CommandResult = Result<i32, fmt::Error>;

#[cfg(test)]
mod tests;

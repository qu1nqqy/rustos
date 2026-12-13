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
use alloc::string::String;
use core::fmt;

// TODO: показывать текущий каталог в приглашении, используя ~ для домашнего
// TODO: читать /etc/hostname и убирать перевод строки через trim_end(), чтобы получить rustos@rustos$
const PROMPT: &str = "rustos$ ";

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
        while !self.exit_requested {
            match self.tty.read_line(PROMPT).await {
                ReadLine::Line(line) => {
                    self.status = self.execute(&line, &mut Console).await;
                }
                ReadLine::Interrupted => self.status = STATUS_INTERRUPTED,
                ReadLine::Eof => break,
            }
        }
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

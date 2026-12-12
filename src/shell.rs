mod builtins;
mod parse;
mod streams;

pub(crate) use builtins::find as command;
pub use builtins::{COMMANDS, Command, CommandFuture, Run};
pub use parse::{ParseError, expand_tilde, split};

use crate::console::Console;
use crate::fs;
use crate::kapi;
use crate::tty::{ReadLine, Tty};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write};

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
        let _ = kapi::chdir(fs::HOME);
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

    pub async fn execute(&mut self, line: &str, out: &mut dyn Write) -> i32 {
        let stages = match parse::pipeline(line, &alloc::format!("{}", kapi::getpid())) {
            Ok(stages) => stages,
            Err(error) => {
                let _ = writeln!(out, "rustos: {error}");
                return STATUS_USAGE;
            }
        };
        let mut previous = None;
        let mut status = self.status;
        let mut stages = stages.into_iter().peekable();
        while let Some(stage) = stages.next() {
            let words: Vec<String> = stage
                .words
                .into_iter()
                .map(|word| expand_tilde(word, fs::HOME))
                .collect();
            let Some(command) = builtins::find(&words[0]) else {
                let _ = writeln!(out, "rustos: {}: command not found", words[0]);
                status = STATUS_NOT_FOUND;
                previous = Some(Vec::new());
                continue;
            };
            self.input = match streams::Input::open(stage.input, previous.take()) {
                Ok(input) => Some(input),
                Err(error) => {
                    let _ = writeln!(out, "rustos: {error}");
                    status = 1;
                    previous = Some(Vec::new());
                    continue;
                }
            };
            let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
            match streams::Output::open(stage.output, stages.peek().is_some(), out) {
                Ok(mut output) => {
                    status = self.run_stage(command, &args, &mut output).await;
                    previous = output.into_pipe();
                }
                Err(error) => {
                    let _ = writeln!(out, "rustos: {error}");
                    status = 1;
                }
            }
            self.input = None;
            if self.exit_requested {
                break;
            }
        }
        status
    }

    async fn run_stage(
        &mut self,
        command: &Command,
        args: &[&str],
        out: &mut streams::Output<'_>,
    ) -> i32 {
        if command.name == "cat" {
            return self.cat_bytes(args, out).await.unwrap_or(1);
        }
        let result = match command.run {
            Run::Sync(run) => run(self, args, out),
            Run::Async(run) => run(self, args, out).await,
        };
        // ошибка записи вывода - это ошибка команды
        result.unwrap_or(1)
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

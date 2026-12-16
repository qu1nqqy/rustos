use super::{Command, Run};
use super::{STATUS_NOT_FOUND, STATUS_USAGE, Shell, builtins, expand_tilde, parse, streams};
use crate::kernel::{api, fs};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;

impl Shell {
    pub async fn execute(&mut self, line: &str, out: &mut dyn Write) -> i32 {
        let stages = match parse::pipeline(line, &alloc::format!("{}", api::getpid())) {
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
}

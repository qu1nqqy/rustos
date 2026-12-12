use super::{CommandResult, ReadLine, Shell, expand_tilde, fs, kapi};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write};

// TODO: выполнять этапы одновременно и приостанавливать запись, когда буфер заполнен
const PIPE_LIMIT: usize = 32 * 1024;

pub(super) struct File(kapi::Fd);

impl Drop for File {
    fn drop(&mut self) {
        let _ = kapi::close(self.0);
    }
}

pub(super) enum Input {
    Terminal,
    File(File),
    Pipe(alloc::vec::IntoIter<u8>),
}

impl Input {
    pub fn open(path: Option<String>, pipe: Option<Vec<u8>>) -> kapi::Result<Self> {
        if let Some(path) = path {
            let path = expand_tilde(path, fs::HOME);
            return Ok(Self::File(File(kapi::open(&path, kapi::Flags::READ)?)));
        }
        Ok(match pipe {
            Some(data) => Self::Pipe(data.into_iter()),
            None => Self::Terminal,
        })
    }

    fn read_all(self) -> kapi::Result<Vec<u8>> {
        match self {
            Self::Pipe(data) => Ok(data.collect()),
            Self::File(file) => {
                let mut data = Vec::new();
                let mut chunk = [0; 512];
                loop {
                    let count = kapi::read(file.0, &mut chunk)?;
                    if count == 0 {
                        return Ok(data);
                    }
                    data.extend_from_slice(&chunk[..count]);
                }
            }
            Self::Terminal => Ok(Vec::new()),
        }
    }
}

pub(super) enum Output<'a> {
    Terminal(&'a mut dyn Write),
    File(File),
    Pipe(Vec<u8>),
}

impl<'a> Output<'a> {
    pub fn open(
        path: Option<(String, bool)>,
        pipe: bool,
        out: &'a mut dyn Write,
    ) -> kapi::Result<Self> {
        if let Some((path, append)) = path {
            let path = expand_tilde(path, fs::HOME);
            let mode = if append {
                kapi::Flags::APPEND
            } else {
                kapi::Flags::TRUNCATE
            };
            return Ok(Self::File(File(kapi::open(
                &path,
                kapi::Flags::WRITE | kapi::Flags::CREATE | mode,
            )?)));
        }
        Ok(if pipe {
            Self::Pipe(Vec::new())
        } else {
            Self::Terminal(out)
        })
    }

    pub fn into_pipe(self) -> Option<Vec<u8>> {
        Some(match self {
            Self::Pipe(bytes) => bytes,
            _ => Vec::new(),
        })
    }

    fn bytes(&mut self, data: &[u8]) -> fmt::Result {
        match self {
            Self::Terminal(out) => out.write_str(&String::from_utf8_lossy(data)),
            Self::File(file) => kapi::write_all(file.0, data).map_err(|_| fmt::Error),
            Self::Pipe(buffer) => {
                if data.len() > PIPE_LIMIT - buffer.len() {
                    return Err(fmt::Error);
                }
                buffer.extend_from_slice(data);
                Ok(())
            }
        }
    }
}

impl Write for Output<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.bytes(text.as_bytes())
    }
}

impl Shell {
    pub(crate) async fn read_input(&mut self) -> Result<Vec<u8>, i32> {
        match self.input.take().unwrap_or(Input::Terminal) {
            Input::Terminal => {
                let mut bytes = Vec::new();
                loop {
                    match self.tty.read_line("").await {
                        ReadLine::Line(line) => {
                            bytes.extend_from_slice(line.as_bytes());
                            bytes.push(b'\n');
                        }
                        ReadLine::Interrupted => return Err(super::STATUS_INTERRUPTED),
                        ReadLine::Eof => return Ok(bytes),
                    }
                }
            }
            input => input.read_all().map_err(|_| 1),
        }
    }

    pub(super) async fn cat_bytes(&mut self, args: &[&str], out: &mut Output<'_>) -> CommandResult {
        if args.is_empty() || args == ["-"] {
            return match self.read_input().await {
                Ok(bytes) => {
                    out.bytes(&bytes)?;
                    Ok(0)
                }
                Err(status) => Ok(status),
            };
        }
        let mut status = 0;
        for path in args {
            let result = kapi::read_to_end(path);
            match result {
                Ok(bytes) => out.bytes(&bytes)?,
                Err(error) => {
                    crate::println!("cat: {path}: {error}");
                    status = 1;
                }
            }
        }
        Ok(status)
    }
}

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    UnclosedQuote(char),
    TrailingBackslash,
    Syntax,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::UnclosedQuote(c) => write!(f, "unclosed quote {}", c),
            ParseError::TrailingBackslash => write!(f, "trailing backslash"),
            ParseError::Syntax => write!(f, "invalid pipeline or redirection"),
        }
    }
}

pub fn split(line: &str) -> Result<Vec<String>, ParseError> {
    Ok(lex(line, false)?
        .into_iter()
        .map(|token| match token {
            Token::Word(word) => word,
            _ => unreachable!("operators disabled"),
        })
        .collect())
}

enum Token {
    Word(String),
    Pipe,
    Input,
    Output(bool),
}

fn lex(line: &str, operators: bool) -> Result<Vec<Token>, ParseError> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if in_word {
                    words.push(Token::Word(core::mem::take(&mut word)));
                    in_word = false;
                }
            }
            '|' | '<' | '>' if operators => {
                if in_word {
                    words.push(Token::Word(core::mem::take(&mut word)));
                    in_word = false;
                }
                words.push(match c {
                    '|' => Token::Pipe,
                    '<' => Token::Input,
                    _ => Token::Output(chars.next_if_eq(&'>').is_some()),
                })
            }
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err(ParseError::UnclosedQuote('\'')),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            Some(c) => {
                                word.push('\\');
                                word.push(c);
                            }
                            None => return Err(ParseError::UnclosedQuote('"')),
                        },
                        Some(c) => word.push(c),
                        None => return Err(ParseError::UnclosedQuote('"')),
                    }
                }
            }
            '\\' => {
                in_word = true;
                match chars.next() {
                    Some(c) => word.push(c),
                    None => return Err(ParseError::TrailingBackslash),
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(Token::Word(word));
    }
    Ok(words)
}

#[derive(Default)]
pub(super) struct Stage {
    pub words: Vec<String>,
    pub input: Option<String>,
    pub output: Option<(String, bool)>,
}

pub(super) fn pipeline(line: &str) -> Result<Vec<Stage>, ParseError> {
    let mut tokens = lex(line, true)?.into_iter().peekable();
    let mut stages = Vec::new();
    if tokens.peek().is_none() {
        return Ok(stages);
    }
    let mut stage = Stage::default();
    while let Some(token) = tokens.next() {
        match token {
            Token::Word(word) => stage.words.push(word),
            Token::Pipe if !stage.words.is_empty() => stages.push(core::mem::take(&mut stage)),
            Token::Input if stage.input.is_none() => {
                let Some(Token::Word(path)) = tokens.next() else {
                    return Err(ParseError::Syntax);
                };
                stage.input = Some(path);
            }
            Token::Output(append) if stage.output.is_none() => {
                let Some(Token::Word(path)) = tokens.next() else {
                    return Err(ParseError::Syntax);
                };
                stage.output = Some((path, append));
            }
            _ => return Err(ParseError::Syntax),
        }
    }
    if stage.words.is_empty() {
        return Err(ParseError::Syntax);
    }
    stages.push(stage);
    Ok(stages)
}

// TODO: в sh `'~'` в кавычках не раскрывается, а у нас раскрывается
pub fn expand_tilde(word: String, home: &str) -> String {
    if word == "~" || word.starts_with("~/") {
        let mut expanded = String::from(home);
        expanded.push_str(&word[1..]);
        expanded
    } else {
        word
    }
}

#[cfg(test)]
mod tests;

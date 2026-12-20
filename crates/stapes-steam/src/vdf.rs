//! A small, strict parser for Valve's text `KeyValues` format (VDF).
//!
//! Supported: quoted and unquoted tokens, the `\\`, `\"`, `\n` and `\t`
//! escapes, `//` comments and nested sections. Platform conditionals such as
//! `[$WIN32]` are skipped. Keys are matched case-insensitively, as Steam does.

use core::iter::Peekable;
use core::str::Chars;

/// Nesting deeper than this is rejected instead of overflowing the stack.
const MAX_DEPTH: usize = 64;

/// A value in a VDF document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// A text value.
    Text(String),
    /// A nested section.
    Section(Section),
}

/// An ordered list of key/value pairs. Keys may repeat, as in the format.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Section {
    entries: Vec<(String, Value)>,
}

impl Section {
    /// The first value under `key`, compared case-insensitively.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    /// The text under `key`, if it is text.
    pub(crate) fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            Value::Section(_) => None,
        }
    }

    /// The section under `key`, if it is a section.
    pub(crate) fn section(&self, key: &str) -> Option<&Section> {
        match self.get(key)? {
            Value::Section(section) => Some(section),
            Value::Text(_) => None,
        }
    }

    /// All entries, in document order.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }
}

/// Why a VDF document could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// A quoted string never closed.
    #[error("line {line}: unterminated string")]
    UnterminatedString {
        /// Line where the string started.
        line: usize,
    },
    /// A key had no value after it.
    #[error("line {line}: key `{key}` has no value")]
    MissingValue {
        /// The key without a value.
        key: String,
        /// Line of the key.
        line: usize,
    },
    /// A `{` appeared where a key was expected.
    #[error("line {line}: unexpected `{{`")]
    UnexpectedOpen {
        /// Line of the brace.
        line: usize,
    },
    /// A `}` closed a section that was never opened.
    #[error("line {line}: unexpected `}}`")]
    UnexpectedClose {
        /// Line of the brace.
        line: usize,
    },
    /// The document ended inside a section.
    #[error("unexpected end of document: a section is still open")]
    UnexpectedEnd,
    /// Sections nested deeper than the parser allows.
    #[error("line {line}: sections nested more than 64 levels deep")]
    TooDeep {
        /// Line where the limit was crossed.
        line: usize,
    },
}

/// Parses a whole VDF document into its top-level section.
///
/// # Errors
///
/// Returns a [`ParseError`] naming the line of the first problem found.
pub(crate) fn parse(input: &str) -> Result<Section, ParseError> {
    let mut lexer = Lexer::new(input);
    parse_section(&mut lexer, 0)
}

fn parse_section(lexer: &mut Lexer<'_>, depth: usize) -> Result<Section, ParseError> {
    let mut section = Section::default();
    loop {
        let Some((token, line)) = lexer.next_token()? else {
            return if depth == 0 {
                Ok(section)
            } else {
                Err(ParseError::UnexpectedEnd)
            };
        };
        let key = match token {
            Token::Text(key) => key,
            Token::Close if depth > 0 => return Ok(section),
            Token::Close => return Err(ParseError::UnexpectedClose { line }),
            Token::Open => return Err(ParseError::UnexpectedOpen { line }),
        };
        let value = match lexer.next_token()? {
            Some((Token::Text(text), _)) => Value::Text(text),
            Some((Token::Open, open_line)) => {
                if depth + 1 > MAX_DEPTH {
                    return Err(ParseError::TooDeep { line: open_line });
                }
                Value::Section(parse_section(lexer, depth + 1)?)
            }
            Some((Token::Close, _)) | None => return Err(ParseError::MissingValue { key, line }),
        };
        section.entries.push((key, value));
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Open,
    Close,
}

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().peekable(),
            line: 1,
        }
    }

    fn next_token(&mut self) -> Result<Option<(Token, usize)>, ParseError> {
        loop {
            self.skip_whitespace();
            let line = self.line;
            let Some(c) = self.chars.next() else {
                return Ok(None);
            };
            let token = match c {
                '{' => Token::Open,
                '}' => Token::Close,
                '"' => Token::Text(self.quoted(line)?),
                '/' if self.chars.peek() == Some(&'/') => {
                    self.skip_line();
                    continue;
                }
                first => {
                    let text = self.unquoted(first);
                    if is_conditional(&text) {
                        continue;
                    }
                    Token::Text(text)
                }
            };
            return Ok(Some((token, line)));
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&c) = self.chars.peek() {
            if !c.is_whitespace() {
                break;
            }
            if c == '\n' {
                self.line += 1;
            }
            self.chars.next();
        }
    }

    fn skip_line(&mut self) {
        for c in self.chars.by_ref() {
            if c == '\n' {
                self.line += 1;
                break;
            }
        }
    }

    fn quoted(&mut self, start_line: usize) -> Result<String, ParseError> {
        let mut text = String::new();
        while let Some(c) = self.chars.next() {
            match c {
                '"' => return Ok(text),
                '\\' => match self.chars.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some(other) => text.push(other),
                    None => break,
                },
                '\n' => {
                    self.line += 1;
                    text.push('\n');
                }
                other => text.push(other),
            }
        }
        Err(ParseError::UnterminatedString { line: start_line })
    }

    fn unquoted(&mut self, first: char) -> String {
        let mut text = String::from(first);
        while let Some(&c) = self.chars.peek() {
            if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
                break;
            }
            text.push(c);
            self.chars.next();
        }
        text
    }
}

fn is_conditional(token: &str) -> bool {
    token.starts_with('[') && token.ends_with(']')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_sections_and_escaped_paths() {
        let doc = parse(
            r#"
            "libraryfolders"
            {
                "0"
                {
                    "path"  "C:\\Program Files (x86)\\Steam"
                }
            }
            "#,
        )
        .unwrap();
        let path = doc
            .section("libraryfolders")
            .and_then(|s| s.section("0"))
            .and_then(|s| s.text("path"));
        assert_eq!(path, Some(r"C:\Program Files (x86)\Steam"));
    }

    #[test]
    fn keys_are_case_insensitive() {
        let doc = parse(r#""AppState" { "appid" "730" }"#).unwrap();
        assert_eq!(
            doc.section("appstate").and_then(|s| s.text("AppID")),
            Some("730")
        );
    }

    #[test]
    fn skips_comments_and_conditionals() {
        let doc = parse(
            "// header comment\n\"root\" { \"a\" \"1\" [$WIN32] // trailing\n unquoted value }",
        )
        .unwrap();
        let root = doc.section("root").unwrap();
        assert_eq!(root.text("a"), Some("1"));
        assert_eq!(root.text("unquoted"), Some("value"));
    }

    #[test]
    fn reports_the_line_of_a_missing_value() {
        let err = parse("\"root\"\n{\n\"orphan\"\n}").unwrap_err();
        assert_eq!(
            err,
            ParseError::MissingValue {
                key: "orphan".into(),
                line: 3
            }
        );
    }

    #[test]
    fn rejects_unbalanced_braces() {
        assert_eq!(parse("\"root\" {").unwrap_err(), ParseError::UnexpectedEnd);
        assert_eq!(
            parse("}").unwrap_err(),
            ParseError::UnexpectedClose { line: 1 }
        );
    }

    #[test]
    fn rejects_unterminated_strings() {
        assert_eq!(
            parse("\"root").unwrap_err(),
            ParseError::UnterminatedString { line: 1 }
        );
    }

    #[test]
    fn rejects_hostile_nesting() {
        let doc = "\"k\" {".repeat(MAX_DEPTH + 1);
        assert!(matches!(parse(&doc), Err(ParseError::TooDeep { .. })));
    }
}

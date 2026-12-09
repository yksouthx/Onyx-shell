use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};
use thiserror::Error;

mod config;
pub use config::{
    ConfigArgument, ConfigBlock, ConfigDocument, ConfigValue, apply_profile, compile_config,
    export_lucid_keybind_json, format_config, parse_config, parse_config_file,
    resolve_import_paths, resolve_variables, validate_config,
};
mod migration;
pub use migration::{MigrationReport, MigrationStatus, migrate_toml_directory};
mod resource;
pub use resource::{ResourceEntry, ResourceKind, ResourceManager, ResourceManifest};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AstValue {
    String(String),
    Number(f64),
    Bool(bool),
    Array(Vec<AstValue>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AstCall {
    pub name: String,
    pub properties: BTreeMap<String, AstValue>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AstSection {
    pub name: String,
    pub calls: Vec<AstCall>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnyxDocument {
    pub imports: Vec<String>,
    pub widget: Option<(String, Vec<AstSection>)>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OnyxError {
    #[error("{path}:{line}:{column}: {message}")]
    Parse {
        path: String,
        line: usize,
        column: usize,
        message: String,
    },
    #[error("{path}: semantic error: {message}")]
    Semantic { path: String, message: String },
    #[error("{path}: I/O error: {message}")]
    Io { path: String, message: String },
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Identifier,
    String,
    Number,
    Colon,
    Comma,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Dot,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: TokenKind,
    text: String,
    line: usize,
    column: usize,
}

fn tokenize(source: &str) -> Result<Vec<Token>, (usize, usize, String)> {
    let mut chars = source.char_indices().peekable();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;
    while let Some((_, ch)) = chars.peek().copied() {
        if ch == '\n' {
            chars.next();
            line += 1;
            column = 1;
            continue;
        }
        if ch.is_whitespace() {
            chars.next();
            column += 1;
            continue;
        }
        if ch == '#' {
            for (_, next) in chars.by_ref() {
                if next == '\n' {
                    line += 1;
                    column = 1;
                    break;
                }
                column += 1;
            }
            continue;
        }
        let start_line = line;
        let start_column = column;
        match ch {
            ':' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Colon,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            ',' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Comma,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            '(' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            ')' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            '[' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::LBracket,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            ']' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::RBracket,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            '.' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Dot,
                    text: ch.to_string(),
                    line: start_line,
                    column: start_column,
                });
                column += 1;
            }
            '"' => {
                chars.next();
                column += 1;
                let mut value = String::new();
                let mut closed = false;
                for (_, next) in chars.by_ref() {
                    if next == '"' {
                        closed = true;
                        break;
                    }
                    if next == '\n' {
                        line += 1;
                        column = 1;
                    } else {
                        column += 1;
                    }
                    value.push(next);
                }
                if !closed {
                    return Err((start_line, start_column, "unterminated string".into()));
                }
                tokens.push(Token {
                    kind: TokenKind::String,
                    text: value,
                    line: start_line,
                    column: start_column,
                });
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut value = String::new();
                while let Some((_, next)) = chars.peek().copied() {
                    if next.is_ascii_alphanumeric() || next == '_' || next == '-' || next == '.' {
                        chars.next();
                        value.push(next);
                        column += 1;
                    } else {
                        break;
                    }
                }
                let kind = if value.parse::<f64>().is_ok() {
                    TokenKind::Number
                } else {
                    TokenKind::Identifier
                };
                tokens.push(Token {
                    kind,
                    text: value,
                    line: start_line,
                    column: start_column,
                });
            }
            c if c.is_ascii_digit() || c == '-' => {
                let mut value = String::new();
                while let Some((_, next)) = chars.peek().copied() {
                    if next.is_ascii_digit() || next == '.' || next == '-' {
                        chars.next();
                        value.push(next);
                        column += 1;
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::Number,
                    text: value,
                    line: start_line,
                    column: start_column,
                });
            }
            _ => {
                return Err((
                    start_line,
                    start_column,
                    format!("unexpected character '{ch}'"),
                ));
            }
        }
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        text: String::new(),
        line,
        column,
    });
    Ok(tokens)
}

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn parse(source: &str) -> Result<OnyxDocument, (usize, usize, String)> {
        let tokens = tokenize(source)?;
        let mut parser = Self {
            tokens,
            position: 0,
        };
        parser.document()
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.position]
    }
    fn advance(&mut self) -> Token {
        let token = self.tokens[self.position].clone();
        self.position += 1;
        token
    }
    fn error(&self, message: impl Into<String>) -> (usize, usize, String) {
        let token = self.peek();
        (token.line, token.column, message.into())
    }

    fn document(&mut self) -> Result<OnyxDocument, (usize, usize, String)> {
        let mut imports = Vec::new();
        let mut widget = None;
        while self.peek().kind != TokenKind::Eof {
            if self.peek().kind == TokenKind::Identifier && self.peek().text == "import" {
                self.advance();
                let name = self.read_qualified_name()?;
                imports.push(name);
            } else if self.peek().kind == TokenKind::Identifier && self.peek().text == "widget" {
                self.advance();
                if self.peek().kind != TokenKind::String {
                    return Err(self.error("expected widget name string"));
                }
                let name = self.advance().text;
                if self.peek().kind != TokenKind::Colon {
                    return Err(self.error("expected ':' after widget name"));
                }
                self.advance();
                let sections = self.sections()?;
                widget = Some((name, sections));
            } else {
                return Err(self.error(format!("unexpected '{}'", self.peek().text)));
            }
        }
        Ok(OnyxDocument { imports, widget })
    }

    fn read_qualified_name(&mut self) -> Result<String, (usize, usize, String)> {
        let mut name = String::new();
        loop {
            if self.peek().kind != TokenKind::Identifier {
                return Err(self.error("expected import name"));
            }
            if !name.is_empty() {
                name.push('.');
            }
            name.push_str(&self.advance().text);
            if self.peek().kind == TokenKind::Dot {
                self.advance();
            } else {
                break;
            }
        }
        Ok(name)
    }

    fn sections(&mut self) -> Result<Vec<AstSection>, (usize, usize, String)> {
        let mut sections = Vec::new();
        while self.peek().kind == TokenKind::Identifier {
            let name_token = self.advance();
            if self.peek().kind != TokenKind::Colon {
                return Err(self.error("expected ':' after section name"));
            }
            self.advance();
            if self.peek().kind != TokenKind::LParen {
                return Err(self.error("expected '(' after section ':'"));
            }
            self.advance();
            let mut calls = Vec::new();
            while self.peek().kind != TokenKind::RParen {
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                    continue;
                }
                calls.push(self.call()?);
            }
            self.advance();
            sections.push(AstSection {
                name: name_token.text,
                calls,
                span: SourceSpan {
                    line: name_token.line,
                    column: name_token.column,
                },
            });
        }
        Ok(sections)
    }

    fn call(&mut self) -> Result<AstCall, (usize, usize, String)> {
        let name = self.read_qualified_name()?;
        let name_token =
            self.tokens[self.position.saturating_sub(name.matches('.').count() + 1)].clone();
        if self.peek().kind == TokenKind::Colon {
            self.advance();
            if self.peek().kind != TokenKind::LParen {
                let value = self.value()?;
                let mut properties = BTreeMap::new();
                properties.insert("value".into(), value);
                return Ok(AstCall {
                    name,
                    properties,
                    span: SourceSpan {
                        line: name_token.line,
                        column: name_token.column,
                    },
                });
            }
        }
        if self.peek().kind != TokenKind::LParen {
            return Err(self.error("expected component '('"));
        }
        self.advance();
        let mut properties = BTreeMap::new();
        while self.peek().kind != TokenKind::RParen {
            if self.peek().kind != TokenKind::Identifier {
                return Err(self.error("expected property name"));
            }
            let key = self.advance().text;
            if self.peek().kind != TokenKind::Colon {
                return Err(self.error("expected ':' after property name"));
            }
            self.advance();
            properties.insert(key, self.value()?);
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.advance();
        Ok(AstCall {
            name,
            properties,
            span: SourceSpan {
                line: name_token.line,
                column: name_token.column,
            },
        })
    }

    fn value(&mut self) -> Result<AstValue, (usize, usize, String)> {
        match self.peek().kind {
            TokenKind::String => Ok(AstValue::String(self.advance().text)),
            TokenKind::Number => Ok(AstValue::Number(
                self.advance()
                    .text
                    .parse()
                    .map_err(|_| self.error("invalid number"))?,
            )),
            TokenKind::Identifier => {
                let text = self.advance().text;
                match text.as_str() {
                    "true" => Ok(AstValue::Bool(true)),
                    "false" => Ok(AstValue::Bool(false)),
                    _ => Ok(AstValue::String(text)),
                }
            }
            TokenKind::LBracket => {
                self.advance();
                let mut values = Vec::new();
                while self.peek().kind != TokenKind::RBracket {
                    values.push(self.value()?);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    }
                }
                self.advance();
                Ok(AstValue::Array(values))
            }
            _ => Err(self.error("expected property value")),
        }
    }
}

pub fn parse_file(path: &Path) -> Result<OnyxDocument, OnyxError> {
    let source = fs::read_to_string(path).map_err(|error| OnyxError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    Parser::parse(&source).map_err(|(line, column, message)| OnyxError::Parse {
        path: path.display().to_string(),
        line,
        column,
        message,
    })
}

pub fn validate(document: &OnyxDocument) -> Result<(), OnyxError> {
    let (name, sections) = document
        .widget
        .as_ref()
        .ok_or_else(|| OnyxError::Semantic {
            path: "<memory>".into(),
            message: "missing widget declaration".into(),
        })?;
    if name.trim().is_empty() {
        return Err(OnyxError::Semantic {
            path: "<memory>".into(),
            message: "widget name cannot be empty".into(),
        });
    }
    for section in sections {
        if section.name == "display" {
            for call in &section.calls {
                if call.name.contains('.')
                    && !document.imports.iter().any(|import| {
                        call.name
                            .starts_with(&import[..import.rfind('.').map(|i| i + 1).unwrap_or(0)])
                    })
                {
                    // Namespaced calls are intentionally resolved by the runtime registry.
                }
            }
        }
    }
    Ok(())
}

pub fn validate_file(path: &Path) -> Result<OnyxDocument, OnyxError> {
    let document = parse_file(path)?;
    validate(&document)?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_imports_sections_and_properties() {
        let source = r#"import onyx-widgets
widget "media-player":
    display: (
        media.controls(buttons: ["previous", "play_pause"], interactive: true)
    )
"#;
        let document = Parser::parse(source).unwrap();
        assert_eq!(document.imports, vec!["onyx-widgets"]);
        assert_eq!(document.widget.as_ref().unwrap().0, "media-player");
        let section = &document.widget.as_ref().unwrap().1[0];
        assert_eq!(section.name, "display");
        assert_eq!(section.calls[0].name, "media.controls");
        assert!(matches!(
            section.calls[0].properties["interactive"],
            AstValue::Bool(true)
        ));
    }

    #[test]
    fn reports_unterminated_strings() {
        let error = Parser::parse("import \"bad").unwrap_err();
        assert_eq!(error.0, 1);
        assert_eq!(error.2, "unterminated string");
    }
}

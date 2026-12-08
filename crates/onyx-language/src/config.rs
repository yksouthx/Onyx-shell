use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

use crate::OnyxError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigDocument {
    pub imports: Vec<String>,
    pub declarations: Vec<ConfigBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigBlock {
    pub kind: String,
    pub name: String,
    pub properties: BTreeMap<String, ConfigValue>,
    pub children: Vec<ConfigBlock>,
    #[serde(skip)]
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ConfigValue {
    String(String),
    Number(f64),
    Bool(bool),
    Array(Vec<ConfigValue>),
    Object(BTreeMap<String, ConfigValue>),
    Call {
        function: String,
        arguments: Vec<ConfigArgument>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigArgument {
    pub name: Option<String>,
    pub value: ConfigValue,
}

#[derive(Debug)]
struct SourceLine {
    number: usize,
    indent: usize,
    text: String,
}

pub fn parse_config(source: &str, path: &str) -> Result<ConfigDocument, OnyxError> {
    let lines = source
        .lines()
        .enumerate()
        .filter_map(|(index, source_line)| {
            let without_comment = strip_comment(source_line);
            let content = without_comment.trim_end();
            if content.trim().is_empty() {
                return None;
            }
            let indent = content.len() - content.trim_start().len();
            Some(SourceLine {
                number: index + 1,
                indent,
                text: content[indent..].to_owned(),
            })
        })
        .collect::<Vec<_>>();

    let mut imports = Vec::new();
    let mut declarations = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if line.indent != 0 {
            return Err(parse_error(path, line, "expected a top-level declaration"));
        }
        if let Some(import) = line.text.strip_prefix("import ") {
            let import = import.trim();
            if import.is_empty()
                || !import
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
            {
                return Err(parse_error(path, line, "invalid import name"));
            }
            imports.push(import.to_owned());
            index += 1;
            continue;
        }
        let (block, next) = parse_block(&lines, index, path)?;
        declarations.push(block);
        index = next;
    }

    if declarations.is_empty() {
        return Err(OnyxError::Semantic {
            path: path.to_owned(),
            message: "configuration must contain a declaration".into(),
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for declaration in &declarations {
        if !seen.insert((declaration.kind.as_str(), declaration.name.as_str())) {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!(
                    "duplicate {} declaration '{}'",
                    declaration.kind, declaration.name
                ),
            });
        }
    }
    Ok(ConfigDocument {
        imports,
        declarations,
    })
}

pub fn parse_config_file(path: &Path) -> Result<ConfigDocument, OnyxError> {
    let source = std::fs::read_to_string(path).map_err(|error| OnyxError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    parse_config(&source, &path.display().to_string())
}

pub fn validate_config(document: &ConfigDocument, path: &str) -> Result<(), OnyxError> {
    for declaration in &document.declarations {
        if declaration.kind == "desktop" {
            validate_properties(declaration, path)?;
            for child in &declaration.children {
                if !matches!(child.kind.as_str(), "bar" | "dock" | "panel") {
                    return Err(OnyxError::Semantic {
                        path: path.to_owned(),
                        message: format!(
                            "{}:{}: unsupported desktop component '{}'",
                            path, child.line, child.kind
                        ),
                    });
                }
                validate_properties(child, path)?;
            }
        }
    }
    Ok(())
}

pub fn compile_config(document: &ConfigDocument) -> Result<serde_json::Value, OnyxError> {
    serde_json::to_value(document).map_err(|error| OnyxError::Semantic {
        path: "<memory>".into(),
        message: format!("cannot serialize configuration: {error}"),
    })
}

pub fn format_config(document: &ConfigDocument) -> String {
    let mut output = String::new();
    for import in &document.imports {
        output.push_str(&format!("import {import}\n"));
    }
    if !document.imports.is_empty() {
        output.push('\n');
    }
    for (index, declaration) in document.declarations.iter().enumerate() {
        format_block(declaration, 0, &mut output);
        if index + 1 < document.declarations.len() {
            output.push('\n');
        }
    }
    output
}

fn format_block(block: &ConfigBlock, indent: usize, output: &mut String) {
    let padding = " ".repeat(indent);
    output.push_str(&format!(
        "{padding}{} {}:\n",
        block.kind,
        serde_json::to_string(&block.name).expect("serializing a string cannot fail")
    ));
    for (key, value) in &block.properties {
        output.push_str(&format!(
            "{}{}: {}\n",
            " ".repeat(indent + 4),
            key,
            format_value(value)
        ));
    }
    for child in &block.children {
        format_block(child, indent + 4, output);
    }
}

fn format_value(value: &ConfigValue) -> String {
    match value {
        ConfigValue::String(value) => {
            serde_json::to_string(value).expect("serializing a string cannot fail")
        }
        ConfigValue::Number(value) => value.to_string(),
        ConfigValue::Bool(value) => value.to_string(),
        ConfigValue::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(format_value)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ConfigValue::Object(values) => format!(
            "({})",
            values
                .iter()
                .map(|(key, value)| format!("{key}: {}", format_value(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ConfigValue::Call {
            function,
            arguments,
        } => format!(
            "{}({})",
            function,
            arguments
                .iter()
                .map(|argument| match &argument.name {
                    Some(name) => format!("{name}: {}", format_value(&argument.value)),
                    None => format_value(&argument.value),
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn validate_properties(block: &ConfigBlock, path: &str) -> Result<(), OnyxError> {
    let checks: &[(&str, fn(&ConfigValue) -> bool, &str)] = match block.kind.as_str() {
        "desktop" => &[
            ("theme", is_string, "a string"),
            ("appearance", is_object, "an object"),
            ("wallpaper", is_object, "an object"),
            ("shortcuts", is_object, "an object"),
        ],
        "bar" | "panel" => &[
            ("position", is_string, "a string"),
            ("height", is_number, "a number"),
            ("spacing", is_number, "a number"),
            ("widgets", is_array, "an array"),
        ],
        "dock" => &[
            ("position", is_string, "a string"),
            ("alignment", is_string, "a string"),
            ("floating", is_bool, "a boolean"),
        ],
        _ => &[],
    };
    for (name, check, expected) in checks {
        if let Some(value) = block.properties.get(*name)
            && !check(value)
        {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!(
                    "{}:{}: '{}.{}' must be {expected}",
                    path, block.line, block.kind, name
                ),
            });
        }
    }
    if block.kind == "bar"
        && let Some(ConfigValue::String(position)) = block.properties.get("position")
        && !matches!(position.as_str(), "top" | "bottom" | "left" | "right")
    {
        return Err(OnyxError::Semantic {
            path: path.to_owned(),
            message: format!(
                "{}:{}: bar position must be top, bottom, left, or right",
                path, block.line
            ),
        });
    }
    Ok(())
}

fn is_string(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::String(_))
}
fn is_number(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Number(_))
}
fn is_bool(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Bool(_))
}
fn is_array(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Array(_))
}
fn is_object(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Object(_))
}

fn parse_block(
    lines: &[SourceLine],
    start: usize,
    path: &str,
) -> Result<(ConfigBlock, usize), OnyxError> {
    let header = &lines[start];
    let (kind, name) = parse_header(&header.text).ok_or_else(|| {
        parse_error(
            path,
            header,
            "expected declaration such as `desktop \"main\":`",
        )
    })?;
    let mut block = ConfigBlock {
        kind,
        name,
        properties: BTreeMap::new(),
        children: Vec::new(),
        line: header.number,
    };
    let mut index = start + 1;
    let mut body_indent = None;
    while index < lines.len() && lines[index].indent > header.indent {
        let line = &lines[index];
        let expected = *body_indent.get_or_insert(line.indent);
        if line.indent != expected {
            return Err(parse_error(path, line, "inconsistent indentation"));
        }
        if let Some((kind, _)) = parse_header(&line.text) {
            if !matches!(kind.as_str(), "bar" | "dock" | "panel") {
                return Err(parse_error(path, line, "unsupported nested declaration"));
            }
            let (child, next) = parse_block(lines, index, path)?;
            block.children.push(child);
            index = next;
        } else {
            let (key, expression) = line
                .text
                .split_once(':')
                .ok_or_else(|| parse_error(path, line, "expected `property: value`"))?;
            let key = key.trim();
            if key.is_empty()
                || !key
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
            {
                return Err(parse_error(path, line, "invalid property name"));
            }
            let (expression, next) = collect_expression(lines, index, expression.trim(), path)?;
            let value = ExpressionParser::new(&expression)
                .parse()
                .map_err(|message| parse_error(path, line, &message))?;
            if block.properties.insert(key.to_owned(), value).is_some() {
                return Err(parse_error(
                    path,
                    line,
                    &format!("duplicate property '{key}'"),
                ));
            }
            index = next;
        }
    }
    Ok((block, index))
}

fn collect_expression(
    lines: &[SourceLine],
    start: usize,
    first: &str,
    path: &str,
) -> Result<(String, usize), OnyxError> {
    let mut expression = first.to_owned();
    let mut balance = 0i32;
    let mut quoted = false;
    let mut escaped = false;
    update_delimiter_balance(first, &mut balance, &mut quoted, &mut escaped);
    let mut next = start + 1;
    while balance > 0 {
        let line = lines
            .get(next)
            .ok_or_else(|| parse_error(path, &lines[start], "unterminated expression"))?;
        expression.push(' ');
        expression.push_str(line.text.trim());
        update_delimiter_balance(&line.text, &mut balance, &mut quoted, &mut escaped);
        next += 1;
    }
    if balance < 0 {
        return Err(parse_error(
            path,
            &lines[start],
            "unexpected closing delimiter",
        ));
    }
    Ok((expression, next))
}

fn update_delimiter_balance(
    source: &str,
    balance: &mut i32,
    quoted: &mut bool,
    escaped: &mut bool,
) {
    for ch in source.chars() {
        if *escaped {
            *escaped = false;
        } else if ch == '\\' && *quoted {
            *escaped = true;
        } else if ch == '"' {
            *quoted = !*quoted;
        } else if !*quoted {
            match ch {
                '(' | '[' => *balance += 1,
                ')' | ']' => *balance -= 1,
                _ => {}
            }
        }
    }
}

fn parse_header(source: &str) -> Option<(String, String)> {
    let header = source.strip_suffix(':')?.trim();
    let (kind, quoted) = header.split_once('"')?;
    let name = quoted.strip_suffix('"')?;
    let kind = kind.trim();
    if kind.is_empty() || name.is_empty() || name.contains('"') {
        return None;
    }
    Some((kind.to_owned(), name.to_owned()))
}

fn parse_error(path: &str, line: &SourceLine, message: &str) -> OnyxError {
    OnyxError::Parse {
        path: path.to_owned(),
        line: line.number,
        column: line.indent + 1,
        message: message.to_owned(),
    }
}

fn strip_comment(source: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in source.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' && quoted {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        } else if ch == '#' && !quoted {
            return &source[..index];
        }
    }
    source
}

struct ExpressionParser<'a> {
    source: &'a str,
    position: usize,
}

impl<'a> ExpressionParser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            position: 0,
        }
    }

    fn parse(mut self) -> Result<ConfigValue, String> {
        let value = self.value()?;
        self.whitespace();
        if self.position != self.source.len() {
            return Err(format!(
                "unexpected expression text '{}'",
                &self.source[self.position..]
            ));
        }
        Ok(value)
    }

    fn value(&mut self) -> Result<ConfigValue, String> {
        self.whitespace();
        match self.peek() {
            Some('"') => self.string().map(ConfigValue::String),
            Some('[') => self.array(),
            Some('(') => self.object(),
            Some(ch) if ch.is_ascii_digit() || ch == '-' => self.number(),
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => self.identifier_or_call(),
            Some(ch) => Err(format!("unexpected character '{ch}'")),
            None => Err("expected a value".into()),
        }
    }

    fn array(&mut self) -> Result<ConfigValue, String> {
        self.expect('[')?;
        let mut values = Vec::new();
        loop {
            self.whitespace();
            if self.take(']') {
                break;
            }
            values.push(self.value()?);
            self.whitespace();
            if !self.take(',') && self.peek() != Some(']') {
                return Err("expected ',' or ']' in array".into());
            }
        }
        Ok(ConfigValue::Array(values))
    }

    fn object(&mut self) -> Result<ConfigValue, String> {
        self.expect('(')?;
        self.whitespace();
        if self.take(')') {
            return Ok(ConfigValue::Object(BTreeMap::new()));
        }
        if !self.tuple_has_property() {
            let mut values = Vec::new();
            loop {
                values.push(self.value()?);
                self.whitespace();
                if self.take(')') {
                    break;
                }
                self.expect(',')?;
                self.whitespace();
                if self.take(')') {
                    break;
                }
            }
            return Ok(ConfigValue::Array(values));
        }
        let mut values = BTreeMap::new();
        loop {
            self.whitespace();
            if self.take(')') {
                break;
            }
            let key = self.identifier()?;
            self.whitespace();
            self.expect(':')?;
            let value = self.value()?;
            if values.insert(key.clone(), value).is_some() {
                return Err(format!("duplicate object property '{key}'"));
            }
            self.whitespace();
            if !self.take(',') && self.peek() != Some(')') {
                return Err("expected ',' or ')' in object".into());
            }
        }
        Ok(ConfigValue::Object(values))
    }

    fn tuple_has_property(&self) -> bool {
        let rest = self.source[self.position..].trim_start();
        let key_length = rest
            .char_indices()
            .take_while(|(_, ch)| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
            .last()
            .map(|(index, ch)| index + ch.len_utf8())
            .unwrap_or(0);
        key_length > 0 && rest[key_length..].trim_start().starts_with(':')
    }

    fn identifier_or_call(&mut self) -> Result<ConfigValue, String> {
        let identifier = self.identifier()?;
        self.whitespace();
        if self.take('(') {
            let mut arguments = Vec::new();
            loop {
                self.whitespace();
                if self.take(')') {
                    break;
                }
                let saved = self.position;
                let name = if self.identifier_start() {
                    let candidate = self.identifier()?;
                    self.whitespace();
                    if self.take(':') {
                        Some(candidate)
                    } else {
                        self.position = saved;
                        None
                    }
                } else {
                    None
                };
                arguments.push(ConfigArgument {
                    name,
                    value: self.value()?,
                });
                self.whitespace();
                if !self.take(',') && self.peek() != Some(')') {
                    return Err("expected ',' or ')' in call".into());
                }
            }
            Ok(ConfigValue::Call {
                function: identifier,
                arguments,
            })
        } else {
            Ok(match identifier.as_str() {
                "true" => ConfigValue::Bool(true),
                "false" => ConfigValue::Bool(false),
                _ => ConfigValue::String(identifier),
            })
        }
    }

    fn number(&mut self) -> Result<ConfigValue, String> {
        let start = self.position;
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-')
        {
            self.bump();
        }
        self.source[start..self.position]
            .parse::<f64>()
            .map(ConfigValue::Number)
            .map_err(|_| "invalid number".into())
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut result = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '"' => return Ok(result),
                '\\' => match self.bump() {
                    Some('"') => result.push('"'),
                    Some('\\') => result.push('\\'),
                    Some('n') => result.push('\n'),
                    Some('t') => result.push('\t'),
                    Some(other) => return Err(format!("unsupported escape '\\{other}'")),
                    None => return Err("unterminated escape sequence".into()),
                },
                other => result.push(other),
            }
        }
        Err("unterminated string".into())
    }

    fn identifier(&mut self) -> Result<String, String> {
        if !self.identifier_start() {
            return Err("expected an identifier".into());
        }
        let start = self.position;
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
        {
            self.bump();
        }
        Ok(self.source[start..self.position].to_owned())
    }

    fn identifier_start(&self) -> bool {
        self.peek()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        self.whitespace();
        if self.take(expected) {
            Ok(())
        } else {
            Err(format!("expected '{expected}'"))
        }
    }

    fn take(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn peek(&self) -> Option<char> {
        self.source[self.position..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.position += ch.len_utf8();
        Some(ch)
    }

    fn whitespace(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: &str = r#"
import onyx-shell
import onyx-widgets
import onyx-theme

desktop "main":
    theme: "classic-mono"
    appearance: (
        transparency: true,
        blur: true,
        animations: true,
        corner_radius: 14
    )
    bar "top":
        position: "top"
        height: 38
        spacing: 12
        widgets: (
            workspace.indicator(),
            system.clock(),
            system.network(),
            system.audio(),
            media.player()
        )
    dock "main":
        position: "bottom"
        alignment: "center"
        floating: true
    wallpaper: (
        source: resources.wallpaper("default"),
        fit: "cover"
    )
    shortcuts: (
        terminal: "SUPER + ENTER",
        launcher: "SUPER + SPACE"
    )
"#;

    #[test]
    fn parses_and_validates_desktop_declarations() {
        let document = parse_config(DESKTOP, "desktop.onyx").unwrap();
        validate_config(&document, "desktop.onyx").unwrap();
        assert_eq!(document.imports.len(), 3);
        assert_eq!(document.declarations[0].children.len(), 2);
        let widgets = &document.declarations[0].children[0].properties["widgets"];
        let ConfigValue::Array(widgets) = widgets else {
            panic!("bar widgets should parse as an array");
        };
        assert!(matches!(widgets[0], ConfigValue::Call { .. }));
    }

    #[test]
    fn example_file_formats_and_parses_without_losing_configuration() {
        let source = include_str!("../../../configs/desktop.onyx");
        let document = parse_config(source, "configs/desktop.onyx").unwrap();
        validate_config(&document, "configs/desktop.onyx").unwrap();
        let formatted = format_config(&document);
        let formatted_document = parse_config(&formatted, "formatted.onyx").unwrap();
        assert_eq!(
            compile_config(&document).unwrap(),
            compile_config(&formatted_document).unwrap()
        );
    }

    #[test]
    fn rejects_wrong_types_and_duplicate_properties() {
        let wrong_type = "desktop \"main\":\n    theme: true\n";
        let document = parse_config(wrong_type, "bad.onyx").unwrap();
        assert!(validate_config(&document, "bad.onyx").is_err());

        let duplicate = "desktop \"main\":\n    theme: \"a\"\n    theme: \"b\"\n";
        assert!(parse_config(duplicate, "bad.onyx").is_err());
    }

    #[test]
    fn rejects_invalid_bar_position() {
        let source = "desktop \"main\":\n    bar \"top\":\n        position: \"middle\"\n";
        let document = parse_config(source, "bad.onyx").unwrap();
        assert!(validate_config(&document, "bad.onyx").is_err());
    }

    #[test]
    fn compile_output_is_deterministic() {
        let document = parse_config(DESKTOP, "desktop.onyx").unwrap();
        assert_eq!(
            compile_config(&document).unwrap(),
            compile_config(&document).unwrap()
        );
    }
}

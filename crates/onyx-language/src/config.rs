use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::OnyxError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigDocument {
    pub imports: Vec<String>,
    pub variables: BTreeMap<String, ConfigValue>,
    pub profiles: Vec<ConfigBlock>,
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
    Reference(String),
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
    let mut variables = BTreeMap::new();
    let mut profiles = Vec::new();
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
        if let Some(variable) = line.text.strip_prefix("var ") {
            let (name, expression) = variable
                .split_once(':')
                .ok_or_else(|| parse_error(path, line, "expected `var name: value`"))?;
            let name = name.trim();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
            {
                return Err(parse_error(path, line, "invalid variable name"));
            }
            let (expression, next) = collect_expression(&lines, index, expression.trim(), path)?;
            let value = ExpressionParser::new(&expression)
                .parse()
                .map_err(|message| parse_error(path, line, &message))?;
            if variables.insert(name.to_owned(), value).is_some() {
                return Err(parse_error(
                    path,
                    line,
                    &format!("duplicate variable '{name}'"),
                ));
            }
            index = next;
            continue;
        }
        let (block, next) = parse_block(&lines, index, path)?;
        if block.kind == "profile" {
            profiles.push(block);
        } else {
            declarations.push(block);
        }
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
        variables,
        profiles,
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
    resolve_variables(document, path)?;
    let mut profile_names = std::collections::BTreeSet::new();
    for profile in &document.profiles {
        if !profile_names.insert(profile.name.as_str()) {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!("duplicate profile declaration '{}'", profile.name),
            });
        }
    }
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
        } else if declaration.kind == "core" {
            validate_core_properties(declaration, path)?;
        }
    }
    Ok(())
}

fn validate_core_properties(block: &ConfigBlock, path: &str) -> Result<(), OnyxError> {
    let schemas: &[(&str, fn(&ConfigValue) -> bool, &str)] = &[
        ("version", is_integer, "an integer"),
        ("log_level", is_string, "a string"),
        ("performance", is_object, "an object"),
        ("workspace", is_object, "an object"),
        ("communication", is_object, "an object"),
    ];
    validate_schema(block, path, schemas)?;
    if let Some(ConfigValue::Object(values)) = block.properties.get("performance") {
        validate_object_schema(
            values,
            path,
            block,
            "performance",
            &[
                ("profile", is_string, "a string"),
                ("max_concurrent_starts", is_integer, "an integer"),
            ],
        )?;
    }
    if let Some(ConfigValue::Object(values)) = block.properties.get("workspace") {
        validate_object_schema(
            values,
            path,
            block,
            "workspace",
            &[
                ("default_transition_ms", is_integer, "an integer"),
                ("maximum_transition_ms", is_integer, "an integer"),
            ],
        )?;
    }
    if let Some(ConfigValue::Object(values)) = block.properties.get("communication") {
        validate_object_schema(
            values,
            path,
            block,
            "communication",
            &[("transport", is_string, "a string")],
        )?;
    }
    if let Some(ConfigValue::String(level)) = block.properties.get("log_level")
        && !matches!(
            level.as_str(),
            "trace" | "debug" | "info" | "warn" | "error"
        )
    {
        return Err(OnyxError::Semantic {
            path: path.to_owned(),
            message: format!(
                "{}:{}: core.log_level must be trace, debug, info, warn, or error",
                path, block.line
            ),
        });
    }
    Ok(())
}

fn validate_schema(
    block: &ConfigBlock,
    path: &str,
    schema: &[(&str, fn(&ConfigValue) -> bool, &str)],
) -> Result<(), OnyxError> {
    validate_object_schema(&block.properties, path, block, "core", schema)
}

fn validate_object_schema(
    values: &BTreeMap<String, ConfigValue>,
    path: &str,
    block: &ConfigBlock,
    prefix: &str,
    schema: &[(&str, fn(&ConfigValue) -> bool, &str)],
) -> Result<(), OnyxError> {
    for (key, value) in values {
        let Some((_, accepts, expected)) = schema.iter().find(|(name, _, _)| name == key) else {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!(
                    "{}:{}: unsupported {} configuration property '{}'",
                    path, block.line, prefix, key
                ),
            });
        };
        if !accepts(value) {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!(
                    "{}:{}: '{}.{}' must be {expected}",
                    path, block.line, prefix, key
                ),
            });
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

pub fn export_lucid_keybind_json(
    document: &ConfigDocument,
    path: &str,
) -> Result<String, OnyxError> {
    let resolved = resolve_variables(document, path)?;
    let mut binds = Vec::new();
    for shortcut in resolved
        .declarations
        .iter()
        .filter(|block| block.kind == "shortcuts")
    {
        for (id, value) in &shortcut.properties {
            let ConfigValue::Object(action) = value else {
                continue;
            };
            let keys = match action.get("keys") {
                Some(ConfigValue::String(keys)) => keys.clone(),
                _ => String::new(),
            };
            let type_name = match action.get("type") {
                Some(ConfigValue::String(type_name)) => type_name.clone(),
                _ => "unsupported".into(),
            };
            let action_value = match action.get("action") {
                Some(ConfigValue::String(action)) => action.clone(),
                _ => String::new(),
            };
            let mut bind = serde_json::Map::new();
            bind.insert("id".into(), serde_json::Value::String(id.clone()));
            bind.insert("keys".into(), serde_json::Value::String(keys));
            bind.insert("type".into(), serde_json::Value::String(type_name.clone()));
            if type_name == "lua" {
                bind.insert("lua".into(), serde_json::Value::String(action_value));
            } else {
                bind.insert("cmd".into(), serde_json::Value::String(action_value));
            }
            binds.push(serde_json::Value::Object(bind));
        }
    }
    let mut root = serde_json::Map::new();
    root.insert("binds".into(), serde_json::Value::Array(binds));
    serde_json::to_string_pretty(&serde_json::Value::Object(root)).map_err(|error| {
        OnyxError::Semantic {
            path: path.to_owned(),
            message: format!("cannot export Lucid keybind JSON: {error}"),
        }
    })
}

pub fn resolve_variables(
    document: &ConfigDocument,
    path: &str,
) -> Result<ConfigDocument, OnyxError> {
    let mut resolved = document.clone();
    let mut cache = BTreeMap::<String, ConfigValue>::new();
    for name in document.variables.keys() {
        resolve_named_variable(
            document,
            name,
            &mut cache,
            &mut std::collections::BTreeSet::new(),
            path,
        )?;
    }

    resolved.variables = cache;

    fn resolve_block_values(
        block: &mut ConfigBlock,
        variables: &BTreeMap<String, ConfigValue>,
        path: &str,
    ) -> Result<(), OnyxError> {
        for value in block.properties.values_mut() {
            resolve_value(value, variables, path)?;
        }
        for child in &mut block.children {
            resolve_block_values(child, variables, path)?;
        }
        Ok(())
    }

    for block in &mut resolved.profiles {
        resolve_block_values(block, &resolved.variables, path)?;
    }
    for block in &mut resolved.declarations {
        resolve_block_values(block, &resolved.variables, path)?;
    }
    Ok(resolved)
}

pub fn apply_profile(
    document: &ConfigDocument,
    profile_name: &str,
    path: &str,
) -> Result<ConfigDocument, OnyxError> {
    let mut resolved = resolve_variables(document, path)?;
    let profile = resolved
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| OnyxError::Semantic {
            path: path.to_owned(),
            message: format!("unknown profile '{profile_name}'"),
        })?
        .clone();

    for declaration in &mut resolved.declarations {
        for (name, value) in &profile.properties {
            declaration.properties.insert(name.clone(), value.clone());
        }
        for profile_child in &profile.children {
            for declaration_child in &mut declaration.children {
                if declaration_child.kind == profile_child.kind
                    && (profile_child.name.is_empty()
                        || declaration_child.name == profile_child.name)
                {
                    for (name, value) in &profile_child.properties {
                        declaration_child
                            .properties
                            .insert(name.clone(), value.clone());
                    }
                }
            }
        }
    }
    Ok(resolved)
}

pub fn resolve_import_paths(
    document: &ConfigDocument,
    base_dir: &Path,
    path: &str,
) -> Result<Vec<(String, PathBuf)>, OnyxError> {
    let mut resolved = Vec::new();
    for import in &document.imports {
        if import.starts_with("onyx-") {
            continue;
        }
        let relative = import.replace('.', "/");
        let candidate = base_dir.join(format!("{relative}.onyx"));
        if !candidate.is_file() {
            return Err(OnyxError::Semantic {
                path: path.to_owned(),
                message: format!(
                    "import '{}' could not be resolved from {}",
                    import,
                    base_dir.display()
                ),
            });
        }
        resolved.push((import.clone(), candidate));
    }
    Ok(resolved)
}

fn resolve_named_variable(
    document: &ConfigDocument,
    name: &str,
    cache: &mut BTreeMap<String, ConfigValue>,
    resolving: &mut std::collections::BTreeSet<String>,
    path: &str,
) -> Result<ConfigValue, OnyxError> {
    if let Some(value) = cache.get(name) {
        return Ok(value.clone());
    }
    if !resolving.insert(name.to_owned()) {
        return Err(OnyxError::Semantic {
            path: path.to_owned(),
            message: format!("cyclic variable reference involving '${name}'"),
        });
    }
    let value = document
        .variables
        .get(name)
        .cloned()
        .ok_or_else(|| OnyxError::Semantic {
            path: path.to_owned(),
            message: format!("unknown variable '${name}'"),
        })?;
    let resolved = resolve_value_cloned(value, document, cache, resolving, path)?;
    resolving.remove(name);
    cache.insert(name.to_owned(), resolved.clone());
    Ok(resolved)
}

fn resolve_value_cloned(
    value: ConfigValue,
    document: &ConfigDocument,
    cache: &mut BTreeMap<String, ConfigValue>,
    resolving: &mut std::collections::BTreeSet<String>,
    path: &str,
) -> Result<ConfigValue, OnyxError> {
    match value {
        ConfigValue::Reference(name) => {
            resolve_named_variable(document, &name, cache, resolving, path)
        }
        ConfigValue::Array(values) => {
            let mut resolved = Vec::new();
            for value in values {
                resolved.push(resolve_value_cloned(
                    value, document, cache, resolving, path,
                )?);
            }
            Ok(ConfigValue::Array(resolved))
        }
        ConfigValue::Object(values) => {
            let mut resolved = BTreeMap::new();
            for (name, value) in values {
                resolved.insert(
                    name,
                    resolve_value_cloned(value, document, cache, resolving, path)?,
                );
            }
            Ok(ConfigValue::Object(resolved))
        }
        ConfigValue::Call {
            function,
            arguments,
        } => {
            let mut resolved = Vec::new();
            for argument in arguments {
                resolved.push(ConfigArgument {
                    name: argument.name,
                    value: resolve_value_cloned(argument.value, document, cache, resolving, path)?,
                });
            }
            Ok(ConfigValue::Call {
                function,
                arguments: resolved,
            })
        }
        value => Ok(value),
    }
}

fn resolve_value(
    value: &mut ConfigValue,
    variables: &BTreeMap<String, ConfigValue>,
    path: &str,
) -> Result<(), OnyxError> {
    match value {
        ConfigValue::Reference(name) => {
            *value = variables
                .get(name)
                .cloned()
                .ok_or_else(|| OnyxError::Semantic {
                    path: path.to_owned(),
                    message: format!("unknown variable '${name}'"),
                })?;
        }
        ConfigValue::Array(values) => {
            for value in values {
                resolve_value(value, variables, path)?;
            }
        }
        ConfigValue::Object(values) => {
            for value in values.values_mut() {
                resolve_value(value, variables, path)?;
            }
        }
        ConfigValue::Call { arguments, .. } => {
            for argument in arguments {
                resolve_value(&mut argument.value, variables, path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn format_config(document: &ConfigDocument) -> String {
    let mut output = String::new();
    for import in &document.imports {
        output.push_str(&format!("import {import}\n"));
    }
    if !document.imports.is_empty() {
        output.push('\n');
    }
    if !document.variables.is_empty() {
        for (name, value) in &document.variables {
            output.push_str(&format!("var {name}: {}\n", format_value(value)));
        }
        output.push('\n');
    }
    let mut blocks = document.profiles.iter().chain(document.declarations.iter());
    let mut block_count = 0;
    while let Some(declaration) = blocks.next() {
        block_count += 1;
        format_block(declaration, 0, &mut output);
        output.push('\n');
    }
    if block_count > 0 && output.ends_with("\n\n") {
        output.pop();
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
        ConfigValue::Reference(value) => format!("${value}"),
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
fn is_integer(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Number(number) if number.fract() == 0.0 && *number >= 0.0)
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
            if !matches!(kind.as_str(), "bar" | "dock" | "panel")
                && !(header.text.starts_with("profile ") && kind == "desktop")
            {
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
            Some('$') => self.reference(),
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

    fn reference(&mut self) -> Result<ConfigValue, String> {
        self.expect('$')?;
        let start = self.position;
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
        {
            self.bump();
        }
        if start == self.position {
            return Err("expected variable name after '$'".into());
        }
        Ok(ConfigValue::Reference(
            self.source[start..self.position].to_owned(),
        ))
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
    fn validates_core_schema_and_rejects_unknown_properties() {
        let valid = parse_config(
            "core \"main\":\n    log_level: \"debug\"\n    performance: (max_concurrent_starts: 4)\n",
            "core.onyx",
        )
        .unwrap();
        validate_config(&valid, "core.onyx").unwrap();

        for invalid in [
            "core \"main\":\n    log_level: 5\n",
            "core \"main\":\n    performance: (max_concurrent_starts: 2.5)\n",
            "core \"main\":\n    unknown: true\n",
            "core \"main\":\n    communication: (port: 8000)\n",
        ] {
            let document = parse_config(invalid, "core.onyx").unwrap();
            assert!(
                validate_config(&document, "core.onyx").is_err(),
                "{invalid}"
            );
        }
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

    #[test]
    fn restored_lucid_components_are_valid_onyx() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .join("components");
        let mut count = 0;
        for entry in walkdir::WalkDir::new(&root) {
            let entry = entry.unwrap();
            if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "onyx")
            {
                let document = parse_config_file(entry.path()).unwrap();
                validate_config(&document, &entry.path().display().to_string()).unwrap();
                count += 1;
            }
        }
        assert_eq!(
            count, 569,
            "all recovered Lucid QML components must be present"
        );
    }

    #[test]
    fn resolves_variables_and_reports_cycles() {
        let source = r#"var radius: 14
var accent: $radius

profile "compact":
    height: $radius

desktop "main":
    theme: "classic-mono"
    appearance: (corner_radius: $radius)
"#;
        let document = parse_config(source, "variables.onyx").unwrap();
        let resolved = resolve_variables(&document, "variables.onyx").unwrap();
        assert_eq!(resolved.variables["radius"], ConfigValue::Number(14.0));
        assert_eq!(resolved.variables["accent"], ConfigValue::Number(14.0));
        assert_eq!(
            resolved.declarations[0].properties["appearance"],
            ConfigValue::Object(BTreeMap::from([(
                "corner_radius".into(),
                ConfigValue::Number(14.0),
            )]))
        );

        let cyclic = "var one: $two\nvar two: $one\ndesktop \"main\":\n";
        let cyclic_document = parse_config(cyclic, "cyclic.onyx").unwrap();
        assert!(resolve_variables(&cyclic_document, "cyclic.onyx").is_err());
    }

    #[test]
    fn resolves_local_import_paths_and_skips_builtin_modules() {
        let temp = std::env::temp_dir().join(format!("onyx-import-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(temp.join("shared")).unwrap();
        std::fs::write(temp.join("shared/theme.onyx"), "desktop \"theme\":\n").unwrap();
        let document = parse_config(
            "import onyx-shell\nimport shared.theme\ndesktop \"main\":\n",
            "imports.onyx",
        )
        .unwrap();
        let resolved = resolve_import_paths(&document, &temp, "imports.onyx").unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].0, "shared.theme");
        assert_eq!(resolved[0].1, temp.join("shared/theme.onyx"));
        let _ = std::fs::remove_dir_all(temp);
    }

    #[test]
    fn applies_named_profile_values_over_desktop_defaults() {
        let source = r#"var compact_height: 32

profile "compact":
    bar "top":
        height: $compact_height

desktop "main":
    bar "top":
        position: "top"
        height: 38
"#;
        let document = parse_config(source, "profile.onyx").unwrap();
        let applied = apply_profile(&document, "compact", "profile.onyx").unwrap();
        let desktop = &applied.declarations[0];
        let bar = &desktop.children[0];
        assert_eq!(bar.properties["height"], ConfigValue::Number(32.0));
    }

    #[test]
    fn exports_lucid_keybind_json() {
        let source = r#"shortcuts "lucid":
    launcher: (
        keys: "SUPER + Super_L",
        type: "exec",
        action: "qs ipc call launcher toggle"
    )
"#;
        let document = parse_config(source, "keybinds.onyx").unwrap();
        let exported = export_lucid_keybind_json(&document, "keybinds.onyx").unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
        assert_eq!(parsed["binds"][0]["keys"].as_str(), Some("SUPER + Super_L"));
        assert_eq!(
            parsed["binds"][0]["cmd"].as_str(),
            Some("qs ipc call launcher toggle")
        );
    }
}

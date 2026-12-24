use std::ops::Range;

use anyhow::{Context, Result};
use rnix::ast::{self, Expr};
use serde_json::{Map, Value};

use super::{entries, parse, path, root, value};

type Entry = (Vec<String>, ast::AttrpathValue);
type Edit = (Range<usize>, String);

pub fn render(config: &Value) -> String {
    format!("{}\n", expr(config, "", ""))
}

pub fn update(text: &str, new: &Value) -> Result<String> {
    let set = root(text)?;
    let new = new.as_object().context("config isn't an attribute set")?;
    let mut edits = Vec::new();
    sync(text, &set, keyed(&set)?, new, &[], "", &mut edits)?;

    let mut out = text.to_owned();
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    for (range, replacement) in edits.into_iter().rev() {
        out.replace_range(range, &replacement);
    }
    parse(&out).context("the edited config is invalid")?;
    Ok(out)
}

fn keyed(set: &ast::AttrSet) -> Result<Vec<Entry>> {
    entries(set)?
        .into_iter()
        .map(|e| Ok((path(&e)?, e)))
        .collect()
}

fn range(node: &impl rnix::ast::AstNode) -> Range<usize> {
    let range = node.syntax().text_range();
    range.start().into()..range.end().into()
}

fn indent_at(text: &str, pos: usize) -> String {
    let line = &text[text[..pos].rfind('\n').map_or(0, |i| i + 1)..];
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

fn sync(
    text: &str,
    set: &ast::AttrSet,
    entries: Vec<Entry>,
    new: &Map<String, Value>,
    dotted: &[String],
    parent: &str,
    edits: &mut Vec<Edit>,
) -> Result<()> {
    let mut groups: Vec<(String, Vec<Entry>)> = Vec::new();
    for (mut path, entry) in entries {
        let first = path.remove(0);
        match groups.iter_mut().find(|(key, _)| *key == first) {
            Some((_, group)) => group.push((path, entry)),
            None => groups.push((first, vec![(path, entry)])),
        }
    }

    let mut added: Vec<(&String, &Value)> = new
        .iter()
        .filter(|(key, _)| !groups.iter().any(|(k, _)| k == *key))
        .collect();

    for (key, group) in groups {
        let Some(new_value) = new.get(&key) else {
            if let [(rest, entry)] = group.as_slice()
                && rest.is_empty()
                && let Some(old) = entry.value()
            {
                let old = value(&old)?;
                if let Some(i) = added.iter().position(|(_, v)| **v == old) {
                    let (name, _) = added.remove(i);
                    let attr = entry
                        .attrpath()
                        .and_then(|p| p.attrs().last())
                        .context("missing attribute name")?;
                    edits.push((range(&attr), attr_name(name, parent)));
                    continue;
                }
            }
            for (_, entry) in &group {
                let entry = range(entry);
                let start = text[..entry.start].trim_end().len();
                edits.push((start..entry.end, String::new()));
            }
            continue;
        };

        match group.as_slice() {
            [(rest, entry)] if rest.is_empty() => {
                let old = entry.value().context("missing value")?;
                match (&old, new_value) {
                    (Expr::AttrSet(child), Value::Object(new)) => {
                        sync(text, child, keyed(child)?, new, &[], &key, edits)?;
                    }
                    _ if value(&old)? != *new_value => {
                        let range = range(&old);
                        let indent = indent_at(text, range.start);
                        edits.push((range, expr(new_value, &indent, &key)));
                    }
                    _ => {}
                }
            }
            _ => {
                let new = new_value.as_object().context("expected an attribute set")?;
                let dotted = [dotted, std::slice::from_ref(&key)].concat();
                sync(text, set, group, new, &dotted, &key, edits)?;
            }
        }
    }

    if added.is_empty() {
        return Ok(());
    }
    let set = range(set);
    let outer = indent_at(text, set.start);
    let indent = format!("{outer}  ");
    let close = set.end - 1;
    let at = text[..close].trim_end().len();
    let spaced = parent == "shortcuts" || parent == "prefixes";
    let mut insertion = String::new();
    for (key, value) in added {
        let prefix: String = dotted.iter().map(|k| format!("{}.", ident(k))).collect();
        if spaced || (parent.is_empty() && value.is_object()) {
            insertion.push('\n');
        }
        insertion.push_str(&format!(
            "\n{indent}{prefix}{}",
            binding(key, value, &indent, parent)
        ));
    }
    if text[..at].ends_with('{') && insertion.starts_with("\n\n") {
        insertion.remove(0);
    }
    if !text[at..close].contains('\n') {
        insertion.push('\n');
        insertion.push_str(&outer);
    }
    edits.push((at..at, insertion));
    Ok(())
}

fn string(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
        .replace("${", "\\${");
    format!("\"{escaped}\"")
}

fn ident(key: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "assert", "else", "if", "in", "inherit", "let", "or", "rec", "then", "with",
    ];
    let mut chars = key.chars();
    let bare = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || "_'-".contains(c))
        && !KEYWORDS.contains(&key);
    if bare { key.to_owned() } else { string(key) }
}

fn attr_name(key: &str, parent: &str) -> String {
    if parent == "shortcuts" {
        string(key)
    } else {
        ident(key)
    }
}

fn binding(key: &str, value: &Value, indent: &str, parent: &str) -> String {
    let name = attr_name(key, parent);
    if let Value::Object(map) = value
        && (key == "env" || key == "options")
        && map.len() == 1
        && let Some((inner, value)) = map.iter().next()
    {
        return format!("{name}.{}", binding(inner, value, indent, key));
    }
    format!("{name} = {};", expr(value, indent, key))
}

fn expr(value: &Value, indent: &str, key: &str) -> String {
    match value {
        Value::String(s) => string(s),
        Value::Array(items) => {
            let items: String = items
                .iter()
                .map(|v| format!(" {}", expr(v, indent, "")))
                .collect();
            format!("[{items} ]")
        }
        Value::Object(map) if map.is_empty() => "{ }".to_owned(),
        Value::Object(map) => {
            let inner = format!("{indent}  ");
            let separator = if key == "shortcuts" || key == "prefixes" {
                "\n\n"
            } else {
                "\n"
            };
            let body: Vec<String> = map
                .iter()
                .enumerate()
                .map(|(i, (k, v))| {
                    let gap = if i > 0 && indent.is_empty() && v.is_object() {
                        "\n"
                    } else {
                        ""
                    };
                    format!("{gap}{inner}{}", binding(k, v, &inner, key))
                })
                .collect();
            format!("{{\n{}\n{indent}}}", body.join(separator))
        }
        other => other.to_string(),
    }
}

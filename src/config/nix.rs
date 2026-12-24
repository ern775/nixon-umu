mod write;

use anyhow::{Context, Result, bail};
use rnix::ast::{self, Expr, HasEntry, InterpolPart};
use rowan::ast::AstNode;
use serde_json::{Map, Value};

pub use write::{render, update};

fn root(text: &str) -> Result<ast::AttrSet> {
    match ast::Root::parse(text).ok()?.expr() {
        Some(Expr::AttrSet(set)) if set.rec_token().is_none() => Ok(set),
        _ => bail!("the config must be an attribute set: {{ ... }}"),
    }
}

pub fn parse(text: &str) -> Result<Value> {
    set_value(&root(text)?).map(Value::Object)
}

fn literal(string: &ast::Str) -> Result<String> {
    string
        .normalized_parts()
        .into_iter()
        .map(|part| match part {
            InterpolPart::Literal(text) => Ok(text),
            InterpolPart::Interpolation(_) => bail!("string interpolation isn't supported"),
        })
        .collect()
}

fn key(attr: ast::Attr) -> Result<String> {
    match attr {
        ast::Attr::Ident(ident) => Ok(ident.syntax().text().to_string()),
        ast::Attr::Str(string) => literal(&string),
        ast::Attr::Dynamic(_) => bail!("dynamic attribute names aren't supported"),
    }
}

fn path(entry: &ast::AttrpathValue) -> Result<Vec<String>> {
    entry
        .attrpath()
        .context("missing attribute name")?
        .attrs()
        .map(key)
        .collect()
}

fn entries(set: &ast::AttrSet) -> Result<Vec<ast::AttrpathValue>> {
    if set.inherits().next().is_some() {
        bail!("inherit isn't supported");
    }
    Ok(set.attrpath_values().collect())
}

fn set_value(set: &ast::AttrSet) -> Result<Map<String, Value>> {
    let mut map = Map::new();
    for entry in entries(set)? {
        let value = value(&entry.value().context("missing value")?)?;
        insert(&mut map, &path(&entry)?, value)?;
    }
    Ok(map)
}

fn insert(map: &mut Map<String, Value>, path: &[String], value: Value) -> Result<()> {
    let (first, rest) = path.split_first().context("missing attribute name")?;
    if !rest.is_empty() {
        let child = map
            .entry(first.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(child) = child else {
            bail!("{first:?} is defined twice");
        };
        return insert(child, rest, value);
    }
    match (map.get_mut(first), value) {
        (None, value) => {
            map.insert(first.clone(), value);
        }
        (Some(Value::Object(old)), Value::Object(new)) => {
            for (k, v) in new {
                insert(old, &[k], v)?;
            }
        }
        _ => bail!("{first:?} is defined twice"),
    }
    Ok(())
}

fn value(expr: &Expr) -> Result<Value> {
    Ok(match expr {
        Expr::Str(string) => Value::String(literal(string)?),
        Expr::Ident(ident) => match ident.syntax().text().to_string().as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            other => bail!("variables aren't supported: {other}"),
        },
        Expr::List(list) => Value::Array(list.items().map(|e| value(&e)).collect::<Result<_>>()?),
        Expr::AttrSet(set) if set.rec_token().is_none() => Value::Object(set_value(set)?),
        other => bail!(
            "only strings, booleans, lists and attribute sets are supported, got {}",
            other.syntax().text()
        ),
    })
}

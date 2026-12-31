use anyhow::{Context, Result, ensure};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::fmt;
use toml_edit::{Array, DocumentMut, Item, Table, value};

pub const BLOCK: &str = "\n<!-- skillpilot:start -->\n## SkillPilot\nConsider SkillPilot recommendations when they fit the task. Read relevant skill instructions through normal tools. Continue normally when advice is unavailable.\n<!-- skillpilot:end -->\n";

pub fn config(text: &str, binary: &str, operation: Operation) -> Result<String> {
    let mut doc = text
        .parse::<DocumentMut>()
        .map_err(|_| anyhow::anyhow!("invalid config.toml"))?;
    if !doc.contains_key("mcp_servers") {
        ensure!(operation == Operation::Add, "missing mcp_servers");
        doc["mcp_servers"] = Item::Table(Table::new());
    }
    let servers = doc["mcp_servers"]
        .as_table_mut()
        .context("mcp_servers must be a table")?;
    let expected = server_table(binary);
    match operation {
        Operation::Add => {
            ensure!(
                !servers.contains_key("skillpilot"),
                "mcp_servers.skillpilot already exists"
            );
            servers.insert("skillpilot", Item::Table(expected));
        }
        Operation::Remove | Operation::Replace => {
            let current = servers
                .get("skillpilot")
                .and_then(Item::as_table)
                .context("missing or changed SkillPilot MCP entry")?;
            let command_matches = current.get("command").and_then(Item::as_str) == Some(binary);
            let args_match = current
                .get("args")
                .and_then(Item::as_array)
                .is_some_and(|a| a.len() == 1 && a.get(0).and_then(|v| v.as_str()) == Some("mcp"));
            ensure!(
                current.len() == 2 && command_matches && args_match,
                "SkillPilot MCP entry was edited"
            );
            servers.remove("skillpilot");
        }
    }
    Ok(doc.to_string())
}

fn server_table(binary: &str) -> Table {
    let mut table = Table::new();
    table.insert("command", value(binary));
    let mut args = Array::new();
    args.push("mcp");
    table.insert("args", Item::Value(args.into()));
    table
}

#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Add,
    Remove,
    Replace,
}

pub fn hook_group(binary: &str) -> Value {
    // Codex executes command hooks through a shell on macOS and Linux.
    let quoted = format!("'{}'", binary.replace('\'', "'\\''"));
    json!({"hooks":[{"type":"command","command":format!("{quoted} hook user-prompt-submit"),"timeout":2}]})
}

pub fn hooks(
    text: Option<&str>,
    old: &str,
    new: Option<&str>,
    operation: Operation,
) -> Result<String> {
    let mut doc: Value = match text {
        Some(text) => {
            serde_json::from_str::<UniqueValue>(text)
                .context("invalid or duplicate keys in hooks.json")?
                .0
        }
        None => json!({}),
    };
    let root = doc
        .as_object_mut()
        .context("hooks.json must be an object")?;
    let hook_map = root
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("hooks must be an object")?;
    let groups = hook_map
        .entry("UserPromptSubmit")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("UserPromptSubmit must be an array")?;
    let expected = hook_group(old);
    match operation {
        Operation::Add => {
            ensure!(
                !groups.iter().any(|group| group
                    .to_string()
                    .to_ascii_lowercase()
                    .contains("skillpilot")),
                "a SkillPilot hook may already exist"
            );
            groups.push(expected);
        }
        Operation::Remove | Operation::Replace => {
            let positions: Vec<_> = groups
                .iter()
                .enumerate()
                .filter(|(_, group)| **group == expected)
                .map(|(i, _)| i)
                .collect();
            ensure!(
                positions.len() == 1,
                "SkillPilot hook is missing, changed or duplicated"
            );
            if operation == Operation::Replace {
                groups[positions[0]] = hook_group(new.context("missing new binary")?);
            } else {
                groups.remove(positions[0]);
            }
        }
    }
    if groups.is_empty() {
        hook_map.remove("UserPromptSubmit");
    }
    if hook_map.is_empty() {
        root.remove("hooks");
    }
    Ok(serde_json::to_string_pretty(&doc)? + "\n")
}

pub fn replace_server(text: &str, old: &str, new: &str) -> Result<String> {
    let removed = config(text, old, Operation::Remove)?;
    config(&removed, new, Operation::Add)
}

pub fn agents(text: &str, add: bool) -> Result<String> {
    if add {
        ensure!(
            !text.contains("<!-- skillpilot:"),
            "SkillPilot instruction markers already exist"
        );
        Ok(text.to_owned() + BLOCK)
    } else {
        ensure!(
            text.matches(BLOCK).count() == 1,
            "SkillPilot instruction block is missing or edited"
        );
        Ok(text.replacen(BLOCK, "", 1))
    }
}

// JSON permits parsers to accept duplicate keys differently. Refuse them before
// rewriting a configuration file so no unrelated entry can disappear.
struct UniqueValue(Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = UniqueValue;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value with unique object keys")
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(UniqueValue(json!(v)))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(UniqueValue(json!(v)))
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(UniqueValue(json!(v)))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(UniqueValue(json!(v)))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(UniqueValue(json!(v)))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element::<UniqueValue>()? {
            values.push(value.0);
        }
        Ok(UniqueValue(Value::Array(values)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = serde_json::Map::new();
        while let Some((key, value)) = map.next_entry::<String, UniqueValue>()? {
            if values.insert(key, value.0).is_some() {
                return Err(de::Error::custom("duplicate JSON key"));
            }
        }
        Ok(UniqueValue(Value::Object(values)))
    }
}

use inventory_core::record::{FieldId, Key, Time, Value, ValueRef};
use inventory_read::model::StoredResource;
use std::collections::BTreeSet;
use std::fmt::Write as _;

const MAX_VISIBLE_NODES: usize = 30_000;
// Keep every displayed path lossless, but do not retain an enormous ancestor
// prefix once it would make descendant materialization unbounded.
const MAX_TREE_PATH_BYTES: usize = 64 * 1024;
const MAX_TREE_PATH_MATERIALIZED_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_DETAIL_TEXT_BYTES: usize = 96 * 1024;
pub const MAX_RECORD_DETAIL_BYTES: usize = 256 * 1024;
const MAX_JSON_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_COMPARISON_FIELDS: usize = 10_000;
const MAX_COMPARISON_PATH_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct InvestigationRecord {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
    pub name: Option<String>,
    pub content_hash: String,
    pub record_bytes: usize,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
    pub value: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleNode {
    pub path: String,
    pub label: String,
    pub kind: &'static str,
    pub preview: String,
    pub depth: usize,
    pub expandable: bool,
    pub expanded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDiff {
    pub path: String,
    pub kind: DiffKind,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonResult {
    pub differences: Vec<FieldDiff>,
    pub complete: bool,
}

pub fn compare_values(before: &Value, after: &Value) -> ComparisonResult {
    let mut before_fields = Vec::new();
    let mut after_fields = Vec::new();
    let mut before_path_bytes = 0;
    let mut after_path_bytes = 0;
    let mut complete = collect_paths(before, "$", &mut before_fields, &mut before_path_bytes)
        & collect_paths(after, "$", &mut after_fields, &mut after_path_bytes);
    if !complete {
        return ComparisonResult {
            differences: Vec::new(),
            complete: false,
        };
    }
    let before_fields = before_fields
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let after_fields = after_fields
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let paths = before_fields
        .keys()
        .chain(after_fields.keys())
        .collect::<BTreeSet<_>>();
    let mut diffs = Vec::new();
    let mut examined = 0;
    for path in paths {
        if examined >= MAX_COMPARISON_FIELDS {
            complete = false;
            break;
        }
        examined = examined.saturating_add(1);
        let left = before_fields.get(path);
        let right = after_fields.get(path);
        let kind = match (left, right) {
            (Some(left), Some(right))
                if left != right
                    && !matches!(
                        (left, right),
                        (Value::Map(_), Value::Map(_)) | (Value::List(_), Value::List(_))
                    ) =>
            {
                Some(DiffKind::Changed)
            }
            (Some(_), None) => Some(DiffKind::Removed),
            (None, Some(_)) => Some(DiffKind::Added),
            _ => None,
        };
        if let Some(kind) = kind {
            diffs.push(FieldDiff {
                path: (*path).clone(),
                kind,
                before: left.map_or_else(|| "—".to_owned(), |value| describe_value(value).1),
                after: right.map_or_else(|| "—".to_owned(), |value| describe_value(value).1),
            });
        }
    }
    if !complete {
        diffs.clear();
    }
    ComparisonResult {
        differences: diffs,
        complete,
    }
}

fn collect_paths<'a>(
    value: &'a Value,
    path: &str,
    output: &mut Vec<(String, &'a Value)>,
    path_bytes: &mut usize,
) -> bool {
    if output.len() >= MAX_COMPARISON_FIELDS {
        return false;
    }
    *path_bytes = path_bytes.saturating_add(path.len());
    if *path_bytes > MAX_COMPARISON_PATH_BYTES {
        return false;
    }
    output.push((path.to_owned(), value));
    match value {
        Value::Map(entries) => {
            for (key, value) in entries {
                if output.len() >= MAX_COMPARISON_FIELDS {
                    return false;
                }
                let segment = match key {
                    Key::Field(field) => format!("f:{}", field.value()),
                    Key::Name(name) => format!("n:{}", escape_path(name)),
                };
                if !collect_paths(value, &format!("{path}/{segment}"), output, path_bytes) {
                    return false;
                }
            }
        }
        Value::List(items) => {
            for (index, value) in items.iter().enumerate() {
                if output.len() >= MAX_COMPARISON_FIELDS {
                    return false;
                }
                if !collect_paths(value, &format!("{path}/i:{index}"), output, path_bytes) {
                    return false;
                }
            }
        }
        _ => {}
    }
    true
}

impl InvestigationRecord {
    pub fn from_stored(stored: StoredResource) -> Result<Self, String> {
        let record_bytes = stored.record.as_bytes().len();
        let value = if record_bytes <= MAX_RECORD_DETAIL_BYTES {
            Some(
                ValueRef::Map(stored.record.root())
                    .to_value()
                    .map_err(|error| format!("Record decode failed · {error}"))?,
            )
        } else {
            None
        };
        let content_hash = stored.content_hash.as_bytes().iter().fold(
            String::with_capacity(64),
            |mut text, byte| {
                write!(&mut text, "{byte:02x}").unwrap_or_default();
                text
            },
        );
        Ok(Self {
            account: stored.key.account.as_str().to_owned(),
            region: stored.key.region.as_str().to_owned(),
            kind: stored.key.kind.as_str().to_owned(),
            id: stored.key.id.as_str().to_owned(),
            name: stored.name,
            content_hash,
            record_bytes,
            first_seen_ms: stored.first_seen_ms,
            last_changed_ms: stored.last_changed_ms,
            value,
        })
    }

    pub fn visible_nodes(&self, search: &str, expanded: &BTreeSet<String>) -> Vec<VisibleNode> {
        let Some(value) = self.value.as_ref() else {
            return Vec::new();
        };
        let mut output = FlattenOutput::default();
        flatten(
            value,
            "Record",
            "$".to_owned(),
            0,
            search.trim().to_lowercase().as_str(),
            expanded,
            &mut output,
        );
        let FlattenOutput {
            mut rows,
            path_truncated,
            ..
        } = output;
        if rows.len() >= MAX_VISIBLE_NODES {
            rows.truncate(MAX_VISIBLE_NODES.saturating_sub(1));
            rows.push(VisibleNode {
                path: String::new(),
                label: "Tree display limited".to_owned(),
                kind: "limit",
                preview: format!("Showing the first {MAX_VISIBLE_NODES} visible fields"),
                depth: 0,
                expandable: false,
                expanded: false,
            });
        } else if path_truncated {
            rows.push(VisibleNode {
                path: String::new(),
                label: "Some paths omitted".to_owned(),
                kind: "limit",
                preview: "A path exceeded the safe display bound".to_owned(),
                depth: 0,
                expandable: false,
                expanded: false,
            });
        }
        rows
    }

    pub fn value_at(&self, path: &str) -> Option<&Value> {
        let root = self.value.as_ref()?;
        if path == "$" || path.is_empty() {
            return Some(root);
        }
        let mut current = root;
        for segment in path.strip_prefix("$/")?.split('/') {
            current = match segment.as_bytes().first().copied()? {
                b'f' => {
                    let id = segment.get(2..)?.parse::<u32>().ok()?;
                    let Value::Map(entries) = current else {
                        return None;
                    };
                    entries.get(&Key::Field(FieldId::new(id).ok()?))?
                }
                b'n' => {
                    let Value::Map(entries) = current else {
                        return None;
                    };
                    entries.get(&Key::Name(unescape_path(segment.get(2..)?)))?
                }
                b'i' => {
                    let index = segment.get(2..)?.parse::<usize>().ok()?;
                    let Value::List(values) = current else {
                        return None;
                    };
                    values.get(index)?
                }
                _ => return None,
            };
        }
        Some(current)
    }

    pub fn pretty_record(&self) -> Option<String> {
        json_value(self.value.as_ref()?)
    }

    pub fn pretty_value(&self, path: &str) -> Option<String> {
        json_value(self.value_at(path)?)
    }
}

#[derive(Default)]
struct FlattenOutput {
    rows: Vec<VisibleNode>,
    path_bytes: usize,
    path_truncated: bool,
}

fn flatten(
    value: &Value,
    label: &str,
    path: String,
    depth: usize,
    search: &str,
    expanded: &BTreeSet<String>,
    output: &mut FlattenOutput,
) -> bool {
    if output.rows.len() >= MAX_VISIBLE_NODES {
        return false;
    }
    if path.len() > MAX_TREE_PATH_BYTES
        || output.path_bytes > MAX_TREE_PATH_MATERIALIZED_BYTES.saturating_sub(path.len())
    {
        output.path_truncated = true;
        return false;
    }
    output.path_bytes = output.path_bytes.saturating_add(path.len());
    let (kind, preview, child_count) = describe_value(value);
    let expandable = child_count > 0;
    let search_here = search.is_empty()
        || label.to_lowercase().contains(search)
        || path.to_lowercase().contains(search)
        || preview.to_lowercase().contains(search)
        || kind.to_lowercase().contains(search);
    let row_index = output.rows.len();
    output.rows.push(VisibleNode {
        path: path.clone(),
        label: label.to_owned(),
        kind,
        preview,
        depth,
        expandable,
        expanded: expanded.contains(&path) || !search.is_empty(),
    });

    let mut descendant_matches = false;
    if expandable && (expanded.contains(&path) || !search.is_empty()) {
        let mut visit_child = |key: String, child_value: &Value, child_path: String| {
            let before = output.rows.len();
            if flatten(
                child_value,
                &key,
                child_path,
                depth.saturating_add(1),
                search,
                expanded,
                output,
            ) {
                descendant_matches = true;
            } else if !search.is_empty() {
                output.rows.drain(before..);
            }
        };
        match value {
            Value::Map(entries) => {
                for (key, child_value) in entries {
                    let (label, segment) = match key {
                        Key::Field(id) => {
                            (format!("Field {}", id.value()), format!("f:{}", id.value()))
                        }
                        Key::Name(name) => (name.clone(), format!("n:{}", escape_path(name))),
                    };
                    visit_child(label, child_value, format!("{path}/{segment}"));
                }
            }
            Value::List(values) => {
                for (index, child_value) in values.iter().enumerate() {
                    visit_child(
                        format!("[{index}]"),
                        child_value,
                        format!("{path}/i:{index}"),
                    );
                }
            }
            _ => {}
        }
    }
    if !search.is_empty() && !search_here && !descendant_matches {
        output.rows.remove(row_index);
        return false;
    }
    search_here || descendant_matches
}

pub fn describe_value(value: &Value) -> (&'static str, String, usize) {
    match value {
        Value::Null => ("null", "null".to_owned(), 0),
        Value::Bool(value) => ("boolean", value.to_string(), 0),
        Value::Int(value) => ("integer", value.to_string(), 0),
        Value::Float(value) => ("number", value.to_f64().to_string(), 0),
        Value::Text(value) => ("text", preview_text(value), 0),
        Value::Bytes(value) => {
            let hex = value.iter().take(12).fold(String::new(), |mut text, byte| {
                write!(&mut text, "{byte:02x}").unwrap_or_default();
                text
            });
            let suffix = if value.len() > 12 { "…" } else { "" };
            (
                "bytes",
                format!("{} bytes · 0x{hex}{suffix}", value.len()),
                0,
            )
        }
        Value::Time(value) => ("timestamp", format_time(*value), 0),
        Value::List(values) => ("array", format!("{} items", values.len()), values.len()),
        Value::Map(values) => ("object", format!("{} fields", values.len()), values.len()),
    }
}

fn preview_text(text: &str) -> String {
    const PREVIEW_CHARS: usize = 96;
    let preview: String = text.chars().take(PREVIEW_CHARS).collect();
    let suffix = if text.chars().count() > PREVIEW_CHARS {
        "…"
    } else {
        ""
    };
    format!("\"{}{suffix}\"", preview.escape_debug())
}

fn format_time(value: Time) -> String {
    let nanos = i128::from(value.seconds())
        .saturating_mul(1_000_000_000)
        .saturating_add(i128::from(value.nanoseconds()));
    time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|value| {
            value
                .format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| format!("{}s + {}ns", value.seconds(), value.nanoseconds()))
}

fn escape_path(text: &str) -> String {
    text.replace('~', "~0").replace('/', "~1")
}

fn unescape_path(text: &str) -> String {
    text.replace("~1", "/").replace("~0", "~")
}

fn json_value(value: &Value) -> Option<String> {
    let mut output = String::new();
    write_json(value, 0, &mut output);
    (output.len() <= MAX_JSON_OUTPUT_BYTES).then_some(output)
}

fn write_json(value: &Value, depth: usize, output: &mut String) {
    let indent = |out: &mut String, level: usize| out.push_str(&"  ".repeat(level));
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Int(value) => {
            write!(output, "{value}").unwrap_or_default();
        }
        Value::Float(value) => {
            let number = value.to_f64();
            if number.is_finite() {
                write!(output, "{number}").unwrap_or_default();
            } else {
                write_string(&number.to_string(), output);
            }
        }
        Value::Text(value) => write_string(value, output),
        Value::Bytes(bytes) => {
            output.push_str("{\"$bytes\": ");
            let encoded = bytes.iter().fold(
                String::with_capacity(bytes.len().saturating_mul(2)),
                |mut out, byte| {
                    write!(&mut out, "{byte:02x}").unwrap_or_default();
                    out
                },
            );
            write_string(&encoded, output);
            output.push('}');
        }
        Value::Time(value) => {
            output.push_str("{\"$time\": ");
            write_string(&format_time(*value), output);
            output.push('}');
        }
        Value::List(values) => {
            if values.is_empty() {
                output.push_str("[]");
                return;
            }
            output.push_str("[\n");
            for (index, item) in values.iter().enumerate() {
                indent(output, depth.saturating_add(1));
                write_json(item, depth.saturating_add(1), output);
                if index < values.len().saturating_sub(1) {
                    output.push(',');
                }
                output.push('\n');
            }
            indent(output, depth);
            output.push(']');
        }
        Value::Map(values) => {
            if values.is_empty() {
                output.push_str("{}");
                return;
            }
            output.push_str("{\n");
            for (index, (key, item)) in values.iter().enumerate() {
                indent(output, depth.saturating_add(1));
                let label = match key {
                    Key::Field(id) => format!("Field {}", id.value()),
                    Key::Name(name) => name.clone(),
                };
                write_string(&label, output);
                output.push_str(": ");
                write_json(item, depth.saturating_add(1), output);
                if index < values.len().saturating_sub(1) {
                    output.push(',');
                }
                output.push('\n');
            }
            indent(output, depth);
            output.push('}');
        }
    }
}

fn write_string(value: &str, output: &mut String) {
    output.push('"');
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            ch if ch.is_control() => {
                write!(output, "\\u{:04x}", u32::from(ch)).unwrap_or_default();
            }
            ch => output.push(ch),
        }
    }
    output.push('"');
}

#[cfg(test)]
mod comparison_tests {
    use super::{DiffKind, Value, compare_values};
    use inventory_core::record::Key;
    use std::collections::BTreeMap;

    #[test]
    fn comparison_distinguishes_changed_added_removed_and_null() {
        let before = Value::Map(BTreeMap::from([
            (Key::Name("count".to_owned()), Value::Int(3)),
            (Key::Name("gone".to_owned()), Value::Bool(true)),
            (Key::Name("nullable".to_owned()), Value::Null),
        ]));
        let after = Value::Map(BTreeMap::from([
            (Key::Name("count".to_owned()), Value::Int(5)),
            (Key::Name("nullable".to_owned()), Value::Null),
            (Key::Name("new-null".to_owned()), Value::Null),
        ]));
        let result = compare_values(&before, &after);
        assert!(result.complete);
        assert_eq!(result.differences.len(), 3);
        assert_eq!(result.differences[0].kind, DiffKind::Changed);
        let added = result
            .differences
            .iter()
            .find(|diff| diff.path.ends_with("new-null"));
        assert_eq!(added.map(|diff| diff.kind), Some(DiffKind::Added));
        assert_eq!(added.map(|diff| diff.after.as_str()), Some("null"));
        let removed = result
            .differences
            .iter()
            .find(|diff| diff.path.ends_with("gone"));
        assert_eq!(removed.map(|diff| diff.kind), Some(DiffKind::Removed));
        assert_eq!(removed.map(|diff| diff.before.as_str()), Some("true"));
    }
}

#[cfg(test)]
mod tree_tests {
    use super::{InvestigationRecord, MAX_TREE_PATH_BYTES};
    use inventory_core::record::{Key, Value};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn oversized_ancestor_path_does_not_materialize_thousands_of_descendants() {
        let huge_name = "n".repeat(200 * 1024);
        let value = Value::Map(BTreeMap::from([(
            Key::Name(huge_name),
            Value::List(vec![Value::Null; 30_000]),
        )]));
        let record = InvestigationRecord {
            account: "account".into(),
            region: "region".into(),
            kind: "kind".into(),
            id: "id".into(),
            name: None,
            content_hash: String::new(),
            record_bytes: 0,
            first_seen_ms: 0,
            last_changed_ms: 0,
            value: Some(value),
        };
        let rows = record.visible_nodes("", &BTreeSet::from(["$".into()]));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].kind, "limit");
        assert_eq!(rows[1].path, "");
        assert!(rows.iter().all(|row| row.path.len() <= MAX_TREE_PATH_BYTES));
    }
}

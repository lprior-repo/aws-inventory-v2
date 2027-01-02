use super::fields::FieldLabels;
use inventory_core::record::{FieldId, Key, Time, Value, ValueRef};
use inventory_read::model::StoredResource;
use std::collections::BTreeSet;
use std::fmt::Write as _;

const MAX_VISIBLE_NODES: usize = 30_000;
const MAX_TREE_PATH_BYTES: usize = 64 * 1024;
const MAX_TREE_PATH_MATERIALIZED_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_DETAIL_TEXT_BYTES: usize = 96 * 1024;
pub const MAX_RECORD_DETAIL_BYTES: usize = 256 * 1024;
const MAX_JSON_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_COMPARISON_FIELDS: usize = 10_000;
const MAX_COMPARISON_PATH_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug)]
pub struct RecordDecodeError(String);

impl std::fmt::Display for RecordDecodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RecordDecodeError {}

fn push_hex(output: &mut String, byte: u8) {
    output.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
    output.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
}

fn push_hex_bytes(output: &mut String, bytes: &[u8]) {
    bytes.iter().for_each(|byte| push_hex(output, *byte));
}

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
    pub fields: FieldLabels,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleNode {
    pub path: String,
    pub label: String,
    pub kind: &'static str,
    pub preview: String,
    pub direct_search_hit: bool,
    pub depth: usize,
    pub expandable: bool,
    pub expanded: bool,
    pub last_sibling: bool,
    pub rails: u16,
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
    let complete = collect_paths(before, "$", &mut before_fields, &mut before_path_bytes)
        & collect_paths(after, "$", &mut after_fields, &mut after_path_bytes);
    if !complete {
        return ComparisonResult {
            differences: Vec::new(),
            complete: false,
        };
    }
    let inner_before_fields = before_fields
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let inner_after_fields = after_fields
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let paths = inner_before_fields
        .keys()
        .chain(inner_after_fields.keys())
        .collect::<BTreeSet<_>>();
    let field_count = paths.len();
    let mut diffs = Vec::new();
    if field_count <= MAX_COMPARISON_FIELDS {
        paths.iter().for_each(|path| {
            push_difference(&mut diffs, path, &inner_before_fields, &inner_after_fields);
        });
    }
    let complete = complete && field_count <= MAX_COMPARISON_FIELDS;
    ComparisonResult {
        differences: diffs,
        complete,
    }
}

fn push_difference(
    diffs: &mut Vec<FieldDiff>,
    path: &String,
    before: &std::collections::BTreeMap<String, &Value>,
    after: &std::collections::BTreeMap<String, &Value>,
) {
    let left = before.get(path);
    let right = after.get(path);
    let Some(present_kind) = difference_kind(left, right) else {
        return;
    };
    diffs.push(FieldDiff {
        path: (*path).clone(),
        kind: present_kind,
        before: left.map_or_else(|| "—".to_owned(), |value| describe_value(value).1),
        after: right.map_or_else(|| "—".to_owned(), |value| describe_value(value).1),
    });
}

fn difference_kind(left: Option<&&Value>, right: Option<&&Value>) -> Option<DiffKind> {
    match (left, right) {
        (Some(present_left), Some(present_right))
            if present_left != present_right
                && !matches!(
                    (*present_left, *present_right),
                    (Value::Map(_), Value::Map(_)) | (Value::List(_), Value::List(_))
                ) =>
        {
            Some(DiffKind::Changed)
        }
        (Some(_), None) => Some(DiffKind::Removed),
        (None, Some(_)) => Some(DiffKind::Added),
        _ => None,
    }
}

fn decode_record_value(
    stored: &StoredResource,
    record_bytes: usize,
) -> Result<Option<Value>, RecordDecodeError> {
    if record_bytes > MAX_RECORD_DETAIL_BYTES {
        return Ok(None);
    }
    ValueRef::Map(stored.record.root())
        .to_value()
        .map(Some)
        .map_err(|error| RecordDecodeError(format!("Record decode failed · {error}")))
}

fn map_segment(key: &Key) -> String {
    match key {
        Key::Field(field) => format!("f:{}", field.value()),
        Key::Name(name) => format!("n:{}", escape_path(name)),
    }
}

enum Children<'a> {
    Map(std::collections::btree_map::Iter<'a, Key, Value>),
    List(std::iter::Enumerate<std::slice::Iter<'a, Value>>),
}

enum ChildKey<'a> {
    Map(&'a Key),
    List(usize),
}

impl<'a> Children<'a> {
    fn of(value: &'a Value) -> Option<Self> {
        match value {
            Value::Map(entries) if !entries.is_empty() => Some(Self::Map(entries.iter())),
            Value::List(items) if !items.is_empty() => Some(Self::List(items.iter().enumerate())),
            _ => None,
        }
    }

    fn next(&mut self) -> Option<(ChildKey<'a>, &'a Value)> {
        match self {
            Self::Map(entries) => entries
                .next()
                .map(|(key, value)| (ChildKey::Map(key), value)),
            Self::List(items) => items
                .next()
                .map(|(index, value)| (ChildKey::List(index), value)),
        }
    }
}

impl ChildKey<'_> {
    fn path(&self, parent: &str) -> String {
        match self {
            Self::Map(key) => format!("{parent}/{}", map_segment(key)),
            Self::List(index) => format!("{parent}/i:{index}"),
        }
    }

    fn label(&self, fields: &FieldLabels) -> String {
        match self {
            Self::Map(Key::Field(id)) => fields.label(*id).into_owned(),
            Self::Map(Key::Name(name)) => name.clone(),
            Self::List(index) => format!("[{index}]"),
        }
    }
}

fn collect_paths<'a>(
    value: &'a Value,
    path: &str,
    output: &mut Vec<(String, &'a Value)>,
    path_bytes: &mut usize,
) -> bool {
    let mut stack = Vec::new();
    let mut current = Some((path.to_owned(), value));
    while let Some((path, value)) = current {
        if !reserve_comparison_path(output.len(), path.len(), path_bytes) {
            return false;
        }
        if let Some(children) = Children::of(value) {
            stack.push((output.len(), children));
        }
        output.push((path, value));
        current = next_path(&mut stack, output);
    }
    true
}

fn reserve_comparison_path(existing: usize, path_len: usize, path_bytes: &mut usize) -> bool {
    if existing >= MAX_COMPARISON_FIELDS {
        return false;
    }
    *path_bytes = path_bytes.saturating_add(path_len);
    *path_bytes <= MAX_COMPARISON_PATH_BYTES
}

fn next_path<'a>(
    stack: &mut Vec<(usize, Children<'a>)>,
    output: &[(String, &'a Value)],
) -> Option<(String, &'a Value)> {
    while let Some((parent, mut children)) = stack.pop() {
        if let Some((key, value)) = children.next() {
            let path = child_path(output, parent, &key)?;
            stack.push((parent, children));
            return Some((path, value));
        }
    }
    None
}

fn child_path(output: &[(String, &Value)], parent: usize, key: &ChildKey<'_>) -> Option<String> {
    let (parent_path, _) = output.get(parent)?;
    Some(key.path(parent_path))
}

impl InvestigationRecord {
    pub fn from_stored(
        stored: StoredResource,
        fields: FieldLabels,
    ) -> Result<Self, RecordDecodeError> {
        let record_bytes = stored.record.as_bytes().len();
        let value = decode_record_value(&stored, record_bytes)?;
        let mut content_hash = String::with_capacity(64);
        push_hex_bytes(&mut content_hash, stored.content_hash.as_bytes());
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
            fields,
        })
    }

    #[must_use]
    pub fn visible_nodes(&self, search: &str, expanded: &BTreeSet<String>) -> Vec<VisibleNode> {
        let Some(value) = self.value.as_ref() else {
            return Vec::new();
        };
        let mut output = FlattenOutput::default();
        let mut search_scratch = String::new();
        let trimmed_search = search.trim().to_lowercase();
        let walk = TreeWalk {
            search: &trimmed_search,
            expanded,
            fields: &self.fields,
        };
        flatten(
            value,
            "Record",
            "$".to_owned(),
            0,
            &walk,
            &mut search_scratch,
            &mut output,
        );
        let FlattenOutput {
            mut rows,
            path_truncated,
            node_truncated,
            ..
        } = output;
        if node_truncated {
            rows.truncate(MAX_VISIBLE_NODES.saturating_sub(1));
            let shown = rows.len();
            rows.push(VisibleNode {
                path: String::new(),
                label: "Tree display limited".to_owned(),
                kind: "limit",
                preview: format!("Showing {shown} visible rows; some rows may be omitted"),
                direct_search_hit: false,
                depth: 0,
                expandable: false,
                expanded: false,
                last_sibling: true,
                rails: 0,
            });
        } else if path_truncated {
            rows.truncate(MAX_VISIBLE_NODES.saturating_sub(1));
            rows.push(VisibleNode {
                path: String::new(),
                label: "Some paths omitted".to_owned(),
                kind: "limit",
                preview: "A path exceeded the safe display bound".to_owned(),
                direct_search_hit: false,
                depth: 0,
                expandable: false,
                expanded: false,
                last_sibling: true,
                rails: 0,
            });
        }
        link_tree_rails(&mut rows);
        rows
    }

    #[must_use]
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

    #[must_use]
    pub fn pretty_record(&self) -> Option<String> {
        json_value(self.value.as_ref()?, &self.fields)
    }

    #[must_use]
    pub fn pretty_value(&self, path: &str) -> Option<String> {
        json_value(self.value_at(path)?, &self.fields)
    }

    #[must_use]
    pub fn display_path(&self, path: &str) -> String {
        display_path(path, &self.fields)
    }
}

fn display_path(path: &str, fields: &FieldLabels) -> String {
    let mut output = String::from("$");
    let Some(segments) = path.strip_prefix("$/") else {
        return if path == "$" || path.is_empty() {
            output
        } else {
            path.to_owned()
        };
    };
    for segment in segments.split('/') {
        display_segment(segment, fields, &mut output);
    }
    output
}

fn display_segment(segment: &str, fields: &FieldLabels, output: &mut String) {
    let Some(rest) = segment.get(2..) else {
        push_member(segment, output);
        return;
    };
    match segment.get(..2) {
        Some("f:") => match field_id_from_rest(rest) {
            Some(id) => push_member(&fields.label(id), output),
            None => push_member(rest, output),
        },
        Some("n:") => push_member(&unescape_path(rest), output),
        Some("i:") => {
            output.push('[');
            output.push_str(rest);
            output.push(']');
        }
        _ => push_member(segment, output),
    }
}

fn field_id_from_rest(rest: &str) -> Option<FieldId> {
    rest.parse::<u32>()
        .ok()
        .and_then(|id| FieldId::new(id).ok())
}

fn push_member(name: &str, output: &mut String) {
    let plain = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if plain {
        output.push('.');
        output.push_str(name);
    } else {
        output.push('[');
        write_string(name, output);
        output.push(']');
    }
}

struct TreeWalk<'a> {
    search: &'a str,
    expanded: &'a BTreeSet<String>,
    fields: &'a FieldLabels,
}

#[derive(Default)]
struct FlattenOutput {
    rows: Vec<VisibleNode>,
    path_bytes: usize,
    path_truncated: bool,
    node_truncated: bool,
}

fn reserve_tree_path(output: &mut FlattenOutput, path: &str) -> bool {
    if output.rows.len() >= MAX_VISIBLE_NODES {
        output.node_truncated = true;
        return false;
    }
    if path.len() > MAX_TREE_PATH_BYTES
        || output.path_bytes > MAX_TREE_PATH_MATERIALIZED_BYTES.saturating_sub(path.len())
    {
        output.path_truncated = true;
        return false;
    }
    output.path_bytes = output.path_bytes.saturating_add(path.len());
    true
}

struct PendingNode<'a> {
    value: &'a Value,
    label: String,
    path: String,
    depth: usize,
}

struct OpenNode<'a> {
    row_index: usize,
    child_depth: usize,
    path: String,
    search_here: bool,
    descendant_matches: bool,
    child_row_start: usize,
    children: Children<'a>,
}

enum WalkStep<'a> {
    Visit(PendingNode<'a>),
    Done(bool),
}

fn flatten<'a>(
    value: &'a Value,
    label: &str,
    path: String,
    depth: usize,
    walk: &TreeWalk<'a>,
    search_scratch: &mut String,
    output: &mut FlattenOutput,
) -> bool {
    let mut stack = Vec::new();
    let mut pending = Some(PendingNode {
        value,
        label: label.to_owned(),
        path,
        depth,
    });
    let mut matched = false;
    while let Some(node) = pending.take() {
        match visit_node(node, &mut stack, walk, search_scratch, output) {
            WalkStep::Visit(next) => pending = Some(next),
            WalkStep::Done(result) => {
                matched = result;
                break;
            }
        }
    }
    matched
}

fn visit_node<'a>(
    node: PendingNode<'a>,
    stack: &mut Vec<OpenNode<'a>>,
    walk: &TreeWalk<'a>,
    search_scratch: &mut String,
    output: &mut FlattenOutput,
) -> WalkStep<'a> {
    if !reserve_tree_path(output, &node.path) {
        return after_child(stack, false, walk, output);
    }
    let row_index = output.rows.len();
    let search_here = push_row(
        &node.label,
        &node.path,
        node.depth,
        node.value,
        walk,
        search_scratch,
        output,
    );
    let descend = walk.expanded.contains(&node.path) || !walk.search.is_empty();
    let children = match descend {
        true => Children::of(node.value),
        false => None,
    };
    match children {
        Some(children) => {
            stack.push(OpenNode {
                row_index,
                child_depth: node.depth.saturating_add(1),
                path: node.path,
                search_here,
                descendant_matches: false,
                child_row_start: output.rows.len(),
                children,
            });
            after_child(stack, false, walk, output)
        }
        None => finish_leaf(row_index, search_here, stack, walk, output),
    }
}

fn finish_leaf<'a>(
    row_index: usize,
    matched: bool,
    stack: &mut Vec<OpenNode<'a>>,
    walk: &TreeWalk<'a>,
    output: &mut FlattenOutput,
) -> WalkStep<'a> {
    remove_unmatched_row(row_index, matched, walk, output);
    after_child(stack, matched, walk, output)
}

fn after_child<'a>(
    stack: &mut Vec<OpenNode<'a>>,
    mut matched: bool,
    walk: &TreeWalk<'a>,
    output: &mut FlattenOutput,
) -> WalkStep<'a> {
    while let Some(mut frame) = stack.pop() {
        frame.descendant_matches |= matched;
        if !walk.search.is_empty() && !matched {
            output.rows.drain(frame.child_row_start..);
        }
        match frame.children.next() {
            Some((key, value)) => {
                let pending = PendingNode {
                    value,
                    label: key.label(walk.fields),
                    path: key.path(&frame.path),
                    depth: frame.child_depth,
                };
                frame.child_row_start = output.rows.len();
                stack.push(frame);
                return WalkStep::Visit(pending);
            }
            None => matched = finish_node(frame, walk, output),
        }
    }
    WalkStep::Done(matched)
}

fn finish_node(frame: OpenNode<'_>, walk: &TreeWalk<'_>, output: &mut FlattenOutput) -> bool {
    let matched = frame.search_here || frame.descendant_matches;
    remove_unmatched_row(frame.row_index, matched, walk, output);
    matched
}

fn remove_unmatched_row(
    row_index: usize,
    matched: bool,
    walk: &TreeWalk<'_>,
    output: &mut FlattenOutput,
) {
    if !walk.search.is_empty() && !matched {
        output.rows.remove(row_index);
    }
}

fn push_row(
    label: &str,
    path: &str,
    depth: usize,
    value: &Value,
    walk: &TreeWalk<'_>,
    search_scratch: &mut String,
    output: &mut FlattenOutput,
) -> bool {
    let search = walk.search;
    let (kind, preview, child_count) = describe_value(value);
    let direct_search_hit = !search.is_empty()
        && (search_contains(label, search, search_scratch)
            || search_contains(path, search, search_scratch)
            || search_contains(&preview, search, search_scratch)
            || search_contains(kind, search, search_scratch)
            || matches!(value, Value::Text(text) if search_contains(text, search, search_scratch))
            || search_contains(&display_path(path, walk.fields), search, search_scratch));
    output.rows.push(VisibleNode {
        path: path.to_owned(),
        label: label.to_owned(),
        kind,
        preview,
        direct_search_hit,
        depth,
        expandable: child_count > 0,
        expanded: walk.expanded.contains(path) || !search.is_empty(),
        last_sibling: true,
        rails: 0,
    });
    search.is_empty() || direct_search_hit
}

fn search_contains(text: &str, search: &str, scratch: &mut String) -> bool {
    scratch.clear();
    if text.is_ascii() {
        scratch.push_str(text);
        scratch.make_ascii_lowercase();
    } else {
        *scratch = text.to_lowercase();
    }
    scratch.contains(search)
}

fn link_tree_rails(rows: &mut [VisibleNode]) {
    let mut later: Vec<bool> = Vec::new();
    for row in rows.iter_mut().rev() {
        let depth = row.depth;
        if later.len() <= depth {
            later.resize(depth.saturating_add(1), false);
        }
        row.last_sibling = !matches!(later.get(depth), Some(true));
        row.rails = later
            .iter()
            .take(depth)
            .enumerate()
            .skip(1)
            .filter(|(_, open)| **open)
            .fold(0_u16, |bits, (ancestor, _)| {
                match u32::try_from(ancestor.saturating_sub(1))
                    .ok()
                    .and_then(|column| 1_u16.checked_shl(column))
                {
                    Some(mask) => bits | mask,
                    None => bits,
                }
            });
        later.truncate(depth.saturating_add(1));
        if let Some(slot) = later.get_mut(depth) {
            *slot = true;
        }
    }
}

pub fn describe_value(value: &Value) -> (&'static str, String, usize) {
    match value {
        Value::Null => ("null", "null".to_owned(), 0),
        Value::Bool(bool_value) => ("boolean", bool_value.to_string(), 0),
        Value::Int(int_value) => ("integer", int_value.to_string(), 0),
        Value::Float(float_value) => ("number", float_value.to_f64().to_string(), 0),
        Value::Text(text_value) => ("text", preview_text(text_value), 0),
        Value::Bytes(bytes_value) => {
            let mut hex = String::new();
            bytes_value
                .iter()
                .take(12)
                .for_each(|byte| push_hex(&mut hex, *byte));
            let suffix = if bytes_value.len() > 12 { "…" } else { "" };
            (
                "bytes",
                format!("{} bytes · 0x{hex}{suffix}", bytes_value.len()),
                0,
            )
        }
        Value::Time(time_value) => ("timestamp", format_time(*time_value), 0),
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
    let formatted = time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|item_value| {
            item_value
                .format(&time::format_description::well_known::Rfc3339)
                .ok()
        });
    match formatted {
        Some(text) => text,
        None => format!("{}s + {}ns", value.seconds(), value.nanoseconds()),
    }
}

fn escape_path(text: &str) -> String {
    text.replace('~', "~0").replace('/', "~1")
}

fn unescape_path(text: &str) -> String {
    text.replace("~1", "/").replace("~0", "~")
}

fn json_value(value: &Value, fields: &FieldLabels) -> Option<String> {
    let mut output = String::new();
    write_json(value, 0, fields, &mut output);
    (output.len() <= MAX_JSON_OUTPUT_BYTES).then_some(output)
}

enum JsonChildren<'a> {
    List {
        items: std::iter::Enumerate<std::slice::Iter<'a, Value>>,
    },
    Map {
        entries: std::iter::Enumerate<std::collections::btree_map::Iter<'a, Key, Value>>,
    },
}

struct JsonFrame<'a> {
    depth: usize,
    children: JsonChildren<'a>,
}

impl<'a> JsonFrame<'a> {
    fn of(value: &'a Value, depth: usize) -> Option<Self> {
        match value {
            Value::List(values) if !values.is_empty() => Some(Self {
                depth,
                children: JsonChildren::List {
                    items: values.iter().enumerate(),
                },
            }),
            Value::Map(values) if !values.is_empty() => Some(Self {
                depth,
                children: JsonChildren::Map {
                    entries: values.iter().enumerate(),
                },
            }),
            _ => None,
        }
    }

    fn next(&mut self, fields: &FieldLabels, output: &mut String) -> Option<&'a Value> {
        match &mut self.children {
            JsonChildren::List { items, .. } => {
                let (index, value) = items.next()?;
                write_json_separator(output, index);
                indent(output, self.depth.saturating_add(1));
                Some(value)
            }
            JsonChildren::Map { entries } => {
                let (index, (key, value)) = entries.next()?;
                write_json_separator(output, index);
                indent(output, self.depth.saturating_add(1));
                write_json_key(key, fields, output);
                output.push_str(": ");
                Some(value)
            }
        }
    }

    fn close(&self, output: &mut String) {
        output.push('\n');
        indent(output, self.depth);
        match &self.children {
            JsonChildren::List { .. } => output.push(']'),
            JsonChildren::Map { .. } => output.push('}'),
        }
    }
}

fn write_json_separator(output: &mut String, index: usize) {
    if index > 0 {
        output.push_str(",\n");
    }
}

fn write_json(value: &Value, depth: usize, fields: &FieldLabels, output: &mut String) {
    let mut stack = Vec::new();
    let mut current = Some((value, depth));
    while let Some((current_value, current_depth)) = current {
        write_json_scalar(current_value, output);
        match JsonFrame::of(current_value, current_depth) {
            Some(frame) => {
                current = descend_json(frame, current_depth, &mut stack, fields, output);
            }
            None => {
                current = close_json_frames(&mut stack, fields, output);
            }
        }
    }
}

fn descend_json<'a>(
    mut frame: JsonFrame<'a>,
    depth: usize,
    stack: &mut Vec<JsonFrame<'a>>,
    fields: &FieldLabels,
    output: &mut String,
) -> Option<(&'a Value, usize)> {
    output.push_str(match &frame.children {
        JsonChildren::List { .. } => "[\n",
        JsonChildren::Map { .. } => "{\n",
    });
    match frame.next(fields, output) {
        Some(value) => {
            stack.push(frame);
            Some((value, depth.saturating_add(1)))
        }
        None => close_json_frames(stack, fields, output),
    }
}

fn close_json_frames<'a>(
    stack: &mut Vec<JsonFrame<'a>>,
    fields: &FieldLabels,
    output: &mut String,
) -> Option<(&'a Value, usize)> {
    while let Some(mut frame) = stack.pop() {
        match frame.next(fields, output) {
            Some(value) => {
                let depth = frame.depth.saturating_add(1);
                stack.push(frame);
                return Some((value, depth));
            }
            None => frame.close(output),
        }
    }
    None
}

fn write_json_scalar(value: &Value, output: &mut String) {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(bool_value) => output.push_str(if *bool_value { "true" } else { "false" }),
        Value::Int(int_value) => {
            write!(output, "{int_value}").unwrap_or_default();
        }
        Value::Float(float_value) => write_float(float_value.to_f64(), output),
        Value::Text(text_value) => write_string(text_value, output),
        Value::Bytes(bytes) => {
            output.push_str("{\"$bytes\": ");
            let mut encoded = String::with_capacity(bytes.len().saturating_mul(2));
            push_hex_bytes(&mut encoded, bytes);
            write_string(&encoded, output);
            output.push('}');
        }
        Value::Time(time_value) => {
            output.push_str("{\"$time\": ");
            write_string(&format_time(*time_value), output);
            output.push('}');
        }
        Value::List(values) if values.is_empty() => output.push_str("[]"),
        Value::Map(values) if values.is_empty() => output.push_str("{}"),
        Value::List(_) | Value::Map(_) => {}
    }
}

fn indent(output: &mut String, level: usize) {
    output.push_str(&"  ".repeat(level));
}

fn write_json_key(key: &Key, fields: &FieldLabels, output: &mut String) {
    match key {
        Key::Field(id) => write_string(&fields.label(*id), output),
        Key::Name(name) => write_string(name, output),
    }
}

fn write_float(number: f64, output: &mut String) {
    if number.is_finite() {
        write!(output, "{number}").unwrap_or_default();
        return;
    }
    write_string(&number.to_string(), output);
}

fn write_string(value: &str, output: &mut String) {
    output.push('"');
    value.chars().for_each(|ch| write_escaped_char(ch, output));
    output.push('"');
}

fn write_escaped_char(ch: char, output: &mut String) {
    match ch {
        '"' => output.push_str("\\\""),
        '\\' => output.push_str("\\\\"),
        '\n' => output.push_str("\\n"),
        '\r' => output.push_str("\\r"),
        '\t' => output.push_str("\\t"),
        matched_ch if matched_ch.is_control() => {
            write!(output, "\\u{:04x}", u32::from(matched_ch)).unwrap_or_default();
        }
        matched_ch => output.push(matched_ch),
    }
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
        assert_eq!(
            result.differences.first().map(|diff| diff.kind),
            Some(DiffKind::Changed)
        );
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
    use super::{
        FieldLabels, InvestigationRecord, MAX_TREE_PATH_BYTES, MAX_VISIBLE_NODES, search_contains,
    };
    use crate::investigate::fields::FieldNames;
    use inventory_core::record::{FieldId, Key, Value};
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    fn record(value: Value, fields: FieldLabels) -> InvestigationRecord {
        InvestigationRecord {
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
            fields,
        }
    }

    fn field(id: u32) -> Key {
        FieldId::new(id).map_or_else(|_| Key::Name(format!("invalid {id}")), Key::Field)
    }

    fn api_gateway_account() -> Value {
        Value::Map(BTreeMap::from([
            (field(1), Value::Text("4".into())),
            (
                field(2),
                Value::Map(BTreeMap::from([(field(3), Value::Int(5000))])),
            ),
            (
                Key::Name("aws:tag/key".into()),
                Value::List(vec![Value::Null]),
            ),
        ]))
    }

    #[test]
    fn full_text_matches_beyond_the_display_preview() {
        let record = record(
            Value::Map(BTreeMap::from([(
                Key::Name("description".into()),
                Value::Text(format!("{}ÜniqueNeedle", "a".repeat(96))),
            )])),
            FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
        );
        let rows = record.visible_nodes("ÜNIQUENEEDLE", &BTreeSet::new());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.first().map(|row| row.direct_search_hit), Some(false));
        assert_eq!(rows.last().map(|row| row.direct_search_hit), Some(true));
        assert!(
            rows.last()
                .is_some_and(|row| !row.preview.contains("Needle"))
        );
    }

    #[test]
    fn field_keys_render_catalog_names_in_tree_json_and_paths() {
        let names = FieldNames::from_names(["apiKeyVersion", "throttleSettings", "burstLimit"]);
        assert!(names.is_some());
        let Some(present_names) = names.map(Arc::new) else {
            return;
        };
        let record = record(api_gateway_account(), FieldLabels::Resolved(present_names));
        let rows = record.visible_nodes("burst", &BTreeSet::new());
        let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Record", "throttleSettings", "burstLimit"]);
        let burst = rows.get(2).map(|row| row.path.as_str());
        assert_eq!(burst, Some("$/f:2/f:3"));
        assert_eq!(
            burst.map(|path| record.display_path(path)).as_deref(),
            Some("$.throttleSettings.burstLimit")
        );
        assert_eq!(
            record.display_path("$/n:aws:tag~1key/i:0"),
            "$[\"aws:tag/key\"][0]"
        );
        let json = record.pretty_record().unwrap_or_default();
        assert!(json.contains("\"apiKeyVersion\": \"4\""), "{json}");
        assert!(json.contains("\"burstLimit\": 5000"), "{json}");
        assert!(!json.contains("Field "), "{json}");
    }

    #[test]
    fn search_matches_displayed_and_encoded_paths() {
        let names = FieldNames::from_names(["apiKeyVersion", "throttleSettings", "burstLimit"]);
        assert!(names.is_some());
        let Some(shared_names) = names.map(Arc::new) else {
            return;
        };
        let record = record(api_gateway_account(), FieldLabels::Resolved(shared_names));
        for query in ["$.throttleSettings.burstLimit", "$/f:2/f:3"] {
            let rows = record.visible_nodes(query, &BTreeSet::new());
            let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
            let hits: Vec<_> = rows.iter().map(|row| row.direct_search_hit).collect();
            assert_eq!(labels, ["Record", "throttleSettings", "burstLimit"]);
            assert_eq!(hits, [false, false, true]);
        }
        let rows = record.visible_nodes("$[\"aws:tag/key\"][0]", &BTreeSet::new());
        let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
        let hits: Vec<_> = rows.iter().map(|row| row.direct_search_hit).collect();
        assert_eq!(labels, ["Record", "aws:tag/key", "[0]"]);
        assert_eq!(hits, [false, false, true]);
    }

    #[test]
    fn field_keys_fall_back_to_ids_without_a_catalog() {
        let record = record(
            api_gateway_account(),
            FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
        );
        let rows = record.visible_nodes("", &BTreeSet::from(["$".into()]));
        assert_eq!(rows.get(1).map(|row| row.label.as_str()), Some("Field 1"));
        assert_eq!(
            record.display_path("$/f:2/f:3"),
            "$[\"Field 2\"][\"Field 3\"]"
        );
        assert!(
            record
                .pretty_record()
                .is_some_and(|json| json.contains("\"Field 3\": 5000"))
        );
    }

    #[test]
    fn tree_rails_follow_visible_siblings() {
        let record = record(
            api_gateway_account(),
            FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
        );
        let expanded = BTreeSet::from(["$".to_owned(), "$/f:2".to_owned()]);
        let rows = record.visible_nodes("", &expanded);
        let shape: Vec<_> = rows
            .iter()
            .map(|row| (row.path.as_str(), row.depth, row.last_sibling, row.rails))
            .collect();
        assert_eq!(
            shape,
            [
                ("$", 0, true, 0),
                ("$/f:1", 1, false, 0),
                ("$/f:2", 1, false, 0),
                ("$/f:2/f:3", 2, true, 0b1),
                ("$/n:aws:tag~1key", 1, true, 0),
            ]
        );
        let next_rows = record.visible_nodes("burst", &BTreeSet::new());
        assert!(
            next_rows
                .iter()
                .all(|row| row.last_sibling && row.rails == 0)
        );
    }

    #[test]
    fn search_scratch_matches_unicode_lowercase_behavior() {
        let mut scratch = String::new();
        for text in ["ASCII Name", "İSTANBUL", "ΟΣ", "Straße", "École"] {
            let search = text.to_lowercase();
            assert!(search_contains(text, &search, &mut scratch));
            assert_eq!(scratch, text.to_lowercase());
        }
    }

    #[test]
    fn search_reports_row_limit_even_when_a_nonmatching_ancestor_is_removed() {
        let mut values = vec![Value::Bool(true); MAX_VISIBLE_NODES.saturating_sub(2)];
        values.push(Value::List(vec![Value::Bool(true)]));
        let record = record(
            Value::List(values),
            FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
        );
        let rows = record.visible_nodes("true", &BTreeSet::new());
        assert_eq!(rows.len(), MAX_VISIBLE_NODES);
        assert_eq!(rows.last().map(|row| row.kind), Some("limit"));
        assert_eq!(
            rows.last().map(|row| row.preview.as_str()),
            Some("Showing 29999 visible rows; some rows may be omitted")
        );
    }

    #[test]
    fn exact_row_cap_is_complete_but_one_extra_row_has_an_honest_notice() {
        for (leaves, expected_limit) in [
            (MAX_VISIBLE_NODES.saturating_sub(1), false),
            (MAX_VISIBLE_NODES, true),
        ] {
            let record = record(
                Value::List(vec![Value::Bool(true); leaves]),
                FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
            );
            let rows = record.visible_nodes("true", &BTreeSet::new());
            assert_eq!(rows.len(), MAX_VISIBLE_NODES);
            assert_eq!(
                rows.last().is_some_and(|row| row.kind == "limit"),
                expected_limit
            );
            if expected_limit {
                assert_eq!(
                    rows.last().map(|row| row.preview.as_str()),
                    Some("Showing 29999 visible rows; some rows may be omitted")
                );
            } else {
                assert!(rows.iter().all(|row| row.kind != "limit"));
            }
        }
    }

    #[test]
    fn oversized_ancestor_path_does_not_materialize_thousands_of_descendants() {
        let huge_name = "n".repeat(200 * 1024);
        let value = Value::Map(BTreeMap::from([(
            Key::Name(huge_name),
            Value::List(vec![Value::Null; 30_000]),
        )]));
        let record = record(
            value,
            FieldLabels::Unavailable(Arc::from("no reviewed catalog")),
        );
        let rows = record.visible_nodes("", &BTreeSet::from(["$".into()]));
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.get(1).map(|row| (row.kind, row.path.as_str())),
            Some(("limit", ""))
        );
        assert!(rows.iter().all(|row| row.path.len() <= MAX_TREE_PATH_BYTES));
    }
}

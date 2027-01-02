use crate::model::{ChangeReport, ResourceChange};
use serde_json::{Map, json};

#[must_use]
pub fn render_panel(report: &ChangeReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Change History: revision {} -> {}",
        report.from_revision, report.to_revision
    ));
    lines.push(format!(
        "added={} removed={} modified={} unchanged={}",
        report.added_count(),
        report.removed_count(),
        report.modified_count(),
        report.unchanged
    ));
    if report.is_empty() {
        lines.push("No changes between revisions.".to_string());
        return lines.join("\n");
    }
    for change in &report.changes {
        lines.push(render_change(change));
    }
    lines.join("\n")
}

#[must_use]
pub fn render_change(change: &ResourceChange) -> String {
    let mut line = format!(
        "[{}] {}/{}::{}",
        change.kind.label(),
        change.key.account.as_str(),
        change.key.region.as_str(),
        change.key.id.as_str()
    );
    if let Some(current) = &change.current {
        if let Some(name) = &current.name {
            line.push_str(&format!(" {name}"));
        }
        line.push_str(&format!(
            " first_seen={} last_changed={}",
            current.first_seen_ms, current.last_changed_ms
        ));
    }
    if let Some(previous) = &change.previous
        && let Some(name) = &previous.name
    {
        line.push_str(&format!(" prev_name={name}"));
    }
    if !change.changed_fields.is_empty() {
        let fields: Vec<String> = change
            .changed_fields
            .iter()
            .map(|field| format!("{}: {} -> {}", field.field, field.previous, field.current))
            .collect();
        line.push_str(&format!(" {}", fields.join("; ")));
    }
    line
}

#[must_use]
pub fn render_json(report: &ChangeReport) -> String {
    let mut object = Map::new();
    object.insert("from_revision".into(), json!(report.from_revision));
    object.insert("to_revision".into(), json!(report.to_revision));
    object.insert(
        "added".into(),
        json!({
            "count": report.added_count(),
            "changes": report.changes.iter().filter(|change| change.kind.label() == "ADDED").map(change_json).collect::<Vec<_>>()
        }),
    );
    object.insert(
        "removed".into(),
        json!({
            "count": report.removed_count(),
            "changes": report.changes.iter().filter(|change| change.kind.label() == "REMOVED").map(change_json).collect::<Vec<_>>()
        }),
    );
    object.insert(
        "modified".into(),
        json!({
            "count": report.modified_count(),
            "changes": report.changes.iter().filter(|change| change.kind.label() == "MODIFIED").map(change_json).collect::<Vec<_>>()
        }),
    );
    object.insert("unchanged".into(), json!(report.unchanged));
    serde_json::to_string_pretty(&object).unwrap_or_else(|_| "{}".to_string())
}

fn change_json(change: &ResourceChange) -> serde_json::Value {
    json!({
        "kind": change.kind.label(),
        "account": change.key.account.as_str(),
        "region": change.key.region.as_str(),
        "kind_id": change.key.kind.as_str(),
        "id": change.key.id.as_str(),
        "changed_fields": change.changed_fields.iter().map(|field| json!({
            "field": field.field,
            "previous": field.previous,
            "current": field.current
        })).collect::<Vec<_>>()
    })
}

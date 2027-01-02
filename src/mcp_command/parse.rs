use super::McpError;
use crate::query_command::select::{self, LibraryRequest, Surface, Target};
use inventory_assessment::query::library::capture_decision::Reason;
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, projection::Subject},
    q08,
};
use inventory_read::{
    QuerySpec, TagSpec,
    model::{GraphNode, ScopeFreshnessQuery},
};
use serde_json::Value;
use std::time::Duration;

pub(super) fn string_arg(arguments: &Value, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(super) fn has_as_of_ms(arguments: &Value) -> bool {
    arguments.get("as_of_ms").is_some()
}

pub(super) fn query_id(arguments: &Value) -> Result<&str, McpError> {
    arguments
        .get("query_id")
        .and_then(Value::as_str)
        .ok_or(McpError::MissingQueryId)
}

pub(super) fn non_empty_env(value: Result<String, std::env::VarError>) -> Option<String> {
    match value {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

pub(super) fn resolve_library_target(
    id_text: &str,
    catalog: &q08::LocalQueryCatalog,
    library: &InventoryLibrary<'_>,
) -> Option<(Subject, Question)> {
    let bundled = catalog.query_catalog();
    let directory = select::Directory::new(
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions())),
    );
    match select::resolve(Surface::Mcp, id_text, &directory) {
        Ok(Target::Library(subject, question)) => Some((subject, question)),
        Ok(Target::Bundled(_)) | Err(_) => None,
    }
}

pub(super) fn parse_library_request(
    subject: Subject,
    question: Question,
    database_configured: bool,
    arguments: &Value,
) -> Result<LibraryRequest, Reason> {
    select::check_request(
        subject,
        question,
        database_configured,
        arguments.get("account_id").and_then(Value::as_str),
        arguments.get("region").and_then(Value::as_str),
    )
}

pub(super) fn parse_search_spec(arguments: &Value) -> QuerySpec {
    QuerySpec {
        account: string_arg(arguments, "account"),
        region: string_arg(arguments, "region"),
        kind: string_arg(arguments, "kind"),
        text: string_arg(arguments, "text"),
        tag: string_arg(arguments, "tag_key").map(|key| TagSpec {
            key,
            value: string_arg(arguments, "tag_value"),
        }),
        ..QuerySpec::default()
    }
}

pub(super) fn parse_history_query(arguments: &Value) -> ScopeFreshnessQuery {
    ScopeFreshnessQuery {
        search: string_arg(arguments, "search").unwrap_or_default(),
        ..ScopeFreshnessQuery::default()
    }
}

pub(super) fn epoch_millis(duration: Duration) -> Result<i64, std::num::TryFromIntError> {
    i64::try_from(duration.as_millis())
}

pub(super) fn parse_node(value: &Value) -> Result<GraphNode, McpError> {
    let field = |name: &'static str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(McpError::EndpointField { field: name })
    };
    let node = GraphNode {
        account: field("account")?,
        region: field("region")?,
        kind: field("kind")?,
        id: field("id")?,
    };
    node.resource_key()?;
    Ok(node)
}

pub(super) fn parse_path_endpoints(arguments: &Value) -> Result<(GraphNode, GraphNode), McpError> {
    let from = parse_node(arguments.get("from").ok_or(McpError::MissingFrom)?)?;
    let to = parse_node(arguments.get("to").ok_or(McpError::MissingTo)?)?;
    Ok((from, to))
}

#[cfg(test)]
mod tests;

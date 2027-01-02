use super::*;
use catalog_tool::{endpoints, kind_map, overlay, runtime_catalog, smithy};
use std::sync::LazyLock;

pub(super) const OPERATIONS: &[&str] = &[
    "ListAdConfigurations",
    "ListFailoverSlateConfigurations",
    "ListChannels",
    "ListStreamKeys",
    "GetAdConfiguration",
    "GetFailoverSlateConfiguration",
    "GetChannel",
    "GetStreamKey",
    "BatchGetChannel",
    "BatchGetStreamKey",
    "GetStream",
    "GetStreamSession",
    "ListStreamSessions",
    "ListStreams",
    "CreateAdConfiguration",
    "CreateFailoverSlateConfiguration",
    "InsertAdBreak",
    "PutMetadata",
];
#[derive(Clone, Debug)]
struct CatalogError(String);

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogError(error.to_string())));

pub(super) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned IVS roots fixture failed: {error}").into()),
    }
}

fn compile() -> TestResult<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source");
    crate::pinned_model::install(&source.join("models"), "ivs", "2020-07-14", OPERATIONS)?;
    let embedded = overlay::embedded()?;
    let policy = embedded
        .iter()
        .find(|policy| policy.service() == "ivs")
        .ok_or("IVS policy absent")?;
    let operations = OPERATIONS
        .iter()
        .map(|operation| {
            let name = overlay::OperationName::new(operation)?;
            Ok((
                *operation,
                policy
                    .operations()
                    .get(&name)
                    .ok_or("IVS operation absent")?
                    .clone(),
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    let policies = [overlay::ServiceOverlay::new("ivs", operations)?];
    let checked = overlay::check_policies(
        &source,
        &policies,
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let fields = fields()?;
    let base = smithy::build_catalog(&source, &fields, "a1da0bc9d6861a87acff780146319b8a05e48b59")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &endpoints::verified_endpoints(&source)?,
    )?)
}

pub(super) fn fields() -> TestResult<smithy::Registry> {
    Ok(smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?)
}

struct ListFrame {
    remaining: std::vec::IntoIter<Value>,
    output: Vec<Json>,
}

struct MapFrame {
    remaining: std::collections::btree_map::IntoIter<Key, Value>,
    output: serde_json::Map<String, Json>,
    key: String,
}

enum JsonFrame {
    List(ListFrame),
    Map(MapFrame),
}

enum JsonStep {
    Value(Value),
    Complete(Json),
    Done(Json),
}

pub(super) fn json_value(value: Value, fields: &smithy::Registry) -> TestResult<Json> {
    let mut frames = Vec::new();
    let mut step = Some(JsonStep::Value(value));
    while let Some(current) = step {
        step = match current {
            JsonStep::Value(value) => Some(start_json_value(value, fields, &mut frames)?),
            JsonStep::Complete(json) => Some(complete_json_value(json, fields, &mut frames)?),
            JsonStep::Done(json) => return Ok(json),
        };
    }
    Err("unexpected non-metadata value in IVS resource".into())
}

fn start_json_value(
    value: Value,
    fields: &smithy::Registry,
    frames: &mut Vec<JsonFrame>,
) -> TestResult<JsonStep> {
    match value {
        Value::Text(text_value) => Ok(JsonStep::Complete(json!(text_value))),
        Value::Int(int_value) => Ok(JsonStep::Complete(json!(int_value))),
        Value::Bool(bool_value) => Ok(JsonStep::Complete(json!(bool_value))),
        Value::List(values) => Ok(start_list(values, frames)),
        Value::Map(values) => start_map(values, fields, frames),
        Value::Null | Value::Float(_) | Value::Bytes(_) | Value::Time(_) => {
            Err("unexpected non-metadata value in IVS resource".into())
        }
    }
}

fn start_list(values: Vec<Value>, frames: &mut Vec<JsonFrame>) -> JsonStep {
    let mut remaining = values.into_iter();
    match remaining.next() {
        Some(value) => {
            frames.push(JsonFrame::List(ListFrame {
                remaining,
                output: Vec::new(),
            }));
            JsonStep::Value(value)
        }
        None => JsonStep::Complete(Json::Array(Vec::new())),
    }
}

fn continue_list(json: Json, frame: ListFrame, frames: &mut Vec<JsonFrame>) -> JsonStep {
    let ListFrame {
        mut remaining,
        mut output,
    } = frame;
    output.push(json);
    match remaining.next() {
        Some(value) => {
            frames.push(JsonFrame::List(ListFrame { remaining, output }));
            JsonStep::Value(value)
        }
        None => JsonStep::Complete(Json::Array(output)),
    }
}

fn start_map(
    values: std::collections::BTreeMap<Key, Value>,
    fields: &smithy::Registry,
    frames: &mut Vec<JsonFrame>,
) -> TestResult<JsonStep> {
    let mut remaining = values.into_iter();
    match remaining.next() {
        Some((key, value)) => {
            let key = map_key(key, fields)?;
            frames.push(JsonFrame::Map(MapFrame {
                remaining,
                output: serde_json::Map::new(),
                key,
            }));
            Ok(JsonStep::Value(value))
        }
        None => Ok(JsonStep::Complete(Json::Object(serde_json::Map::new()))),
    }
}

fn continue_map(
    json: Json,
    frame: MapFrame,
    fields: &smithy::Registry,
    frames: &mut Vec<JsonFrame>,
) -> TestResult<JsonStep> {
    let MapFrame {
        mut remaining,
        mut output,
        key,
    } = frame;
    output.insert(key, json);
    match remaining.next() {
        Some((key, value)) => {
            let key = map_key(key, fields)?;
            frames.push(JsonFrame::Map(MapFrame {
                remaining,
                output,
                key,
            }));
            Ok(JsonStep::Value(value))
        }
        None => Ok(JsonStep::Complete(Json::Object(output))),
    }
}

fn complete_json_value(
    json: Json,
    fields: &smithy::Registry,
    frames: &mut Vec<JsonFrame>,
) -> TestResult<JsonStep> {
    match frames.pop() {
        Some(JsonFrame::List(frame)) => Ok(continue_list(json, frame, frames)),
        Some(JsonFrame::Map(frame)) => continue_map(json, frame, fields, frames),
        None => Ok(JsonStep::Done(json)),
    }
}

fn map_key(key: Key, fields: &smithy::Registry) -> TestResult<String> {
    match key {
        Key::Field(id) => Ok(fields.name(id).ok_or("unknown persisted field")?.to_owned()),
        Key::Name(name) => Ok(name),
    }
}

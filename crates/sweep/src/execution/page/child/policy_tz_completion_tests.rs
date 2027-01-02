mod catalog;
mod lattice;
mod mail;
mod mail_collision;
mod marketplace;
mod metadata;
mod queries;
mod scenario;
mod waf;
mod wafv2;
mod wire;
mod workspaces;
mod zero_collection;
mod zero_influx;
mod zero_influx_tags;

use super::super::{PageRequest, assembly, consumer_index::ConsumerIndex, cursor, preparation};
use super::*;
use crate::{execution::routing, record};
use inventory_core::catalog::runtime::{PlanScope, RuntimeCatalog};
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, WorkLease};
use inventory_harness::postgres::TestDatabase;
use serde_json::{Value as Json, json};
use std::{collections::BTreeMap, error::Error, sync::LazyLock};

#[derive(Clone, Debug)]
struct FieldCatalogError(String);

impl std::fmt::Display for FieldCatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for FieldCatalogError {}
use wire::decode_rpc_body;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
static FIELDS: LazyLock<Result<catalog_tool::smithy::Registry, FieldCatalogError>> =
    LazyLock::new(|| {
        catalog_tool::smithy::Registry::parse(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../catalog/field-ids.txt"
        )))
        .map_err(|error| FieldCatalogError(error.to_string()))
    });

struct Scenario<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    database: TestDatabase,
    store: PgStore,
    sweep: SweepId,
    account: AccountId,
    home: RegionId,
    consumers: ConsumerIndex<'a, 'catalog>,
}

fn text<'a>(record: &'a Record, name: &str) -> TestResult<&'a str> {
    let fields = FIELDS.as_ref().map_err(|error| error.clone())?;
    let path = [fields.id(name).ok_or("named input field absent")?];
    match record::path_value(record.root(), &path)? {
        Some(ValueRef::Text(value)) => Ok(value),
        _ => Err(format!("encoded input omitted {name}").into()),
    }
}

fn page(items: &str, row: Json, next: bool, token_name: &str) -> Json {
    let mut body = serde_json::Map::new();
    body.insert(items.to_owned(), Json::Array(vec![row]));
    if next {
        body.insert(token_name.to_owned(), json!("page-two"));
    }
    Json::Object(body)
}

fn correlated(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| format!("{}:{part}", part.len()))
        .collect::<Vec<_>>()
        .join("|")
}

fn assert_replay_host(wire: &http::Request<bytes::Bytes>) -> TestResult {
    let host = wire
        .headers()
        .get(http::header::HOST)
        .ok_or("captured SDK request omitted Host")?
        .to_str()?;
    let uri = http::Uri::try_from(format!("https://{host}"))?;
    let resolved_host = uri.host().ok_or("captured SDK request host absent")?;
    assert!(
        resolved_host == "localhost"
            || resolved_host == "127.0.0.1"
            || resolved_host.ends_with(".localhost"),
        "captured SDK request escaped local replay host: {resolved_host}"
    );
    Ok(())
}
fn assert_token(wire: &http::Request<bytes::Bytes>, name: &str, resumed: bool) -> TestResult {
    let expected = resumed.then_some("page-two");
    if wire.method() == http::Method::GET {
        let actual = wire.uri().query().and_then(|query| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
        });
        assert_eq!(actual, expected);
        return Ok(());
    }
    if wire.headers().get("smithy-protocol") == Some(&http::HeaderValue::from_static("rpc-v2-cbor"))
    {
        let body = decode_rpc_body(wire.body())?;
        let actual = body.get(name).and_then(Json::as_str);
        assert_eq!(actual, expected);
        return Ok(());
    }
    let body: Json = if wire.body().is_empty() {
        Json::Null
    } else {
        serde_json::from_slice(wire.body())?
    };
    assert_eq!(body.get(name).and_then(Json::as_str), expected);
    Ok(())
}

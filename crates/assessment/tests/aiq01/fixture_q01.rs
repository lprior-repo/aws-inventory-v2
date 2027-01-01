use super::fixture::{self, HistorySpec, InventoryRow, TagSpec};
use inventory_assessment::snapshot::s02::SweepCompletion;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{Kind, ScopeOutcome};
use inventory_core::record::{KeyRef, Record, RecordBuilder, ValueRef};
use std::error::Error;

pub const KNOWN_KIND: &str = "AWS::ApiOnly::CloudFormationStack";

type FixtureResult<T> = Result<T, Box<dyn Error>>;

pub fn record_with_name(
    catalog: &RuntimeCatalog<'_>,
    kind: &str,
    name: &str,
) -> FixtureResult<Record> {
    let parsed_kind = Kind::parse(kind)?;
    let path = catalog
        .name_path(&parsed_kind)
        .ok_or_else(|| std::io::Error::other("catalog kind has no display-name path"))?;
    let (last, parents) = path
        .path
        .split_last()
        .ok_or_else(|| std::io::Error::other("catalog display-name path is empty"))?;
    let mut builder = RecordBuilder::new(4096, 64, 10)?;
    builder.begin_map(None)?;
    for field in parents {
        builder.begin_map(Some(KeyRef::Field(*field)))?;
    }
    builder.scalar(Some(KeyRef::Field(*last)), ValueRef::Text(name))?;
    for _ in 0..=parents.len() {
        builder.end()?;
    }
    Ok(builder.finish()?)
}

pub fn snapshot(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
) -> FixtureResult<Vec<u8>> {
    snapshot_with_records_complete(catalog, as_of_ms, rows, history, tags, true)
}

pub fn snapshot_with_records_complete(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
    records_complete: bool,
) -> FixtureResult<Vec<u8>> {
    snapshot_with_scope_coverage(
        catalog,
        as_of_ms,
        rows,
        history,
        tags,
        records_complete,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
    )
}

pub fn snapshot_with_scope_coverage(
    catalog: &RuntimeCatalog<'_>,
    as_of_ms: i64,
    rows: &[InventoryRow<'_>],
    history: &[HistorySpec<'_>],
    tags: &[TagSpec<'_>],
    records_complete: bool,
    completion: SweepCompletion,
    scope_outcome: Option<ScopeOutcome>,
) -> FixtureResult<Vec<u8>> {
    fixture::snapshot_with_scopes(
        catalog,
        as_of_ms,
        rows,
        history,
        tags,
        None,
        records_complete,
        completion,
        scope_outcome,
        None,
        None,
    )
}

pub fn snapshot_with_catalog_digest(
    catalog: &RuntimeCatalog<'_>,
    catalog_digest: &[u8; 32],
) -> FixtureResult<Vec<u8>> {
    fixture::snapshot_with_scopes(
        catalog,
        200,
        &[],
        &[],
        &[],
        None,
        true,
        SweepCompletion::Complete,
        Some(ScopeOutcome::Complete),
        None,
        Some(catalog_digest),
    )
}

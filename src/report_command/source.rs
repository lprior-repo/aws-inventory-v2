//! `OpenSource` and `ReadSource` of the model: the one database snapshot or
//! the one `.snap` file, read whole before anything is decided. This is the
//! I/O shell; the bounds are `decision::read_step` and `decision::over`.

use super::decision::{self, MAX_SCOPES, Reason, Refusal, refuse};
use super::render::Identity;
use super::scopes::{Plans, ScopeRow, snapshot_rows};
use crate::{asof_sql_command, query_command::capture};
use inventory_assessment::{
    query::q01,
    snapshot::{SnapshotIdentity, s01::SectionKind, s02::SweepSnapshot, snap},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
    record::Record,
};
use inventory_read::{
    model::MAX_PAGE_LIMIT,
    native::{
        NativeFilter, NativePageBudget, NativeReadContract, NativeReadError, NativeReadOptions,
        NativeReader, NativeSnapshot,
    },
    pg::{ScopeOutcomeFilter, StoredScopeOutcome},
};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};
use tokio_util::sync::CancellationToken;

/// Everything read from the one source.
#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub identity: Identity,
    pub catalog_digest: [u8; 32],
    /// Every record, in `ResourceKey` order.
    pub records: Vec<(ResourceKey, Record)>,
    /// Root-scope rows of the `--account` selection.
    pub rows: Vec<ScopeRow>,
    /// The same rows as stored, for the query capture (database only).
    pub stored: Vec<StoredScopeOutcome>,
    /// The database contract the query capture needs (database only).
    pub contract: Option<NativeReadContract>,
}

const READ_OPTIONS: NativeReadOptions = NativeReadOptions {
    max_connections: 1,
    acquire_timeout: Duration::from_secs(5),
    statement_timeout: Duration::from_secs(30),
    max_snapshot_age: Duration::from_secs(300),
};
const RESOURCE_PAGE: NativePageBudget = NativePageBudget {
    max_rows: 1_000,
    max_bytes: 16_777_216,
};
const MAX_RESOURCE_BYTES: usize = 33_554_432;
const MAX_DETAIL_PAGE_BYTES: usize = 67_108_864;

pub(crate) type Read<T> = anyhow::Result<Result<T, Refusal>>;

fn native_refusal(error: NativeReadError) -> Read<Source> {
    match error {
        NativeReadError::SnapshotExpired => Ok(Err(refuse(
            Reason::SnapshotExpired,
            "the database snapshot outlived its age bound",
        ))),
        other => Err(other.into()),
    }
}

/// Opens one native snapshot and reads every record and every root-scope
/// row of the selection through it, then finishes it.
pub(crate) async fn read_database(
    url: &str,
    catalog: &RuntimeCatalog<'_>,
    plans: &Plans,
    account: Option<&AccountId>,
    now_ms: impl FnOnce() -> anyhow::Result<i64>,
) -> Read<Source> {
    let unavailable =
        |error: NativeReadError| Ok(Err(refuse(Reason::DbUnavailable, error.to_string())));
    let reader = match NativeReader::open(url, READ_OPTIONS).await {
        Ok(reader) => reader,
        Err(error) => return unavailable(error),
    };
    let result = async {
        let snapshot = match reader.snapshot().await {
            Ok(snapshot) => snapshot,
            Err(error) => return unavailable(error),
        };
        let observed_at_ms = now_ms()?;
        read_snapshot(snapshot, catalog, plans, account, observed_at_ms).await
    }
    .await;
    reader.close().await;
    result
}

async fn read_snapshot(
    mut snapshot: NativeSnapshot,
    catalog: &RuntimeCatalog<'_>,
    plans: &Plans,
    account: Option<&AccountId>,
    observed_at_ms: i64,
) -> Read<Source> {
    if !capture::catalog_matches(snapshot.contract(), catalog) {
        return Ok(Err(refuse(
            Reason::Catalog,
            "the inventory's reviewed catalog is not --catalog",
        )));
    }
    let records = match read_records(&mut snapshot).await {
        Ok(Ok(records)) => records,
        Ok(Err(refusal)) => return Ok(Err(refusal)),
        Err(error) => return native_refusal(error),
    };
    let stored = match read_rows(&mut snapshot, plans, account).await {
        Ok(Ok(rows)) => rows,
        Ok(Err(refusal)) => return Ok(Err(refusal)),
        Err(error) => return native_refusal(error),
    };
    let contract = snapshot.contract().clone();
    if let Err(error) = snapshot.finish().await {
        return native_refusal(error);
    }
    let rows = stored
        .iter()
        .map(|row| ScopeRow {
            account: row.account.clone(),
            region: row.region.clone(),
            service: row.service.clone(),
            operation: row.operation.clone(),
            outcome: row.outcome,
        })
        .collect();
    Ok(Ok(Source {
        identity: Identity::Database {
            name: contract.database_name.clone(),
            oid: contract.database_oid,
            observed_at_ms,
        },
        catalog_digest: contract.catalog_digest,
        records,
        rows,
        stored,
        contract: Some(contract),
    }))
}

fn too_large(records: usize) -> Refusal {
    refuse(
        Reason::SourceTooLarge,
        format!(
            "the source holds more than {} records or {} record bytes (read {records}); the report refuses rather than truncate",
            decision::MAX_SOURCE_RECORDS,
            decision::MAX_SOURCE_BYTES
        ),
    )
}

/// Every stored resource, stale rows included, in key order. The reader's
/// page budget also counts tags, which the report's bound does not, so a
/// page over it is read in halves; only `read_step` decides the bound.
async fn read_records(
    snapshot: &mut NativeSnapshot,
) -> Result<Result<Vec<(ResourceKey, Record)>, Refusal>, NativeReadError> {
    let filter = NativeFilter::default();
    let mut records = Vec::new();
    let (mut count, mut bytes) = (0_usize, 0_usize);
    let mut after: Option<ResourceKey> = None;
    loop {
        let page = snapshot
            .page(&filter, after.as_ref(), RESOURCE_PAGE)
            .await?;
        let keys = page.rows.into_iter().map(|row| row.key).collect::<Vec<_>>();
        let mut pending = vec![keys.as_slice()];
        while let Some(chunk) = pending.pop() {
            let mut details = match snapshot
                .details(&filter, chunk, MAX_RESOURCE_BYTES, MAX_DETAIL_PAGE_BYTES)
                .await
            {
                Ok(details) => details,
                Err(NativeReadError::ResourceBudget) if chunk.len() > 1 => {
                    let (first, second) = chunk.split_at(chunk.len() / 2);
                    pending.extend([second, first]);
                    continue;
                }
                Err(error) => return Err(error),
            };
            if details.len() != chunk.len() {
                return Err(NativeReadError::View(inventory_read::StoreError::StoredRow));
            }
            details.sort_unstable_by(|left, right| left.key.cmp(&right.key));
            for resource in details {
                match decision::read_step(count, bytes, resource.record.as_bytes().len()) {
                    Ok(next) => (count, bytes) = next,
                    Err(_) => return Ok(Err(too_large(count))),
                }
                records.push((resource.key, resource.record));
            }
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(records)),
        }
    }
}

fn too_many_scopes() -> Refusal {
    refuse(
        Reason::TooManyScopes,
        format!(
            "the selection has more than {MAX_SCOPES} stored root scopes; narrow it with --account"
        ),
    )
}

/// Every page of the selection's latest root-scope outcomes, keeping the
/// rows of root enumeration operations (as `snapshot_rows` does for a
/// `.snap` file) and counting them against `MAX_SCOPES`.
async fn read_rows(
    snapshot: &mut NativeSnapshot,
    plans: &Plans,
    account: Option<&AccountId>,
) -> Result<Result<Vec<StoredScopeOutcome>, Refusal>, NativeReadError> {
    let roots = plans.root_operations();
    let filter = ScopeOutcomeFilter {
        account,
        region: None,
        operations: &[],
        roots_only: true,
    };
    let mut rows = Vec::new();
    let mut after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(&filter, after.as_deref(), MAX_PAGE_LIMIT)
            .await?;
        rows.extend(
            page.rows
                .into_iter()
                .filter(|row| roots.contains(&(row.service.clone(), row.operation.clone()))),
        );
        if decision::over(rows.len(), MAX_SCOPES) {
            return Ok(Err(too_many_scopes()));
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(Ok(rows)),
        }
    }
}

fn history_invalid(error: impl std::fmt::Display) -> Refusal {
    refuse(Reason::HistoryInvalid, error.to_string())
}

/// `HistoryIndex::build` over `dir` under `--catalog`'s identity, then the
/// one file chosen as of `as_of_local_ms`, read once and digest-checked.
pub(crate) fn read_history(
    dir: &Path,
    as_of_local_ms: i64,
    identity: &SnapshotIdentity<'_>,
    catalog: &RuntimeCatalog<'_>,
    plans: &Plans,
    account: Option<&AccountId>,
    cancel: &CancellationToken,
) -> Result<Source, Refusal> {
    let paths = asof_sql_command::selected_snapshot_paths(dir).map_err(history_invalid)?;
    let index = asof_sql_command::build_history(identity, &paths, 0).map_err(history_invalid)?;
    index
        .with_as_of_bytes(identity, as_of_local_ms, |_, snapshot, bytes| {
            read_snap(snapshot, bytes, catalog, plans, account, cancel)
        })
        .map_err(history_invalid)?
        .ok_or_else(|| {
            refuse(
                Reason::NoSnapshot,
                format!(
                    "no .snap file in {} at or before {as_of_local_ms}",
                    dir.display()
                ),
            )
        })?
}

fn snap_key(row: &q01::ResourceRow<'_>) -> Result<ResourceKey, Refusal> {
    let invalid = |error: inventory_core::inventory::InventoryError| history_invalid(error);
    Ok(ResourceKey {
        account: AccountId::parse(row.key.scope()).map_err(invalid)?,
        region: Region::parse(row.key.location()).map_err(invalid)?,
        kind: Kind::parse(row.key.kind()).map_err(invalid)?,
        id: ResourceId::parse(row.key.id()).map_err(invalid)?,
    })
}

/// Every record of the file (q01 pages) and its sweep coverage entries of
/// root enumeration operations in the selection.
fn read_snap(
    snapshot: &snap::Snapshot<'_>,
    bytes: &[u8],
    catalog: &RuntimeCatalog<'_>,
    plans: &Plans,
    account: Option<&AccountId>,
    cancel: &CancellationToken,
) -> Result<Source, Refusal> {
    let scope = q01::Scope {
        partition: snapshot.identity().partition.as_str(),
        account: None,
        region: None,
    };
    let mut records = Vec::new();
    let (mut count, mut size) = (0_usize, 0_usize);
    let mut after = None;
    loop {
        let page = q01::query(snapshot, catalog, scope, after, q01::MAX_PAGE_SIZE, cancel)
            .map_err(|error| match error {
                q01::RelationError::Query(q01::QueryError::ResourceLimit) => too_large(count),
                other => history_invalid(other),
            })?;
        for row in page.resources() {
            (count, size) =
                decision::read_step(count, size, row.record.len()).map_err(|_| too_large(count))?;
            let record = Record::from_bytes(row.record.to_vec()).map_err(history_invalid)?;
            records.push((snap_key(row)?, record));
        }
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    records.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    let sweep = snapshot
        .section(SectionKind::Sweep)
        .ok_or_else(|| history_invalid("the .snap file has no sweep section"))?;
    let sweep = SweepSnapshot::decode(sweep.bytes).map_err(history_invalid)?;
    let entries = sweep.coverage().iter().map(|entry| ScopeRow {
        account: entry.account().clone(),
        region: entry.region().clone(),
        service: entry.service().clone(),
        operation: entry.operation().clone(),
        outcome: entry.outcome(),
    });
    let rows = snapshot_rows(entries, plans, account);
    if decision::over(rows.len(), MAX_SCOPES) {
        return Err(too_many_scopes());
    }
    Ok(Source {
        identity: Identity::Snapshot {
            sha256: Sha256::digest(bytes).into(),
            finished_at_ms: snapshot.finished_at_ms(),
        },
        catalog_digest: *snapshot.identity().catalog_digest,
        records,
        rows,
        stored: Vec::new(),
        contract: None,
    })
}

mod catalog;
mod ecs;
mod freshness;
mod native;
#[cfg(test)]
mod probes;
mod progress;
mod queries;
mod records;
mod scan;
mod scope_outcomes;
mod snapshot;
mod sweep_evidence;
#[cfg(test)]
mod tests;

pub use ecs::InactiveTaskDefinition;
pub use scan::{
    ParentLink, RecordRef, RecordVisitBounds, RecordVisitError, RecordVisitLimit, Revision,
    SnapshotGeneration,
};
pub(crate) use scope_outcomes::filter_binds as scope_outcome_binds;
pub use scope_outcomes::{
    MAX_SCOPE_KEY_BYTES, MAX_SCOPE_OPERATIONS, ScopeHead, ScopeOutcomeFilter, ScopeOutcomePage,
    StoredScopeOutcome, decode_scope_head, head_matches,
};
pub use sweep_evidence::{LatestScopeObservation, ScopedObservation, SweepMetadata};

use crate::error::StoreError;
use crate::model::{
    DatabaseCounts, EdgeDirection, EdgePage, EdgePageRequest, FRONTIER_BATCH, GraphEdge, GraphNode,
    LodSummary, MAX_PAGE_LIMIT, PageRequest, PendingScopeCounts, ResourceFilter, ResourcePage,
    ResourceRow, ResourceRowPage, ResourceRowSlice, ResourceTag, ScopeCoverageReport,
    ScopeFreshness, ScopeFreshnessReport, ScopeOutcomeCounts, StoredResource, StoredTagObservation,
    next_edge_cursor, next_resource_cursor, next_row_cursor, resource_key, stored_hash,
    validate_page_limit,
};
#[cfg(test)]
use crate::model::{ScopeFreshnessQuery, TagFilter};
use futures_util::{TryStreamExt, stream};
use inventory_core::inventory::{ResourceKey, SqlName, TagCoverage};
use inventory_core::record::{ContentHash, Record};
use sqlx::postgres::{PgPoolOptions, PgRow};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static NEXT_READ_SNAPSHOT_ID: AtomicU64 = AtomicU64::new(1);

async fn configure_connection(
    connection: &mut sqlx::postgres::PgConnection,
    statement_timeout: Option<Duration>,
) -> Result<(), sqlx::Error> {
    sqlx::raw_sql("SET search_path = inventory; SET default_transaction_read_only = on")
        .execute(&mut *connection)
        .await?;
    if let Some(limit) = statement_timeout {
        sqlx::query(
            "SELECT set_config('statement_timeout',$1,false)
                            FROM pg_settings WHERE name='statement_timeout'
                              AND (setting='0' OR setting::bigint > $1::text::bigint)",
        )
        .bind(limit.as_millis().to_string())
        .execute(connection)
        .await?;
    }
    Ok(())
}

pub struct Database {
    pool: PgPool,
}

pub struct Snapshot {
    tx: Transaction<'static, Postgres>,
    tables: BTreeMap<String, SqlName>,
    snapshot_id: u64,
}

impl Database {
    pub async fn open(target: &str) -> Result<Self, StoreError> {
        Self::open_configured(target, 4, std::time::Duration::from_secs(30)).await
    }

    pub async fn open_configured(
        target: &str,
        max_connections: u32,
        acquire_timeout: std::time::Duration,
    ) -> Result<Self, StoreError> {
        Self::open_pool(target, max_connections, acquire_timeout, None).await
    }

    pub async fn open_topology(target: &str, timeout: Duration) -> Result<Self, StoreError> {
        Self::open_pool(target, 1, timeout, Some(timeout)).await
    }

    async fn open_pool(
        target: &str,
        max_connections: u32,
        acquire_timeout: Duration,
        statement_timeout: Option<Duration>,
    ) -> Result<Self, StoreError> {
        if !valid_pool_options(max_connections, acquire_timeout) {
            return Err(StoreError::PostgresOptions);
        }
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .acquire_timeout(acquire_timeout)
            .after_connect(move |connection, _| {
                Box::pin(async move { configure_connection(connection, statement_timeout).await })
            })
            .connect(target)
            .await
            .map_err(open_error)?;
        #[cfg(test)]
        probes::record_pool(&pool);
        let version: Option<Vec<u8>> = match tokio::time::timeout(
            acquire_timeout,
            sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='schema_version'")
                .fetch_optional(&pool),
        )
        .await
        {
            Ok(Ok(version)) => version,
            Ok(Err(error)) => {
                pool.close().await;
                return Err(open_error(error));
            }
            Err(_) => {
                pool.close().await;
                return Err(StoreError::Sql(sqlx::Error::PoolTimedOut));
            }
        };
        if version.as_deref() != Some(b"14".as_slice()) {
            pool.close().await;
            return Err(StoreError::PostgresVersion);
        }
        Ok(Self { pool })
    }

    pub async fn snapshot(&self) -> Result<Snapshot, StoreError> {
        let mut snapshot = self.begin_read_snapshot().await?;
        let supported = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM inventory.metadata
                           WHERE key='schema_version' AND value=$1)",
        )
        .bind(b"14".as_slice())
        .fetch_one(&mut *snapshot.tx)
        .await?;
        if !supported {
            return Err(StoreError::PostgresVersion);
        }
        Ok(snapshot)
    }

    async fn begin_read_snapshot(&self) -> Result<Snapshot, sqlx::Error> {
        let tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;
        let snapshot_id = NEXT_READ_SNAPSHOT_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
                id.checked_add(1).filter(|_| id != 0)
            })
            .map_err(|_| sqlx::Error::Protocol("read snapshot identifier exhausted".to_owned()))?;
        Ok(Snapshot {
            tx,
            tables: BTreeMap::new(),
            snapshot_id,
        })
    }
}

pub(crate) fn valid_pool_options(max_connections: u32, acquire_timeout: Duration) -> bool {
    (1..=32).contains(&max_connections)
        && (Duration::from_millis(1)..=Duration::from_secs(60)).contains(&acquire_timeout)
}

fn open_error(error: sqlx::Error) -> StoreError {
    match error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .as_deref()
    {
        Some("28P01" | "28000") => StoreError::PostgresAuthentication,
        Some("3D000") => StoreError::PostgresDatabase,
        Some("42P01" | "3F000") => StoreError::PostgresSchema,
        _ => StoreError::PostgresConnect,
    }
}

fn row_key(row: &PgRow) -> Result<ResourceKey, StoreError> {
    resource_key([
        row.try_get("account")?,
        row.try_get("region")?,
        row.try_get("kind")?,
        row.try_get("id")?,
    ])
}

fn row_tags(
    row: &PgRow,
) -> Result<(Vec<ResourceTag>, bool, Option<StoredTagObservation>), StoreError> {
    let pairs: Vec<(String, String)> = row.try_get("tag_pairs")?;
    let truncated = pairs.len() > MAX_PAGE_LIMIT;
    let tags = pairs
        .into_iter()
        .take(MAX_PAGE_LIMIT)
        .map(|(key, value)| ResourceTag { key, value })
        .collect();
    let observation = row
        .try_get::<Option<&str>, _>("coverage")?
        .map(|coverage| {
            let inner_coverage = match coverage {
                "complete" => TagCoverage::Complete,
                "partial" => TagCoverage::Partial,
                "failed" => TagCoverage::Failed,
                "unobserved" => TagCoverage::Unobserved,
                _ => return Err(StoreError::StoredRow),
            };
            Ok(StoredTagObservation {
                coverage: inner_coverage,
                observed_at_ms: row.try_get("observed_at")?,
                last_complete_at_ms: row.try_get("last_complete_at")?,
                sweep_id: row.try_get("tag_sweep")?,
                scope_key: row.try_get("tag_scope")?,
            })
        })
        .transpose()?;
    Ok((tags, truncated, observation))
}

fn matching_hash(metadata: &PgRow, detail: &PgRow) -> Result<ContentHash, StoreError> {
    let expected: &[u8] = metadata.try_get("content_hash")?;
    let actual: &[u8] = detail.try_get("content_hash")?;
    if expected != actual {
        return Err(StoreError::StoredRow);
    }
    Ok(ContentHash::from_bytes(stored_hash(expected)?))
}

fn decode_resource(
    key: ResourceKey,
    row: PgRow,
    detail: PgRow,
) -> Result<StoredResource, StoreError> {
    let content_hash = matching_hash(&row, &detail)?;
    let (tags, tags_truncated, tag_observation) = row_tags(&row)?;
    let first_seen_ms: i64 = row.try_get("first_seen")?;
    let last_changed_ms: i64 = row.try_get("last_changed")?;
    if first_seen_ms < 0 || last_changed_ms < 0 {
        return Err(StoreError::StoredRow);
    }
    Ok(StoredResource {
        key,
        name: row.try_get("name")?,
        content_hash,
        record: Record::from_bytes(detail.try_get::<Vec<u8>, _>("record")?)?,
        first_seen_ms,
        last_changed_ms,
        tags,
        tags_truncated,
        tag_observation,
    })
}

async fn decode_resources(
    snapshot: &mut Snapshot,
    rows: Vec<PgRow>,
) -> Result<Vec<StoredResource>, StoreError> {
    let details = records::read(snapshot, &rows, records::Fields::Record).await?;
    rows.into_iter()
        .zip(details)
        .map(|(row, detail)| {
            let key = row_key(&row)?;
            decode_resource(key, row, detail.ok_or(StoreError::StoredRow)?)
        })
        .collect()
}

const ROW_PAGE_BYTES: usize = 10_485_760;

fn row_payload_bytes(key: &ResourceKey, name: Option<&str>, tags: &[ResourceTag]) -> usize {
    let identity_bytes = [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
    .into_iter()
    .map(str::len)
    .sum::<usize>();
    let row_bytes = size_of::<ResourceRow>()
        .saturating_add(identity_bytes)
        .saturating_add(name.map_or(0, str::len));
    tags.iter().fold(row_bytes, |sum, tag| {
        sum.saturating_add(size_of::<ResourceTag>())
            .saturating_add(tag.key.len())
            .saturating_add(tag.value.len())
    })
}

fn decode_keyed_row(row: PgRow, detail: PgRow) -> Result<ResourceRow, StoreError> {
    let record_bytes = usize::try_from(detail.try_get::<i64, _>("record_bytes")?)
        .map_err(|_| StoreError::StoredRow)?;
    let (tags, tags_truncated, tag_observation) = row_tags(&row)?;
    let first_seen_ms: i64 = row.try_get("first_seen")?;
    let last_changed_ms: i64 = row.try_get("last_changed")?;
    if first_seen_ms < 0 || last_changed_ms < 0 {
        return Err(StoreError::StoredRow);
    }
    Ok(ResourceRow {
        key: row_key(&row)?,
        name: row.try_get("name")?,
        content_hash: matching_hash(&row, &detail)?,
        record_bytes,
        first_seen_ms,
        last_changed_ms,
        tags,
        tags_truncated,
        tag_observation,
    })
}

fn decode_rows(
    rows: Vec<PgRow>,
    lengths: &BTreeMap<ResourceKey, usize>,
) -> Result<(Vec<ResourceRow>, bool), StoreError> {
    let (rows_iter, _, truncated) = rows.into_iter().try_fold(
        (Vec::new(), 0_usize, false),
        |(mut result, bytes, truncated), row| {
            if truncated {
                return Ok((result, bytes, true));
            }
            let key = row_key(&row)?;
            let record_bytes = *lengths.get(&key).ok_or(StoreError::StoredRow)?;
            let (tags, tags_truncated, tag_observation) = row_tags(&row)?;
            let name: Option<String> = row.try_get("name")?;
            let first_seen_ms: i64 = row.try_get("first_seen")?;
            let last_changed_ms: i64 = row.try_get("last_changed")?;
            if first_seen_ms < 0 || last_changed_ms < 0 {
                return Err(StoreError::StoredRow);
            }
            let row_bytes = row_payload_bytes(&key, name.as_deref(), &tags);
            let total = bytes.saturating_add(row_bytes);
            if total > ROW_PAGE_BYTES {
                if result.is_empty() {
                    return Err(StoreError::PageBudget);
                }
                return Ok((result, bytes, true));
            }
            let expected: Vec<u8> = row.try_get("content_hash")?;
            result.push(ResourceRow {
                key,
                name,
                content_hash: ContentHash::from_bytes(stored_hash(&expected)?),
                record_bytes,
                first_seen_ms,
                last_changed_ms,
                tags,
                tags_truncated,
                tag_observation,
            });
            Ok::<_, StoreError>((result, total, false))
        },
    )?;
    Ok((rows_iter, truncated))
}

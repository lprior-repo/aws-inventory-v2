//! `aws-inventory snapshot`: the thin I/O shell around `plan`. It reads the
//! stored inventory in one read transaction, reads the clock twice, and
//! publishes through `SnapshotIdentity::publish_new`, whose admission
//! callback lists DIR while holding its lock.

use crate::{asof_sql_command, catalog, cli::SnapshotArgs};
use anyhow::{Context, Result};
use inventory_assessment::snapshot::{
    SnapshotIdentity,
    s08::{Admission, PublishError},
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::TagSource;
use inventory_fleet_core::Partition;
use inventory_read::{
    model::{MAX_PAGE_LIMIT, PageRequest, ResourceFilter},
    pg::{Database, RecordRef, RecordVisitError, ScopeOutcomeFilter, Snapshot},
};
use plan::{Key, Read, Refusal, StoredRecord, StoredRow, StoredScope, StoredTag};
use std::{cell::Cell, convert::Infallible, path::Path, process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

pub(crate) mod plan;

const STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) async fn run(options: SnapshotArgs) -> Result<(String, ExitCode)> {
    crate::signal_watcher::interruptible(&CancellationToken::new(), publish(options)).await
}

async fn publish(options: SnapshotArgs) -> Result<(String, ExitCode)> {
    let catalog_bytes = catalog::read_catalog(&options.catalog)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let partition = match options.partition.as_str() {
        "aws" => Partition::Aws,
        "aws-cn" => Partition::AwsCn,
        "aws-us-gov" => Partition::AwsUsGov,
        _ => anyhow::bail!("invalid partition"),
    };
    let identity = SnapshotIdentity::for_catalog(partition, &runtime);
    let url = std::env::var(&options.database_env)
        .with_context(|| format!("set {} to a PostgreSQL reader URL", options.database_env))?;
    let started_ms = now_ms()?;
    let read = match read(&url).await? {
        Ok(read) => read,
        Err(refusal) => return Ok(plan::report(plan::Outcome::Refused(refusal))),
    };
    let finished_ms = now_ms()?;
    let candidate = match plan::candidate(&read, &catalog_bytes, &identity, started_ms, finished_ms)
    {
        Ok(candidate) => candidate,
        Err(refusal) => return Ok(plan::report(plan::Outcome::Refused(refusal))),
    };
    let name = candidate.file_name();
    let length = u64::try_from(candidate.bytes.len())?;
    let admitted = Cell::new(false);
    let result = identity.publish_new(
        &options.history_dir.join(&name),
        &candidate.bytes,
        candidate.directory_length,
        |locked| {
            admitted.set(true);
            let listing = list(locked, &identity);
            let restates = listing.as_ref().is_some_and(|(_, latest)| {
                plan::restates_latest(&read, &catalog_bytes, &identity, latest)
            });
            plan::admitted(plan::admission(
                listing.map(|(listing, _)| listing),
                restates,
                finished_ms,
                length,
            ))
        },
    );
    let outcome = match result {
        Ok(Admission::Publish) => plan::Outcome::Published(name),
        Ok(Admission::Unchanged) => plan::Outcome::Unchanged,
        Ok(Admission::Refuse(refusal)) => plan::Outcome::Refused(refusal),
        Err(PublishError::Invalid(_)) => plan::Outcome::Refused(Refusal::Invalid),
        Err(PublishError::BeforeRename(error))
            if !admitted.get() && error.kind() == std::io::ErrorKind::WouldBlock =>
        {
            plan::Outcome::Busy
        }
        Err(PublishError::ReleaseFailed(error)) => {
            eprintln!(
                "aws-inventory: {name} is durable but unlocking the directory failed: {error}"
            );
            plan::Outcome::Published(name)
        }
        Err(error) => return Err(error).context("publishing the snapshot"),
    };
    Ok(plan::report(outcome))
}

fn now_ms() -> Result<i64> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .context("the system clock is before 1970")?;
    Ok(i64::try_from(elapsed.as_millis())?)
}

/// `HistoryIndex::build` on the locked listing, with the reader's own file
/// selection; `None` when the reader would reject DIR. `directory` is the
/// path `publish_new` gives for the locked directory itself.
fn list(
    directory: &Path,
    identity: &SnapshotIdentity<'_>,
) -> Option<(plan::Listing, Vec<plan::LatestFile>)> {
    let paths = asof_sql_command::selected_snapshot_paths(directory).ok()?;
    let index = asof_sql_command::build_history(identity, &paths, 0).ok()?;
    let bytes = paths.iter().try_fold(0_u64, |total, path| {
        total.checked_add(std::fs::symlink_metadata(path).ok()?.len())
    })?;
    let latest_finished_ms = index.snapshots().last().map(|file| file.created_at_ms());
    let latest = index
        .snapshots()
        .rev()
        .take_while(|file| Some(file.created_at_ms()) == latest_finished_ms)
        .map(|file| {
            index
                .with_snapshot_id_bytes(identity, file.id(), |_, snapshot, bytes| {
                    plan::latest_file(snapshot, bytes)
                })
                .ok()
                .flatten()
                .flatten()
        })
        .collect::<Option<Vec<_>>>()?;
    let listing = plan::Listing {
        files: paths.len(),
        bytes,
        latest_finished_ms,
    };
    Some((listing, latest))
}

async fn read(url: &str) -> Result<Result<Read, Refusal>> {
    let database = Database::open_topology(url, STATEMENT_TIMEOUT).await?;
    let mut snapshot = match database.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            database.close().await;
            return Err(error.into());
        }
    };
    let read = read_snapshot(&mut snapshot).await;
    let finish = snapshot.finish().await;
    database.close().await;
    crate::command_output::settle(read, finish.map_err(anyhow::Error::from))
}

async fn read_snapshot(snapshot: &mut Snapshot) -> Result<Result<Read, Refusal>> {
    let max_resources = usize::try_from(plan::MAX_RESOURCES)?;
    let catalog = snapshot.reviewed_catalog().await?;
    let mut records = Vec::new();
    let visited = snapshot
        .visit_records_bounded(
            MAX_PAGE_LIMIT,
            max_resources,
            usize::try_from(plan::MAX_SECTION_BYTES)?,
            inventory_core::record::MAX_RECORD_BYTES,
            |record: RecordRef<'_>| -> Result<(), Infallible> {
                records.push(StoredRecord {
                    key: key(record.account, record.region, record.kind, record.id),
                    record: record.record.to_vec(),
                });
                Ok(())
            },
        )
        .await;
    match visited {
        Ok(_) => {}
        Err(RecordVisitError::Limit(_)) => return Ok(Err(Refusal::Bounds)),
        Err(error) => return Err(error.into()),
    }
    let mut rows = Vec::new();
    let mut rows_truncated = false;
    let mut after = None;
    loop {
        let page = snapshot
            .page_row_slice(
                &ResourceFilter::default(),
                PageRequest {
                    limit: MAX_PAGE_LIMIT,
                    after,
                },
            )
            .await?;
        // `page.truncated` also means the page stopped at its byte budget,
        // with `next` set to go on; only a resource's dropped tags lose data.
        rows_truncated |= page.rows.iter().any(|row| row.tags_truncated);
        rows.extend(page.rows.into_iter().map(|row| {
            StoredRow {
                key: key(
                    row.key.account.as_str(),
                    row.key.region.as_str(),
                    row.key.kind.as_str(),
                    row.key.id.as_str(),
                ),
                first_seen_ms: row.first_seen_ms,
                last_changed_ms: row.last_changed_ms,
                tags: row
                    .tags
                    .into_iter()
                    .map(|tag| (tag.key, tag.value))
                    .collect(),
                tag: row.tag_observation.map(|tag| StoredTag {
                    coverage: tag.coverage,
                    observed_at_ms: tag.observed_at_ms,
                    last_complete_at_ms: tag.last_complete_at_ms,
                    producer: if tag.scope_key.is_some() {
                        TagSource::Dedicated
                    } else {
                        TagSource::Inline
                    },
                }),
            }
        }));
        match page.next {
            Some(next) if rows.len() <= max_resources && !rows_truncated => after = Some(next),
            _ => break,
        }
    }
    // Every page of the scope read, folded as it arrives: memory is one
    // page plus the folded map, which refuses past `MAX_SWEEP_COVERAGE`.
    let mut folded = std::collections::BTreeMap::new();
    let mut after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter::default(),
                after.as_deref(),
                MAX_PAGE_LIMIT,
            )
            .await?;
        for scope in page.rows {
            let stored = StoredScope {
                account: scope.account.as_str().to_owned(),
                region: scope.region.as_str().to_owned(),
                service: scope.service.as_str().to_owned(),
                operation: scope.operation.as_str().to_owned(),
                outcome: scope.outcome,
            };
            if let Err(refusal) = plan::fold_scope(&mut folded, stored) {
                return Ok(Err(refusal));
            }
        }
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    Ok(Ok(Read {
        catalog,
        records,
        rows,
        rows_truncated,
        scopes: plan::folded_scopes(folded),
    }))
}

fn key(account: &str, region: &str, kind: &str, id: &str) -> Key {
    Key {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

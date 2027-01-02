use crate::{asof_sql_command, catalog, cli::SnapshotArgs};
use anyhow::{Context, Result};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::{
    model::{MAX_PAGE_LIMIT, PageRequest, ResourceFilter},
    pg::{Database, RecordRef, RecordVisitBounds, ScopeOutcomeFilter, Snapshot},
};
use plan::{Read, Refusal};
use std::{
    cell::Cell, convert::Infallible, io::Write, path::Path, process::ExitCode, time::Duration,
};
use tokio_util::sync::CancellationToken;

mod assemble;
pub(crate) mod plan;

const STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) async fn run(options: SnapshotArgs) -> Result<(String, ExitCode)> {
    crate::signal_watcher::interruptible(&CancellationToken::new(), Box::pin(publish(options)))
        .await
}

async fn publish(options: SnapshotArgs) -> Result<(String, ExitCode)> {
    let catalog_bytes = catalog::read_catalog(&options.catalog)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let identity =
        SnapshotIdentity::for_catalog(crate::cli::parse_partition(&options.partition)?, &runtime);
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
                listing.map(|(item_listing, _)| item_listing),
                restates,
                finished_ms,
                length,
            ))
        },
    );
    let resolution = assemble::publish_outcome(result, admitted.get(), name)
        .context("publishing the snapshot")?;
    if let Some(warning) = resolution.warning {
        writeln!(&mut std::io::stderr().lock(), "{warning}")?;
    }
    Ok(plan::report(resolution.outcome))
}

fn now_ms() -> Result<i64> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .context("the system clock is before 1970")?;
    Ok(assemble::duration_to_ms(elapsed)?)
}

fn list(
    directory: &Path,
    identity: &SnapshotIdentity<'_>,
) -> Option<(plan::Listing, Vec<plan::LatestFile>)> {
    let paths = asof_sql_command::selected_snapshot_paths(directory).ok()?;
    let index = asof_sql_command::build_history(identity, &paths, 0).ok()?;
    let lengths = paths
        .iter()
        .map(|path| std::fs::symlink_metadata(path).ok().map(|meta| meta.len()))
        .collect::<Option<Vec<_>>>()?;
    let (latest_finished_ms, latest_ids) = assemble::latest_snapshot_ids(
        index
            .snapshots()
            .map(|file| (file.id(), file.created_at_ms())),
    );
    let listing = assemble::build_listing(&lengths, latest_finished_ms)?;
    let latest = latest_ids
        .into_iter()
        .map(|id| {
            index
                .with_snapshot_id_bytes(identity, id, |_, snapshot, bytes| {
                    plan::latest_file(snapshot, bytes)
                })
                .ok()
                .flatten()
                .flatten()
        })
        .collect::<Option<Vec<_>>>()?;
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
    crate::command_output::settle(read, finish.map_err(Into::into))
}

async fn read_snapshot(snapshot: &mut Snapshot) -> Result<Result<Read, Refusal>> {
    let max_resources = usize::try_from(plan::MAX_RESOURCES)?;
    let catalog = snapshot.reviewed_catalog().await?;
    let mut records = Vec::new();
    let visited = snapshot
        .visit_records_bounded(
            MAX_PAGE_LIMIT,
            &RecordVisitBounds {
                max_rows: max_resources,
                max_bytes: usize::try_from(plan::MAX_SECTION_BYTES)?,
                max_record_bytes: inventory_core::record::MAX_RECORD_BYTES,
            },
            |record: RecordRef<'_>| -> Result<(), Infallible> {
                records.push(assemble::stored_record(&record));
                Ok(())
            },
        )
        .await;
    if let Err(refusal) = assemble::record_visit_outcome(visited)? {
        return Ok(Err(refusal));
    }
    let mut row_accumulator = assemble::RowAccumulator::new(max_resources);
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
        match row_accumulator.push_page(page) {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    let (rows, rows_truncated) = row_accumulator.into_parts();
    let mut scope_accumulator = assemble::ScopeAccumulator::new();
    let mut next_after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(
                &ScopeOutcomeFilter::default(),
                next_after.as_deref(),
                MAX_PAGE_LIMIT,
            )
            .await?;
        match scope_accumulator.push_page(page) {
            Ok(Some(next)) => next_after = Some(next),
            Ok(None) => break,
            Err(refusal) => return Ok(Err(refusal)),
        }
    }
    Ok(Ok(Read {
        catalog,
        records,
        rows,
        rows_truncated,
        scopes: scope_accumulator.into_scopes(),
    }))
}

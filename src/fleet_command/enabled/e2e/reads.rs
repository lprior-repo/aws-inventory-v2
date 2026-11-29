use std::{future::Future, time::Instant};

use anyhow::{Context, Result, ensure};
use futures_util::{StreamExt, TryStreamExt, future::BoxFuture, stream};
use inventory_read::{PageBudget, QuerySpec, Reader};
use sqlx::{Connection, PgConnection};
use tokio_util::sync::CancellationToken;

use super::super::{Collected, elapsed_ms};
use super::{
    Prepared,
    report::{AccountCheck, AccountExport, E2eReport},
};

pub(super) async fn analyze(prepared: &Prepared, cancel: &CancellationToken) -> Result<()> {
    let mut connection = cancellable(cancel, async {
        Ok(tokio::time::timeout(
            prepared.reader.acquire_timeout,
            PgConnection::connect(&prepared.database_url),
        )
        .await??)
    })
    .await?;
    let deadline = prepared
        .reader
        .statement_timeout
        .checked_add(prepared.reader.acquire_timeout)
        .context("statistics deadline overflow")?;
    let result = cancellable(cancel, async {
        tokio::time::timeout(deadline, async {
        sqlx::query(
            "SELECT set_config('statement_timeout',$1,false),set_config('lock_timeout',$2,false)",
        )
        .bind(format!(
            "{}ms",
            prepared.reader.statement_timeout.as_millis()
        ))
        .bind(format!("{}ms", prepared.reader.acquire_timeout.as_millis()))
        .execute(&mut connection)
        .await?;
            let permitted: bool = sqlx::query_scalar("SELECT pg_has_role(current_user, datdba, 'USAGE') OR (has_table_privilege('inventory.resources','MAINTAIN') AND has_table_privilege('inventory.tags','MAINTAIN')) FROM pg_database WHERE datname=current_database()")
            .fetch_one(&mut connection).await?;
            ensure!(permitted, "statistics refresh requires database ownership or MAINTAIN on resources and tags; use --skip-analyze to retain existing statistics");
        sqlx::query("ANALYZE inventory.resources, inventory.tags")
            .execute(&mut connection)
            .await?;
        Ok::<(), anyhow::Error>(())
        }).await.context("statistics refresh exceeded client deadline")?
    })
    .await;
    // A disconnected ANALYZE cannot delay report generation indefinitely even
    // when the network fails during shutdown. Server statement_timeout remains.
    let closed = tokio::time::timeout(prepared.reader.acquire_timeout, connection.close()).await;
    result?;
    closed.context("closing statistics connection exceeded deadline")??;
    Ok(())
}

pub(super) async fn open(prepared: &Prepared, cancel: &CancellationToken) -> Result<Reader> {
    let deadline = prepared
        .reader
        .statement_timeout
        .checked_add(prepared.reader.acquire_timeout)
        .context("reader startup deadline overflow")?;
    cancellable(cancel, async {
        Ok(tokio::time::timeout(
            deadline,
            Reader::open(&prepared.database_url, prepared.reader),
        )
        .await
        .context("reader initialization exceeded client deadline")??)
    })
    .await
}

pub(super) async fn verify_and_export(
    reader: &Reader,
    collected: &Collected,
    prepared: &Prepared,
    cancel: &CancellationToken,
    skip_export: bool,
    started: Instant,
    report: &mut E2eReport,
) -> Result<()> {
    let width = usize::try_from(prepared.reader.max_connections)?;
    let digest = collected.catalog_digest.as_str();
    let phase = Instant::now();
    // Owned account IDs and a concrete Send boundary avoid higher-ranked
    // borrowed async-fn lifetimes in the dispatcher. Mapping stays lazy: at
    // most `width` of these cold postprocessing jobs are allocated.
    let checks = stream::iter(collected.accounts.iter().cloned())
        .map(|account| -> BoxFuture<'_, Result<AccountCheck>> {
            Box::pin(async move { check(reader, &account, digest, cancel).await })
        })
        .buffer_unordered(width)
        .try_collect::<Vec<_>>()
        .await;
    report.phases.read_probe_ms = elapsed_ms(phase);
    report.account_checks = checks?;
    report
        .account_checks
        .sort_unstable_by(|left, right| left.account.cmp(&right.account));
    report.sql_ready = true;
    report.phases.time_until_sql_ready_ms = Some(elapsed_ms(started));
    if skip_export {
        return Ok(());
    }
    export_all(reader, collected, prepared, cancel, report).await
}

async fn export_all(
    reader: &Reader,
    collected: &Collected,
    prepared: &Prepared,
    cancel: &CancellationToken,
    report: &mut E2eReport,
) -> Result<()> {
    let width = usize::try_from(prepared.reader.max_connections)?;
    let digest = collected.catalog_digest.as_str();
    report.failed_phase = Some("export");
    let phase = Instant::now();
    super::files::create_directory(&prepared.directory.join("exports")).await?;
    let stop = cancel.child_token();
    let stopping = &stop;
    // On one failure, cancel the other exporters and await their cleanup. Keep
    // every successfully published receipt, including concurrent completions.
    let (exports, failure) = stream::iter(collected.accounts.iter().cloned())
        .map(|account| -> BoxFuture<'_, Result<AccountExport>> {
            Box::pin(async move { export(reader, &account, prepared, digest, stopping).await })
        })
        .buffer_unordered(width)
        .fold((Vec::new(), None), |(mut receipts, mut failure), result| {
            match result {
                Ok(receipt) => receipts.push(receipt),
                Err(error) => {
                    if failure.is_none() {
                        failure = Some(error);
                    }
                    stop.cancel();
                }
            }
            std::future::ready((receipts, failure))
        })
        .await;
    report.phases.export_ms = elapsed_ms(phase);
    report.exports = exports;
    report
        .exports
        .sort_unstable_by(|left, right| left.account.cmp(&right.account));
    if let Some(error) = failure {
        return Err(error);
    }
    ensure!(
        report.exports.len() == collected.accounts.len(),
        "export account count mismatch"
    );
    report.export_complete = true;
    Ok(())
}

async fn check(
    reader: &Reader,
    account: &str,
    digest: &str,
    cancel: &CancellationToken,
) -> Result<AccountCheck> {
    let started = Instant::now();
    let query = reader.prepare(QuerySpec {
        account: Some(account.to_owned()),
        ..QuerySpec::default()
    })?;
    let mut snapshot = reader.snapshot(&query, cancel).await?;
    ensure!(
        snapshot.catalog_digest() == digest,
        "SQL reader catalog differs from collected catalog"
    );
    let page = snapshot
        .page(
            None,
            PageBudget {
                max_rows: 1,
                max_bytes: 1_048_576,
            },
            cancel,
        )
        .await?;
    snapshot.finish(cancel).await?;
    let check = AccountCheck {
        account: account.to_owned(),
        readable: true,
        sample_rows: page.rows.len(),
        has_more: page.next.is_some(),
        contract: page.contract,
        elapsed_ms: elapsed_ms(started),
    };
    Ok(check)
}

async fn export(
    reader: &Reader,
    account: &str,
    prepared: &Prepared,
    digest: &str,
    cancel: &CancellationToken,
) -> Result<AccountExport> {
    ensure!(!cancel.is_cancelled(), "account export cancelled");
    let query = reader.prepare(QuerySpec {
        account: Some(account.to_owned()),
        ..QuerySpec::default()
    })?;
    let file = format!("exports/{account}.jsonl");
    let summary = reader
        .export(
            &query,
            &prepared.directory.join(&file),
            prepared.export,
            cancel,
        )
        .await?;
    ensure!(
        summary.catalog_digest == digest,
        "export catalog differs from collected catalog"
    );
    Ok(AccountExport {
        account: account.to_owned(),
        file,
        summary,
    })
}

async fn cancellable<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => anyhow::bail!("end-to-end postprocessing cancelled"),
        result = work => result,
    }
}

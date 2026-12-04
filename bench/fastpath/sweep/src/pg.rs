//! PostgreSQL sink: schema, the writer that streams batches with binary COPY,
//! and the one transaction that finishes a sweep.

use crate::chain::{Batch, ChainResult};
use crate::schedule::module_of;
use crate::{Error, Result};
use bytes::Bytes;
use fastpath::OpEntry;
use futures_util::SinkExt;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_postgres::config::SslMode;
use tokio_postgres::{Client, Connection, NoTls};

pub const SCHEMA: &str = "fastsweep";
/// PGCOPY trailer: field count -1.
const TRAILER: [u8; 2] = (-1i16).to_be_bytes();

const SWEEPS_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.sweeps (\
    id bigserial PRIMARY KEY, account text, started_at timestamptz NOT NULL DEFAULT now(), \
    finished_at timestamptz, status text NOT NULL, regions text[] NOT NULL DEFAULT '{}', \
    resources int8 NOT NULL DEFAULT 0, requests int8 NOT NULL DEFAULT 0, \
    retries int8 NOT NULL DEFAULT 0, wall_ms int8 NOT NULL DEFAULT 0, report jsonb)";

const OUTCOMES_DDL: &str = "CREATE TABLE IF NOT EXISTS fastsweep.outcomes (\
    sweep_id int8 NOT NULL, service text NOT NULL, operation text NOT NULL, region text NOT NULL, \
    status text NOT NULL, error_code text, pages int4 NOT NULL, rows int8 NOT NULL, \
    bytes int8 NOT NULL, retries int4 NOT NULL, ms int8 NOT NULL)";

const OUTCOME_INSERT: &str = "INSERT INTO fastsweep.outcomes (sweep_id, service, operation, region, \
    status, error_code, pages, rows, bytes, retries, ms) \
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)";

/// Qualified table name of an operation: `fastsweep.<table>`.
pub fn table_name(entry: &OpEntry) -> String {
    format!("{SCHEMA}.{}", entry.meta.table)
}

fn db(e: tokio_postgres::Error) -> Error {
    Error::Database(e.to_string())
}

/// Opens a connection. `sslmode=prefer` (the default) uses TLS when roots are
/// available and falls back to plaintext otherwise. `require` without roots is an error.
pub async fn connect(url: &str, tls: Option<Arc<rustls::ClientConfig>>) -> Result<Client> {
    let config: tokio_postgres::Config = url
        .parse()
        .map_err(|_| Error::Database("invalid database URL".into()))?;
    let mode = config.get_ssl_mode();
    match tls {
        Some(cfg) if mode != SslMode::Disable => {
            let connector = tokio_postgres_rustls::MakeRustlsConnect::new((*cfg).clone());
            let (client, connection) = config.connect(connector).await.map_err(db)?;
            spawn_connection(connection);
            Ok(client)
        }
        None if mode == SslMode::Require => Err(Error::Database(
            "sslmode=require but no TLS roots are available (pass --ca-file)".into(),
        )),
        _ => {
            let (client, connection) = config.connect(NoTls).await.map_err(db)?;
            spawn_connection(connection);
            Ok(client)
        }
    }
}

fn spawn_connection<S, T>(connection: Connection<S, T>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        // Errors surface through the client's next call; nothing to add here.
        let _ = connection.await;
    });
}

/// Creates the schema and every table and `_current` view, then inserts the
/// sweep row with status `running`. Returns its id.
pub async fn setup(control: &Client, ops: &[&'static OpEntry]) -> Result<i64> {
    control
        .batch_execute("CREATE SCHEMA IF NOT EXISTS fastsweep")
        .await
        .map_err(db)?;
    control.batch_execute(SWEEPS_DDL).await.map_err(db)?;
    control.batch_execute(OUTCOMES_DDL).await.map_err(db)?;
    for entry in ops {
        control
            .batch_execute(&(entry.create_table)(&table_name(entry)))
            .await
            .map_err(db)?;
    }
    for entry in ops {
        let table = table_name(entry);
        let view = format!(
            "CREATE OR REPLACE VIEW {table}_current AS SELECT * FROM {table} \
             WHERE sweep_id = (SELECT max(id) FROM fastsweep.sweeps \
             WHERE status IN ('complete', 'partial'))"
        );
        control.batch_execute(&view).await.map_err(db)?;
    }
    let row = control
        .query_one(
            "INSERT INTO fastsweep.sweeps (status) VALUES ('running') RETURNING id",
            &[],
        )
        .await
        .map_err(db)?;
    row.try_get::<_, i64>(0).map_err(db)
}

/// Writer task: one binary COPY per batch, in the open transaction. The client
/// is shared so the caller can still roll back after the writer ends. The
/// receiver is dropped on error, so chains fail their next send instead of waiting.
pub async fn write(client: Arc<Client>, mut rx: mpsc::Receiver<Batch>) -> Result<u64> {
    let mut batches = 0_u64;
    while let Some(batch) = rx.recv().await {
        write_batch(&client, batch).await?;
        batches += 1;
    }
    Ok(batches)
}

async fn write_batch(client: &Client, batch: Batch) -> Result<()> {
    let table = table_name(batch.entry);
    let statement = (batch.entry.copy_statement)(&table);
    let sink = client
        .copy_in::<_, Bytes>(statement.as_str())
        .await
        .map_err(db)?;
    let mut sink = std::pin::pin!(sink);
    sink.send(Bytes::from(batch.bytes)).await.map_err(db)?;
    sink.send(Bytes::from_static(&TRAILER)).await.map_err(db)?;
    let stored = sink.as_mut().finish().await.map_err(db)?;
    if stored != batch.rows {
        return Err(Error::Database(format!(
            "COPY into {table} stored {stored} rows, expected {}",
            batch.rows
        )));
    }
    Ok(())
}

/// What the final transaction writes.
pub struct Finish<'a> {
    pub sweep_id: i64,
    /// `complete` or `partial`.
    pub status: &'static str,
    pub account: Option<&'a str>,
    pub regions: &'a [String],
    pub resources: i64,
    pub requests: i64,
    pub retries: i64,
    pub wall_ms: i64,
    pub report: serde_json::Value,
    /// Every chain result; only the recorded ones become outcome rows.
    pub outcomes: &'a [ChainResult],
    /// Complete sweeps to keep.
    pub keep: i64,
}

/// Opens the transaction the writer's COPYs run in.
pub async fn begin(writer: &Client) -> Result<()> {
    writer.batch_execute("BEGIN").await.map_err(db)
}

/// Outcomes, the sweep row, and retention, inside the open transaction. The
/// caller commits. Sweeps older than the oldest of the last `keep` complete
/// sweeps are deleted.
pub async fn finalize(writer: &Client, f: &Finish<'_>) -> Result<()> {
    for outcome in f.outcomes.iter().filter(|o| o.record) {
        let service = module_of(outcome.entry);
        let error_code = outcome.error_code.as_deref();
        let pages = i32::try_from(outcome.pages).unwrap_or(i32::MAX);
        let retries = i32::try_from(outcome.retries).unwrap_or(i32::MAX);
        let rows = i64::try_from(outcome.rows).unwrap_or(i64::MAX);
        let bytes = i64::try_from(outcome.bytes).unwrap_or(i64::MAX);
        let ms = i64::try_from(outcome.elapsed.as_millis()).unwrap_or(i64::MAX);
        writer
            .execute(
                OUTCOME_INSERT,
                &[
                    &f.sweep_id,
                    &service,
                    &outcome.entry.meta.operation,
                    &outcome.region,
                    &outcome.status.as_str(),
                    &error_code,
                    &pages,
                    &rows,
                    &bytes,
                    &retries,
                    &ms,
                ],
            )
            .await
            .map_err(db)?;
    }
    writer
        .execute(
            "UPDATE fastsweep.sweeps SET status = $2, finished_at = now(), account = $3, \
             regions = $4, resources = $5, requests = $6, retries = $7, wall_ms = $8, report = $9 \
             WHERE id = $1",
            &[
                &f.sweep_id,
                &f.status,
                &f.account,
                &f.regions,
                &f.resources,
                &f.requests,
                &f.retries,
                &f.wall_ms,
                &f.report,
            ],
        )
        .await
        .map_err(db)?;
    prune(writer, f.keep).await
}

async fn prune(writer: &Client, keep: i64) -> Result<()> {
    let kept: Vec<i64> = writer
        .query(
            "SELECT id FROM fastsweep.sweeps WHERE status IN ('complete', 'partial') \
             ORDER BY id DESC LIMIT $1",
            &[&keep],
        )
        .await
        .map_err(db)?
        .iter()
        .map(|row| row.get(0))
        .collect();
    let Some(&oldest) = kept.last() else {
        return Ok(());
    };
    if i64::try_from(kept.len()).unwrap_or(i64::MAX) < keep {
        return Ok(());
    }
    let mut tables: Vec<String> = fastpath::ops::ALL.iter().map(|e| table_name(e)).collect();
    tables.push(format!("{SCHEMA}.outcomes"));
    for table in tables {
        writer
            .execute(
                &format!("DELETE FROM {table} WHERE sweep_id < $1"),
                &[&oldest],
            )
            .await
            .map_err(db)?;
    }
    writer
        .execute(
            "DELETE FROM fastsweep.sweeps WHERE id < $1 AND status <> 'running'",
            &[&oldest],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// Rolls back the open transaction, if there is one.
pub async fn rollback(writer: &Client) {
    // Nothing to roll back when BEGIN never ran; the error says so and is ignored.
    let _ = writer.batch_execute("ROLLBACK").await;
}

/// Marks a sweep failed on the control connection, outside any transaction.
pub async fn mark_failed(control: &Client, sweep_id: i64, message: &str) -> Result<()> {
    let report = serde_json::json!({ "error": message });
    control
        .execute(
            "UPDATE fastsweep.sweeps SET status = 'failed', finished_at = now(), report = $2 WHERE id = $1",
            &[&sweep_id, &report],
        )
        .await
        .map_err(db)?;
    Ok(())
}

/// Commits the open transaction.
pub async fn commit(writer: &Client) -> Result<()> {
    writer.batch_execute("COMMIT").await.map_err(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{Batch, ChainResult, Status};
    use fastpath::copy::{CopyBuf, row_prefix};
    use std::time::Duration;

    const ECR_PAGE: &str = r#"{"repositories":[{"repositoryName":"a","repositoryArn":"arn:x","createdAt":1700000000.5},{"repositoryName":"b\"q","createdAt":1700000001},{"repositoryName":"c"}]}"#;

    fn ecr() -> &'static OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| {
                e.meta.operation == "DescribeRepositories"
                    && e.meta.service_endpoint_prefix == "api.ecr"
            })
            .expect("ecr DescribeRepositories")
    }

    /// Decodes `page` with the generated decoder, exactly as a chain does.
    fn batch_for(sweep_id: i64, page: &str) -> Batch {
        let entry = ecr();
        let mut buf = CopyBuf::with_capacity(1024);
        let mut token = Vec::new();
        let prefix = row_prefix(sweep_id, "us-east-1");
        (entry.decode_page)(page.as_bytes(), &mut buf, &mut token, &prefix).expect("decode page");
        Batch {
            entry,
            bytes: buf.buf,
            rows: buf.rows,
        }
    }

    fn outcome(sweep_id: i64) -> ChainResult {
        ChainResult {
            entry: ecr(),
            region: "us-east-1".into(),
            record: true,
            status: Status::Ok,
            error_code: None,
            requests: 1,
            pages: 1,
            rows: 3,
            bytes: 100,
            retries: 0,
            elapsed: Duration::from_millis(7),
            captured: vec![format!("sweep {sweep_id}")],
        }
    }

    /// One complete sweep: setup, COPY through the writer, finish, commit.
    async fn complete_sweep(url: &str, keep: i64) -> i64 {
        let control = connect(url, None).await.expect("control");
        let sweep_id = setup(&control, fastpath::ops::ALL).await.expect("setup");
        let writer = Arc::new(connect(url, None).await.expect("writer"));
        begin(&writer).await.expect("begin");
        let (tx, rx) = mpsc::channel(4);
        tx.send(batch_for(sweep_id, ECR_PAGE)).await.expect("send");
        drop(tx);
        assert_eq!(write(writer.clone(), rx).await.expect("write"), 1);
        let regions = vec!["us-east-1".to_owned()];
        let results = vec![outcome(sweep_id)];
        let finish = Finish {
            sweep_id,
            status: "complete",
            account: Some("123456789012"),
            regions: &regions,
            resources: 3,
            requests: 1,
            retries: 0,
            wall_ms: 5,
            report: serde_json::json!({ "sweep": sweep_id }),
            outcomes: &results,
            keep,
        };
        finalize(&writer, &finish).await.expect("finalize");
        commit(&writer).await.expect("commit");
        sweep_id
    }

    async fn count(client: &Client, sql: &str) -> i64 {
        client.query_one(sql, &[]).await.expect("count").get(0)
    }

    /// Needs a scratch PostgreSQL database; the schema is dropped first. Example:
    /// `FASTSWEEP_TEST_DATABASE_URL='postgres://u@localhost/scratch?sslmode=disable'
    /// cargo test -p sweep -- --ignored writer_loads`
    #[tokio::test]
    #[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
    async fn writer_loads_one_transaction_and_views_follow_the_latest_complete_sweep() {
        let url =
            std::env::var("FASTSWEEP_TEST_DATABASE_URL").expect("set FASTSWEEP_TEST_DATABASE_URL");
        let control = connect(&url, None).await.expect("connect");
        control
            .batch_execute("DROP SCHEMA IF EXISTS fastsweep CASCADE")
            .await
            .expect("reset");
        drop(control);

        let first = complete_sweep(&url, 1).await;
        let control = connect(&url, None).await.expect("connect");
        assert_eq!(
            count(
                &control,
                "SELECT count(*) FROM fastsweep.ecr_describe_repositories_current"
            )
            .await,
            3
        );

        // A sweep that fails rolls back: its rows never appear and the row is marked failed.
        let failed = setup(&control, fastpath::ops::ALL).await.expect("setup");
        let writer = Arc::new(connect(&url, None).await.expect("writer"));
        begin(&writer).await.expect("begin");
        let (tx, rx) = mpsc::channel(4);
        tx.send(batch_for(failed, ECR_PAGE)).await.expect("send");
        drop(tx);
        write(writer.clone(), rx).await.expect("write");
        rollback(&writer).await;
        mark_failed(&control, failed, "boom")
            .await
            .expect("mark failed");
        assert_eq!(
            count(&control, &format!("SELECT count(*) FROM fastsweep.ecr_describe_repositories WHERE sweep_id = {failed}")).await,
            0
        );
        assert_eq!(
            count(
                &control,
                "SELECT count(*) FROM fastsweep.ecr_describe_repositories_current"
            )
            .await,
            3
        );

        // With --keep 1, the next complete sweep replaces the view and prunes older rows.
        let third = complete_sweep(&url, 1).await;
        assert!(third > first);
        assert_eq!(
            count(
                &control,
                "SELECT count(*) FROM fastsweep.ecr_describe_repositories_current"
            )
            .await,
            3
        );
        assert_eq!(
            count(&control, &format!("SELECT count(*) FROM fastsweep.ecr_describe_repositories WHERE sweep_id = {first}")).await,
            0,
            "the older complete sweep was pruned"
        );
        assert_eq!(
            count(&control, "SELECT count(*) FROM fastsweep.sweeps").await,
            1
        );
        assert_eq!(
            count(&control, "SELECT count(*) FROM fastsweep.outcomes").await,
            1
        );
        let status: String = control
            .query_one("SELECT status FROM fastsweep.sweeps", &[])
            .await
            .expect("row")
            .get(0);
        assert_eq!(status, "complete");
    }
}

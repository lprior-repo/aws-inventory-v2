//! Writers: connections that load batches into the operation tables with binary COPY.
//!
//! Each writer owns one connection, sets its statement timeout once, and waits until
//! setup is ready. It then takes batches from the shared queue. Batches for the same
//! table that are already queued go into one COPY: the first batch keeps its PGCOPY
//! header, the others are sent without theirs, and one trailer ends the stream. Each
//! COPY is its own autocommit transaction, so the rows stay invisible until the sweep's
//! final transaction moves a scope to this sweep.

use super::conn::{SslChoice, connect, db};
use super::{literal, table_name};
use crate::chain::{Batch, BufferPool, Stop};
use crate::{Error, Result};
use bytes::Buf;
use fastpath::copy::HEADER;
use futures_util::SinkExt;
use rustls::ClientConfig;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_postgres::{Client, Config};

/// PGCOPY trailer: field count -1.
const TRAILER: [u8; 2] = (-1i16).to_be_bytes();
/// Statement timeout of a writer connection: one COPY.
const WRITER_STATEMENT_TIMEOUT: &str = "120s";
/// Queued bytes merged into one COPY at most.
const MERGE_LIMIT: usize = 16 << 20;

/// Where setup stands. Writers wait until it is no longer `Pending`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    Pending,
    Ready,
    Failed,
}

/// What a writer needs to open its own connection.
#[derive(Clone)]
pub struct Writers {
    pub config: Config,
    pub choice: SslChoice,
    pub tls: Option<Arc<ClientConfig>>,
    pub count: usize,
}

/// The queue of batches. Every writer holds a clone of the receiver: an MPMC channel,
/// so no lock is held while a writer waits for work.
pub type Queue = async_channel::Receiver<Batch>;

/// Starts the writers. Each one connects, then waits for `ready`. Their results are the
/// rows each one stored. A writer that fails sends `Stop::Aborted` at once, so the
/// chains stop instead of filling the queue for a writer that is gone.
pub fn spawn(
    writers: &Writers,
    sweep_id: i64,
    queue: Queue,
    ready: watch::Receiver<Setup>,
    pool: Arc<BufferPool>,
    stop: watch::Sender<Stop>,
) -> Vec<JoinHandle<Result<u64>>> {
    (0..writers.count)
        .enumerate()
        .map(|(index, _)| {
            let work = run(
                writers.config.clone(),
                sweep_id,
                super::writer_fence_key(sweep_id, index),
                writers.choice,
                writers.tls.clone(),
                queue.clone(),
                ready.clone(),
                pool.clone(),
            );
            let stop = stop.clone();
            tokio::spawn(async move {
                let result = work.await;
                if result.is_err() {
                    stop.send_if_modified(|s| {
                        let changed = *s == Stop::Run;
                        if changed {
                            *s = Stop::Aborted;
                        }
                        changed
                    });
                }
                result
            })
        })
        .collect()
}

async fn run(
    config: Config,
    sweep_id: i64,
    fence_key: i64,
    choice: SslChoice,
    tls: Option<Arc<ClientConfig>>,
    queue: Queue,
    mut ready: watch::Receiver<Setup>,
    pool: Arc<BufferPool>,
) -> Result<u64> {
    let client = connect(&config, choice, tls).await?;
    client
        .batch_execute(&format!(
            "SET statement_timeout = {}",
            literal(WRITER_STATEMENT_TIMEOUT)
        ))
        .await
        .map_err(db)?;
    client
        .execute("SELECT pg_advisory_lock($1)", &[&fence_key])
        .await
        .map_err(db)?;
    let state: Setup = *ready
        .wait_for(|s| *s != Setup::Pending)
        .await
        .map_err(|_| Error::Database("setup ended without a result".into()))?;
    if state == Setup::Failed {
        return Err(Error::Database(
            "schema setup failed; no rows were written".into(),
        ));
    }
    writer_loop(&client, &queue, &pool, sweep_id).await
}

async fn writer_loop(
    client: &Client,
    queue: &Queue,
    pool: &BufferPool,
    sweep_id: i64,
) -> Result<u64> {
    let mut written = 0_u64;
    // A batch for another table that was taken while merging. It starts the next COPY.
    let mut carry: Option<Batch> = None;
    loop {
        let first = match carry.take() {
            Some(batch) => batch,
            None => match queue.recv().await {
                Ok(batch) => batch,
                Err(_) => return Ok(written),
            },
        };
        let mut bytes = first.bytes.len();
        let table = first.entry.meta.table;
        let mut group = vec![first];
        while bytes < MERGE_LIMIT {
            match queue.try_recv() {
                Ok(next) if next.entry.meta.table == table => {
                    bytes += next.bytes.len();
                    group.push(next);
                }
                Ok(next) => {
                    carry = Some(next);
                    break;
                }
                Err(_) => break,
            }
        }
        written += copy_group(client, group, pool, sweep_id).await?;
    }
}

/// One binary COPY for batches of one table. Returns the rows stored.
async fn copy_group(
    client: &Client,
    group: Vec<Batch>,
    pool: &BufferPool,
    sweep_id: i64,
) -> Result<u64> {
    let first = group
        .first()
        .ok_or_else(|| Error::Database("empty COPY group".into()))?;
    let table = table_name(first.entry);
    let statement = (first.entry.copy_statement)(&table);
    let expected: u64 = group.iter().map(|b| b.rows).sum();
    // Keep a row-level lock in the same transaction as COPY. Failure marking and
    // the next sweep's abandoned-row update both conflict with FOR SHARE, so they
    // cannot race a backend that is still able to commit this COPY.
    client.batch_execute("BEGIN").await.map_err(db)?;
    client
        .query_one(
            "SELECT status FROM fastsweep.sweeps WHERE id = $1 AND status = 'running' FOR SHARE",
            &[&sweep_id],
        )
        .await
        .map_err(db)?;
    let sink = client
        .copy_in::<_, SharedBuf>(statement.as_str())
        .await
        .map_err(db)?;
    let mut sink = std::pin::pin!(sink);
    // Each batch's budget stays held until its bytes have been written and returned.
    let mut held = Vec::with_capacity(group.len());
    let mut parts = Vec::with_capacity(group.len());
    for (index, batch) in group.into_iter().enumerate() {
        let skip = if index == 0 { 0 } else { HEADER.len() };
        let data = Arc::new(batch.bytes);
        sink.send(SharedBuf {
            data: Arc::clone(&data),
            pos: skip,
        })
        .await
        .map_err(db)?;
        parts.push(data);
        held.push(batch.budget);
    }
    sink.send(SharedBuf {
        data: Arc::new(TRAILER.to_vec()),
        pos: 0,
    })
    .await
    .map_err(db)?;
    let stored = sink.as_mut().finish().await.map_err(db)?;
    client.batch_execute("COMMIT").await.map_err(db)?;
    for part in parts {
        if let Some(buf) = Arc::into_inner(part) {
            pool.give(buf);
        }
    }
    drop(held);
    if stored != expected {
        return Err(Error::Database(format!(
            "COPY into {table} stored {stored} rows, expected {expected}"
        )));
    }
    Ok(expected)
}

/// Payload for one COPY part. `Buf` over a shared vector, so the writer can take the
/// vector back when the COPY has been written.
pub struct SharedBuf {
    data: Arc<Vec<u8>>,
    pos: usize,
}

#[cfg(test)]
impl SharedBuf {
    pub fn for_test(data: Vec<u8>) -> Self {
        Self {
            data: Arc::new(data),
            pos: 0,
        }
    }
}

impl Buf for SharedBuf {
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn chunk(&self) -> &[u8] {
        self.data.get(self.pos..).unwrap_or(&[])
    }

    fn advance(&mut self, cnt: usize) {
        self.pos = self.pos.saturating_add(cnt).min(self.data.len());
    }
}

/// Test helper: runs writers over `batches` until the queue closes, and returns the rows
/// they stored. `ready` must already hold a final state.
#[cfg(test)]
pub async fn write_all(
    writers: &Writers,
    sweep_id: i64,
    batches: Vec<Batch>,
    ready: watch::Receiver<Setup>,
    pool: Arc<BufferPool>,
) -> Result<u64> {
    let (tx, rx) = async_channel::bounded(batches.len().max(1));
    for batch in batches {
        tx.send(batch)
            .await
            .map_err(|_| Error::Database("queue closed".into()))?;
    }
    drop(tx);
    let queue: Queue = rx;
    let (stop, _) = watch::channel(Stop::Run);
    let mut total = 0;
    for task in spawn(writers, sweep_id, queue, ready, pool, stop) {
        total += task
            .await
            .map_err(|_| Error::Database("writer panicked".into()))??;
    }
    Ok(total)
}

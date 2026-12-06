//! Local recovery checkpoints. AWS, not this database, authorizes any deletion.

use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use tokio::{
    sync::{mpsc, oneshot},
    task::{self, JoinHandle},
};

use crate::model::{Kind, Manifest};

const QUEUE: usize = 512;
const BATCH: usize = 128;
const SCHEMA: i64 = 1;
const SCHEMA_SQL: &str = "
    CREATE TABLE fixture (key INTEGER PRIMARY KEY CHECK (key = 1), manifest TEXT NOT NULL) STRICT;
    CREATE TABLE resources (
        name TEXT PRIMARY KEY NOT NULL,
        kind TEXT NOT NULL,
        state TEXT NOT NULL DEFAULT 'planned' CHECK (state IN (
            'planned', 'applying', 'apply_acknowledged', 'present',
            'deleting', 'delete_acknowledged', 'absent'
        )),
        updated_at INTEGER NOT NULL DEFAULT (unixepoch())
    ) STRICT, WITHOUT ROWID;
";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Applying,
    ApplyAcknowledged,
    Present,
    Deleting,
    DeleteAcknowledged,
    Absent,
}

impl Stage {
    const fn label(self) -> &'static str {
        match self {
            Self::Applying => "applying",
            Self::ApplyAcknowledged => "apply_acknowledged",
            Self::Present => "present",
            Self::Deleting => "deleting",
            Self::DeleteAcknowledged => "delete_acknowledged",
            Self::Absent => "absent",
        }
    }
}

enum Mutation {
    Resource { name: String, stage: Stage },
    Kind { kind: Kind, stage: Stage },
}

struct Pending {
    mutation: Mutation,
    committed: oneshot::Sender<()>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecoveryProbe {
    Untouched,
    SettlingCreate,
    Touched,
}

struct Recovery {
    probe: HashMap<String, RecoveryProbe>,
    ambiguous_create: bool,
    pending_delete: bool,
}

pub(crate) struct Ledger {
    queue: mpsc::Sender<Pending>,
    recovery: Recovery,
    writer: JoinHandle<Result<()>>,
}

impl Ledger {
    pub(crate) async fn start(manifest: &Path, plan: &Manifest) -> Result<Self> {
        let (manifest, plan) = (manifest.to_path_buf(), plan.clone());
        let (connection, recovery) = task::spawn_blocking(move || {
            let connection = open_or_seed(&manifest, &plan)?;
            let recovery = recovery(&connection)?;
            Ok::<_, anyhow::Error>((connection, recovery))
        })
        .await
        .context("joining SQLite ledger initialization")??;
        let (queue, receiver) = mpsc::channel(QUEUE);
        Ok(Self {
            queue,
            recovery,
            writer: task::spawn(writer(connection, receiver)),
        })
    }

    pub(crate) fn recovery_probe(&self, name: &str) -> RecoveryProbe {
        self.recovery
            .probe
            .get(name)
            .map_or(RecoveryProbe::Untouched, |&probe| probe)
    }

    pub(crate) fn has_ambiguous_create(&self) -> bool {
        self.recovery.ambiguous_create
    }

    pub(crate) fn has_pending_delete(&self) -> bool {
        self.recovery.pending_delete
    }

    pub(crate) async fn record(&self, name: &str, stage: Stage) -> Result<()> {
        self.persist(Mutation::Resource {
            name: name.to_owned(),
            stage,
        })
        .await
    }

    pub(crate) async fn settle(&self, kind: Kind, stage: Stage) -> Result<()> {
        self.persist(Mutation::Kind { kind, stage }).await
    }

    async fn persist(&self, mutation: Mutation) -> Result<()> {
        let (committed, result) = oneshot::channel();
        self.queue
            .send(Pending {
                mutation,
                committed,
            })
            .await
            .map_err(|_| anyhow::anyhow!("SQLite checkpoint writer stopped"))?;
        result.await.context("SQLite checkpoint was not committed")
    }

    pub(crate) async fn close(self) -> Result<()> {
        drop(self.queue);
        self.writer
            .await
            .context("joining SQLite checkpoint writer")?
    }
}

async fn writer(mut connection: Connection, mut queue: mpsc::Receiver<Pending>) -> Result<()> {
    let mut batch = Vec::with_capacity(BATCH);
    while queue.recv_many(&mut batch, BATCH).await != 0 {
        (connection, batch) = task::spawn_blocking(move || {
            commit_batch(&mut connection, &batch)?;
            Ok::<_, anyhow::Error>((connection, batch))
        })
        .await
        .context("joining SQLite checkpoint transaction")??;
        for event in batch.drain(..) {
            // A cancelled waiter can drop its receiver; the checkpoint stays committed.
            let _ = event.committed.send(());
        }
    }
    Ok(())
}

fn commit_batch(connection: &mut Connection, batch: &[Pending]) -> Result<()> {
    let transaction = connection.transaction()?;
    for event in batch {
        let rows = match &event.mutation {
            Mutation::Resource { name, stage } => transaction
                .prepare_cached(
                    "UPDATE resources SET state = ?1, updated_at = unixepoch() WHERE name = ?2",
                )?
                .execute(params![stage.label(), name])?,
            Mutation::Kind { kind, stage } => transaction
                .prepare_cached(
                    "UPDATE resources SET state = ?1, updated_at = unixepoch() WHERE kind = ?2",
                )?
                .execute(params![stage.label(), kind.label()])?,
        };
        ensure!(
            rows != 0,
            "checkpoint refers to a resource outside the SQLite ledger"
        );
    }
    transaction
        .commit()
        .context("committing SQLite fixture checkpoints")
}

fn recovery(connection: &Connection) -> Result<Recovery> {
    let mut stmt = connection
        .prepare("SELECT name, state FROM resources WHERE state NOT IN ('planned', 'absent')")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut state = Recovery {
        probe: HashMap::new(),
        ambiguous_create: false,
        pending_delete: false,
    };
    for row in rows {
        let (name, stage) = row?;
        let ambiguous = stage == Stage::Applying.label();
        state.ambiguous_create |= ambiguous;
        state.pending_delete |= matches!(stage.as_str(), "deleting" | "delete_acknowledged");
        let probe = if ambiguous || stage == Stage::ApplyAcknowledged.label() {
            RecoveryProbe::SettlingCreate
        } else {
            RecoveryProbe::Touched
        };
        state.probe.insert(name, probe);
    }
    Ok(state)
}

pub(crate) fn path_for(manifest: &Path) -> PathBuf {
    let mut path = manifest.as_os_str().to_os_string();
    path.push(".sqlite3");
    PathBuf::from(path)
}

pub(crate) fn seed(manifest: &Path, plan: &Manifest) -> Result<PathBuf> {
    open_or_seed(manifest, plan)?;
    Ok(path_for(manifest))
}

fn open_or_seed(manifest: &Path, plan: &Manifest) -> Result<Connection> {
    let path = path_for(manifest);
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(_) => {}
        Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
        Err(err) => return Err(err).with_context(|| format!("creating {}", path.display())),
    }
    let mut connection = connect(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let identity = serde_json::to_string(plan)?;
    let version = schema_version(&connection)?;
    if version == 0 {
        let objects = connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| {
            row.get::<_, i64>(0)
        })?;
        ensure!(
            objects == 0,
            "{} is not an empty fixture ledger",
            path.display()
        );
    } else {
        check_identity(&connection, version, &identity)?;
    }
    let mode = connection.query_row("PRAGMA journal_mode = WAL", [], |row| {
        row.get::<_, String>(0)
    })?;
    ensure!(mode == "wal", "fixture ledger could not enable WAL");
    connection.pragma_update(None, "synchronous", "FULL")?;
    if version == 0 {
        init_schema(&mut connection, plan, &identity)?;
        let parent = path
            .parent()
            .filter(|part| !part.as_os_str().is_empty())
            .map_or(Path::new("."), |part| part);
        File::open(parent)?
            .sync_all()
            .context("syncing the new fixture ledger directory")?;
    }
    Ok(connection)
}

fn init_schema(connection: &mut Connection, plan: &Manifest, identity: &str) -> Result<()> {
    let tx = connection.transaction()?;
    tx.execute_batch(SCHEMA_SQL)?;
    tx.pragma_update(None, "user_version", SCHEMA)?;
    tx.execute("INSERT INTO fixture VALUES (1, ?1)", [identity])?;
    {
        let mut insert = tx.prepare("INSERT INTO resources (name, kind) VALUES (?1, ?2)")?;
        for kind in Kind::ALL {
            for name in plan.resources(kind) {
                insert.execute(params![name, kind.label()])?;
            }
        }
    }
    tx.commit()
        .context("committing the fixture ledger manifest")
}

fn connect(path: &Path, access: OpenFlags) -> Result<Connection> {
    let connection = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .with_context(|| format!("opening fixture ledger {}", path.display()))?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(connection)
}

fn schema_version(connection: &Connection) -> Result<i64> {
    Ok(connection.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

fn check_identity(connection: &Connection, version: i64, identity: &str) -> Result<()> {
    if version != SCHEMA {
        bail!("unsupported fixture ledger schema {version}; expected {SCHEMA}");
    }
    let stored = connection.query_row("SELECT manifest FROM fixture WHERE key = 1", [], |row| {
        row.get::<_, String>(0)
    })?;
    ensure!(
        stored == identity,
        "fixture ledger belongs to a different manifest; do not replace either file"
    );
    Ok(())
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Progress {
    pub(crate) kind: String,
    pub(crate) state: String,
    pub(crate) count: u32,
}

pub(crate) fn status(manifest: &Path, plan: &Manifest) -> Result<Vec<Progress>> {
    let connection = connect(&path_for(manifest), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    check_identity(
        &connection,
        schema_version(&connection)?,
        &serde_json::to_string(plan)?,
    )?;
    let mut stmt = connection.prepare(
        "SELECT kind, state, count(*) FROM resources GROUP BY kind, state ORDER BY kind, state",
    )?;
    let progress = stmt.query_map([], |row| {
        Ok(Progress {
            kind: row.get(0)?,
            state: row.get(1)?,
            count: row.get(2)?,
        })
    })?;
    Ok(progress.collect::<rusqlite::Result<_>>()?)
}

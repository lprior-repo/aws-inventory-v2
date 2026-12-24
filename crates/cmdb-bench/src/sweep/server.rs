use sqlx::{Connection, PgConnection};
use std::time::Duration;
use tokio::time::{Instant, sleep_until, timeout_at};
const SETTINGS: &[&str] = &[
    "server_version",
    "shared_buffers",
    "effective_cache_size",
    "work_mem",
    "max_wal_size",
    "checkpoint_timeout",
    "synchronous_commit",
    "fsync",
    "full_page_writes",
    "wal_level",
    "max_connections",
    "max_locks_per_transaction",
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counters {
    pub wal: u64,
    pub logged: u64,
    pub unlogged: u64,
}
impl Counters {
    pub(crate) fn since(self, earlier: Self) -> Result<Self, String> {
        let difference = |now: u64, before| {
            now.checked_sub(before)
                .ok_or_else(|| "PostgreSQL counter moved backwards".to_string())
        };
        Ok(Self {
            wal: difference(self.wal, earlier.wal)?,
            logged: difference(self.logged, earlier.logged)?,
            unlogged: difference(self.unlogged, earlier.unlogged)?,
        })
    }
}
pub(crate) async fn connect(url: &str) -> Result<PgConnection, String> {
    PgConnection::connect(url)
        .await
        .map_err(|error| error.to_string())
}
pub(crate) async fn enforce_synchronous_commit(admin: &str, database: &str) -> Result<(), String> {
    let mut connection = connect(admin).await?;
    let query = format!(
        "ALTER DATABASE {} SET synchronous_commit TO 'on'",
        quote_identifier(database)
    );
    let outcome = sqlx::raw_sql(sqlx::AssertSqlSafe(query))
        .execute(&mut connection)
        .await
        .map_err(|error| error.to_string());
    let closed = connection.close().await.map_err(|error| error.to_string());
    outcome?;
    closed
}
fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}
pub(crate) async fn settings(
    connection: &mut PgConnection,
) -> Result<Vec<(String, String)>, String> {
    sqlx::query_as("SELECT 'server.' || name, current_setting(name) FROM unnest($1::text[]) WITH ORDINALITY AS settings(name, ordinal) ORDER BY ordinal")
        .bind(SETTINGS).fetch_all(connection).await.map_err(|error| error.to_string())
}
pub(crate) fn publishable(settings: &[(String, String)]) -> bool {
    [
        ("server.fsync", "on"),
        ("server.synchronous_commit", "on"),
        ("collector.synchronous_commit", "on"),
        ("commit_state", "clean"),
        ("collector.success", "yes"),
        ("seed_fixture_parity", "verified"),
    ]
    .iter()
    .all(|(key, expected)| {
        settings
            .iter()
            .any(|(actual, value)| actual == key && value == expected)
    }) && settings
        .iter()
        .any(|(key, value)| key == "os" && value.starts_with("Linux "))
        && settings.iter().any(|(key, value)| {
            key == "collector.sha256"
                && value.len() == 64
                && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}
pub(crate) async fn database_bytes(connection: &mut PgConnection) -> Result<u64, String> {
    let size: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(connection)
        .await
        .map_err(|error| error.to_string())?;
    unsigned(size)
}
pub(crate) async fn counters(connection: &mut PgConnection) -> Result<Counters, String> {
    settle(connection).await?;
    sqlx::query("SELECT pg_stat_clear_snapshot()")
        .execute(&mut *connection)
        .await
        .map_err(|error| error.to_string())?;
    let (wal, logged, unlogged): (i64, i64, i64) = sqlx::query_as(
        "SELECT pg_wal_lsn_diff(pg_current_wal_lsn(), '0/0')::bigint, \
         COALESCE(sum(s.n_tup_ins + s.n_tup_upd + s.n_tup_del) FILTER (WHERE c.relpersistence = 'p'), 0)::bigint, \
         COALESCE(sum(s.n_tup_ins + s.n_tup_upd + s.n_tup_del) FILTER (WHERE c.relpersistence = 'u'), 0)::bigint \
         FROM pg_stat_user_tables s JOIN pg_class c ON c.oid = s.relid")
        .fetch_one(connection).await.map_err(|error| error.to_string())?;
    Ok(Counters {
        wal: unsigned(wal)?,
        logged: unsigned(logged)?,
        unlogged: unsigned(unlogged)?,
    })
}
async fn settle(connection: &mut PgConnection) -> Result<(), String> {
    wait_for_quiet(async || {
        sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE backend_type = 'autovacuum worker') \
             FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid()",
        )
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| error.to_string())
    })
    .await
}

const SESSION_TIMEOUT: &str = "another session stayed connected for five seconds";
const VACUUM_TIMEOUT: &str = "autovacuum did not finish within sixty seconds";

async fn wait_for_quiet(
    mut activity: impl AsyncFnMut() -> Result<(i64, i64), String>,
) -> Result<(), String> {
    // Counter snapshots are outside the collector timer. Wait for a quiet database
    // even when an automatic vacuum starts just after the collector exits.
    let start = Instant::now();
    let clients = start
        .checked_add(Duration::from_secs(5))
        .ok_or("client deadline is out of range")?;
    let maintenance = start
        .checked_add(Duration::from_secs(60))
        .ok_or("maintenance deadline is out of range")?;
    let mut deadline = clients;
    let mut error = SESSION_TIMEOUT;
    while Instant::now() < deadline {
        let (total, vacuum) = timeout_at(deadline, activity())
            .await
            .map_err(|_| error)??;
        if total == 0 {
            return Ok(());
        }
        (deadline, error) = if total == vacuum {
            (maintenance, VACUUM_TIMEOUT)
        } else {
            (clients, SESSION_TIMEOUT)
        };
        let next_check = Instant::now()
            .checked_add(Duration::from_millis(100))
            .unwrap_or(deadline);
        sleep_until(deadline.min(next_check)).await;
    }
    Err(error.into())
}
fn unsigned(value: i64) -> Result<u64, String> {
    u64::try_from(value).map_err(|error| error.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    use inventory_harness::postgres::{TestDatabase, admin_url};
    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn server_settings_and_logged_unlogged_deltas_follow_real_writes()
    -> Result<(), Box<dyn std::error::Error>> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let result = exercise(database.url()).await;
        database.finish().await?;
        Ok(result?)
    }
    async fn exercise(url: &str) -> Result<(), String> {
        let mut reader = connect(url).await?;
        let settings = settings(&mut reader).await?;
        assert_eq!(settings.len(), SETTINGS.len());
        assert!(settings.iter().all(|(_, value)| !value.is_empty()));
        let before = counters(&mut reader).await?;
        let mut writer = connect(url).await?;
        sqlx::raw_sql("CREATE TABLE kept(n int); CREATE UNLOGGED TABLE scratch(n int); INSERT INTO kept VALUES (1),(2),(3); INSERT INTO scratch VALUES (1),(2)")
            .execute(&mut writer).await.map_err(|error| error.to_string())?;
        writer.close().await.map_err(|error| error.to_string())?;
        let delta = counters(&mut reader).await?.since(before)?;
        assert_eq!(delta.logged, 3);
        assert_eq!(delta.unlogged, 2);
        assert!(delta.wal > 0);
        assert!(database_bytes(&mut reader).await? > 0);
        reader.close().await.map_err(|error| error.to_string())
    }
    #[test]
    fn publication_requires_durable_and_verified_fixture_evidence() {
        assert!(!publishable(&[("server.fsync".into(), "off".into())]));
        assert!(!publishable(&[
            ("server.fsync".into(), "on".into()),
            ("server.synchronous_commit".into(), "on".into()),
            ("collector.synchronous_commit".into(), "on".into()),
            ("commit_state".into(), "clean".into()),
            ("collector.success".into(), "yes".into()),
            ("seed_fixture_parity".into(), "unverified".into()),
            ("collector.sha256".into(), "a".repeat(64)),
            ("os".into(), "Linux fixture".into())
        ]));
        assert!(publishable(&[
            ("server.fsync".into(), "on".into()),
            ("server.synchronous_commit".into(), "on".into()),
            ("collector.synchronous_commit".into(), "on".into()),
            ("commit_state".into(), "clean".into()),
            ("collector.success".into(), "yes".into()),
            ("seed_fixture_parity".into(), "verified".into()),
            ("collector.sha256".into(), "a".repeat(64)),
            ("os".into(), "Linux fixture".into())
        ]));
    }

    #[test]
    fn database_identifiers_are_quoted_as_identifiers() {
        assert_eq!(quote_identifier("bench\"db"), "\"bench\"\"db\"");
    }

    #[test]
    fn missing_binary_identity_or_unlogged_commit_setting_blocks_publication() {
        let mut headers = vec![
            ("server.fsync".into(), "on".into()),
            ("server.synchronous_commit".into(), "on".into()),
            ("collector.synchronous_commit".into(), "on".into()),
            ("commit_state".into(), "clean".into()),
            ("collector.success".into(), "yes".into()),
            ("seed_fixture_parity".into(), "verified".into()),
            ("collector.sha256".into(), "a".repeat(64)),
            ("os".into(), "Linux fixture".into()),
        ];
        headers.retain(|(key, _)| key != "collector.sha256");
        assert!(!publishable(&headers));
        headers.push(("collector.sha256".into(), "a".repeat(64)));
        headers
            .iter_mut()
            .filter(|(key, _)| key == "collector.synchronous_commit")
            .for_each(|(_, value)| *value = "off".into());
        assert!(!publishable(&headers));
    }

    #[test]
    fn counter_resets_are_rejected() {
        assert!(
            Counters::default()
                .since(Counters {
                    wal: 1,
                    ..Counters::default()
                })
                .is_err()
        );
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn database_default_enforces_sync_commit_for_new_sessions() -> Result<(), String> {
        let admin = admin_url().map_err(|error| error.to_string())?;
        let database = TestDatabase::create(&admin)
            .await
            .map_err(|error| error.to_string())?;
        enforce_synchronous_commit(&admin, database.name()).await?;
        let mut connection = connect(database.url()).await?;
        let settings = settings(&mut connection).await?;
        assert!(
            settings
                .iter()
                .any(|(key, value)| { key == "server.synchronous_commit" && value == "on" })
        );
        connection
            .close()
            .await
            .map_err(|error| error.to_string())?;
        database.finish().await.map_err(|error| error.to_string())?;
        Ok(())
    }
    #[test]
    fn failed_or_dirty_runs_are_not_publishable() {
        let clean = vec![
            ("server.fsync".into(), "on".into()),
            ("server.synchronous_commit".into(), "on".into()),
            ("collector.synchronous_commit".into(), "on".into()),
            ("commit_state".into(), "clean".into()),
            ("collector.success".into(), "yes".into()),
            ("seed_fixture_parity".into(), "verified".into()),
            ("collector.sha256".into(), "a".repeat(64)),
            ("os".into(), "Linux fixture".into()),
        ];
        assert!(publishable(&clean));
        let mut failed = clean.clone();
        failed
            .iter_mut()
            .filter(|(key, _)| key == "collector.success")
            .for_each(|(_, value)| *value = "no".into());
        assert!(!publishable(&failed));
        let mut dirty = clean;
        dirty
            .iter_mut()
            .filter(|(key, _)| key == "commit_state")
            .for_each(|(_, value)| *value = "dirty".into());
        assert!(!publishable(&dirty));
    }
    #[tokio::test(start_paused = true)]
    async fn maintenance_must_finish_before_counters_can_be_sampled() -> Result<(), String> {
        let start = Instant::now();
        wait_for_quiet(async || {
            Ok(if start.elapsed() < Duration::from_secs(7) {
                (2, 2)
            } else {
                (0, 0)
            })
        })
        .await?;
        assert_eq!(start.elapsed(), Duration::from_secs(7));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn maintenance_cannot_hide_a_client_or_extend_the_original_client_deadline() {
        let start = Instant::now();
        let result = wait_for_quiet(async || {
            Ok(if start.elapsed() < Duration::from_secs(4) {
                (1, 1)
            } else {
                (2, 1)
            })
        })
        .await;
        assert_eq!(result, Err(SESSION_TIMEOUT.into()));
        assert_eq!(start.elapsed(), Duration::from_secs(5));
    }

    #[tokio::test(start_paused = true)]
    async fn maintenance_grace_is_bounded_and_query_errors_propagate() {
        let start = Instant::now();
        let result = wait_for_quiet(async || Ok((1, 1))).await;
        assert_eq!(result, Err(VACUUM_TIMEOUT.into()));
        assert_eq!(start.elapsed(), Duration::from_secs(60));
        let failed = wait_for_quiet(async || Err("query failed".into())).await;
        assert_eq!(failed, Err("query failed".into()));
        assert_eq!(start.elapsed(), Duration::from_secs(60));
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn connected_writer_exhausts_the_virtual_five_second_settle_bound()
    -> Result<(), Box<dyn std::error::Error>> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let mut reader = connect(database.url()).await?;
        let writer = connect(database.url()).await?;
        tokio::time::pause();
        let started = tokio::time::Instant::now();
        let result = settle(&mut reader).await;
        let elapsed = started.elapsed();
        tokio::time::resume();
        writer.close().await?;
        reader.close().await?;
        database.finish().await?;
        assert_eq!(
            result,
            Err("another session stayed connected for five seconds".into())
        );
        assert!(
            (std::time::Duration::from_secs(5)..=std::time::Duration::from_millis(5001))
                .contains(&elapsed)
        );
        Ok(())
    }
}

use super::super::SuiteResult;
use sqlx::{AssertSqlSafe, ConnectOptions, Connection, PgConnection, postgres::PgConnectOptions};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::Duration,
};

const SETTINGS: [&str; 13] = [
    "server_version_num",
    "fsync",
    "synchronous_commit",
    "full_page_writes",
    "shared_buffers",
    "work_mem",
    "maintenance_work_mem",
    "max_connections",
    "max_wal_size",
    "wal_level",
    "max_parallel_workers",
    "max_worker_processes",
    "max_locks_per_transaction",
];

async fn connect(admin: &str) -> SuiteResult<PgConnection> {
    let options = admin
        .parse::<PgConnectOptions>()?
        .disable_statement_logging();
    let mut connection = tokio::time::timeout(Duration::from_secs(15), options.connect())
        .await
        .map_err(|_| "PostgreSQL administrative connection timed out")??;
    sqlx::query("SET statement_timeout='15000ms'")
        .execute(&mut connection)
        .await?;
    Ok(connection)
}

pub(super) async fn settings(admin: &str) -> SuiteResult<BTreeMap<String, String>> {
    tokio::time::timeout(Duration::from_secs(30), settings_owned(admin))
        .await
        .map_err(|_| "PostgreSQL settings inspection exceeded 30 seconds")?
}

async fn settings_owned(admin: &str) -> SuiteResult<BTreeMap<String, String>> {
    let mut connection = connect(admin).await?;
    let outcome = read_settings(&mut connection).await;
    let closed = connection.close().await;
    let settings = outcome?;
    closed?;
    Ok(settings)
}

async fn read_settings(connection: &mut PgConnection) -> SuiteResult<BTreeMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name,setting FROM pg_catalog.pg_settings WHERE name=ANY($1) ORDER BY name",
    )
    .bind(SETTINGS.as_slice())
    .fetch_all(&mut *connection)
    .await?;
    let mut settings: BTreeMap<_, _> = rows.into_iter().collect();
    if settings.len() != SETTINGS.len() {
        return Err("database settings snapshot is incomplete".into());
    }
    let version: u64 = settings
        .get("server_version_num")
        .ok_or("missing server version")?
        .parse()?;
    if version < 180_000 {
        return Err("production inventory suite requires PostgreSQL 18+".into());
    }
    for setting in ["fsync", "synchronous_commit", "full_page_writes"] {
        if settings.get(setting).map(String::as_str) != Some("on") {
            return Err(format!("benchmark requires {setting}=on").into());
        }
    }
    let (ssl, version, cipher, bits): (bool, Option<String>, Option<String>, Option<i32>) =
        sqlx::query_as(
            "SELECT ssl,version,cipher,bits FROM pg_catalog.pg_stat_ssl WHERE pid=pg_backend_pid()",
        )
        .fetch_one(connection)
        .await?;
    settings.extend([
        ("admin_ssl".into(), if ssl { "on" } else { "off" }.into()),
        (
            "admin_ssl_version".into(),
            version.unwrap_or_else(|| "none".into()),
        ),
        (
            "admin_ssl_cipher".into(),
            cipher.unwrap_or_else(|| "none".into()),
        ),
        (
            "admin_ssl_bits".into(),
            bits.map_or_else(|| "none".into(), |bits| bits.to_string()),
        ),
    ]);
    Ok(settings)
}

pub(super) async fn databases(admin: &str, scratch: &Path, pid: u32, started: u64) -> SuiteResult {
    tokio::time::timeout(
        Duration::from_secs(60),
        databases_owned(admin, scratch, pid, started),
    )
    .await
    .map_err(|_| "PostgreSQL worker cleanup exceeded 60 seconds; retain the database ledger")?
}

async fn databases_owned(admin: &str, scratch: &Path, pid: u32, started: u64) -> SuiteResult {
    let owned = registered_names(scratch, pid, started)?;
    if owned.is_empty() {
        return Ok(());
    }
    let mut connection = connect(admin).await?;
    let result = remove_owned(&mut connection, owned).await;
    let closed = connection.close().await;
    result?;
    closed?;
    Ok(())
}

fn registered_names(scratch: &Path, pid: u32, started: u64) -> SuiteResult<BTreeSet<String>> {
    let mut owned = BTreeSet::new();
    let ledger = scratch.join("db-names");
    if ledger.is_file() {
        let bytes = super::super::report::read_bounded(&ledger, 65_536)?;
        for (index, name) in std::str::from_utf8(&bytes)?.lines().enumerate() {
            if index >= 110 {
                return Err("worker database count exceeded sample limit".into());
            }
            if !owns(name, pid, started) {
                return Err(
                    "refusing cleanup of a database outside this worker's ownership".into(),
                );
            }
            owned.insert(name.to_owned());
        }
    }
    Ok(owned)
}

async fn remove_owned(connection: &mut PgConnection, owned: BTreeSet<String>) -> SuiteResult {
    for name in owned {
        settle_creation(connection, &name).await?;
        // owns accepts only the harness prefix and fixed hexadecimal components.
        let sql = format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)");
        sqlx::query(AssertSqlSafe(sql))
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

async fn settle_creation(connection: &mut PgConnection, name: &str) -> SuiteResult {
    // This startup identity is present before the creator can send any SQL,
    // including while its CREATE is in transit or not yet reflected in query.
    let application = inventory_harness::postgres::creation_application_name(name)?;
    let terminated: Vec<bool> = sqlx::query_scalar(
        "SELECT pg_terminate_backend(pid,5000) FROM pg_catalog.pg_stat_activity WHERE pid<>pg_backend_pid() AND application_name=$1 AND backend_type='client backend'"
    ).bind(&application).fetch_all(&mut *connection).await?;
    if terminated.iter().any(|stopped| !stopped) {
        // A backend can exit between its discovery and the termination call.
        let remaining: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity WHERE application_name=$1 AND backend_type='client backend')",
        )
        .bind(application)
        .fetch_one(connection)
        .await?;
        if remaining {
            return Err("database creation backend did not stop before cleanup".into());
        }
    }
    Ok(())
}

fn owns(name: &str, pid: u32, started: u64) -> bool {
    let Some(suffix) = name.strip_prefix("inv_t_") else {
        return false;
    };
    let mut parts = suffix.split('_');
    let (Some(time), Some(process), Some(random), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if time.len() != 8
        || process.is_empty()
        || process.len() > 8
        || random.len() != 8
        || ![time, process, random]
            .iter()
            .all(|value| value.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return false;
    }
    u32::from_str_radix(process, 16).ok() == Some(pid)
        && u32::from_str_radix(time, 16)
            .ok()
            .is_some_and(|time| u64::from(time) >= started)
}

#[cfg(test)]
mod tests {
    use super::{owns, registered_names};
    use crate::suite::check;
    #[test]
    fn cleanup_requires_exact_worker_and_creation_window() {
        assert!(owns("inv_t_00000064_7b_12345678", 123, 100));
        assert!(!owns("inv_t_00000064_7b_12345678", 124, 100));
        assert!(!owns("inv_t_00000063_7b_12345678", 123, 100));
        assert!(!owns("production", 123, 100));
        assert!(!owns("inv_t_00000064_7b_12345678\"", 123, 100));
        assert!(!owns("inv_t_00000064_7b_12345678_extra", 123, 100));
    }

    #[test]
    fn cleanup_uses_only_registered_names_and_rejects_foreign_entries() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        check(
            registered_names(root.path(), 123, 100)?.is_empty(),
            "missing ledger must own no databases",
        )?;
        let ledger = root.path().join("db-names");
        std::fs::write(&ledger, "inv_t_00000064_7b_12345678\n")?;
        let names = registered_names(root.path(), 123, 100)?;
        check(names.len() == 1, "ledger returned wrong database count")?;
        check(
            names.contains("inv_t_00000064_7b_12345678"),
            "ledger lost exact database name",
        )?;
        std::fs::write(
            &ledger,
            "inv_t_00000064_7b_12345678\ninv_t_00000064_7c_12345678\n",
        )?;
        check(
            registered_names(root.path(), 123, 100).is_err(),
            "ledger accepted foreign database",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_rejects_overlong_ledger_even_when_entries_repeat() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        std::fs::write(
            root.path().join("db-names"),
            "inv_t_00000064_7b_12345678\n".repeat(111),
        )?;
        check(
            registered_names(root.path(), 123, 100).is_err(),
            "ledger accepted excess entries",
        )?;
        Ok(())
    }
}

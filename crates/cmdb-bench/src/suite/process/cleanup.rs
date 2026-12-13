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

type LedgerIssue = Option<Box<dyn std::error::Error + Send + Sync>>;

#[derive(Default)]
struct Ledger {
    owned: BTreeSet<String>,
    pending: BTreeSet<String>,
    issue: LedgerIssue,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ownership {
    Pending,
    Owned,
}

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
    let ledger = ledger_names(scratch, pid, started)?;
    if ledger.owned.is_empty() && ledger.pending.is_empty() {
        return ledger.issue.map_or(Ok(()), Err);
    }
    let mut connection = connect(admin).await?;
    let result = settle_registered(&mut connection, &ledger).await;
    let closed = connection.close().await;
    result?;
    closed?;
    ledger.issue.map_or(Ok(()), Err)
}

#[cfg(test)]
fn registered_names(scratch: &Path, pid: u32, started: u64) -> SuiteResult<BTreeSet<String>> {
    let ledger = ledger_names(scratch, pid, started)?;
    ledger.issue.map_or(Ok(ledger.owned), Err)
}

fn ledger_names(scratch: &Path, pid: u32, started: u64) -> SuiteResult<Ledger> {
    let mut states = BTreeMap::new();
    let mut issue = None;
    let ledger = scratch.join("db-names");
    if ledger.is_file() {
        let bytes = super::super::report::read_bounded(&ledger, 65_536)?;
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(error) => {
                let valid = error.valid_up_to();
                issue = Some(
                    format!("database ledger contains invalid trailing bytes at {valid}").into(),
                );
                let prefix = bytes
                    .get(..valid)
                    .ok_or("invalid UTF-8 prefix boundary in database ledger")?;
                std::str::from_utf8(prefix)?
            }
        };
        for (index, line) in text.split_inclusive('\n').enumerate() {
            // A grouped case registers a candidate and a reference per sample.
            if index >= 440 {
                issue = Some("database ledger event limit exceeded; cleanup was truncated".into());
                break;
            }
            let Some(line) = line.strip_suffix('\n') else {
                issue = Some("database ledger ended with an incomplete record".into());
                break;
            };
            let Some((state, name)) = line.split_once('\t') else {
                issue = Some(
                    "database ledger contains an unconfirmed legacy entry; refusing cleanup".into(),
                );
                break;
            };
            let state = match state {
                "pending" => Ownership::Pending,
                "owned" => Ownership::Owned,
                _ => {
                    issue = Some("database ledger contains an unknown ownership state".into());
                    break;
                }
            };
            if !owns(name, pid, started) {
                issue =
                    Some("refusing cleanup of a database outside this worker's ownership".into());
                break;
            }
            if state == Ownership::Owned && states.get(name) != Some(&Ownership::Pending) {
                issue =
                    Some("database ledger confirmed a name without a pending registration".into());
                break;
            }
            if states.len() >= 220 && !states.contains_key(name) {
                issue = Some("worker database count exceeded sample limit".into());
                break;
            }
            // A later pending state is conservative if a ledger write was
            // interrupted around confirmation: never turn ambiguity into a
            // destructive DROP.
            states.insert(name.to_owned(), state);
        }
    }
    let mut ledger = Ledger {
        issue,
        ..Ledger::default()
    };
    for (name, state) in states {
        if state == Ownership::Owned {
            ledger.owned.insert(name);
        } else {
            ledger.pending.insert(name);
        }
    }
    Ok(ledger)
}

async fn settle_registered(connection: &mut PgConnection, ledger: &Ledger) -> SuiteResult {
    // Even an unconfirmed CREATE must settle before checking whether a database
    // exists. Terminate only the exact startup identity registered by this
    // reaped worker; a pending name never grants permission to DROP it.
    let owned_error = remove_owned(connection, &ledger.owned).await.err();
    let mut pending_error = None;
    for name in &ledger.pending {
        if let Err(error) = settle_creation(connection, name).await
            && pending_error.is_none()
        {
            pending_error = Some(error);
        }
    }
    if let Some(owned_error) = owned_error.as_ref()
        && let Some(pending_error) = pending_error.as_ref()
    {
        return Err(format!(
            "confirmed database cleanup failed: {owned_error}; pending database settlement also failed: {pending_error}"
        )
        .into());
    }
    if let Some(owned_error) = owned_error {
        return Err(owned_error);
    }
    // Pending settlement is fail-closed: no pending database is ever dropped.
    if let Some(pending_error) = pending_error {
        return Err(pending_error);
    }
    if ledger.pending.is_empty() {
        return Ok(());
    }
    let pending: Vec<String> = ledger.pending.iter().cloned().collect();
    let remaining: Vec<String> = sqlx::query_scalar(
        "SELECT datname FROM pg_catalog.pg_database WHERE datname = ANY($1::text[]) ORDER BY datname",
    )
    .bind(&pending)
    .fetch_all(connection)
    .await?;
    if remaining.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "database cleanup incomplete: unconfirmed ownership; retained pending databases: {}; retain the registration ledger and verify ownership before removal",
            remaining.join(", ")
        )
        .into())
    }
}

async fn remove_owned(connection: &mut PgConnection, owned: &BTreeSet<String>) -> SuiteResult {
    for name in owned {
        settle_creation(connection, name).await?;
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
    use super::{ledger_names, owns, registered_names};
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
        std::fs::write(
            &ledger,
            "pending\tinv_t_00000064_7b_12345678\nowned\tinv_t_00000064_7b_12345678\n",
        )?;
        let names = registered_names(root.path(), 123, 100)?;
        check(names.len() == 1, "ledger returned wrong database count")?;
        check(
            names.contains("inv_t_00000064_7b_12345678"),
            "ledger lost exact database name",
        )?;
        std::fs::write(
            &ledger,
            "pending\tinv_t_00000064_7b_12345678\nowned\tinv_t_00000064_7b_12345678\npending\tinv_t_00000064_7c_12345678\n",
        )?;
        check(
            registered_names(root.path(), 123, 100).is_err(),
            "ledger accepted foreign database",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_never_drops_pending_or_legacy_registration() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        let ledger = root.path().join("db-names");
        std::fs::write(
            &ledger,
            "pending\tinv_t_00000064_7b_12345678\nowned\tinv_t_00000064_7b_12345678\npending\tinv_t_00000064_7b_87654321\n",
        )?;
        let registration = ledger_names(root.path(), 123, 100)?;
        check(
            registration.owned.len() == 1,
            "pending database was made cleanup-eligible",
        )?;
        check(
            registration.owned.contains("inv_t_00000064_7b_12345678"),
            "owned database was not retained for cleanup",
        )?;
        check(
            registration.pending.len() == 1
                && registration.pending.contains("inv_t_00000064_7b_87654321"),
            "unresolved pending database was not retained as a cleanup obligation",
        )?;
        std::fs::write(&ledger, "inv_t_00000064_7b_12345678\n")?;
        check(
            registered_names(root.path(), 123, 100).is_err(),
            "legacy ambiguous entry was silently accepted",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_reports_more_than_220_registered_databases() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        let mut ledger = String::new();
        for random in 0..220_u32 {
            let name = format!("inv_t_00000064_7b_{random:08x}");
            ledger.push_str(&format!("pending\t{name}\nowned\t{name}\n"));
        }
        ledger.push_str("pending\tinv_t_00000064_7b_abcdef01\n");
        std::fs::write(root.path().join("db-names"), ledger)?;
        let registration = ledger_names(root.path(), 123, 100)?;
        check(
            registration.owned.len() == 220,
            "complete registrations were discarded after the cap",
        )?;
        check(
            registration.issue.is_some(),
            "excess registration was not reported",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_accepts_two_events_for_each_of_220_registered_databases() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        let mut ledger = String::new();
        for random in 0..220_u32 {
            let name = format!("inv_t_00000064_7b_{random:08x}");
            ledger.push_str(&format!("pending\t{name}\nowned\t{name}\n"));
        }
        std::fs::write(root.path().join("db-names"), ledger)?;
        check(
            registered_names(root.path(), 123, 100)?.len() == 220,
            "valid two-event registrations were rejected",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_rejects_owned_without_matching_pending() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        std::fs::write(
            root.path().join("db-names"),
            "owned\tinv_t_00000064_7b_12345678\n",
        )?;
        check(
            registered_names(root.path(), 123, 100).is_err(),
            "unmatched ownership confirmation was accepted",
        )?;
        Ok(())
    }

    #[test]
    fn cleanup_keeps_complete_owned_names_before_torn_record() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        std::fs::write(
            root.path().join("db-names"),
            "pending\tinv_t_00000064_7b_12345678\nowned\tinv_t_00000064_7b_12345678\npending\tinv_t_00000064_7b_87654321",
        )?;
        let ledger = ledger_names(root.path(), 123, 100)?;
        check(
            ledger.owned.len() == 1,
            "complete owned record was discarded",
        )?;
        check(ledger.issue.is_some(), "torn record was not reported")?;
        Ok(())
    }

    #[test]
    fn cleanup_does_not_drop_unterminated_owned_record() -> super::SuiteResult {
        let root = tempfile::tempdir()?;
        std::fs::write(
            root.path().join("db-names"),
            "pending\tinv_t_00000064_7b_12345678\nowned\tinv_t_00000064_7b_12345678",
        )?;
        let ledger = ledger_names(root.path(), 123, 100)?;
        check(
            ledger.owned.is_empty(),
            "unterminated owned record became droppable",
        )?;
        check(
            ledger.pending.len() == 1,
            "pending registration obligation was discarded",
        )?;
        check(
            ledger.issue.is_some(),
            "unterminated owned record was not reported",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod runtime_tests;

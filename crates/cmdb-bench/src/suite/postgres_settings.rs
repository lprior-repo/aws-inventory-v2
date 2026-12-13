//! Read the paired database run's settings without putting a URL in argv or diagnostics.
use super::SuiteResult;
use sqlx::{ConnectOptions, Connection, postgres::PgConnectOptions};
use std::{fmt::Write as _, io::Write as _, process::ExitCode, time::Duration};

type Setting = (String, Option<String>, Option<String>);

pub(super) async fn run() -> SuiteResult<ExitCode> {
    let url = inventory_harness::postgres::admin_url()
        .map_err(|_| "Set INVENTORY_POSTGRES_URL to a valid PostgreSQL URL")?;
    let rows = tokio::time::timeout(Duration::from_secs(30), read_settings(&url))
        .await
        .map_err(|_| "PostgreSQL settings inspection timed out")??;
    let tsv = render(rows)?;
    std::io::stdout().lock().write_all(tsv.as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

async fn read_settings(url: &str) -> SuiteResult<Vec<Setting>> {
    // Database errors can contain credentials or other parts of the URL.
    let options = url
        .parse::<PgConnectOptions>()
        .map_err(|_| "Invalid PostgreSQL URL")?
        .disable_statement_logging();
    let mut connection = options
        .connect()
        .await
        .map_err(|_| "Could not connect to PostgreSQL")?;
    let rows = sqlx::query_as(
        "SELECT name, setting, unit FROM pg_catalog.pg_settings
         WHERE name IN ('server_version', 'data_directory', 'fsync', 'synchronous_commit',
                        'full_page_writes', 'wal_level', 'max_wal_size')
         ORDER BY name",
    )
    .fetch_all(&mut connection)
    .await;
    let closed = connection.close().await;
    let rows = rows.map_err(|_| "PostgreSQL settings query failed")?;
    closed.map_err(|_| "Could not close PostgreSQL settings connection")?;
    Ok(rows)
}

fn render(rows: Vec<Setting>) -> SuiteResult<String> {
    let mut output = String::from("name\tsetting\tunit\n");
    for (name, setting, unit) in rows {
        let setting = setting.as_deref().unwrap_or_default();
        let unit = unit.as_deref().unwrap_or_default();
        if [name.as_str(), setting, unit]
            .iter()
            .any(|value| value.contains(['\t', '\r', '\n']))
        {
            return Err("PostgreSQL setting cannot be represented as TSV".into());
        }
        writeln!(output, "{name}\t{setting}\t{unit}")?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite::{Command, check, parse};

    #[test]
    fn postgres_settings_refuses_command_line_credentials() -> SuiteResult {
        check(
            matches!(
                parse(["postgres-settings".into()].into_iter())?,
                Command::PostgresSettings
            ),
            "expected settings command",
        )?;
        check(
            parse(["postgres-settings".into(), "postgres://example".into()].into_iter()).is_err(),
            "settings command accepted a URL argument",
        )
    }

    #[test]
    fn postgres_settings_preserves_tsv_columns_and_nulls() -> SuiteResult {
        let text = render(vec![
            ("data_directory".into(), None, None),
            ("fsync".into(), Some("on".into()), None),
            (
                "max_wal_size".into(),
                Some("1024".into()),
                Some("MB".into()),
            ),
        ])?;
        check(
            text == "name\tsetting\tunit\ndata_directory\t\t\nfsync\ton\t\nmax_wal_size\t1024\tMB\n",
            "wrong TSV",
        )
    }

    #[test]
    fn postgres_settings_rejects_invalid_cells_without_echoing_values() -> SuiteResult {
        for row in [
            ("secret\t".into(), None, None),
            ("fsync".into(), Some("secret\r".into()), None),
            ("fsync".into(), None, Some("secret\n".into())),
        ] {
            let error = render(vec![row]).err().ok_or("accepted invalid TSV")?;
            check(!error.to_string().contains("secret"), "value in TSV error")?;
        }
        Ok(())
    }
}

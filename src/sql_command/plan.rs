use crate::cli::SqlArgs;
use inventory_engine::sql::{Bounds, SqlError, validate};

pub(super) const DEFAULT_DATABASE_ENV: &str = "INVENTORY_READER_DATABASE_URL";
pub(super) const DEFAULT_POSTGRES_SQL: &str = "SELECT name, kind, region, id FROM inventory.resources ORDER BY account, region, kind, id LIMIT 50";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DatabaseSource {
    Direct(String),
    EnvVar(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PreparedSql {
    pub(super) sql: String,
    pub(super) bounds: Bounds,
    pub(super) database: DatabaseSource,
}

pub(super) fn prepare_query(options: SqlArgs) -> anyhow::Result<PreparedSql> {
    let bounds = Bounds {
        rows: options.limit,
        ..Bounds::default()
    };
    let sql = match options.sql.as_deref() {
        Some(sql) => sql,
        None => DEFAULT_POSTGRES_SQL,
    };
    validate(sql)?;
    bounds.validate()?;
    let database = resolve_database_source(
        options.database.map(|url| url.as_str().to_owned()),
        options.database_env,
    );
    Ok(PreparedSql {
        sql: sql.to_owned(),
        bounds,
        database,
    })
}

pub(super) fn resolve_database_source(
    database: Option<String>,
    database_env: Option<String>,
) -> DatabaseSource {
    match database {
        Some(url) => DatabaseSource::Direct(url),
        None => DatabaseSource::EnvVar(match database_env {
            Some(database_env) => database_env,
            None => DEFAULT_DATABASE_ENV.to_owned(),
        }),
    }
}

pub(super) fn redact_database_error(error: SqlError) -> anyhow::Error {
    match error {
        SqlError::Database(_) => anyhow::anyhow!("PostgreSQL operation failed"),
        SqlError::Policy(_)
        | SqlError::Bounds(_)
        | SqlError::ReaderPolicy(_)
        | SqlError::Binary(_)
        | SqlError::UnsupportedServerVersion
        | SqlError::Cancelled
        | SqlError::Timeout
        | SqlError::StatementTimeout
        | SqlError::Allocation => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Result, ensure};
    use inventory_engine::sql::{BoundsError, PolicyError};

    fn args(
        sql: &str,
        limit: usize,
        database: Option<&str>,
        database_env: Option<&str>,
    ) -> SqlArgs {
        SqlArgs {
            database: database.and_then(|url| url.parse().ok()),
            database_env: database_env.map(str::to_owned),
            sql: Some(sql.to_owned()),
            limit,
            history_dir: None,
            as_of_local_ms: None,
            timezone_offset_seconds: 0,
            history_catalog: None,
            account: None,
            region: None,
            local_history: false,
            partition: "aws".to_owned(),
        }
    }

    #[test]
    fn resolve_database_source_prefers_direct_then_custom_env_then_default() -> Result<()> {
        ensure!(
            resolve_database_source(
                Some("postgres://reader@localhost/inv".to_owned()),
                Some("CUSTOM_URL".to_owned()),
            ) == DatabaseSource::Direct("postgres://reader@localhost/inv".to_owned())
        );
        ensure!(
            resolve_database_source(None, Some("CUSTOM_URL".to_owned()))
                == DatabaseSource::EnvVar("CUSTOM_URL".to_owned())
        );
        ensure!(
            resolve_database_source(None, None)
                == DatabaseSource::EnvVar(DEFAULT_DATABASE_ENV.to_owned())
        );
        Ok(())
    }

    #[test]
    fn prepare_query_builds_bounds_and_resolves_database_source() -> Result<()> {
        let prepared = prepare_query(args("SELECT 1", 25, None, None))?;
        ensure!(prepared.sql == "SELECT 1");
        ensure!(
            prepared.bounds
                == Bounds {
                    rows: 25,
                    ..Bounds::default()
                }
        );
        ensure!(prepared.database == DatabaseSource::EnvVar(DEFAULT_DATABASE_ENV.to_owned()));

        let direct = prepare_query(args(
            "SELECT 1",
            10,
            Some("postgres://reader@localhost/inv"),
            None,
        ))?;
        ensure!(
            direct.database == DatabaseSource::Direct("postgres://reader@localhost/inv".to_owned())
        );
        Ok(())
    }

    #[test]
    fn prepare_query_rejects_disallowed_sql_and_invalid_bounds() -> Result<()> {
        ensure!(prepare_query(args("DELETE FROM inventory.resources", 10, None, None)).is_err());
        ensure!(prepare_query(args("", 10, None, None)).is_err());
        ensure!(prepare_query(args("SELECT 1", 0, None, None)).is_err());
        ensure!(
            prepare_query(args(
                "SELECT 1",
                Bounds::default().rows.saturating_add(1),
                None,
                None,
            ))
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn redact_database_error_hides_database_details_and_preserves_other_errors() -> Result<()> {
        let redacted = redact_database_error(SqlError::Database(sqlx::Error::Protocol(
            "postgres://reader:secret-password@db.internal/inventory".to_owned(),
        )));
        ensure!(redacted.to_string() == "PostgreSQL operation failed");
        ensure!(!redacted.to_string().contains("secret-password"));

        let preserved = redact_database_error(SqlError::Bounds(BoundsError::InvalidBounds));
        ensure!(
            preserved.to_string() == "SQL bounds must be positive and no greater than the defaults"
        );

        let denied = redact_database_error(SqlError::Policy(PolicyError::QueryDenied(
            "missing SQL query",
        )));
        ensure!(denied.to_string().contains("missing SQL query"));
        Ok(())
    }
}

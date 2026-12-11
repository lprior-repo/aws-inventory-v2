use super::{
    bounded, database,
    worker::{Actions, CreateOutcome},
};
use crate::HarnessError;
use futures_util::{StreamExt, TryStreamExt};
use sqlx::{
    ConnectOptions, Connection, Executor,
    postgres::{PgConnection, PgDatabaseError, PgSeverity},
};
use std::time::Duration;

const BACKEND_EXITED_SQL: &str =
    "SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity WHERE pid = $1)";

pub(super) struct Postgres {
    pub admin: String,
    pub name: String,
}

impl Actions for Postgres {
    async fn create(&self) -> CreateOutcome {
        let (mut connection, pid) = match bounded(prepare(&self.admin, &self.name)).await {
            Ok(prepared) => prepared,
            Err(error) => return CreateOutcome::NotCreated(error),
        };
        let statement = format!("CREATE DATABASE {}", self.name);
        let result = database::bounded_ddl(async {
            sqlx::raw_sql(sqlx::AssertSqlSafe(statement.as_str()))
                .execute(&mut connection)
                .await?;
            Ok(())
        })
        .await;
        match result {
            Ok(()) => {
                let close = bounded(async { Ok(connection.close().await?) }).await;
                CreateOutcome::Created { close }
            }
            Err(error) if statement_rejected(&error) => CreateOutcome::NotCreated(error),
            Err(error) => {
                drop(connection);
                CreateOutcome::Unconfirmed {
                    error,
                    settlement: bounded(settle(&self.admin, pid)).await,
                }
            }
        }
    }

    async fn remove(&self) -> Result<(), HarnessError> {
        database::drop_database(&self.admin, &self.name, database::DropMode::Forced).await
    }
}

fn statement_rejected(error: &HarnessError) -> bool {
    let HarnessError::Sqlx(sqlx::Error::Database(error)) = error else {
        return false;
    };
    error
        .try_downcast_ref::<PgDatabaseError>()
        .is_some_and(|error| server_rejected(error.severity(), error.code()))
}

fn server_rejected(severity: PgSeverity, code: &str) -> bool {
    let completion_unknown = code.starts_with("08") || code.starts_with("57") || code == "40003";
    severity == PgSeverity::Error && !completion_unknown
}

/// Session identity installed in the PostgreSQL startup packet, before CREATE
/// can be sent. Supervisors can find an owned creator even between SQL queries.
pub fn application_name(name: &str) -> Result<String, HarnessError> {
    if super::names::created_at(name).is_none() {
        return Err(HarnessError::invalid(
            "invalid harness creation database name",
        ));
    }
    let application = format!("inventory-create:{name}");
    if application.len() > 63 {
        return Err(HarnessError::invalid(
            "creation session identity exceeds PostgreSQL limit",
        ));
    }
    Ok(application)
}

async fn prepare(admin: &str, name: &str) -> Result<(PgConnection, i32), HarnessError> {
    let mut connection = database::options(admin)?
        .application_name(&application_name(name)?)
        .connect()
        .await?;
    connection.execute("SET statement_timeout = '60s'").await?;
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut connection)
        .await?;
    Ok((connection, pid))
}

async fn settle(admin: &str, pid: i32) -> Result<(), HarnessError> {
    let connection = database::connect(admin).await?;
    let (connection, exited) = futures_util::stream::iter(0..100)
        .map(Ok::<_, HarnessError>)
        .try_fold(
            (connection, false),
            |(mut connection, exited), _| async move {
                if exited {
                    return Ok::<_, HarnessError>((connection, true));
                }
                let exited: bool = sqlx::query_scalar(BACKEND_EXITED_SQL)
                    .bind(pid)
                    .fetch_one(&mut connection)
                    .await?;
                if !exited {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Ok((connection, exited))
            },
        )
        .await?;
    connection.close().await?;
    match exited {
        true => Ok(()),
        false => Err(HarnessError::invalid(
            "CREATE DATABASE backend did not exit within 100 attempts",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn given_disabled_activity_when_checking_settlement_then_only_backend_exit_settles()
    -> Result<(), HarnessError> {
        let admin = crate::postgres::admin_url()?;
        let name = super::super::names::generate()?;
        let (mut backend, pid) = prepare(&admin, name.as_str()).await?;
        let mut observer = database::connect(&admin).await?;
        let application: String = sqlx::query_scalar(
            "SELECT application_name FROM pg_catalog.pg_stat_activity WHERE pid=$1",
        )
        .bind(pid)
        .fetch_one(&mut observer)
        .await?;
        if application != application_name(name.as_str())? {
            return Err(HarnessError::invalid(
                "creation session identity was not installed",
            ));
        }
        let state = || {
            sqlx::query_scalar::<_, String>(
                "SELECT state FROM pg_catalog.pg_stat_activity WHERE pid = $1",
            )
            .bind(pid)
        };
        let exited = || sqlx::query_scalar::<_, bool>(BACKEND_EXITED_SQL).bind(pid);

        backend.execute("SET track_activities = off").await?;
        assert_eq!(state().fetch_one(&mut observer).await?, "disabled");
        assert!(!exited().fetch_one(&mut observer).await?);
        backend.execute("SET track_activities = on").await?;
        assert!(!exited().fetch_one(&mut observer).await?);

        backend.close().await?;
        settle(&admin, pid).await?;
        assert!(exited().fetch_one(&mut observer).await?);
        observer.close().await?;
        Ok(())
    }

    #[test]
    fn given_duplicate_or_unique_sqlstate_when_classifying_then_server_rejected_create() {
        assert!(server_rejected(PgSeverity::Error, "42P04"));
        assert!(server_rejected(PgSeverity::Error, "23505"));
    }

    #[test]
    fn given_connection_cancel_shutdown_or_unknown_outcome_when_classifying_then_not_rejected() {
        for code in ["08000", "08006", "40003", "57014", "57P01"] {
            assert!(!server_rejected(PgSeverity::Error, code), "{code}");
        }
    }

    #[test]
    fn given_fatal_severity_when_classifying_then_not_rejected() {
        assert!(!server_rejected(PgSeverity::Fatal, "42P04"));
    }
}

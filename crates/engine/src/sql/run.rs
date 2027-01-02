use super::{Bounds, Budget, ReaderUrl, SqlError, SqlValue, reader::Backend, validate, value};
use futures_util::{StreamExt, TryStreamExt};
use sqlx::{
    Column, Connection, Executor, PgConnection, Postgres, Row, SqlSafeStr, Statement, Transaction,
};
use std::{sync::Arc, time::Duration};

mod core;
use self::core::{Accumulator, TransactionPlan};

#[derive(Debug, PartialEq)]
pub struct SqlResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlValue>>,
}

#[tracing::instrument(skip_all)]
pub async fn run(reader: &ReaderUrl, sql: &str, bounds: Bounds) -> Result<SqlResult, SqlError> {
    run_until_cancelled(reader, sql, bounds, std::future::pending()).await
}

#[tracing::instrument(skip_all)]
pub async fn run_until_cancelled(
    reader: &ReaderUrl,
    sql: &str,
    bounds: Bounds,
    cancelled: impl Future<Output = ()>,
) -> Result<SqlResult, SqlError> {
    validate(sql)?;
    bounds.validate()?;
    tokio::pin!(cancelled);
    let (mut connection, backend) = tokio::select! {
        biased;
        () = &mut cancelled => return Err(SqlError::Cancelled),
        connected = reader.connect() => connected?,
    };
    let mut guard = TerminateOnDrop {
        reader,
        backend,
        runtime: tokio::runtime::Handle::current(),
        armed: true,
    };
    #[cfg(not(test))]
    let server_millis = bounds.millis;
    #[cfg(test)]
    let server_millis = reader.server_millis.unwrap_or(bounds.millis);
    let result = tokio::select! {
        biased;
        () = &mut cancelled => Err(SqlError::Cancelled),
        result = execute(SqlRun {
            connection: &mut connection,
            sql,
            bounds: &bounds,
            server_millis,
            schema: reader.namespace.schema(),
        }) => result,
    };
    if matches!(result, Err(SqlError::Cancelled | SqlError::Timeout)) {
        reader.terminate(&backend).await?;
        guard.armed = false;
        return result;
    }
    guard.armed = false;
    let resolved_result = result?;
    super::reader::close(connection).await?;
    Ok(resolved_result)
}

struct TerminateOnDrop<'a> {
    reader: &'a ReaderUrl,
    backend: Backend,
    runtime: tokio::runtime::Handle,
    armed: bool,
}

impl Drop for TerminateOnDrop<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.reader.abandon(self.backend, &self.runtime);
        }
    }
}

struct SqlRun<'a> {
    connection: &'a mut PgConnection,
    sql: &'a str,
    bounds: &'a Bounds,
    server_millis: u64,
    schema: &'a str,
}

#[tracing::instrument(skip_all)]
async fn execute(
    SqlRun { connection, sql, bounds, server_millis, schema }: SqlRun<'_>,
) -> Result<SqlResult, SqlError> {
    let plan = TransactionPlan::new(bounds, server_millis, schema);
    let mut tx = tokio::time::timeout(
        Duration::from_secs(1),
        connection.begin_with(TransactionPlan::BEGIN),
    )
    .await
    .map_err(|_| SqlError::Timeout)??;
    let result = tokio::time::timeout(plan.watchdog, query_transaction(SqlQuery {
        tx: &mut tx,
        sql,
        bounds,
        plan,
    }))
        .await
        .map_err(|_| SqlError::Timeout)??;
    tokio::time::timeout(Duration::from_secs(1), tx.rollback())
        .await
        .map_err(|_| SqlError::Timeout)??;
    Ok(result)
}

struct SqlQuery<'a, 'b> {
    tx: &'a mut Transaction<'b, Postgres>,
    sql: &'a str,
    bounds: &'a Bounds,
    plan: TransactionPlan<'a>,
}

#[tracing::instrument(skip_all)]
async fn query_transaction(
    SqlQuery { tx, sql, bounds, plan }: SqlQuery<'_, '_>,
) -> Result<SqlResult, SqlError> {
    sqlx::query("SELECT set_config('statement_timeout', $1, true)")
        .bind(plan.statement_timeout)
        .execute(&mut **tx)
        .await?;
    sqlx::query("SELECT set_config('search_path', $1, true)")
        .bind(plan.schema)
        .execute(&mut **tx)
        .await?;
    fetch(tx, sql, bounds).await
}

#[tracing::instrument(skip_all)]
async fn fetch(
    connection: &mut PgConnection,
    sql: &str,
    bounds: &Bounds,
) -> Result<SqlResult, SqlError> {
    let converted_sql: Arc<str> = Arc::from(sql);
    let statement = connection
        .prepare(sqlx::AssertSqlSafe(Arc::clone(&converted_sql)).into_sql_str())
        .await
        .map_err(query_error)?;
    let accumulator = Accumulator::new(bounds, statement.columns().iter().map(Column::name))?;
    sqlx::query(sqlx::AssertSqlSafe(converted_sql))
        .fetch(connection)
        .map_err(query_error)
        .take(accumulator.fetch_limit())
        .try_fold(accumulator, |output, row| async move {
            tokio::task::coop::consume_budget().await;
            output.push(row.columns().len(), |index, budget| {
                value::decode(&row, index, budget)
            })
        })
        .await
        .map(Accumulator::finish)
}

fn query_error(error: sqlx::Error) -> SqlError {
    if let sqlx::Error::Database(database) = &error
        && database.code().as_deref() == Some("57014")
    {
        return SqlError::StatementTimeout;
    }
    SqlError::Database(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::test_peer::{Peer, Stall};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn given_peer_stalling_rollback_when_executing_then_step_timeout_is_returned()
    -> TestResult {
        let mut peer = Peer::start(Stall::Rollback).await?;
        let result = tokio::time::timeout(Duration::from_secs(30), async {
            let mut connection = PgConnection::connect_with(&peer.options).await?;
            let result = execute(SqlRun {
                connection: &mut connection,
                sql: "SELECT 1 AS n",
                bounds: &Bounds::default(),
                server_millis: Bounds::default().millis,
                schema: "inventory",
            })
            .await;
            (&mut peer.stalled).await?;
            Ok::<_, Box<dyn std::error::Error>>(result)
        })
        .await;
        let cleanup = peer.finish().await;
        let error = result??.err().ok_or("expected an error")?;
        cleanup?;
        assert_eq!(
            error.to_string(),
            "SQL connection or transaction step exceeded time bound"
        );
        assert!(matches!(error, SqlError::Timeout));
        Ok(())
    }
}

#[cfg(test)]
#[path = "run/watchdog_tests.rs"]
mod watchdog_tests;

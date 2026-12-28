pub(crate) mod table;

use crate::cli::SqlArgs;
use anyhow::Context;
use inventory_engine::sql::{Bounds, ReaderUrl, SqlError, validate};

const DEFAULT_SQL: &str =
    "SELECT name, kind, region, id FROM inventory.resources ORDER BY account, region, kind, id";
const DEFAULT_ROWS: usize = 50;

#[tracing::instrument(skip_all)]
pub(super) async fn execute(options: SqlArgs) -> anyhow::Result<String> {
    let bounds = Bounds {
        rows: options.limit,
        ..Bounds::default()
    };
    let sql = match options.sql.as_deref() {
        Some(sql) => sql,
        None => &default_sql(options.limit),
    };
    validate(sql)?;
    bounds.validate()?;
    let database = match options.database {
        Some(url) => url.as_str().to_owned(),
        None => {
            let variable = options
                .database_env
                .as_deref()
                .map_or("INVENTORY_READER_DATABASE_URL", |name| name);
            std::env::var(variable)
                .with_context(|| format!("set {variable} to a PostgreSQL reader URL"))?
        }
    };
    let reader = ReaderUrl::establish(&database)
        .await
        .map_err(redact_database_error)?;
    let result = inventory_engine::sql::run(&reader, sql, bounds)
        .await
        .map_err(redact_database_error)?;
    table::render(&result, bounds.bytes)
}
fn default_sql(limit: usize) -> String {
    format!("{DEFAULT_SQL} LIMIT {}", limit.min(DEFAULT_ROWS))
}

fn redact_database_error(error: SqlError) -> anyhow::Error {
    match error {
        SqlError::Database(_) => anyhow::anyhow!("PostgreSQL operation failed"),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::default_sql;

    #[test]
    fn the_default_query_never_asks_for_more_rows_than_the_limit() {
        assert!(default_sql(10).ends_with(" LIMIT 10"));
        assert!(default_sql(1000).ends_with(" LIMIT 50"));
    }
}

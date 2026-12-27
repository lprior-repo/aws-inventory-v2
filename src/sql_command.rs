pub(crate) mod table;

use crate::cli::SqlArgs;
use anyhow::Context;
use inventory_engine::sql::{Bounds, ReaderUrl, SqlError, validate};

const DEFAULT_SQL: &str = "SELECT name, kind, region, id FROM inventory.resources ORDER BY account, region, kind, id LIMIT 50";

#[tracing::instrument(skip_all)]
pub(super) async fn execute(options: SqlArgs) -> anyhow::Result<String> {
    let bounds = Bounds {
        rows: options.limit,
        ..Bounds::default()
    };
    let sql = options.sql.as_deref().unwrap_or(DEFAULT_SQL);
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
fn redact_database_error(error: SqlError) -> anyhow::Error {
    match error {
        SqlError::Database(_) => anyhow::anyhow!("PostgreSQL operation failed"),
        other => other.into(),
    }
}

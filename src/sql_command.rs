mod plan;
pub(crate) mod table;

use crate::cli::SqlArgs;
use anyhow::Context;
use inventory_engine::sql::ReaderUrl;
use plan::{DatabaseSource, prepare_query, redact_database_error};

#[tracing::instrument(skip_all)]
pub(super) async fn execute(options: SqlArgs) -> anyhow::Result<String> {
    let prepared = prepare_query(options)?;
    let database = match prepared.database {
        DatabaseSource::Direct(url) => url,
        DatabaseSource::EnvVar(variable) => std::env::var(&variable)
            .with_context(|| format!("set {variable} to a PostgreSQL reader URL"))?,
    };
    let reader = ReaderUrl::establish(&database)
        .await
        .map_err(redact_database_error)?;
    let result = inventory_engine::sql::run(&reader, &prepared.sql, prepared.bounds)
        .await
        .map_err(redact_database_error)?;
    table::render(&result, prepared.bounds.bytes)
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sql(#[from] sqlx::Error),
    #[error(transparent)]
    Identity(#[from] inventory_core::inventory::InventoryError),
    #[error(transparent)]
    Record(#[from] inventory_core::record::RecordError),
    #[error("PostgreSQL connection failed")]
    PostgresConnect,
    #[error("PostgreSQL reader requires 1..=32 connections and a 1 ms..=60 s acquisition timeout")]
    PostgresOptions,
    #[error("PostgreSQL authentication failed")]
    PostgresAuthentication,
    #[error("PostgreSQL database does not exist")]
    PostgresDatabase,
    #[error("PostgreSQL inventory schema is missing")]
    PostgresSchema,
    #[error("unsupported PostgreSQL inventory schema; expected 14")]
    PostgresVersion,
    #[error("invalid stored resource row")]
    StoredRow,
    #[error("page limit must be in 1..=1000")]
    PageLimit,
    #[error("resource row exceeds the 10 MiB page budget")]
    PageBudget,
    #[error("stored SQL table name is invalid")]
    SqlName,
    #[error("stored reviewed catalog {0}")]
    ReviewedCatalog(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("invalid inventory query: {0}")]
    Query(&'static str),
    #[error("cursor is malformed, oversized, or unsupported")]
    Cursor,
    #[error("cursor does not belong to this query, database, catalog, or snapshot")]
    CursorContract,
    #[error("inventory read cancelled")]
    Cancelled,
    #[error("export options are outside the supported bounds: {0}")]
    ExportOptions(&'static str),
    #[error("export exceeded its {0} budget")]
    ExportBudget(&'static str),
    #[error("export checkpoint is malformed or does not match the output and query")]
    Checkpoint,
    #[error("export output or another active export already exists")]
    OutputExists,
    #[error("a matching resource disappeared within a pinned page")]
    InconsistentDetail,
    #[error("export was published but final directory synchronization or cleanup failed")]
    Published(#[source] std::io::Error),
    #[error("export failed and its owned partial-file cleanup also failed: {cause}")]
    Cleanup {
        cause: Box<ReadError>,
        cleanup: std::io::Error,
    },
    #[error(transparent)]
    Native(#[from] crate::native::NativeReadError),
    #[error("inventory artifact I/O failed")]
    Io(#[from] std::io::Error),
    #[error("inventory artifact encoding failed")]
    Json(#[from] serde_json::Error),
}

pub(crate) fn check_cancel(token: &tokio_util::sync::CancellationToken) -> Result<(), ReadError> {
    if token.is_cancelled() {
        Err(ReadError::Cancelled)
    } else {
        Ok(())
    }
}

pub(crate) async fn cancel_read<T>(
    token: &tokio_util::sync::CancellationToken,
    future: impl Future<Output = Result<T, crate::native::NativeReadError>>,
) -> Result<T, ReadError> {
    tokio::select! {
        biased;
        () = token.cancelled() => Err(ReadError::Cancelled),
        result = future => result.map_err(ReadError::from),
    }
}

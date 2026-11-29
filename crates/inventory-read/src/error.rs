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
    Native(#[from] cmdb_view::NativeReadError),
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
    future: impl Future<Output = Result<T, cmdb_view::NativeReadError>>,
) -> Result<T, ReadError> {
    tokio::select! {
        biased;
        () = token.cancelled() => Err(ReadError::Cancelled),
        result = future => result.map_err(ReadError::from),
    }
}

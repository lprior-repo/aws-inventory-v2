use inventory_read::StoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ViewError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(
        "unsupported schema version {0}; expected 15, 16, or 17 (open with the writer to migrate schema 14/15/16)"
    )]
    Version(i64),
    #[error(transparent)]
    Backend(#[from] inventory_graph::GraphError),
    #[error("FalkorDB operation timed out")]
    GraphTimeout,
    #[error("invalid FalkorDB graph name")]
    GraphName,
    #[error("FalkorDB response is malformed")]
    GraphResponse,
    #[error("graph traversal limits are out of range")]
    GraphLimits,
}

impl From<sqlx::Error> for ViewError {
    fn from(error: sqlx::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

impl From<inventory_core::inventory::InventoryError> for ViewError {
    fn from(error: inventory_core::inventory::InventoryError) -> Self {
        Self::Store(StoreError::from(error))
    }
}

impl From<inventory_core::record::RecordError> for ViewError {
    fn from(error: inventory_core::record::RecordError) -> Self {
        Self::Store(StoreError::from(error))
    }
}

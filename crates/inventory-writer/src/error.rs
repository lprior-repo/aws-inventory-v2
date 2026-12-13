use inventory_engine::inventory::StoreError;

use crate::WriterStats;

#[derive(Debug, thiserror::Error)]
pub enum WriterError {
    #[error("invalid group writer options: {0}")]
    Options(&'static str),
    #[error("the group writer requires an active Tokio runtime")]
    Runtime,
    #[error(
        "group writer shutdown failed: deadline_exceeded={deadline_exceeded}, failed_workers={failed_workers}, unsettled_workers={unsettled_workers}"
    )]
    Shutdown {
        deadline_exceeded: bool,
        failed_workers: u8,
        unsettled_workers: usize,
        statistics: Box<WriterStats>,
    },
}

pub(crate) fn closed() -> StoreError {
    StoreError::Invalid("group writer is not accepting work")
}
pub(crate) fn admission_timeout() -> StoreError {
    StoreError::Invalid("group writer admission deadline exceeded; page was not enqueued")
}
pub(crate) fn unknown() -> StoreError {
    StoreError::Postgres(sqlx::Error::Protocol(
        "group commit outcome may be durable; recover from persisted work cursors before retrying"
            .into(),
    ))
}

pub(crate) fn definitely_rejected(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::FleetLeaseLost
            | StoreError::StaleLease
            | StoreError::Invalid(_)
            | StoreError::Catalog(_)
            | StoreError::RuntimeCatalog(_)
            | StoreError::CatalogMismatch
            | StoreError::Domain(_)
            | StoreError::Record(_)
    )
}

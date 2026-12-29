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
    error.is_retryable_transaction_abort()
        || matches!(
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

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_harness::postgres::{TestDatabase, admin_url};

    #[test]
    fn connection_errors_and_unknown_commits_remain_ambiguous() {
        assert!(!definitely_rejected(&unknown()));
        assert!(!definitely_rejected(&StoreError::Postgres(
            sqlx::Error::PoolTimedOut
        )));
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn only_transaction_abort_codes_are_definite_postgres_rejections()
    -> Result<(), Box<dyn std::error::Error>> {
        let db = TestDatabase::create(&admin_url()?).await?;
        let pool = sqlx::PgPool::connect(db.url()).await?;
        for (statement, rejected) in [
            ("DO $$ BEGIN RAISE serialization_failure; END $$", true),
            ("DO $$ BEGIN RAISE deadlock_detected; END $$", true),
            ("DO $$ BEGIN RAISE connection_failure; END $$", false),
            ("DO $$ BEGIN RAISE lock_not_available; END $$", false),
        ] {
            let error = sqlx::query(statement)
                .execute(&pool)
                .await
                .err()
                .ok_or("expected PostgreSQL exception")?;
            assert_eq!(definitely_rejected(&StoreError::Postgres(error)), rejected);
        }
        pool.close().await;
        db.finish().await?;
        Ok(())
    }
}

use super::{DatabaseUrl, PgWriteConfig};
use crate::inventory::StoreError;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::time::Duration;

pub(super) async fn connect(
    url: &DatabaseUrl,
    config: PgWriteConfig,
) -> Result<PgPool, StoreError> {
    let pool = PgPoolOptions::new()
        .max_connections(config.max_connections())
        .acquire_timeout(Duration::from_secs(5))
        .after_connect(|connection, _| {
            Box::pin(async move {
                // Lifecycle and reference protocols recheck state in fresh
                // statements after lock waits. Snapshot readers explicitly
                // choose REPEATABLE READ inside their own transaction.
                sqlx::raw_sql(
                    "SET search_path = inventory; \
                     SET application_name = 'aws-inventory'; \
                     SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED",
                )
                .execute(connection)
                .await?;
                Ok(())
            })
        })
        .connect_with(url.options()?)
        .await
        .map_err(|_| StoreError::Invalid("PostgreSQL connection failed"))?;
    let version = pool.acquire().await?.server_version_num();
    if !crate::postgres_version::supported(version) {
        pool.close().await;
        return Err(StoreError::UnsupportedPostgresVersion);
    }
    Ok(pool)
}

pub(super) async fn check_version(pool: &PgPool) -> Result<(), StoreError> {
    let bytes = match super::schema::state(pool).await? {
        super::schema::SchemaState::Ready => {
            super::schema::metadata(pool, "schema_version").await?
        }
        super::schema::SchemaState::Incomplete => {
            return Err(StoreError::InitializationIncomplete);
        }
        super::schema::SchemaState::Absent => {
            return Err(StoreError::Invalid("inventory schema is missing"));
        }
    };
    validate_schema_version(&bytes)
}

fn validate_schema_version(bytes: &[u8]) -> Result<(), StoreError> {
    let found = std::str::from_utf8(bytes)
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .ok_or(StoreError::Invalid("invalid PostgreSQL schema version"))?;
    if found != 14 {
        return Err(StoreError::SchemaVersion { found });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_version_distinguishes_unreadable_from_unsupported() {
        assert!(validate_schema_version(b"14").is_ok());
        assert!(matches!(
            validate_schema_version(b"13"),
            Err(StoreError::SchemaVersion { found: 13 })
        ));
        for bytes in [b"".as_slice(), b"14 ", &[0xff]] {
            assert!(matches!(
                validate_schema_version(bytes),
                Err(StoreError::Invalid(_))
            ));
        }
    }
}

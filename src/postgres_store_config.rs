use anyhow::{Context, Result};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig};
use std::env::VarError;
use std::num::NonZeroUsize;

const MIN_ROWS: &str = "INVENTORY_POSTGRES_COPY_MIN_ROWS";

pub async fn open_current(
    url: &DatabaseUrl,
    config: PgWriteConfig,
    bytes: &[u8],
) -> Result<PgStore> {
    let store = PgStore::open(url, config).await?;
    if let Err(error) = store.validate_catalog(bytes).await {
        store.close().await;
        return Err(error.into());
    }
    Ok(store)
}

pub fn write_config_from_env() -> Result<PgWriteConfig> {
    write_config(env_value(MIN_ROWS)?.as_deref())
}

fn write_config(min_rows: Option<&str>) -> Result<PgWriteConfig> {
    match min_rows {
        Some(value) => {
            let threshold = value
                .parse::<NonZeroUsize>()
                .with_context(|| format!("{MIN_ROWS} must be a positive integer"))?;
            Ok(PgWriteConfig::default().with_copy_min_rows(threshold))
        }
        None => Ok(PgWriteConfig::default()),
    }
}

fn env_value(name: &str) -> Result<Option<String>> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => anyhow::bail!("{name} must be valid UTF-8"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_copy_min_rows_unset_when_configured_then_config_is_default() -> Result<()> {
        assert_eq!(write_config(None)?, PgWriteConfig::default());
        Ok(())
    }

    #[test]
    fn given_copy_min_rows_one_when_configured_then_copy_enabled_at_one_row() -> Result<()> {
        assert_eq!(
            write_config(Some("1"))?,
            PgWriteConfig::default().with_copy_min_rows(NonZeroUsize::MIN)
        );
        Ok(())
    }

    #[test]
    fn given_copy_min_rows_sixty_four_when_configured_then_threshold_is_set() -> Result<()> {
        let threshold = NonZeroUsize::new(64).context("64 is non-zero")?;
        assert_eq!(
            write_config(Some("64"))?,
            PgWriteConfig::default().with_copy_min_rows(threshold)
        );
        Ok(())
    }

    #[test]
    fn given_copy_min_rows_zero_when_configured_then_error_names_setting() {
        let error = write_config(Some("0")).err();
        assert!(error.is_some_and(|e| format!("{e:#}").contains(MIN_ROWS)));
    }

    #[test]
    fn given_copy_min_rows_non_numeric_when_configured_then_error_names_setting() {
        let error = write_config(Some("abc")).err();
        assert!(error.is_some_and(|e| format!("{e:#}").contains(MIN_ROWS)));
    }
}

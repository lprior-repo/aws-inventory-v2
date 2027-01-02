use super::Backend;

#[derive(Debug, thiserror::Error)]
pub enum ReaderPolicyError {
    #[error("invalid PostgreSQL reader URL")]
    InvalidUrl,
    #[error("SQL requires a reader role with no inventory write or administrative privileges")]
    ReaderRequired,
    #[error("SQL requires PostgreSQL setting {name} = {required}")]
    SettingRequired { name: &'static str, required: &'static str },
}
use std::time::Duration;

pub(super) const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);
pub(super) const SEARCH_PATH: &str = "SET search_path = pg_catalog";
pub(super) const PRODUCT_SCHEMAS: [&str; 2] = ["inventory", "native_scan"];

pub(super) fn validate_url(url: &str) -> Result<(), ReaderPolicyError> {
    if url.len() > 8_192 || !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
        return Err(ReaderPolicyError::InvalidUrl);
    }
    Ok(())
}

pub(super) fn checked_backend(
    reader: bool,
    pid: i32,
    started: Option<i64>,
) -> Result<Backend, ReaderPolicyError> {
    if !reader {
        return Err(ReaderPolicyError::ReaderRequired);
    }
    let inner_started = started.ok_or(ReaderPolicyError::SettingRequired {
        name: "track_activities",
        required: "on",
    })?;
    Ok(Backend {
        pid,
        started_us: inner_started,
    })
}

pub(super) fn require_standard_strings(standard: bool) -> Result<(), ReaderPolicyError> {
    if !standard {
        return Err(ReaderPolicyError::SettingRequired {
            name: "standard_conforming_strings",
            required: "on",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn reader_denial_precedes_missing_activity() {
        assert!(matches!(
            checked_backend(false, 42, None),
            Err(ReaderPolicyError::ReaderRequired)
        ));
        assert!(matches!(
            checked_backend(true, 42, None),
            Err(ReaderPolicyError::SettingRequired {
                name: "track_activities",
                required: "on"
            })
        ));
        assert!(matches!(
            checked_backend(true, 42, Some(-3)),
            Ok(Backend {
                pid: 42,
                started_us: -3
            })
        ));
        assert!(matches!(
            require_standard_strings(false),
            Err(ReaderPolicyError::SettingRequired {
                name: "standard_conforming_strings",
                required: "on"
            })
        ));
        assert!(require_standard_strings(true).is_ok());
    }

    #[test]
    fn url_scheme_is_exact() {
        for url in [
            "",
            "POSTGRES://db",
            "postgres:/db",
            " postgresql://db",
            "mysql://db",
        ] {
            assert!(matches!(validate_url(url), Err(ReaderPolicyError::InvalidUrl)));
        }
    }

    proptest! {
        #[test]
        fn url_limit_counts_bytes(long in any::<bool>(), padding in 8165_usize..8192) {
            let scheme = if long { "postgresql://" } else { "postgres://" };
            let url = format!("{scheme}é{}", "a".repeat(padding));
            prop_assert_eq!(validate_url(&url).is_ok(), url.len() <= 8192);
        }
    }
}

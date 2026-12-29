#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn config() -> SweepConfig {
    SweepConfig {
        region: None,
        max_pages: 1,
        account_execution_workers: 1,
        resume: false,
        endpoint: None,
        ca_bundle: None,
        regional_emulators: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_page_size: None,
        catalog_loaded_ms: 0,
        phase_origin: None,
    }
}

#[test]
fn malformed_requested_regions_are_rejected_during_configuration_validation() {
    for region in [
        "".to_owned(),
        "global".to_owned(),
        "us-east".to_owned(),
        "US-east-1".to_owned(),
        "us-east-1/".to_owned(),
        " us-east-1".to_owned(),
        "eu-é-1".to_owned(),
        format!("{}-1", "a".repeat(63)),
    ] {
        let config = SweepConfig {
            region: Some(region),
            ..config()
        };
        assert!(matches!(
            config.validate(),
            Err(SweepError::InvalidConfig("region is invalid"))
        ));
    }
}

#[test]
fn absent_and_bounded_requested_regions_remain_valid() -> TestResult {
    config().validate()?;
    for region in [
        "us-east-1".to_owned(),
        "us-gov-west-1".to_owned(),
        "cn-north-1".to_owned(),
        format!("{}-1", "a".repeat(62)),
    ] {
        SweepConfig {
            region: Some(region),
            ..config()
        }
        .validate()?;
    }
    Ok(())
}

#[tokio::test]
async fn invalid_requested_region_is_rejected_before_consulting_credentials() -> TestResult {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Credentials(AtomicUsize);
    impl CredentialSource for Credentials {
        fn region(&self) -> &str {
            self.0.fetch_add(1, Ordering::Relaxed);
            "us-east-1"
        }

        fn credentials_provider(
            &self,
        ) -> aws_credential_types::provider::SharedCredentialsProvider {
            crate::credentials::TestCredentials::new("us-east-1").credentials_provider()
        }
    }

    let credentials = Credentials(AtomicUsize::new(0));
    let invalid = SweepConfig {
        region: Some("invalid region".to_owned()),
        ..config()
    };
    let result = collection::Resources::new(
        &invalid,
        &credentials,
        tokio_util::sync::CancellationToken::new(),
    )
    .await;
    assert_eq!(credentials.0.load(Ordering::Relaxed), 0);
    assert!(matches!(
        result,
        Err(SweepError::InvalidConfig("region is invalid"))
    ));
    let _resources = collection::Resources::new(
        &config(),
        &credentials,
        tokio_util::sync::CancellationToken::new(),
    )
    .await?;
    assert!(credentials.0.load(Ordering::Relaxed) > 0);
    Ok(())
}

#[test]
fn page_size_outside_the_allowed_range_is_rejected() {
    for size in [0, 1_000_001] {
        let requested = SweepConfig {
            max_page_size: Some(size),
            ..config()
        };
        assert!(matches!(
            requested.validate(),
            Err(SweepError::InvalidConfig(
                "max-page-size must be in 1..=1000000"
            ))
        ));
    }
}

#[test]
fn page_size_at_either_bound_is_accepted() -> TestResult {
    for size in [1, 1_000_000] {
        let requested = SweepConfig {
            max_page_size: Some(size),
            ..config()
        };
        requested.validate()?;
    }
    Ok(())
}

#[test]
fn default_idle_pool_size_is_independent_of_machine_connection_capacity() -> TestResult {
    let (idle_timeout, pool_idle_per_host) = pool_settings(&config())?;
    assert_eq!(idle_timeout, Duration::from_secs(90));
    assert_eq!(pool_idle_per_host, usize::MAX);
    Ok(())
}

#[test]
fn standalone_sweep_watches_only_responses_and_keeps_a_custom_stall_policy() -> TestResult {
    use aws_types::{SdkConfig, sdk_config::StalledStreamProtectionConfig};
    let default_grace = StalledStreamProtectionConfig::enabled()
        .build()
        .grace_period();
    let timeout = Duration::from_millis(5_001);
    for (setup, grace) in [
        (None, default_grace),
        (Some(Duration::from_secs(5)), default_grace),
        (Some(timeout), timeout),
    ] {
        let sdk = collection::standalone_sdk_config(SdkConfig::builder().build(), setup);
        let policy = sdk
            .stalled_stream_protection()
            .ok_or("missing stall policy")?;
        assert!(!policy.upload_enabled() && policy.download_enabled());
        assert_eq!(policy.grace_period(), grace);
    }
    for custom in [
        StalledStreamProtectionConfig::disabled(),
        StalledStreamProtectionConfig::enabled()
            .upload_enabled(false)
            .grace_period(Duration::from_secs(2))
            .build(),
    ] {
        let sdk = SdkConfig::builder()
            .stalled_stream_protection(custom.clone())
            .build();
        let bound = collection::standalone_sdk_config(sdk, Some(timeout));
        let policy = bound
            .stalled_stream_protection()
            .ok_or("lost custom policy")?;
        assert_eq!(policy.upload_enabled(), custom.upload_enabled());
        assert_eq!(policy.download_enabled(), custom.download_enabled());
        assert_eq!(policy.grace_period(), custom.grace_period());
    }
    Ok(())
}

#[tokio::test]
async fn standalone_setup_deadline_is_independent_of_idle_reuse_and_admission() -> TestResult {
    let settings = SweepConfig {
        idle_timeout: Some(Duration::from_millis(567)),
        ..config()
    };
    for (requested, expected) in [
        (None, 3_000),
        (Some(1), 1),
        (Some(10_000), 10_000),
        (Some(30_000), 30_000),
    ] {
        let options = transport_options(&settings, requested.map(Duration::from_millis)).await?;
        assert_eq!(options.connect_timeout, Duration::from_millis(expected));
        assert_eq!(options.pool_idle_timeout, settings.idle_timeout);
        assert_eq!(options.max_connections, None);
        assert_eq!(options.max_idle_per_host, usize::MAX);
    }
    Ok(())
}

#[tokio::test]
async fn standalone_setup_deadline_rejects_invalid_durations_before_loading_trust_roots() {
    for timeout in [
        Duration::ZERO,
        Duration::from_nanos(999_999),
        Duration::new(30, 1),
        Duration::MAX,
    ] {
        assert!(matches!(
            StandaloneTransport::with_connect_timeout(config(), Some(timeout)).await,
            Err(SweepError::InvalidConfig(
                "connection setup timeout must be between 1 ms and 30 seconds"
            ))
        ));
    }
}

#[test]
fn explicit_idle_pool_size_is_not_bounded_by_unenforced_connections() -> TestResult {
    let (idle_timeout, pool_idle_per_host) = pool_settings(&SweepConfig {
        pool_idle_per_host: Some(769),
        ..config()
    })?;
    assert_eq!(idle_timeout, Duration::from_secs(90));
    assert_eq!(pool_idle_per_host, 769);
    Ok(())
}

#[test]
fn given_transport_overrides_when_configured_then_the_pool_uses_them() -> TestResult {
    let requested = SweepConfig {
        idle_timeout: Some(Duration::from_secs(10)),
        pool_idle_per_host: Some(64),
        ..config()
    };
    assert_eq!(pool_settings(&requested)?, (Duration::from_secs(10), 64));
    Ok(())
}

#[test]
fn invalid_idle_timeout_reports_its_value_and_range() {
    for milliseconds in [0, 90_001] {
        let requested = SweepConfig {
            idle_timeout: Some(Duration::from_millis(milliseconds)),
            ..config()
        };
        let result = pool_settings(&requested);
        assert_eq!(
            result.err().map(|error| error.to_string()),
            Some(format!(
                "invalid sweep configuration: --idle-timeout-ms (INVENTORY_SWEEP_IDLE_TIMEOUT_MS) \
                 was {milliseconds}; allowed range is 1..=90000 ms"
            ))
        );
    }
}

async fn regional_bundle(sizes: &[usize]) -> Result<Vec<u8>, SweepError> {
    let directory = tempfile::tempdir().map_err(|_| SweepError::InvalidConfig("tempdir failed"))?;
    let regions = ["us-east-1", "us-east-2", "us-east-3", "us-east-4"];
    let mut rows = String::new();
    for (index, (region, size)) in regions.iter().zip(sizes).enumerate() {
        std::fs::write(
            directory.path().join(format!("ca-{index}.pem")),
            vec![b'A'; *size],
        )
        .map_err(|_| SweepError::InvalidConfig("ca write failed"))?;
        std::fs::write(
            directory.path().join(format!("credentials-{index}")),
            format!("aws_access_key_id = KEY-{index}\naws_secret_access_key = secret-{index}\n"),
        )
        .map_err(|_| SweepError::InvalidConfig("credentials write failed"))?;
        rows.push_str(&format!(
            "{region}\thttps://127.0.0.1:19001\tca-{index}.pem\tcredentials-{index}\n"
        ));
    }
    let routes =
        crate::RegionalEmulators::parse(&format!("home\tus-east-1\n{rows}"), directory.path())
            .map_err(SweepError::InvalidConfig)?;
    Ok(regional_ca_bundle(&routes).await?)
}

#[tokio::test]
async fn regional_ca_bundle_never_exceeds_its_one_mib_limit() -> TestResult {
    const LIMIT: usize = 1_048_576;

    let exact = regional_bundle(&[LIMIT - 1]).await?;
    assert_eq!(exact.len(), LIMIT);

    assert!(matches!(
        regional_bundle(&[LIMIT]).await,
        Err(SweepError::InvalidConfig(
            "combined CA bundles exceed 1 MiB"
        ))
    ));

    let pair = regional_bundle(&[LIMIT / 2 - 1, LIMIT / 2 - 1]).await?;
    assert_eq!(pair.len(), LIMIT);

    assert!(matches!(
        regional_bundle(&[LIMIT / 2, LIMIT / 2]).await,
        Err(SweepError::InvalidConfig(
            "combined CA bundles exceed 1 MiB"
        ))
    ));
    Ok(())
}

#[test]
fn pool_idle_size_rejects_zero_without_an_inactive_connection_cap() -> TestResult {
    let requested = SweepConfig {
        pool_idle_per_host: Some(0),
        ..config()
    };
    assert!(matches!(
        pool_settings(&requested),
        Err(SweepError::InvalidPoolIdlePerHost { given: 0, min: 1 })
    ));
    assert_eq!(
        pool_settings(&SweepConfig {
            pool_idle_per_host: Some(5),
            ..config()
        })?,
        (Duration::from_secs(90), 5)
    );
    Ok(())
}

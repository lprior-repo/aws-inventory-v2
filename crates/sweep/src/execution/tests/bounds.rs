use super::*;
use descriptors::SoftLimit;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn config() -> SweepConfig {
    SweepConfig {
        region: None,
        max_pages: 1,
        account_execution_workers: 1,
        resume: false,
        endpoint: None,
        ca_bundle: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_page_size: None,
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
    assert_eq!(credentials.0.load(Ordering::Relaxed), 1);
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
fn default_idle_pool_size_respects_machine_capacity() -> TestResult {
    let connections = descriptors::machine_bound(
        Some(SoftLimit::Files(1_024)),
        descriptors::local_port_range(),
    );
    let (idle_timeout, pool_idle_per_host) = pool_settings(&config(), connections)?;
    assert_eq!(idle_timeout, Duration::from_secs(1));
    assert_eq!(
        pool_idle_per_host,
        connections.min(DEFAULT_POOL_IDLE_PER_HOST)
    );
    Ok(())
}

#[test]
fn explicit_idle_pool_size_is_not_bounded_by_unenforced_connections() -> TestResult {
    let (idle_timeout, pool_idle_per_host) = pool_settings(
        &SweepConfig {
            pool_idle_per_host: Some(769),
            ..config()
        },
        768,
    )?;
    assert_eq!(idle_timeout, Duration::from_secs(1));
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
    assert_eq!(
        pool_settings(&requested, usize::MAX)?,
        (Duration::from_secs(10), 64)
    );
    Ok(())
}

#[test]
fn invalid_idle_timeout_reports_its_value_and_range() {
    for milliseconds in [0, 90_001] {
        let requested = SweepConfig {
            idle_timeout: Some(Duration::from_millis(milliseconds)),
            ..config()
        };
        let result = pool_settings(&requested, 4);
        assert_eq!(
            result.err().map(|error| error.to_string()),
            Some(format!(
                "invalid sweep configuration: --idle-timeout-ms (INVENTORY_SWEEP_IDLE_TIMEOUT_MS) \
                 was {milliseconds}; allowed range is 1..=90000 ms"
            ))
        );
    }
}

#[test]
fn pool_idle_size_rejects_zero_without_an_inactive_connection_cap() -> TestResult {
    let requested = SweepConfig {
        pool_idle_per_host: Some(0),
        ..config()
    };
    assert!(matches!(
        pool_settings(&requested, 4),
        Err(SweepError::InvalidPoolIdlePerHost { given: 0, max: 1 })
    ));
    assert_eq!(
        pool_settings(
            &SweepConfig {
                pool_idle_per_host: Some(5),
                ..config()
            },
            4,
        )?,
        (Duration::from_secs(1), 5)
    );
    Ok(())
}

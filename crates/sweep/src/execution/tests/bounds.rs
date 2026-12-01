use super::*;
use descriptors::SoftLimit;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn config(concurrency: usize) -> SweepConfig {
    SweepConfig {
        region: None,
        max_pages: 1,
        concurrency,
        account_execution_workers: 1,
        resume: false,
        endpoint: None,
        ca_bundle: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_rps: None,
        max_rps_milli: None,
        initial_rps: None,
        per_bucket_concurrency: None,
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
            ..config(1)
        };
        assert!(matches!(
            config.validate(),
            Err(SweepError::InvalidConfig("region is invalid"))
        ));
    }
}

#[test]
fn absent_and_bounded_requested_regions_remain_valid() -> TestResult {
    config(1).validate()?;
    for region in [
        "us-east-1".to_owned(),
        "us-gov-west-1".to_owned(),
        "cn-north-1".to_owned(),
        format!("{}-1", "a".repeat(62)),
    ] {
        SweepConfig {
            region: Some(region),
            ..config(1)
        }
        .validate()?;
    }
    Ok(())
}

#[test]
fn invalid_requested_region_is_rejected_before_consulting_credentials() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Credentials(AtomicUsize);
    impl CredentialSource for Credentials {
        fn region(&self) -> &str {
            self.0.fetch_add(1, Ordering::Relaxed);
            "us-east-1"
        }

        fn resolve(
            &self,
        ) -> impl Future<Output = Result<aws_wire::sign::Credentials, crate::CredentialFailure>> + Send
        {
            std::future::ready(Err(crate::CredentialFailure {
                retryable: false,
                message: "credentials must not be resolved".to_owned(),
            }))
        }
    }

    let credentials = Credentials(AtomicUsize::new(0));
    let invalid = SweepConfig {
        region: Some("invalid region".to_owned()),
        ..config(1)
    };
    let result = collection::Resources::new(&invalid, &credentials);
    assert_eq!(credentials.0.load(Ordering::Relaxed), 0);
    assert!(matches!(
        result,
        Err(SweepError::InvalidConfig("region is invalid"))
    ));
    assert!(collection::Resources::new(&config(1), &credentials).is_ok());
    assert_eq!(credentials.0.load(Ordering::Relaxed), 1);
}

#[test]
fn given_concurrency_outside_the_limiter_range_when_validated_then_it_is_rejected() {
    for concurrency in [0, 4_097] {
        let result = config(concurrency).validate();
        assert!(matches!(
            result,
            Err(SweepError::InvalidConfig("concurrency must be in 1..=4096"))
        ));
    }
}

#[test]
fn given_a_rate_cap_outside_the_limiter_range_when_validated_then_it_is_rejected() {
    for cap in [0, 100_001] {
        let config = SweepConfig {
            max_rps: Some(cap),
            ..config(1)
        };
        let result = config.validate();
        assert!(matches!(
            result,
            Err(SweepError::InvalidConfig("max-rps must be in 1..=100000"))
        ));
    }
}

#[test]
fn given_a_rate_cap_at_either_bound_when_validated_then_it_is_accepted() -> TestResult {
    for cap in [1, 100_000] {
        let config = SweepConfig {
            max_rps: Some(cap),
            ..config(1)
        };
        config.validate()?;
    }
    Ok(())
}

#[test]
fn given_fractional_rate_caps_when_validated_then_supported_values_are_accepted() -> TestResult {
    let accepted = SweepConfig {
        max_rps_milli: Some(500),
        ..config(1)
    };
    accepted.validate()?;
    for cap in [0, 3, 1_000] {
        let rejected = SweepConfig {
            max_rps_milli: Some(cap),
            ..config(1)
        };
        assert!(matches!(
            rejected.validate(),
            Err(SweepError::InvalidConfig(_))
        ));
    }
    Ok(())
}

#[test]
fn given_a_page_size_outside_the_allowed_range_when_validated_then_it_is_rejected() {
    for size in [0, 1_000_001] {
        let config = SweepConfig {
            max_page_size: Some(size),
            ..config(1)
        };
        let result = config.validate();
        assert!(matches!(
            result,
            Err(SweepError::InvalidConfig(
                "max-page-size must be in 1..=1000000"
            ))
        ));
    }
}

#[test]
fn given_a_page_size_at_either_bound_when_validated_then_it_is_accepted() -> TestResult {
    for size in [1, 1_000_000] {
        let config = SweepConfig {
            max_page_size: Some(size),
            ..config(1)
        };
        config.validate()?;
    }
    Ok(())
}

#[tokio::test]
async fn given_the_largest_concurrency_when_resources_are_built_then_every_layer_accepts_it()
-> TestResult {
    let config = config(4_096);
    config.validate()?;
    let transport = transport_config(&config, Some(SoftLimit::Unlimited))?;
    let settings = executor_config(config.concurrency, config.per_bucket_concurrency)?;
    assert_eq!(transport.max_connections, 4_096);
    let _client = Client::new(transport)?;
    let _executor = ApiExecutor::new(settings)?;
    assert!(lease_budget(settings)? > 0);
    Ok(())
}

#[test]
fn given_a_1024_file_limit_when_concurrency_is_4096_then_connections_stop_at_768() -> TestResult {
    let config = config(4_096);
    let transport = transport_config(&config, Some(SoftLimit::Files(1_024)))?;
    assert_eq!(transport.max_connections, 768);
    assert_eq!(transport.idle_timeout, Duration::from_secs(1));
    assert_eq!(transport.pool_idle_per_host, 8);
    Ok(())
}

#[test]
fn given_one_page_at_a_time_when_configured_then_the_idle_pool_fits_the_connection_bound()
-> TestResult {
    let config = config(1);
    let transport = transport_config(&config, None)?;
    assert_eq!(transport.max_connections, 1);
    assert_eq!(transport.pool_idle_per_host, 1);
    Ok(())
}

#[test]
fn given_transport_overrides_when_configured_then_the_pool_uses_them() -> TestResult {
    let config = SweepConfig {
        idle_timeout: Some(Duration::from_secs(10)),
        pool_idle_per_host: Some(64),
        ..config(64)
    };
    let transport = transport_config(&config, Some(SoftLimit::Unlimited))?;
    assert_eq!(transport.idle_timeout, Duration::from_secs(10));
    assert_eq!(transport.pool_idle_per_host, 64);
    assert_eq!(Client::new(transport)?.statistics(), Default::default());
    Ok(())
}

#[test]
fn given_invalid_idle_timeout_when_configured_then_the_error_names_the_option_value_and_range() {
    for milliseconds in [0, 90_001] {
        let config = SweepConfig {
            idle_timeout: Some(Duration::from_millis(milliseconds)),
            ..config(64)
        };
        let result = transport_config(&config, Some(SoftLimit::Unlimited));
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
fn given_invalid_pool_size_when_configured_then_the_error_names_the_descriptor_bound() {
    for given in [0, 17] {
        let config = SweepConfig {
            pool_idle_per_host: Some(given),
            ..config(64)
        };
        let result = transport_config(&config, Some(SoftLimit::Files(272)));
        assert_eq!(
            result.err().map(|error| error.to_string()),
            Some(format!(
                "invalid sweep configuration: --pool-idle-per-host \
                 (INVENTORY_SWEEP_POOL_IDLE_PER_HOST) was {given}; allowed range is 1..=16"
            ))
        );
    }
}

mod burst;
mod provider;
mod roles;

use super::{CredentialCacheOptions, CredentialError, ProfileCredentials, cache};
use aws_credential_types::Credentials;
use aws_credential_types::provider::{ProvideCredentials, SharedCredentialsProvider};
use aws_types::{SdkConfig, region::Region};
use provider::{Mode, TestProvider};
use std::error::Error;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

fn profile(
    provider: TestProvider,
    options: CredentialCacheOptions,
) -> Result<ProfileCredentials, CredentialError> {
    ProfileCredentials::from_config_with_options(
        SdkConfig::builder()
            .region(Region::new("us-east-2"))
            .credentials_provider(SharedCredentialsProvider::new(provider))
            .build(),
        options,
    )
}

fn credentials(expiry: Option<SystemTime>) -> Credentials {
    Credentials::new(
        "TESTACCESS",
        "private-test-secret",
        Some("private-test-token".to_owned()),
        expiry,
        "test",
    )
}

#[tokio::test]
async fn given_clones_and_repeated_resolution_when_fresh_then_one_provider_call_serves_all()
-> TestResult {
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let profile = profile(provider.clone(), CredentialCacheOptions::default())?;
    assert!(profile.try_cached()?.is_none());
    let first = profile.resolve().await?;
    for _ in 0..100 {
        profile.clone().resolve().await?;
    }
    assert_eq!(provider.calls(), 1);
    assert_eq!(profile.region(), "us-east-2");
    let debug = format!("{first:?}");
    assert!(!debug.contains("private-test-secret"));
    assert!(debug.contains("** redacted **"));
    assert!(!format!("{profile:?}").contains("private-test"));
    Ok(())
}

#[tokio::test]
async fn given_concurrent_cache_misses_when_refresh_completes_then_only_one_provider_call_runs()
-> TestResult {
    let provider = TestProvider::blocked(Mode::Success(credentials(None)));
    let profile = profile(provider.clone(), CredentialCacheOptions::default())?;
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..32 {
        let copy = profile.clone();
        tasks.spawn(async move { copy.resolve().await });
    }
    provider.started.notified().await;
    tokio::task::yield_now().await;
    assert_eq!(provider.calls(), 1);
    provider.release.add_permits(1);
    for _ in 0..32 {
        tasks.join_next().await.ok_or("missing worker")???;
    }
    assert_eq!(provider.calls(), 1);
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn given_cancelled_refresh_when_next_caller_arrives_then_all_permits_and_state_recover()
-> TestResult {
    let provider = TestProvider::blocked(Mode::Success(credentials(None)));
    let profile = profile(provider.clone(), CredentialCacheOptions::default())?;
    {
        let mut pending = Box::pin(profile.resolve());
        tokio::select! {
            result = &mut pending => return Err(format!("unexpected result {result:?}").into()),
            () = provider.started.notified() => {}
        }
        assert_eq!(provider.active.load(Ordering::SeqCst), 1);
    }
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    assert_eq!(profile.inner.admission.available_permits(), 64);
    assert_eq!(profile.inner.refresh.available_permits(), 1);
    assert!(profile.try_cached()?.is_none());
    provider.release.add_permits(1);
    profile.resolve().await?;
    assert_eq!(provider.calls(), 2);
    Ok(())
}

#[tokio::test]
async fn given_full_refresh_admission_when_another_caller_arrives_then_it_fails_without_new_io()
-> TestResult {
    let provider = TestProvider::blocked(Mode::Success(credentials(None)));
    let options = CredentialCacheOptions {
        max_refresh_waiters: 1,
        ..Default::default()
    };
    let profile = profile(provider.clone(), options)?;
    let mut first = Box::pin(profile.resolve());
    tokio::select! {
        result = &mut first => return Err(format!("unexpected result {result:?}").into()),
        () = provider.started.notified() => {}
    }
    assert!(matches!(
        profile.resolve().await,
        Err(CredentialError::Busy)
    ));
    assert_eq!(provider.calls(), 1);
    provider.release.add_permits(1);
    first.await?;
    assert_eq!(profile.inner.admission.available_permits(), 1);
    Ok(())
}

#[tokio::test]
async fn given_sdk_provider_burst_at_default_bound_when_refresh_is_slow_then_one_overflow_is_rejected()
-> TestResult {
    let provider = TestProvider::blocked(Mode::Success(credentials(None)));
    let options = CredentialCacheOptions::default();
    let profile = profile(provider.clone(), options)?;
    let sdk_provider = profile.credentials_provider();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..options.max_refresh_waiters {
        let sdk_provider_copy = sdk_provider.clone();
        tasks.spawn(async move { sdk_provider_copy.provide_credentials().await.map(|_| ()) });
    }
    provider.started.notified().await;
    tokio::time::timeout(Duration::from_secs(1), async {
        while profile.inner.admission.available_permits() > 0 {
            tokio::task::yield_now().await;
        }
    })
    .await?;

    assert_eq!(provider.calls(), 1);
    assert!(sdk_provider.provide_credentials().await.is_err());
    assert_eq!(provider.calls(), 1);

    provider.release.add_permits(1);
    for _ in 0..options.max_refresh_waiters {
        tasks
            .join_next()
            .await
            .ok_or("missing provider worker")???;
    }
    assert_eq!(
        profile.inner.admission.available_permits(),
        options.max_refresh_waiters
    );
    assert_eq!(provider.calls(), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn given_provider_failure_when_callers_retry_within_backoff_then_no_request_storm_occurs()
-> TestResult {
    let provider = TestProvider::new(Mode::Failure);
    let options = CredentialCacheOptions::default();
    let profile = profile(provider.clone(), options)?;
    for _ in 0..40 {
        assert!(profile.resolve().await.is_err());
    }
    assert_eq!(provider.calls(), 1);
    tokio::time::advance(options.failure_backoff).await;
    assert!(profile.resolve().await.is_err());
    assert_eq!(provider.calls(), 2);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn given_stalled_provider_when_deadline_expires_then_future_is_cancelled_and_failure_is_cached()
-> TestResult {
    let provider = TestProvider::blocked(Mode::Success(credentials(None)));
    let options = CredentialCacheOptions {
        resolve_timeout: Duration::from_millis(10),
        ..Default::default()
    };
    let profile = profile(provider.clone(), options)?;
    assert!(matches!(
        profile.resolve().await,
        Err(CredentialError::Timeout)
    ));
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    assert_eq!(profile.inner.refresh.available_permits(), 1);
    assert!(matches!(
        profile.resolve().await,
        Err(CredentialError::Timeout)
    ));
    assert_eq!(provider.calls(), 1);
    tokio::time::advance(options.failure_backoff).await;
    provider.release.add_permits(1);
    profile.resolve().await?;
    assert_eq!(provider.calls(), 2);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn given_credentials_without_expiration_when_ttl_passes_then_provider_is_reloaded()
-> TestResult {
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let options = CredentialCacheOptions {
        non_expiring_ttl: Duration::from_secs(5),
        ..Default::default()
    };
    let profile = profile(provider.clone(), options)?;
    profile.resolve().await?;
    tokio::time::advance(Duration::from_secs(4)).await;
    assert!(profile.try_cached()?.is_some());
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(profile.try_cached()?.is_none());
    profile.resolve().await?;
    assert_eq!(provider.calls(), 2);
    Ok(())
}

#[test]
fn given_actual_expiration_when_wall_clock_moves_in_either_direction_then_cached_lifetime_is_not_extended()
-> TestResult {
    let wall = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(1_000))
        .ok_or("clock overflow")?;
    let now = cache::Now {
        wall,
        monotonic: tokio::time::Instant::now(),
    };
    let expiry = wall
        .checked_add(Duration::from_secs(100))
        .ok_or("clock overflow")?;
    let options = CredentialCacheOptions {
        refresh_before_expiry: Duration::from_secs(10),
        ..Default::default()
    };
    let cached = cache::Cached::new(credentials(Some(expiry)), now, options)?;
    let store = cache::Cache::default();
    store.publish(Ok(cached), now, options.failure_backoff)?;
    let before = cache::Now {
        monotonic: now
            .monotonic
            .checked_add(Duration::from_secs(89))
            .ok_or("clock overflow")?,
        ..now
    };
    assert!(store.read(before, |_| ())?.is_some());
    let monotonic_expired = cache::Now {
        wall: SystemTime::UNIX_EPOCH,
        monotonic: now
            .monotonic
            .checked_add(Duration::from_secs(90))
            .ok_or("clock overflow")?,
    };
    assert!(store.read(monotonic_expired, |_| ())?.is_none());
    let wall_expired = cache::Now {
        wall: wall
            .checked_add(Duration::from_secs(90))
            .ok_or("clock overflow")?,
        ..now
    };
    assert!(store.read(wall_expired, |_| ())?.is_none());
    Ok(())
}

#[test]
fn given_expiry_beyond_the_ttl_cap_when_cached_then_freshness_ends_at_the_cap() -> TestResult {
    let wall = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(1_000))
        .ok_or("clock overflow")?;
    let now = cache::Now {
        wall,
        monotonic: tokio::time::Instant::now(),
    };

    let expiry = wall
        .checked_add(Duration::from_secs(172_800))
        .ok_or("clock overflow")?;
    let options = CredentialCacheOptions {
        refresh_before_expiry: Duration::from_secs(10),
        ..Default::default()
    };
    let cached = cache::Cached::new(credentials(Some(expiry)), now, options)?;
    let store = cache::Cache::default();
    store.publish(Ok(cached), now, options.failure_backoff)?;

    let before_cap = cache::Now {
        monotonic: now
            .monotonic
            .checked_add(Duration::from_secs(86_399))
            .ok_or("clock overflow")?,
        ..now
    };
    assert!(store.read(before_cap, |_| ())?.is_some());
    let at_cap = cache::Now {
        wall,
        monotonic: now
            .monotonic
            .checked_add(Duration::from_secs(86_400))
            .ok_or("clock overflow")?,
    };
    assert!(store.read(at_cap, |_| ())?.is_none());
    Ok(())
}

#[tokio::test]
async fn given_expired_or_expiring_provider_credentials_when_resolved_then_no_signing_identity_is_published()
-> TestResult {
    for expiry in [SystemTime::UNIX_EPOCH, SystemTime::now()] {
        let provider = TestProvider::new(Mode::Success(credentials(Some(expiry))));
        let profile = profile(provider, CredentialCacheOptions::default())?;
        assert!(matches!(
            profile.resolve().await,
            Err(CredentialError::Expired)
        ));
        assert!(matches!(
            profile.try_cached(),
            Err(CredentialError::Expired)
        ));
    }
    Ok(())
}

#[tokio::test]
async fn given_invalid_provider_credentials_when_resolved_then_error_is_safe() -> TestResult {
    let invalid = Credentials::new("", "private-invalid-value", None, None, "test");
    let profile = profile(
        TestProvider::new(Mode::Success(invalid)),
        CredentialCacheOptions::default(),
    )?;
    let error = profile
        .resolve()
        .await
        .err()
        .ok_or("invalid credentials accepted")?;
    assert!(matches!(error, CredentialError::InvalidCredentials));
    assert!(!format!("{error:?}").contains("private-invalid-value"));
    assert!(!error.is_retryable());
    Ok(())
}

#[tokio::test]
async fn given_identity_outside_wire_bounds_when_resolved_then_only_exact_limits_are_accepted()
-> TestResult {
    let long_id = "A".repeat(129);
    let max_id = "A".repeat(128);
    let long_secret = "s".repeat(129);
    let max_secret = "s".repeat(128);
    let long_token = "t".repeat(16_385);
    let max_token = "t".repeat(16_384);
    let cases = [
        (
            "empty access key id",
            "",
            "private-test-secret",
            Some("private-test-token"),
            false,
        ),
        (
            "access key id with hyphen",
            "TEST-ACCESS",
            "private-test-secret",
            Some("private-test-token"),
            false,
        ),
        (
            "access key id with space",
            "TEST ACCESS",
            "private-test-secret",
            Some("private-test-token"),
            false,
        ),
        (
            "access key id with non-ascii letter",
            "TEST\u{c4}CCESS",
            "private-test-secret",
            Some("private-test-token"),
            false,
        ),
        (
            "access key id over 128 bytes",
            long_id.as_str(),
            "private-test-secret",
            Some("private-test-token"),
            false,
        ),
        (
            "access key id at 128 bytes",
            max_id.as_str(),
            "private-test-secret",
            Some("private-test-token"),
            true,
        ),
        (
            "empty secret",
            "TESTACCESS",
            "",
            Some("private-test-token"),
            false,
        ),
        (
            "secret with space",
            "TESTACCESS",
            "private secret",
            Some("private-test-token"),
            false,
        ),
        (
            "secret with tab",
            "TESTACCESS",
            "private\tsecret",
            Some("private-test-token"),
            false,
        ),
        (
            "secret over 128 bytes",
            "TESTACCESS",
            long_secret.as_str(),
            Some("private-test-token"),
            false,
        ),
        (
            "secret at 128 bytes",
            "TESTACCESS",
            max_secret.as_str(),
            Some("private-test-token"),
            true,
        ),
        (
            "empty session token",
            "TESTACCESS",
            "private-test-secret",
            Some(""),
            false,
        ),
        (
            "session token with space",
            "TESTACCESS",
            "private-test-secret",
            Some("private token"),
            false,
        ),
        (
            "session token over 16384 bytes",
            "TESTACCESS",
            "private-test-secret",
            Some(long_token.as_str()),
            false,
        ),
        (
            "session token at 16384 bytes",
            "TESTACCESS",
            "private-test-secret",
            Some(max_token.as_str()),
            true,
        ),
        (
            "no session token",
            "TESTACCESS",
            "private-test-secret",
            None,
            true,
        ),
    ];
    for (name, id, secret, token, accepted) in cases {
        let provider = TestProvider::new(Mode::Success(Credentials::new(
            id,
            secret,
            token.map(str::to_owned),
            None,
            "test",
        )));
        let outcome = profile(provider, CredentialCacheOptions::default())?
            .resolve()
            .await
            .map(|_| ());
        match (accepted, outcome) {
            (true, Ok(())) | (false, Err(CredentialError::InvalidCredentials)) => {}
            (_, matched_outcome) => {
                return Err(format!("{name}: accepted={accepted}, got {matched_outcome:?}").into());
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn given_provider_secret_in_error_when_rendered_then_entire_source_chain_is_redacted()
-> TestResult {
    for mode in [Mode::Failure, Mode::InvalidConfiguration] {
        let provider = TestProvider::new(mode);
        let profile = profile(provider, CredentialCacheOptions::default())?;
        let error = profile
            .resolve()
            .await
            .err()
            .ok_or("provider failure accepted")?;
        assert_eq!(error.to_string(), "AWS credential provider failed");
        assert!(!format!("{error:?}").contains("private-provider-material"));
        let source_provider = profile
            .source_config()
            .credentials_provider()
            .ok_or("provider missing")?;
        let mapped = source_provider
            .provide_credentials()
            .await
            .err()
            .ok_or("provider error missing")?;
        let mut error_chain: Option<&(dyn Error + 'static)> = Some(&mapped);
        for _ in 0..4 {
            let Some(current) = error_chain else {
                break;
            };
            assert!(!format!("{current:?}").contains("private-provider-material"));
            error_chain = current.source();
        }
        assert!(error_chain.is_none());
    }
    Ok(())
}

#[tokio::test]
async fn given_reused_source_config_when_sdk_and_provider_resolve_then_the_same_cache_is_used()
-> TestResult {
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let profile = profile(provider.clone(), CredentialCacheOptions::default())?;
    let source = profile.source_config();
    let sdk = source.credentials_provider().ok_or("provider missing")?;
    let raw = sdk.provide_credentials().await?;
    assert_eq!(raw.access_key_id(), "TESTACCESS");
    profile.resolve().await?;
    assert_eq!(provider.calls(), 1);
    assert_eq!(
        source.retry_config().map(|retry| retry.max_attempts()),
        Some(1)
    );
    assert_eq!(
        source
            .timeout_config()
            .and_then(|value| value.operation_timeout()),
        Some(Duration::from_secs(30))
    );
    Ok(())
}

#[test]
fn given_invalid_options_when_configuring_then_no_provider_work_is_possible() -> TestResult {
    let invalid = CredentialCacheOptions {
        max_refresh_waiters: 0,
        ..Default::default()
    };
    assert!(matches!(
        invalid.validate(),
        Err(CredentialError::InvalidCacheOptions)
    ));
    let too_long = CredentialCacheOptions {
        resolve_timeout: Duration::from_secs(121),
        ..Default::default()
    };
    assert!(too_long.validate().is_err());
    assert!(super::options::validate_region("aws-global").is_err());
    assert!(super::options::validate_region("us--east-1").is_err());
    for region in ["0", "east-1", "us-1"] {
        assert!(super::options::validate_region(region).is_err(), "{region}");
    }
    assert!(super::options::validate_profile(Some("private\nprofile")).is_err());
    for region in ["us-east-1", "us-gov-west-1", "cn-north-1", "eusc-de-east-1"] {
        super::options::validate_region(region)?;
    }
    Ok(())
}

#[test]
fn publication_rechecks_both_clocks_before_returning_a_signing_identity() -> TestResult {
    let now = cache::Now {
        wall: SystemTime::UNIX_EPOCH,
        monotonic: tokio::time::Instant::now(),
    };
    let options = CredentialCacheOptions {
        refresh_before_expiry: Duration::from_secs(10),
        ..Default::default()
    };
    let ttl = Duration::from_secs(1);
    let expiry = now
        .wall
        .checked_add(Duration::from_secs(11))
        .ok_or("wall expiry")?;
    for published_at in [
        cache::Now {
            wall: now.wall.checked_add(ttl).ok_or("wall deadline")?,
            ..now
        },
        cache::Now {
            monotonic: now.monotonic.checked_add(ttl).ok_or("monotonic deadline")?,
            ..now
        },
    ] {
        let value = cache::Cached::new(credentials(Some(expiry)), now, options)?;
        let store = cache::Cache::default();
        assert!(matches!(
            store.publish(Ok(value), published_at, ttl),
            Err(CredentialError::Expired)
        ));
        assert!(matches!(
            store.read(published_at, |_| ()),
            Err(CredentialError::Expired)
        ));
    }
    Ok(())
}

#[test]
fn publication_requires_every_applicable_deadline_to_be_in_the_future() -> TestResult {
    let start = cache::Now {
        wall: SystemTime::UNIX_EPOCH + Duration::from_secs(1),
        monotonic: tokio::time::Instant::now(),
    };
    let options = CredentialCacheOptions {
        refresh_before_expiry: Duration::from_secs(10),
        non_expiring_ttl: Duration::from_secs(60),
        ..Default::default()
    };
    let expiry = start.wall + Duration::from_secs(70);
    for (seconds, before_cutoff) in [
        (0, true),
        (1, true),
        (60, true),
        (61, false),
        (62, false),
        (86_401, false),
        (86_402, false),
    ] {
        assert_publication_deadlines(start, options, Some(expiry), seconds, before_cutoff)?;
    }
    assert_publication_deadlines(start, options, None, 86_402, true)
}

fn assert_publication_deadlines(
    start: cache::Now,
    options: CredentialCacheOptions,
    expiry: Option<SystemTime>,
    seconds: u64,
    before_wall_cutoff: bool,
) -> TestResult {
    for elapsed in [0, 59, 60, 61, 86_400] {
        let now = cache::Now {
            wall: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
            monotonic: start.monotonic + Duration::from_secs(elapsed),
        };
        let value = cache::Cached::new(credentials(expiry), start, options)?;
        let store = cache::Cache::default();
        let published = store.publish(Ok(value), now, options.failure_backoff);
        let cached = store.read(now, |_| ());
        if before_wall_cutoff && elapsed < 60 {
            assert!(published.is_ok());
            assert_eq!(cached?, Some(()));
        } else {
            assert!(matches!(published, Err(CredentialError::Expired)));
            assert!(matches!(cached, Err(CredentialError::Expired)));
        }
    }
    Ok(())
}

#[test]
fn cached_busy_remains_retryable_until_backoff_ends() -> TestResult {
    let now = cache::Now::capture();
    let backoff = Duration::from_secs(1);
    let store = cache::Cache::default();
    assert!(matches!(
        store.publish(Err(CredentialError::Busy), now, backoff),
        Err(CredentialError::Busy)
    ));
    let Err(error) = store.read(now, |_| ()) else {
        return Err("missing cached overload".into());
    };
    assert!(matches!(error, CredentialError::Busy));
    assert!(error.is_retryable());
    let retry = cache::Now {
        monotonic: now.monotonic.checked_add(backoff).ok_or("retry deadline")?,
        ..now
    };
    assert!(store.read(retry, |_| ())?.is_none());
    Ok(())
}

#[test]
fn given_published_credentials_when_they_lapse_at_once_then_the_publisher_still_gets_them()
-> TestResult {
    let now = cache::Now {
        wall: SystemTime::UNIX_EPOCH,
        monotonic: tokio::time::Instant::now(),
    };
    let options = CredentialCacheOptions {
        refresh_before_expiry: Duration::from_secs(10),
        ..Default::default()
    };
    let expiry = SystemTime::UNIX_EPOCH + Duration::from_secs(11);
    let cached = cache::Cached::new(credentials(Some(expiry)), now, options)?;
    let store = cache::Cache::default();
    let published = store.publish(Ok(cached), now, options.failure_backoff)?;
    let lapsed = cache::Now {
        wall: SystemTime::UNIX_EPOCH + Duration::from_secs(2),
        monotonic: now.monotonic + Duration::from_secs(2),
    };
    assert_eq!(published.access_key_id(), "TESTACCESS");
    assert!(store.read(lapsed, |_| ())?.is_none());
    Ok(())
}

#[test]
fn given_provider_configuration_errors_when_classified_then_only_recoverable_failures_retry() {
    use aws_credential_types::provider::error::CredentialsError;
    assert!(
        !CredentialError::Provider(CredentialsError::invalid_configuration("private"))
            .is_retryable()
    );
    assert!(!CredentialError::Provider(CredentialsError::not_loaded_no_source()).is_retryable());
    assert!(CredentialError::Provider(CredentialsError::provider_error("private")).is_retryable());
    assert!(CredentialError::Timeout.is_retryable());
    assert!(CredentialError::Busy.is_retryable());
}

#[test]
#[ignore = "manual credential-cache timing probe"]
fn credential_cache_timing_probe() -> TestResult {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let cached = profile(provider.clone(), CredentialCacheOptions::default())?;
    runtime.block_on(cached.resolve())?;
    let samples = 100_000_u32;
    let before = std::time::Instant::now();
    runtime.block_on(async {
        for _ in 0..samples {
            std::hint::black_box(provider.provide_credentials().await?);
        }
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    })?;
    let uncached = before.elapsed();
    let next_before = std::time::Instant::now();
    for _ in 0..samples {
        std::hint::black_box(cached.try_cached()?.ok_or("cache missed")?);
    }
    let cached_elapsed = next_before.elapsed();
    println!(
        "credential_cache samples={samples} uncached_ns_per_call={} cached_ns_per_call={} provider_calls={}",
        uncached.as_nanos() / u128::from(samples),
        cached_elapsed.as_nanos() / u128::from(samples),
        provider.calls()
    );
    Ok(())
}

#[test]
fn given_throttled_provider_failure_when_replayed_from_cache_then_throttle_signal_survives()
-> TestResult {
    use aws_credential_types::provider::error::CredentialsError;

    #[derive(Debug)]
    struct UnhandledSts(&'static str);

    impl std::fmt::Display for UnhandledSts {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(formatter, "unhandled error ({})", self.0)
        }
    }

    impl Error for UnhandledSts {}

    let now = cache::Now {
        wall: SystemTime::UNIX_EPOCH,
        monotonic: tokio::time::Instant::now(),
    };
    let store = cache::Cache::default();
    let throttled =
        CredentialError::Provider(CredentialsError::provider_error(UnhandledSts("Throttling")));
    if store
        .publish(Err(throttled), now, Duration::from_secs(1))
        .is_ok()
    {
        return Err("publishing a failure should return it".into());
    }
    let Err(replayed) = store.read(now, |_| ()) else {
        return Err("a cached failure should be replayed".into());
    };
    if !replayed.is_retryable() {
        return Err("a throttled failure should stay retryable".into());
    }
    let provider = replayed.into_provider();
    let mut current: Option<&(dyn Error + 'static)> = Some(&provider);
    let mut throttle = false;
    while let Some(cause) = current {
        throttle |= cause.to_string() == "AWS credential provider was throttled";
        current = cause.source();
    }
    if throttle {
        Ok(())
    } else {
        Err("replayed failure lost the throttle signal".into())
    }
}

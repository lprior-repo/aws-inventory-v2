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
use aws_credential_types::provider::error::CredentialsError;
use std::task::{Context, Waker};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Success,
    Failure,
    Timeout,
    CancelLeader,
}

#[tokio::test(start_paused = true)]
async fn sdk_burst_shares_publication_and_releases_all_slots() -> TestResult {
    for outcome in [
        Outcome::Success,
        Outcome::Failure,
        Outcome::Timeout,
        Outcome::CancelLeader,
    ] {
        burst(outcome).await?;
    }
    Ok(())
}

async fn burst(outcome: Outcome) -> TestResult {
    let provider = TestProvider::blocked(if outcome == Outcome::Failure {
        Mode::Failure
    } else {
        Mode::Success(credentials(None))
    });
    let options = CredentialCacheOptions::default();
    let profile = profile(provider.clone(), options)?;
    let sdk = profile
        .source_config()
        .credentials_provider()
        .ok_or("missing SDK provider")?;
    let mut waiters = Vec::new();
    for _ in 0..options.max_refresh_waiters {
        let mut waiter = Box::pin(sdk.provide_credentials());
        assert!(
            waiter
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        waiters.push(waiter);
    }
    assert_eq!(provider.calls(), 1);
    assert_eq!(profile.inner.admission.available_permits(), 0);
    for _ in 0..16 {
        let Err(error @ CredentialsError::ProviderError(_)) = sdk.provide_credentials().await
        else {
            return Err("SDK overflow must be a retryable provider error".into());
        };
        assert_eq!(
            error.source().ok_or("missing overload detail")?.to_string(),
            CredentialError::Busy.to_string()
        );
    }
    if outcome == Outcome::CancelLeader {
        drop(waiters.remove(0));
        assert_eq!(provider.active.load(Ordering::SeqCst), 0);
        assert_eq!(profile.inner.admission.available_permits(), 1);
    }
    if outcome == Outcome::Timeout {
        tokio::time::advance(options.resolve_timeout).await;
    } else {
        provider.release.add_permits(1);
    }
    let expected_success = matches!(outcome, Outcome::Success | Outcome::CancelLeader);
    for waiter in waiters {
        let value = waiter.await;
        assert_eq!(value.is_ok(), expected_success, "{outcome:?}");
        if let Err(error) = value {
            assert!(!format!("{error:?}").contains("private-provider-material"));
        }
    }
    let calls = if outcome == Outcome::CancelLeader {
        2
    } else {
        1
    };
    assert_eq!(provider.calls(), calls);
    assert_eq!(provider.active.load(Ordering::SeqCst), 0);
    assert_eq!(
        profile.inner.admission.available_permits(),
        options.max_refresh_waiters
    );
    assert_eq!(profile.inner.refresh.available_permits(), 1);
    assert_eq!(sdk.provide_credentials().await.is_ok(), expected_success);
    assert_eq!(provider.calls(), calls);
    if !expected_success {
        tokio::time::advance(options.failure_backoff).await;
        provider.release.add_permits(1);
        assert_eq!(
            sdk.provide_credentials().await.is_ok(),
            outcome == Outcome::Timeout
        );
        assert_eq!(provider.calls(), 2);
    }
    Ok(())
}

#[tokio::test]
async fn publication_between_cache_miss_and_full_admission_wins_over_busy() -> TestResult {
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let options = CredentialCacheOptions::default();
    let profile = profile(provider.clone(), options)?;
    assert!(profile.try_cached()?.is_none());
    profile.resolve().await?;
    let _held = profile
        .inner
        .admission
        .acquire_many(u32::try_from(options.max_refresh_waiters)?)
        .await?;
    profile.refresh().await?;
    assert_eq!(provider.calls(), 1);
    Ok(())
}

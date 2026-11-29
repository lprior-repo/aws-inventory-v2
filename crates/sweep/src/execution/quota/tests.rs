use super::*;
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};
use tokio::time::{Instant, sleep};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixture_config() -> SweepConfig {
    SweepConfig {
        region: None,
        max_pages: 10,
        concurrency: 4,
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

#[tokio::test(start_paused = true)]
async fn second_account_job_preserves_fractional_pacing_and_resets_metrics() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let config = SweepConfig {
        max_rps: None,
        max_rps_milli: Some(500),
        ..fixture_config()
    };
    let quota = AccountQuotaState::new(&account, &config, QuotaBudget::new(8)?)?;
    let first = quota.begin(&account, &config)?;
    let start = first
        .execute("same", || async { Ok(Instant::now()) })
        .await?;
    drop(first);
    let second = quota.begin(&account, &config)?;
    assert_eq!(second.stats().attempts, 0);
    let next = second
        .execute("same", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_secs(2));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn changed_account_concurrency_or_rate_is_rejected_without_consuming_the_loan() -> TestResult
{
    let account = AccountId::parse("123456789012")?;
    let config = SweepConfig {
        concurrency: 4,
        max_rps: Some(10),
        ..fixture_config()
    };
    let quota = AccountQuotaState::new(&account, &config, QuotaBudget::new(8)?)?;
    assert!(
        quota
            .begin(&AccountId::parse("234567890123")?, &config)
            .is_err()
    );
    assert!(
        quota
            .begin(
                &account,
                &SweepConfig {
                    concurrency: 2,
                    ..config.clone()
                }
            )
            .is_err()
    );
    assert!(
        quota
            .begin(
                &account,
                &SweepConfig {
                    max_rps: Some(20),
                    ..config.clone()
                }
            )
            .is_err()
    );
    let changed_page_policy = SweepConfig {
        max_pages: 3,
        max_page_size: Some(50),
        ..config
    };
    quota
        .begin(&account, &changed_page_policy)?
        .execute("bucket", || async { Ok(()) })
        .await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn changed_initial_rate_or_bucket_window_is_rejected_but_worker_count_can_change()
-> TestResult {
    let account = AccountId::parse("123456789012")?;
    let config = SweepConfig {
        concurrency: 32,
        max_rps: Some(100),
        initial_rps: Some(50),
        per_bucket_concurrency: Some(16),
        ..fixture_config()
    };
    let quota = AccountQuotaState::new(&account, &config, QuotaBudget::new(8)?)?;
    for changed in [
        SweepConfig {
            initial_rps: Some(60),
            ..config.clone()
        },
        SweepConfig {
            per_bucket_concurrency: Some(32),
            ..config.clone()
        },
    ] {
        assert!(quota.begin(&account, &changed).is_err());
    }
    quota
        .begin(
            &account,
            &SweepConfig {
                account_execution_workers: 4,
                ..config
            },
        )?
        .execute("bucket", || async { Ok(()) })
        .await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelled_account_job_preserves_retry_after_for_the_next_job() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let config = SweepConfig {
        max_rps: Some(10),
        ..fixture_config()
    };
    let quota = AccountQuotaState::new(&account, &config, QuotaBudget::new(8)?)?;
    let first = quota.begin(&account, &config)?;
    let start = Instant::now();
    let request = first.execute("bucket", || async {
        Err::<(), _>(ApiError::RetryAfter {
            kind: RetryKind::Transient,
            message: "fixture".into(),
            retry_after: RetryAfter::Delay(Duration::from_secs(20)),
        })
    });
    let cancel = async {
        sleep(Duration::from_millis(50)).await;
        first.cancel();
    };
    let (result, ()) = tokio::join!(request, cancel);
    assert_eq!(result, Err(ApiError::Cancelled));
    drop(first);
    let second = quota.begin(&account, &config)?;
    assert!(!second.is_cancelled());
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_secs(20));
    assert_eq!(second.stats().attempts, 1);
    Ok(())
}

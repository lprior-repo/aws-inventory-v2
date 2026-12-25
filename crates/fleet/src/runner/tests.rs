use super::{
    AccountSweepSummary, FleetPlan, Outcome, StoreError, SweepError, Target, record_aws_limits, recover_poisoned,
    report, sweep_failure_code,
};
use inventory_sweep::ScopeOutcomes;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn target() -> Result<Target, Box<dyn std::error::Error>> {
    FleetPlan::from_toml(
        br#"version = 1
targets = [{ account = "123456789012", home_region = "us-east-1" }]"#,
        &HOST,
    )?
    .targets()
    .first()
    .cloned()
    .ok_or_else(|| "missing target".into())
}

#[test]
fn unobserved_scopes_and_pending_work_remain_partial_in_fleet_reports() -> TestResult {
    let target = target()?;
    for (unobserved, work_remaining, expected) in [
        (0, 0, Outcome::Complete),
        (1, 0, Outcome::Partial),
        (0, 1, Outcome::Partial),
    ] {
        let summary = AccountSweepSummary {
            outcomes: ScopeOutcomes {
                complete: 1,
                unobserved,
                ..ScopeOutcomes::default()
            },
            work_remaining,
            ..AccountSweepSummary::default()
        };
        let result = report(&target, summary, ELAPSED_MS)?;
        assert_eq!(result.outcome, expected);
        assert_eq!(result.elapsed_ms, ELAPSED_MS);
        assert_eq!(result.scopes_incomplete, unobserved);
        assert_eq!(result.work_remaining, work_remaining);
        assert_eq!(
            result.error_code.as_deref(),
            (expected == Outcome::Partial).then_some("incomplete_scopes")
        );
    }
    Ok(())
}

#[test]
fn overflowing_incomplete_counts_preserve_the_fleet_failure_code() -> TestResult {
    let summary = AccountSweepSummary {
        outcomes: ScopeOutcomes {
            partial: u64::MAX,
            failed: 1,
            ..ScopeOutcomes::default()
        },
        ..AccountSweepSummary::default()
    };
    let error = report(&target()?, summary, ELAPSED_MS)
        .err()
        .ok_or("overflow was not rejected")?;
    assert_eq!(error.outcome, Outcome::Failed);
    assert_eq!(error.code, "scope_count_overflow");
    Ok(())
}

#[test]
fn mixed_incomplete_scopes_keep_valid_counts_and_a_partial_outcome() -> TestResult {
    let summary = AccountSweepSummary {
        rows: 17,
        outcomes: ScopeOutcomes {
            complete: 13,
            partial: 2,
            inaccessible: 3,
            unsupported: 5,
            failed: 7,
            unobserved: 11,
        },
        work_remaining: 19,
        ..AccountSweepSummary::default()
    };
    let result = report(&target()?, summary, ELAPSED_MS)?;
    assert_eq!(result.outcome, Outcome::Partial);
    assert_eq!(result.elapsed_ms, ELAPSED_MS);
    assert!(result.counts_complete);
    assert_eq!(result.rows, 17);
    assert_eq!(result.scopes_complete, 13);
    assert_eq!(result.scopes_incomplete, 28);
    assert_eq!(result.work_remaining, 19);
    assert_eq!(result.error_code.as_deref(), Some("incomplete_scopes"));
    Ok(())
}

#[test]
fn report_mapping_passes_the_supplied_elapsed_value_and_settles_every_outcome() -> TestResult {
    let target = target()?;
    for (outcomes, work_remaining, expected) in [
        (
            ScopeOutcomes {
                complete: 2,
                ..ScopeOutcomes::default()
            },
            0,
            Outcome::Complete,
        ),
        (
            ScopeOutcomes {
                complete: 2,
                partial: 1,
                ..ScopeOutcomes::default()
            },
            0,
            Outcome::Partial,
        ),
        (ScopeOutcomes::default(), 5, Outcome::Partial),
    ] {
        let summary = AccountSweepSummary {
            outcomes,
            work_remaining,
            ..AccountSweepSummary::default()
        };
        let mapped = report(&target, summary, u64::MAX)?;
        assert_eq!(mapped.elapsed_ms, u64::MAX);
        assert_eq!(mapped.outcome, expected);
        assert_eq!(mapped.scopes_complete, outcomes.complete);
        assert_eq!(
            mapped.scopes_incomplete,
            outcomes.incomplete_count().ok_or("count overflow")?
        );
    }
    let overflow = AccountSweepSummary {
        outcomes: ScopeOutcomes {
            partial: u64::MAX,
            unobserved: 1,
            ..ScopeOutcomes::default()
        },
        ..AccountSweepSummary::default()
    };
    let error = report(&target, overflow, 17)
        .err()
        .ok_or("overflow was not rejected")?;
    assert_eq!(error.outcome, Outcome::Failed);
    assert_eq!(error.code, "scope_count_overflow");
    Ok(())
}

#[test]
fn sweep_failures_keep_store_configuration_and_lease_causes_apart() {
    let codes = [
        SweepError::InvalidConfig("max_pages"),
        SweepError::Store(StoreError::FleetLeaseLost),
        SweepError::Store(StoreError::CatalogMismatch),
        SweepError::Operation("page"),
    ]
    .map(|error| sweep_failure_code(&error));
    assert_eq!(
        codes,
        [
            "sweep_configuration",
            "fleet_lease_lost",
            "sweep_store_failed",
            "sweep_failed",
        ]
    );
}

#[test]
fn a_poisoned_limit_store_still_records_samples() -> TestResult {
    let retained = std::sync::Mutex::new(Vec::new());
    let poisoned = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _held = retained.lock();
                std::panic::resume_unwind(Box::new(()));
            })
            .join()
            .is_err()
    });
    assert!(poisoned && retained.is_poisoned());
    let sample = inventory_sweep::BucketLimit {
        bucket: "ec2:DescribeInstances".to_owned(),
        requests: 1,
        throttles: 0,
        peak_in_flight: 1,
        in_flight_at_first_throttle: None,
        concurrency_target: None,
        cooldown_remaining_ms: 0,
        longest_retry_chain_ms: 0,
    };
    record_aws_limits(true, &retained, std::slice::from_ref(&sample))?;
    let recorded = recover_poisoned(retained.into_inner());
    assert_eq!(recorded.len(), 1);
    Ok(())
}

#[test]
fn warm_job_limit_sampling_retains_zero_samples_while_cli_sampling_is_preserved() -> TestResult {
    let retained = std::sync::Mutex::new(Vec::new());
    let sample = inventory_sweep::BucketLimit {
        bucket: "ec2:DescribeInstances".to_owned(),
        requests: 12,
        throttles: 1,
        peak_in_flight: 2,
        in_flight_at_first_throttle: Some(2),
        concurrency_target: Some(1),
        cooldown_remaining_ms: 0,
        longest_retry_chain_ms: 0,
    };
    for _ in 0..1_000 {
        record_aws_limits(false, &retained, std::slice::from_ref(&sample))?;
    }
    assert_eq!(
        retained
            .lock()
            .map(|samples| samples.len())
            .unwrap_or(usize::MAX),
        0
    );

    record_aws_limits(true, &retained, std::slice::from_ref(&sample))?;
    assert_eq!(
        retained
            .lock()
            .map(|samples| samples.len())
            .unwrap_or(usize::MAX),
        1
    );
    Ok(())
}

const HOST: inventory_fleet_core::Host = inventory_fleet_core::Host {
    memory: inventory_fleet_core::HostMemory {
        bytes: inventory_fleet_core::FALLBACK_PAGE_MEMORY,
        source: inventory_fleet_core::MemorySource::Fallback,
    },
    parallelism: inventory_fleet_core::Parallelism::Unavailable,
};

const ELAPSED_MS: u64 = 4_321;

#[tokio::test]
#[ignore = "requires a disposable empty PostgreSQL 18 database and a reviewed catalog"]
async fn independent_account_runs_wait_for_retained_lease() -> TestResult {
    use super::claim_account_run;
    use inventory_core::inventory::AccountId;
    use inventory_engine::inventory::{
        CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry,
    };

    let url = DatabaseUrl::parse(&std::env::var("INVENTORY_FLEET_LEASE_TEST_URL")?)?;
    let bytes = std::fs::read(
        std::env::var_os("INVENTORY_FLEET_LEASE_TEST_CATALOG")
            .ok_or("missing INVENTORY_FLEET_LEASE_TEST_CATALOG")?,
    )?;
    let catalog = CompleteCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::from_complete(&catalog)?;
    let store = PgStore::create_fresh(&url, registry, PgWriteConfig::default()).await?;
    let a = AccountId::parse("123456789012")?;
    let b = AccountId::parse("987654321098")?;
    let contract = [7; 32];
    let lease_ms = 120_000;

    let first = claim_account_run(&store, &a, &contract, lease_ms)
        .await
        .map_err(|failure| failure.code)?;
    let retry = store
        .claim_fleet(&a, first.owner(), &contract, lease_ms)
        .await?;
    assert_eq!(retry.as_ref(), Some(&first));
    let second_account = claim_account_run(&store, &b, &contract, lease_ms)
        .await
        .map_err(|failure| failure.code)?;
    let competing = claim_account_run(&store, &a, &contract, lease_ms)
        .await
        .err()
        .ok_or("independent invocation reclaimed retained lease")?;
    assert_eq!(competing.outcome, Outcome::Busy);
    assert_eq!(competing.code, "account_owned_by_another_worker");
    assert_eq!(
        store
            .claim_fleet(&b, second_account.owner(), &contract, lease_ms)
            .await?,
        Some(second_account.clone())
    );
    assert_eq!(
        store
            .claim_fleet(&a, first.owner(), &contract, lease_ms)
            .await?,
        Some(first.clone())
    );

    store.release_fleet(&first).await?;
    let next = claim_account_run(&store, &a, &contract, lease_ms)
        .await
        .map_err(|failure| failure.code)?;
    assert_ne!(next.owner(), first.owner());
    assert_eq!(Some(next.epoch()), first.epoch().checked_add(1));
    store.release_fleet(&next).await?;
    store.release_fleet(&second_account).await?;
    store.close().await;
    Ok(())
}

use inventory_fleet_core::{Budget, BudgetSpec, Shard};

#[test]
fn single_account_profile_reserves_the_full_512_call_window()
-> Result<(), Box<dyn std::error::Error>> {
    let spec: BudgetSpec = serde_json::from_str(include_str!(
        "../../../deploy/fleet-budget-single-account.json"
    ))?;
    let budget = Budget::new(spec)?;
    assert_eq!(budget.spec().active_accounts, 1);
    assert_eq!(budget.spec().calls_per_account, 512);
    assert_eq!(budget.effective_global_calls(), 512);
    assert_eq!(budget.spec().max_connection_idle_seconds, 30);
    assert_eq!(budget.spec().idle_connections_per_host, 8);
    Ok(())
}

#[test]
fn effective_window_never_exceeds_either_memory_or_call_limit()
-> Result<(), Box<dyn std::error::Error>> {
    let budget = Budget::new(BudgetSpec::default())?;
    assert!(budget.effective_global_calls() <= budget.spec().global_calls);
    let reservation = u64::from(budget.effective_global_calls())
        .checked_mul(budget.page_reservation_bytes())
        .ok_or("overflow")?;
    assert!(reservation <= budget.spec().page_memory_bytes);
    Ok(())
}

#[test]
fn insufficient_memory_and_invalid_rates_are_rejected() {
    let spec = BudgetSpec {
        page_memory_bytes: 65_536,
        ..BudgetSpec::default()
    };
    assert!(Budget::new(spec).is_err());
    for value in [0, 1, 3, 1_001, 50_500, 100_000_001] {
        assert!(
            Budget::new(BudgetSpec {
                max_rps_milli: Some(value),
                ..BudgetSpec::default()
            })
            .is_err()
        );
    }
}

#[test]
fn omitted_admission_fields_preserve_legacy_serialization() -> Result<(), Box<dyn std::error::Error>>
{
    let legacy: BudgetSpec = serde_json::from_str("{}")?;
    let serialized = serde_json::to_value(legacy)?;
    for field in [
        "initial_rps",
        "per_bucket_concurrency",
        "account_execution_workers",
    ] {
        assert!(serialized.get(field).is_none());
    }
    Ok(())
}

#[test]
fn explicit_admission_profile_keeps_global_and_memory_bounds()
-> Result<(), Box<dyn std::error::Error>> {
    let spec: BudgetSpec = serde_json::from_str(include_str!(
        "../../../deploy/fleet-budget-single-account-throughput.json"
    ))?;
    let budget = Budget::new(spec)?;
    assert_eq!(budget.spec().initial_rps, Some(50));
    assert_eq!(budget.spec().per_bucket_concurrency, Some(64));
    assert_eq!(budget.effective_global_calls(), 512);
    assert_eq!(budget.effective_account_execution_workers(1), 8);
    let smaller = Budget::new(BudgetSpec {
        global_calls: 4,
        ..budget.spec().clone()
    })?;
    assert_eq!(smaller.spec().per_bucket_concurrency, Some(64));
    assert_eq!(smaller.effective_global_calls(), 4);
    Ok(())
}

#[test]
fn initial_rate_must_fit_the_ceiling_and_fractional_policy() {
    for (initial, ceiling) in [
        (0, None),
        (100_001, None),
        (51, Some(50_000)),
        (1, Some(500)),
    ] {
        assert!(
            Budget::new(BudgetSpec {
                initial_rps: Some(initial),
                max_rps_milli: ceiling,
                ..BudgetSpec::default()
            })
            .is_err()
        );
    }
}

#[test]
fn valid_initial_rate_and_fractional_boundaries_are_accepted()
-> Result<(), Box<dyn std::error::Error>> {
    for (initial, ceiling) in [
        (Some(1), Some(1_000)),
        (Some(50), Some(50_000)),
        (Some(100_000), None),
        (None, Some(4)),
        (None, Some(999)),
    ] {
        Budget::new(BudgetSpec {
            initial_rps: initial,
            max_rps_milli: ceiling,
            ..BudgetSpec::default()
        })?;
    }
    Ok(())
}

#[test]
fn per_bucket_concurrency_cannot_exceed_the_account_window() {
    for concurrency in [0, 17, 4_097] {
        assert!(
            Budget::new(BudgetSpec {
                per_bucket_concurrency: Some(concurrency),
                ..BudgetSpec::default()
            })
            .is_err()
        );
    }
}

#[test]
fn account_workers_share_the_process_execution_budget() -> Result<(), Box<dyn std::error::Error>> {
    let budget = Budget::new(BudgetSpec {
        account_execution_workers: Some(8),
        ..BudgetSpec::default()
    })?;
    for (selected, expected) in [(1, 8), (2, 4), (3, 2), (4, 2), (8, 1), (10_000, 1)] {
        assert_eq!(
            budget.effective_account_execution_workers(selected),
            expected
        );
    }
    for workers in [0, 9, 65] {
        assert!(
            Budget::new(BudgetSpec {
                account_execution_workers: Some(workers),
                ..BudgetSpec::default()
            })
            .is_err()
        );
    }
    assert!(
        Budget::new(BudgetSpec {
            account_execution_workers: Some(8),
            calls_per_account: 4,
            ..BudgetSpec::default()
        })
        .is_err()
    );
    Ok(())
}

#[test]
fn source_sts_budget_is_conservatively_divided_across_shards()
-> Result<(), Box<dyn std::error::Error>> {
    let budget = Budget::new(BudgetSpec::default())?;
    let shard = Shard::new(2, 3)?;
    assert_eq!(budget.per_shard_sts_milli_rps(shard)?, 133_333);
    Ok(())
}

proptest::proptest! {
    #[test]
    fn admitted_reservations_always_fit(memory in 65_536_u64..68_719_476_737, response in 1024_u64..67_108_865, factor in 2_u16..33, calls in 1_u16..4097) {
        let spec = BudgetSpec { page_memory_bytes: memory, response_bytes: response, response_working_factor: factor, global_calls: calls, ..BudgetSpec::default() };
        if let Ok(budget) = Budget::new(spec) {
            let reserved = u64::from(budget.effective_global_calls()).checked_mul(budget.page_reservation_bytes());
            proptest::prop_assert!(reserved.is_some_and(|value| value <= memory));
            proptest::prop_assert!(budget.effective_global_calls() <= calls);
        }
    }
}

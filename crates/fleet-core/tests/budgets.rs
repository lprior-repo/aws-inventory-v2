use inventory_fleet_core::{Budget, BudgetSpec, Shard};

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
fn explicit_sts_rate_overrides_remain_range_checked() {
    // Given: invalid lower and upper STS rate overrides.
    // When: each budget is validated.
    // Then: values outside the explicit rate range are rejected.
    for rate in [0, 1_000_001] {
        assert!(
            Budget::new(BudgetSpec {
                sts_milli_requests_per_second: Some(rate),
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
        "sts_milli_requests_per_second",
    ] {
        assert!(serialized.get(field).is_none());
    }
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
    // Given: the default account window is 512, and an explicit window is 16.
    // When: bucket concurrency is zero or greater than its account window.
    // Then: every invalid override is rejected.
    for concurrency in [0, 513, 4_097] {
        assert!(
            Budget::new(BudgetSpec {
                per_bucket_concurrency: Some(concurrency),
                ..BudgetSpec::default()
            })
            .is_err()
        );
    }
    assert!(
        Budget::new(BudgetSpec {
            calls_per_account: 16,
            per_bucket_concurrency: Some(17),
            ..BudgetSpec::default()
        })
        .is_err()
    );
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
fn omitted_sts_rate_disables_shard_pacing_and_explicit_rate_is_divided()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: omitted and explicit STS rate settings.
    // When: each setting is divided across three shards.
    // Then: omission stays unpaced and the explicit limit is divided.
    let shard = Shard::new(2, 3)?;
    let omitted = Budget::new(BudgetSpec::default())?;
    assert_eq!(omitted.per_shard_sts_milli_rps(shard)?, None);
    let explicit = Budget::new(BudgetSpec {
        sts_milli_requests_per_second: Some(400_000),
        ..BudgetSpec::default()
    })?;
    assert_eq!(explicit.per_shard_sts_milli_rps(shard)?, Some(133_333));
    Ok(())
}

#[test]
fn omitted_account_workers_use_available_process_capacity() -> Result<(), Box<dyn std::error::Error>>
{
    // Given: account worker count is omitted, then explicitly capped.
    // When: one or two accounts are selected.
    // Then: available process workers are used unless the explicit cap is lower.
    let budget = Budget::new(BudgetSpec::default())?;
    assert_eq!(budget.spec().calls_per_account, 512);
    assert_eq!(budget.effective_account_execution_workers(1), 8);
    assert_eq!(budget.effective_account_execution_workers(2), 4);
    let capped = Budget::new(BudgetSpec {
        account_execution_workers: Some(2),
        ..BudgetSpec::default()
    })?;
    assert_eq!(capped.effective_account_execution_workers(1), 2);
    let narrow = Budget::new(BudgetSpec {
        calls_per_account: 2,
        global_calls: 1,
        ..BudgetSpec::default()
    })?;
    assert_eq!(narrow.effective_account_execution_workers(1), 1);
    Ok(())
}

#[test]
fn explicit_low_account_call_and_worker_budgets_are_preserved()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: explicit lower call, global, and worker limits.
    // When: the budget derives its effective admission values.
    // Then: each configured cap remains intact.
    let budget = Budget::new(BudgetSpec {
        account_execution_workers: Some(1),
        calls_per_account: 4,
        global_calls: 2,
        ..BudgetSpec::default()
    })?;
    assert_eq!(budget.effective_global_calls(), 2);
    assert_eq!(budget.spec().calls_per_account, 4);
    assert_eq!(budget.effective_account_execution_workers(1), 1);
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

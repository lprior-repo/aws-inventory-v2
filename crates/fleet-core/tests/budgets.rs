use std::num::NonZeroUsize;

use inventory_fleet_core::{
    Budget, BudgetSpec, FALLBACK_PAGE_MEMORY, Host, HostMemory, MemorySource, PageMemory,
    Parallelism, Shard,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn host(memory_bytes: u64, cpus: usize) -> Result<Host, &'static str> {
    Ok(Host {
        memory: HostMemory {
            bytes: memory_bytes,
            source: MemorySource::MemAvailable,
        },
        parallelism: Parallelism::Measured(NonZeroUsize::new(cpus).ok_or("zero CPUs")?),
    })
}

#[test]
fn page_slots_are_limited_only_by_memory() -> TestResult {
    let spec = BudgetSpec {
        page_memory_bytes: Some(1_000_000_000_000),
        ..BudgetSpec::default()
    };
    let budget = Budget::new(spec, &host(FALLBACK_PAGE_MEMORY, 4)?)?;
    // 1e12 / (8 MiB response * 4 working factor + 64 KiB).
    assert_eq!(budget.page_reservation_bytes(), 33_619_968);
    assert_eq!(budget.effective_page_slots(), 29_744);
    Ok(())
}

#[test]
fn unconfigured_page_memory_comes_from_the_host() -> TestResult {
    let probed = host(67_239_936, 4)?;
    let budget = Budget::new(BudgetSpec::default(), &probed)?;
    assert_eq!(budget.page_memory(), PageMemory::Host(probed.memory));
    assert_eq!(budget.effective_page_slots(), 2);
    Ok(())
}

#[test]
fn insufficient_memory_is_rejected() -> TestResult {
    let configured = BudgetSpec {
        page_memory_bytes: Some(65_536),
        ..BudgetSpec::default()
    };
    assert!(Budget::new(configured, &host(FALLBACK_PAGE_MEMORY, 4)?).is_err());
    assert!(Budget::new(BudgetSpec::default(), &host(65_536, 4)?).is_err());
    Ok(())
}

#[test]
fn host_dependent_defaults_are_not_serialized() -> Result<(), Box<dyn std::error::Error>> {
    let budget: BudgetSpec = serde_json::from_str("{}")?;
    let serialized = serde_json::to_value(budget)?;
    for field in [
        "calls_per_account",
        "global_calls",
        "max_rps_milli",
        "initial_rps",
        "per_bucket_concurrency",
        "page_memory_bytes",
        "account_execution_workers",
    ] {
        assert!(serialized.get(field).is_none(), "{field} was serialized");
    }
    Ok(())
}

#[test]
fn account_workers_default_to_host_parallelism() -> TestResult {
    let budget = Budget::new(BudgetSpec::default(), &host(FALLBACK_PAGE_MEMORY, 12)?)?;
    assert_eq!(budget.effective_account_execution_workers(), 12);
    Ok(())
}

#[test]
fn explicit_account_worker_override_must_be_positive() -> TestResult {
    let probed = host(FALLBACK_PAGE_MEMORY, 12)?;
    let zero = BudgetSpec {
        account_execution_workers: Some(0),
        ..BudgetSpec::default()
    };
    assert!(Budget::new(zero, &probed).is_err());
    let three = BudgetSpec {
        account_execution_workers: Some(3),
        ..BudgetSpec::default()
    };
    assert_eq!(
        Budget::new(three, &probed)?.effective_account_execution_workers(),
        3
    );
    Ok(())
}

#[test]
fn source_sts_budget_is_conservatively_divided_across_shards() -> TestResult {
    let budget = Budget::new(BudgetSpec::default(), &host(FALLBACK_PAGE_MEMORY, 4)?)?;
    let shard = Shard::new(2, 3)?;
    assert_eq!(budget.per_shard_sts_milli_rps(shard)?, 133_333);
    Ok(())
}

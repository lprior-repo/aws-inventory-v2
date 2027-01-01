use super::{Budget, BudgetSpec, PageMemory};
use crate::host::{Host, HostMemory, MemorySource, Parallelism};
use std::num::NonZeroUsize;

fn host(bytes: u64, parallelism: Parallelism) -> Host {
    Host {
        memory: HostMemory {
            bytes,
            source: MemorySource::Cgroup,
        },
        parallelism,
    }
}

fn default_reservation() -> u64 {
    8_388_608 * 4 + 65_536
}

#[test]
fn default_reservation_admits_exactly_complete_slots() -> crate::Result<()> {
    let reservation = default_reservation();
    for bytes in [
        reservation - 1,
        reservation,
        2 * reservation - 1,
        2 * reservation,
    ] {
        let spec = BudgetSpec {
            page_memory_bytes: Some(bytes),
            ..BudgetSpec::default()
        };
        let result = Budget::new(spec, &host(u64::MAX, Parallelism::Unavailable));
        if bytes < reservation {
            assert!(matches!(
                result,
                Err(crate::Error::Setting(
                    "page memory cannot admit one bounded response"
                ))
            ));
        } else {
            let budget = result?;
            assert_eq!(budget.page_reservation_bytes(), reservation);
            assert_eq!(budget.effective_page_slots(), bytes / reservation);
            assert_eq!(budget.page_memory(), PageMemory::Configured(bytes));
        }
    }
    Ok(())
}

#[test]
fn configured_and_host_memory_yield_same_slot_count() -> crate::Result<()> {
    let bytes = 100_000_000;
    let configured = Budget::new(
        BudgetSpec {
            page_memory_bytes: Some(bytes),
            ..BudgetSpec::default()
        },
        &host(1, Parallelism::Unavailable),
    )?;
    let hosted = Budget::new(
        BudgetSpec::default(),
        &host(bytes, Parallelism::Unavailable),
    )?;
    assert_eq!(configured.effective_page_slots(), 2);
    assert_eq!(hosted.effective_page_slots(), 2);
    assert_eq!(configured.page_memory(), PageMemory::Configured(bytes));
    assert_eq!(
        hosted.page_memory(),
        PageMemory::Host(HostMemory {
            bytes,
            source: MemorySource::Cgroup
        })
    );
    assert_eq!(
        configured.page_memory().bytes(),
        hosted.page_memory().bytes()
    );
    Ok(())
}

#[test]
fn account_worker_resolution_uses_requested_value() -> crate::Result<()> {
    let parallelism = Parallelism::Measured(
        NonZeroUsize::new(4).ok_or(crate::Error::Setting("invalid fixture"))?,
    );
    for (requested, expected) in [
        (None, 4),
        (Some(1), 1),
        (Some(7), 7),
        (Some(usize::MAX), usize::MAX),
    ] {
        let budget = Budget::new(
            BudgetSpec {
                account_execution_workers: requested,
                ..BudgetSpec::default()
            },
            &host(u64::MAX, parallelism),
        )?;
        assert_eq!(budget.effective_account_execution_workers(), expected);
    }
    let zero = BudgetSpec {
        account_execution_workers: Some(0),
        ..BudgetSpec::default()
    };
    assert!(matches!(
        Budget::new(zero, &host(u64::MAX, parallelism)),
        Err(crate::Error::Setting(
            "account_execution_workers must be positive"
        ))
    ));
    Ok(())
}

#[test]
fn reservation_extremes_include_fixed_overhead() -> crate::Result<()> {
    for (response_bytes, response_working_factor, required) in
        [(1024, 2, 67_584_u64), (67_108_864, 32, 2_147_549_184)]
    {
        let spec = BudgetSpec {
            response_bytes,
            response_working_factor,
            ..BudgetSpec::default()
        };
        assert!(matches!(
            Budget::new(spec.clone(), &host(required - 1, Parallelism::Unavailable)),
            Err(crate::Error::Setting(
                "page memory cannot admit one bounded response"
            ))
        ));
        let budget = Budget::new(spec, &host(required, Parallelism::Unavailable))?;
        assert_eq!(budget.page_reservation_bytes(), required);
        assert_eq!(budget.effective_page_slots(), 1);
        assert_eq!(budget.effective_account_execution_workers(), 1);
    }
    Ok(())
}

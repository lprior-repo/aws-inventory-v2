use super::*;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use std::fmt::Debug;

trait Must<T> {
    fn must(self, context: &str) -> T;
}

impl<T, E: Debug> Must<T> for Result<T, E> {
    fn must(self, context: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{context}: {error:?}"),
        }
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self, context: &str) -> T {
        match self {
            Some(value) => value,
            None => panic!("{context}"),
        }
    }
}

const UNATTACHED_THRESHOLD: i128 = 31;
const STALE_IOPS_THRESHOLD: i128 = 31;

fn vol(
    state: VolumeState,
    volume_type: VolumeType,
    gib: i128,
    iops: Option<i128>,
    days: Option<i128>,
    locked: bool,
) -> VolumeEvidence {
    VolumeEvidence {
        volume_type,
        state,
        provisioned_gib: gib,
        provisioned_iops: iops,
        unattached_days: days,
        retention_locked: locked,
        scope: DependencyScope::Ec2DescribeVolumes,
    }
}

fn available(volume_type: VolumeType, gib: i128, iops: Option<i128>, days: i128) -> VolumeEvidence {
    vol(
        VolumeState::Available,
        volume_type,
        gib,
        iops,
        Some(days),
        false,
    )
}

fn rates(
    storage_usd_micros_per_gib_month: Option<i128>,
    iops_usd_micros_per_unit_month: Option<i128>,
) -> ResolvedRates {
    ResolvedRates::from_usd_micros(
        storage_usd_micros_per_gib_month,
        iops_usd_micros_per_unit_month,
    )
}

fn full_rates() -> ResolvedRates {
    rates(Some(8_000_000), Some(1_000_000))
}

// Price-list amounts are scaled by 1e10: $0.10/GiB-month resolves to 100,000 micros.
#[test]
fn price_rate_adapter_preserves_usd_micros_and_validates_units() {
    use crate::prices::p01::{Currency, Money, PriceDate, Rate, Unit};

    let date = PriceDate::parse("2026-01-01").must("valid effective date");
    let storage = Rate::new(
        Money::new(1_000_000_000, Currency::USD),
        Unit::GBMonth,
        date,
    );
    let iops = Rate::new(
        Money::new(10_000_000, Currency::USD),
        Unit::MonthlyIOPS,
        date,
    );
    let resolved = ResolvedRates::from_price_rates(Some(storage), Some(iops))
        .must("authoritative USD EBS rates have matching units");
    assert_eq!(resolved.storage_usd_micros_per_gib_month(), Some(100_000));
    assert_eq!(resolved.iops_usd_micros_per_unit_month(), Some(1_000));

    let evidence = available(VolumeType::Gp3, 100, None, 31);
    assert_eq!(
        classify(CheckId::UnattachedVolume, evidence, resolved),
        Classification::Priced {
            monthly_savings: 10_000_000,
            remediation: Remediation::DeleteVolume,
        }
    );

    let wrong_currency = Rate::new(Money::new(100_000_000, Currency::EUR), Unit::GBMonth, date);
    assert_eq!(
        ResolvedRates::from_price_rates(Some(wrong_currency), Some(iops)),
        Err(RateResolutionError::Currency)
    );
    let wrong_unit = Rate::new(Money::new(100_000_000, Currency::USD), Unit::Hours, date);
    assert_eq!(
        ResolvedRates::from_price_rates(Some(wrong_unit), Some(iops)),
        Err(RateResolutionError::Unit)
    );
    let inexact_micros = Rate::new(Money::new(1, Currency::USD), Unit::GBMonth, date);
    assert_eq!(
        ResolvedRates::from_price_rates(Some(inexact_micros), Some(iops)),
        Err(RateResolutionError::InexactMicros)
    );
}

#[test]
fn unattached_is_no_finding_at_exactly_30_days() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 30),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            unattached_days: 30
        }
    );
}

#[test]
fn unattached_priced_at_exact_stale_days() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 31),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 800_000_000,
            remediation: Remediation::DeleteVolume,
        }
    );
}

#[test]
fn stale_iops_priced_at_exact_stale_days() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, Some(5000), 31),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 5_000_000_000,
            remediation: Remediation::ReduceIopsToBaseline,
        }
    );
}

#[test]
fn stale_iops_is_no_finding_at_exactly_30_days() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, Some(5000), 30),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            unattached_days: 30
        }
    );
}

#[test]
fn stale_iops_unknown_iops_is_not_assessed_even_for_non_billed_type() {
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            available(VolumeType::Gp3, 100, None, 31),
            full_rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops)
    );
}

#[test]
fn stale_iops_is_not_eligible_at_zero_provisioned_iops() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, Some(0), 31),
        full_rates(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn stale_iops_gp3_has_no_finding_for_any_provisioned_iops_count() {
    for iops in [Some(0), Some(3000), Some(4000)] {
        assert_eq!(
            classify(
                CheckId::DetachedStaleIops,
                available(VolumeType::Gp3, 100, iops, 31),
                full_rates(),
            ),
            Classification::NotEligible
        );
    }
}

#[test]
fn unattached_unknown_volume_type_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            available(VolumeType::Unknown, 100, None, 31),
            full_rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
    );
}

#[test]
fn stale_iops_unknown_volume_type_or_iops_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            available(VolumeType::Unknown, 100, Some(5000), 31),
            full_rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
    );
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            available(VolumeType::Io2, 100, None, 31),
            full_rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops)
    );
}

#[test]
fn stale_iops_io1_prices_all_provisioned_units_at_boundary() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io1, 100, Some(1), STALE_IOPS_THRESHOLD),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1_000_000,
            remediation: Remediation::ReduceIopsToBaseline,
        }
    );
}

#[test]
fn stale_iops_non_io1_io2_known_types_are_not_eligible() {
    let rates = full_rates();
    for volume_type in [
        VolumeType::Gp2,
        VolumeType::Standard,
        VolumeType::Sc1,
        VolumeType::St1,
        VolumeType::Gp3,
    ] {
        // Even a large proven IOPS count and past the stale window is not
        // eligible: these types never bill provisioned IOPS separately.
        let v = available(volume_type, 100, Some(5000), 31);
        assert_eq!(
            classify(CheckId::DetachedStaleIops, v, rates),
            Classification::NotEligible
        );
    }
}

#[test]
fn stale_iops_io1_and_io2_price_all_provisioned_iops() {
    for volume_type in [VolumeType::Io1, VolumeType::Io2] {
        let v = available(volume_type, 100, Some(300), 31);
        assert_eq!(
            classify(CheckId::DetachedStaleIops, v, full_rates()),
            Classification::Priced {
                monthly_savings: 300_000_000,
                remediation: Remediation::ReduceIopsToBaseline,
            }
        );
    }
}

#[test]
fn stale_iops_helper_validates_negative_days_and_quantities() {
    let negative_days = available(VolumeType::Io2, 100, Some(5000), -1);
    assert_eq!(
        classify_stale_iops(negative_days, full_rates(), -1),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_gib = available(VolumeType::Io2, -5, Some(5000), 31);
    assert_eq!(
        classify_stale_iops(negative_gib, full_rates(), 31),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_iops = available(VolumeType::Io2, 100, Some(-1000), 31);
    assert_eq!(
        classify_stale_iops(negative_iops, full_rates(), 31),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn unattached_helper_validates_negative_days_and_quantities() {
    let negative_days = available(VolumeType::Gp3, 100, None, -1);
    assert_eq!(
        classify_unattached(negative_days, full_rates(), -1),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_gib = available(VolumeType::Gp3, -5, None, 31);
    assert_eq!(
        classify_unattached(negative_gib, full_rates(), 31),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_iops = available(VolumeType::Gp3, 100, Some(-1), 31);
    assert_eq!(
        classify_unattached(negative_iops, full_rates(), 31),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn stale_iops_missing_provisioned_iops_is_not_assessed() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, None, 20),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops)
    );
}

#[test]
fn stale_iops_unknown_volume_type_is_not_assessed() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Unknown, 100, Some(5000), STALE_IOPS_THRESHOLD),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
    );
}

#[test]
fn unknown_state_is_not_assessed_for_both_ids() {
    let v = vol(
        VolumeState::Unknown,
        VolumeType::Gp3,
        100,
        Some(5000),
        Some(20),
        false,
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::StateUnknown)
    );
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::StateUnknown)
    );
}

#[test]
fn in_use_volume_is_not_eligible_for_both_ids() {
    let v = vol(
        VolumeState::InUse,
        VolumeType::Gp3,
        100,
        Some(5000),
        Some(20),
        false,
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, full_rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, full_rates()),
        Classification::NotEligible
    );
}

#[test]
fn missing_observation_interval_is_not_assessed_for_both_ids() {
    let v = vol(
        VolumeState::Available,
        VolumeType::Gp3,
        100,
        Some(5000),
        None,
        false,
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
}

#[test]
fn missing_dependency_scope_is_not_assessed_for_both_ids() {
    let v = VolumeEvidence {
        scope: DependencyScope::Unknown,
        ..available(VolumeType::Gp3, 100, Some(5000), 20)
    };
    for check in CHECK_TABLE.iter().map(|s| s.id) {
        assert_eq!(
            classify(check, v, full_rates()),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
    }
}

#[test]
fn negative_days_is_invalid_quantity_for_both_ids() {
    let v1 = available(VolumeType::Gp3, 100, None, -1);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v1, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let v2 = available(VolumeType::Io2, 100, Some(5000), -1);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v2, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_gib_is_invalid_quantity_for_both_ids() {
    let v = available(VolumeType::Gp3, -5, None, 31);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let v_iops = available(VolumeType::Io2, -5, Some(5000), 31);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v_iops, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_provisioned_iops_is_invalid_quantity() {
    let v = available(VolumeType::Io2, 100, Some(-1000), 31);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let v1 = available(VolumeType::Gp3, 100, Some(-1), 7);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v1, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn missing_storage_rate_is_not_assessed_for_unattached_id_only() {
    let v = available(VolumeType::Io2, 100, Some(5000), 31);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, rates(None, Some(1_000_000))),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, rates(None, Some(1_000_000))),
        Classification::Priced {
            monthly_savings: 5_000_000_000,
            remediation: Remediation::ReduceIopsToBaseline,
        }
    );
}

#[test]
fn missing_iops_rate_is_not_assessed_for_stale_id_only() {
    let v = available(VolumeType::Io2, 100, Some(5000), 31);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, rates(Some(8_000_000), None)),
        Classification::NotAssessed(NotAssessedReason::MissingIopsRate)
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, rates(Some(8_000_000), None)),
        Classification::Priced {
            monthly_savings: 800_000_000,
            remediation: Remediation::DeleteVolume,
        }
    );
}

#[test]
fn negative_rates_are_invalid_rate_not_savings() {
    let v = available(VolumeType::Gp3, 100, None, 31);
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            v,
            rates(Some(-8_000_000), Some(1_000_000))
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let v2 = available(VolumeType::Io2, 100, Some(5000), 31);
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            v2,
            rates(Some(8_000_000), Some(-1_000_000))
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn storage_overflow_is_not_assessed_not_panicked() {
    let v = available(VolumeType::Gp3, i128::MAX, None, 31);
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            v,
            rates(Some(i128::MAX), Some(1_000_000))
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn iops_overflow_is_not_assessed_not_panicked() {
    let v = available(VolumeType::Io2, 100, Some(i128::MAX), 31);
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            v,
            rates(Some(8_000_000), Some(i128::MAX))
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn retention_lock_is_a_protected_exclusion_not_a_saving() {
    let locked = vol(
        VolumeState::Available,
        VolumeType::Gp3,
        100,
        None,
        Some(31),
        true,
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, locked, full_rates()),
        Classification::Protected
    );
    let locked_iops = VolumeEvidence {
        retention_locked: true,
        ..available(VolumeType::Io2, 100, Some(5000), 31)
    };
    assert_eq!(
        classify(CheckId::DetachedStaleIops, locked_iops, full_rates()),
        Classification::Protected
    );
}

#[test]
fn each_id_is_independent_and_single() {
    let v = available(VolumeType::Gp3, 100, Some(4000), 31);
    let a = classify(CheckId::UnattachedVolume, v, full_rates());
    let b = classify(CheckId::DetachedStaleIops, v, full_rates());
    assert_eq!(
        a,
        Classification::Priced {
            monthly_savings: 800_000_000,
            remediation: Remediation::DeleteVolume,
        }
    );
    assert_eq!(b, Classification::NotEligible);
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(CheckId::UnattachedVolume.as_str(), "ebs.unattached_volume");
    assert_eq!(
        CheckId::DetachedStaleIops.as_str(),
        "ebs.detached_stale_provisioned_iops"
    );
}

#[test]
fn policy_table_documents_source_units_signal_lookback_and_remediation() {
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_eq!(UNATTACHED_SPEC.stale_days_threshold, UNATTACHED_THRESHOLD);
    assert_eq!(STALE_IOPS_SPEC.stale_days_threshold, STALE_IOPS_THRESHOLD);
    assert_eq!(UNATTACHED_SPEC.lookback_days, 30);
    assert_eq!(STALE_IOPS_SPEC.lookback_days, 30);
    assert!(!UNATTACHED_SPEC.requires_proven_iops);
    assert!(STALE_IOPS_SPEC.requires_proven_iops);
    assert!(UNATTACHED_SPEC.aws_source.contains("ec2:DescribeVolumes"));
    assert_eq!(UNATTACHED_SPEC.quantity_unit, "GiB-month");
    assert_eq!(STALE_IOPS_SPEC.quantity_unit, "IOPS-month");
    assert_eq!(UNATTACHED_SPEC.remediation, Remediation::DeleteVolume);
    assert_eq!(
        STALE_IOPS_SPEC.remediation,
        Remediation::ReduceIopsToBaseline
    );
}

#[test]
fn free_iops_baseline_is_zero_for_all_volume_types() {
    for volume_type in [
        VolumeType::Gp2,
        VolumeType::Gp3,
        VolumeType::Io1,
        VolumeType::Io2,
        VolumeType::Standard,
        VolumeType::Sc1,
        VolumeType::St1,
        VolumeType::Unknown,
    ] {
        assert_eq!(free_iops_baseline(volume_type), 0);
    }
}

#[test]
fn only_io1_and_io2_are_eligible_for_provisioned_iops() {
    assert!(bills_provisioned_iops(VolumeType::Io1));
    assert!(bills_provisioned_iops(VolumeType::Io2));
    for volume_type in [
        VolumeType::Gp2,
        VolumeType::Gp3,
        VolumeType::Standard,
        VolumeType::Sc1,
        VolumeType::St1,
        VolumeType::Unknown,
    ] {
        assert!(!bills_provisioned_iops(volume_type));
    }
}

#[test]
fn zero_iops_rate_never_claims_savings() {
    let v = available(VolumeType::Io2, 100, Some(5000), 31);
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            v,
            rates(Some(8_000_000), Some(0))
        ),
        Classification::BelowThreshold {
            unattached_days: 31
        }
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, rng_seed: RngSeed::Fixed(5101), ..ProptestConfig::default() })]
    #[test]
    fn consumer_prices_both_policy_ids_from_independent_bounded_components(
        gib in 1i128..=1_000,
        iops in 1i128..=10_000,
        days in 30i128..=32,
        storage_rate in 1i128..=10_000,
        iops_rate in 1i128..=10_000,
        retention_locked in any::<bool>(),
    ) {
        let evidence = available(VolumeType::Io2, gib, Some(iops), days);
        let evidence = VolumeEvidence { retention_locked, ..evidence };
        let result = assess_ebs(
            &[("vol-property", evidence)],
            rates(Some(storage_rate), Some(iops_rate)),
        ).map_err(|error| TestCaseError::fail(format!("bounded row rejected: {error:?}")))?;
        prop_assert_eq!(result.len(), 2);
        prop_assert_eq!(
            result.first().map(|item| (item.subject, item.check)),
            Some(("vol-property", CheckId::UnattachedVolume))
        );
        let unattached = if days < UNATTACHED_THRESHOLD {
            Classification::BelowThreshold { unattached_days: days }
        } else if retention_locked {
            Classification::Protected
        } else {
            Classification::Priced {
                monthly_savings: match gib.checked_mul(storage_rate) {
                    Some(amount) => amount,
                    None => return Err(TestCaseError::fail("bounded storage oracle overflowed")),
                },
                remediation: Remediation::DeleteVolume,
            }
        };
        prop_assert_eq!(result.first().map(|item| item.classification), Some(unattached));
        prop_assert_eq!(
            result.get(1).map(|item| (item.subject, item.check)),
            Some(("vol-property", CheckId::DetachedStaleIops))
        );
        let stale_iops = if days < STALE_IOPS_THRESHOLD {
            Classification::BelowThreshold { unattached_days: days }
        } else if retention_locked {
            Classification::Protected
        } else {
            Classification::Priced {
                monthly_savings: match iops.checked_mul(iops_rate) {
                    Some(amount) => amount,
                    None => return Err(TestCaseError::fail("bounded IOPS oracle overflowed")),
                },
                remediation: Remediation::ReduceIopsToBaseline,
            }
        };
        prop_assert_eq!(result.get(1).map(|item| item.classification), Some(stale_iops));
    }
}

#[test]
fn consumer_observes_independent_unattached_and_iops_policy_edges() {
    let cases = [
        (
            available(VolumeType::Gp3, 100, Some(0), 30),
            Classification::BelowThreshold {
                unattached_days: 30,
            },
            Classification::NotEligible,
        ),
        (
            available(VolumeType::Gp3, 100, Some(0), 31),
            Classification::Priced {
                monthly_savings: 800_000_000,
                remediation: Remediation::DeleteVolume,
            },
            Classification::NotEligible,
        ),
        (
            available(VolumeType::Io1, 100, Some(1), 30),
            Classification::BelowThreshold {
                unattached_days: 30,
            },
            Classification::BelowThreshold {
                unattached_days: 30,
            },
        ),
        (
            available(VolumeType::Io2, 100, Some(1), 31),
            Classification::Priced {
                monthly_savings: 800_000_000,
                remediation: Remediation::DeleteVolume,
            },
            Classification::Priced {
                monthly_savings: 1_000_000,
                remediation: Remediation::ReduceIopsToBaseline,
            },
        ),
    ];
    for (index, (evidence, expected_unattached, expected_iops)) in cases.into_iter().enumerate() {
        let Ok(output) = assess_ebs(&[("vol-boundary", evidence)], full_rates()) else {
            panic!("one bounded evidence row rejected");
        };
        assert_eq!(output.len(), 2);
        assert_eq!(
            output
                .first()
                .map(|item| (item.subject, item.check, item.classification)),
            Some((
                "vol-boundary",
                CheckId::UnattachedVolume,
                expected_unattached
            )),
            "case {index}"
        );
        assert_eq!(
            output
                .get(1)
                .map(|item| (item.subject, item.check, item.classification)),
            Some(("vol-boundary", CheckId::DetachedStaleIops, expected_iops)),
            "case {index}"
        );
    }
}

#[test]
fn consumer_emits_one_item_per_subject_and_id() {
    let rows = [
        ("vol-1", available(VolumeType::Io2, 100, Some(4000), 31)),
        ("vol-1", available(VolumeType::Io2, 100, Some(4000), 31)),
    ];
    let out = assess_ebs(&rows, full_rates()).must("bounded rows");
    assert_eq!(out.len(), 2);
    assert_eq!(
        out.first()
            .map(|item| (item.subject, item.check, item.classification)),
        Some((
            "vol-1",
            CheckId::UnattachedVolume,
            Classification::Priced {
                monthly_savings: 800_000_000,
                remediation: Remediation::DeleteVolume,
            },
        ))
    );
    assert_eq!(
        out.get(1)
            .map(|item| (item.subject, item.check, item.classification)),
        Some((
            "vol-1",
            CheckId::DetachedStaleIops,
            Classification::Priced {
                monthly_savings: 4_000_000_000,
                remediation: Remediation::ReduceIopsToBaseline,
            },
        ))
    );
}

#[test]
fn consumer_rejects_conflicting_evidence_without_savings() {
    let rows = [
        ("vol-1", available(VolumeType::Gp3, 100, None, 7)),
        ("vol-1", available(VolumeType::Gp3, 200, None, 7)),
    ];
    let out = assess_ebs(&rows, full_rates()).must("bounded rows");
    assert_eq!(out.len(), 2);
    for item in out {
        assert_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
}

#[test]
fn consumer_unknown_scope_is_not_assessed() {
    let rows = [(
        "vol-1",
        VolumeEvidence {
            scope: DependencyScope::Unknown,
            ..available(VolumeType::Gp3, 100, None, 7)
        },
    )];
    let out = assess_ebs(&rows, full_rates()).must("bounded rows");
    assert_eq!(out.len(), 2);
    for item in out {
        assert_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
    }
}

#[test]
fn consumer_rejects_over_bound_rows() {
    let evidence = available(VolumeType::Gp3, 100, None, 7);
    let rows: Vec<(&str, VolumeEvidence)> = (0..=MAX_EVIDENCE_ROWS)
        .map(|_| ("vol-1", evidence))
        .collect();
    assert_eq!(
        assess_ebs(&rows, full_rates()).err(),
        Some(ConsumerError::TooManyRows)
    );
}

#[test]
fn consumer_keeps_first_row_order_with_interleaved_duplicates() {
    let evidence = available(VolumeType::Gp3, 100, None, 31);
    let other = available(VolumeType::Gp3, 200, None, 31);
    let rows = [
        ("vol-c", evidence),
        ("vol-a", evidence),
        ("vol-c", evidence),
        ("vol-b", evidence),
        ("vol-a", other),
        ("vol-a", evidence),
    ];
    let out = assess_ebs(&rows, full_rates()).must("bounded rows");
    let emitted: Vec<_> = out
        .iter()
        .map(|item| {
            let conflicting = item.classification
                == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
            (item.subject, item.check, conflicting)
        })
        .collect();
    assert_eq!(
        emitted,
        [
            ("vol-c", CheckId::UnattachedVolume, false),
            ("vol-c", CheckId::DetachedStaleIops, false),
            ("vol-a", CheckId::UnattachedVolume, true),
            ("vol-a", CheckId::DetachedStaleIops, true),
            ("vol-b", CheckId::UnattachedVolume, false),
            ("vol-b", CheckId::DetachedStaleIops, false),
        ]
    );
}

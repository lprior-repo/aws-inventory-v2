use super::*;

const UNATTACHED_THRESHOLD: i128 = 7;
const STALE_IOPS_THRESHOLD: i128 = 14;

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

fn rates(storage: Option<i128>, iops: Option<i128>) -> ResolvedRates {
    ResolvedRates {
        storage_per_gib_month: storage,
        iops_per_unit_month: iops,
    }
}

fn full_rates() -> ResolvedRates {
    rates(Some(8), Some(1))
}

#[test]
fn unattached_priced_at_exact_stale_days() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 7),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 800,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
}

#[test]
fn unattached_one_day_below_stale_window_is_below_threshold() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 6),
        full_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { unattached_days: 6 });
}

#[test]
fn unattached_priced_well_above_stale_window() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 30),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 800,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
}

#[test]
fn unattached_zero_days_below_positive_window() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 100, None, 0),
        full_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { unattached_days: 0 });
}

#[test]
fn unattached_zero_cost_volume_never_claims_savings() {
    let c = classify(
        CheckId::UnattachedVolume,
        available(VolumeType::Gp3, 0, None, 7),
        full_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { unattached_days: 7 });
}

#[test]
fn stale_iops_priced_at_exact_stale_days() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, Some(5000), 14),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 5000,
            remediation: Some(Remediation::ReduceIopsToBaseline),
        }
    );
}

#[test]
fn stale_iops_one_day_below_window_is_below_threshold() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Io2, 100, Some(5000), 13),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            unattached_days: 13
        }
    );
}

#[test]
fn stale_iops_gp3_at_free_baseline_has_no_excess() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Gp3, 100, Some(3000), 20),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            unattached_days: 20
        }
    );
}

#[test]
fn stale_iops_gp3_above_free_baseline_prices_only_excess() {
    let c = classify(
        CheckId::DetachedStaleIops,
        available(VolumeType::Gp3, 100, Some(4000), 20),
        full_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::ReduceIopsToBaseline),
        }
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
    let v = available(VolumeType::Gp3, -5, None, 7);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let v_iops = available(VolumeType::Io2, -5, Some(5000), 14);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v_iops, full_rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_provisioned_iops_is_invalid_quantity() {
    let v = available(VolumeType::Io2, 100, Some(-1000), 14);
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
    let v = available(VolumeType::Gp3, 100, Some(5000), 20);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, rates(None, Some(1))),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, rates(None, Some(1))),
        Classification::Priced {
            monthly_savings: 2000,
            remediation: Some(Remediation::ReduceIopsToBaseline),
        }
    );
}

#[test]
fn missing_iops_rate_is_not_assessed_for_stale_id_only() {
    let v = available(VolumeType::Io2, 100, Some(5000), 14);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, rates(Some(8), None)),
        Classification::NotAssessed(NotAssessedReason::MissingIopsRate)
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, rates(Some(8), None)),
        Classification::Priced {
            monthly_savings: 800,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
}

#[test]
fn negative_rates_are_invalid_rate_not_savings() {
    let v = available(VolumeType::Gp3, 100, None, 7);
    assert_eq!(
        classify(CheckId::UnattachedVolume, v, rates(Some(-8), Some(1))),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let v2 = available(VolumeType::Io2, 100, Some(5000), 14);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v2, rates(Some(8), Some(-1))),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn storage_overflow_is_not_assessed_not_panicked() {
    let v = available(VolumeType::Gp3, i128::MAX, None, 7);
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            v,
            rates(Some(i128::MAX), Some(1))
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn iops_overflow_is_not_assessed_not_panicked() {
    let v = available(VolumeType::Io2, 100, Some(i128::MAX), 14);
    assert_eq!(
        classify(
            CheckId::DetachedStaleIops,
            v,
            rates(Some(8), Some(i128::MAX))
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn retention_lock_blocks_guidance_but_not_pricing() {
    let v = available(VolumeType::Gp3, 100, None, 7);
    let locked = vol(
        VolumeState::Available,
        VolumeType::Gp3,
        100,
        None,
        Some(7),
        true,
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, locked, full_rates()),
        Classification::Priced {
            monthly_savings: 800,
            remediation: None,
        }
    );
    let unlocked = classify(CheckId::UnattachedVolume, v, full_rates());
    assert_eq!(
        unlocked,
        Classification::Priced {
            monthly_savings: 800,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
    let locked_iops = available(VolumeType::Io2, 100, Some(5000), 14);
    let locked_iops = VolumeEvidence {
        retention_locked: true,
        ..locked_iops
    };
    assert_eq!(
        classify(CheckId::DetachedStaleIops, locked_iops, full_rates()),
        Classification::Priced {
            monthly_savings: 5000,
            remediation: None,
        }
    );
}

#[test]
fn each_id_is_independent_and_single() {
    let v = available(VolumeType::Gp3, 100, Some(4000), 20);
    let a = classify(CheckId::UnattachedVolume, v, full_rates());
    let b = classify(CheckId::DetachedStaleIops, v, full_rates());
    assert_eq!(
        a,
        Classification::Priced {
            monthly_savings: 800,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
    assert_eq!(
        b,
        Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::ReduceIopsToBaseline),
        }
    );
    assert_eq!(classify(CheckId::UnattachedVolume, v, full_rates()), a);
    assert_eq!(classify(CheckId::DetachedStaleIops, v, full_rates()), b);
}

#[test]
fn not_assessed_and_not_eligible_never_carry_priced_savings() {
    let v_unknown = vol(
        VolumeState::Unknown,
        VolumeType::Gp3,
        100,
        Some(5000),
        Some(20),
        false,
    );
    let v_in_use = vol(
        VolumeState::InUse,
        VolumeType::Gp3,
        100,
        Some(5000),
        Some(20),
        false,
    );
    let v_no_days = vol(
        VolumeState::Available,
        VolumeType::Gp3,
        100,
        Some(5000),
        None,
        false,
    );
    for check in CHECK_TABLE.iter().map(|s| s.id) {
        for v in [v_unknown, v_in_use, v_no_days] {
            let c = classify(check, v, full_rates());
            assert!(!matches!(c, Classification::Priced { .. }));
        }
    }
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::UnattachedVolume.as_str(),
        "webs01.unattached_volume"
    );
    assert_eq!(
        CheckId::DetachedStaleIops.as_str(),
        "webs01.detached_stale_iops"
    );
}

#[test]
fn policy_table_matches_threshold_constants() {
    assert_eq!(UNATTACHED_SPEC.stale_days_threshold, UNATTACHED_THRESHOLD);
    assert_eq!(STALE_IOPS_SPEC.stale_days_threshold, STALE_IOPS_THRESHOLD);
    assert!(!UNATTACHED_SPEC.requires_proven_iops);
    assert!(STALE_IOPS_SPEC.requires_proven_iops);
    assert_eq!(CHECK_TABLE.len(), 2);
}

#[test]
fn free_iops_baseline_is_per_volume_type() {
    assert_eq!(free_iops_baseline(VolumeType::Gp3), 3000);
    assert_eq!(free_iops_baseline(VolumeType::Io1), 0);
    assert_eq!(free_iops_baseline(VolumeType::Io2), 0);
    assert_eq!(free_iops_baseline(VolumeType::Gp2), 0);
    assert_eq!(free_iops_baseline(VolumeType::Standard), 0);
    assert_eq!(free_iops_baseline(VolumeType::Sc1), 0);
    assert_eq!(free_iops_baseline(VolumeType::St1), 0);
}

#[test]
fn zero_iops_rate_never_claims_savings() {
    let v = available(VolumeType::Io2, 100, Some(5000), 14);
    assert_eq!(
        classify(CheckId::DetachedStaleIops, v, rates(Some(8), Some(0))),
        Classification::BelowThreshold {
            unattached_days: 14
        }
    );
}

//! Bounded harnesses for the production EBS classifier and consumer boundary.
//! These call the public pure core directly; no proof-only classifier is used.

use super::*;

const MAX_PROOF_ROWS: usize = 4;

fn example(
    volume_type: VolumeType,
    iops: Option<i128>,
    days: Option<i128>,
    locked: bool,
    state: VolumeState,
) -> VolumeEvidence {
    VolumeEvidence {
        volume_type,
        state,
        provisioned_gib: 100,
        provisioned_iops: iops,
        unattached_days: days,
        retention_locked: locked,
        scope: DependencyScope::Ec2DescribeVolumes,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_for_both_stable_ids() {
    let delta = kani::any::<i128>();
    kani::assume(delta >= 0 && delta <= MAX_PROOF_QUANTITY);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let unattached = example(VolumeType::Gp3, None, Some(7), false, VolumeState::Available);
    let unattached_below = VolumeEvidence { unattached_days: Some(6), ..unattached };
    let unattached_above = VolumeEvidence { unattached_days: Some(8), ..unattached };
    let stale_iops = example(VolumeType::Io2, Some(delta + 1), Some(14), false, VolumeState::Available);
    let stale_iops_below = VolumeEvidence { unattached_days: Some(13), ..stale_iops };
    let stale_iops_above = VolumeEvidence { unattached_days: Some(15), ..stale_iops };
    for (check, at, below, above) in [
        (CheckId::UnattachedVolume, unattached, unattached_below, unattached_above),
        (CheckId::DetachedStaleIops, stale_iops, stale_iops_below, stale_iops_above),
    ] {
        assert!(matches!(classify(check, at, rates), Classification::Priced { monthly_savings, .. } if monthly_savings > 0));
        assert!(matches!(classify(check, below, rates), Classification::BelowThreshold { .. }));
        assert!(matches!(classify(check, above, rates), Classification::Priced { monthly_savings, .. } if monthly_savings > 0));
        kani::cover!(matches!(classify(check, at, rates), Classification::Priced { .. }));
        kani::cover!(matches!(classify(check, below, rates), Classification::BelowThreshold { .. }));
        kani::cover!(matches!(classify(check, above, rates), Classification::Priced { .. }));
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn duplicate_rows_emit_one_item_per_subject_and_id() {
    let evidence = example(VolumeType::Io2, Some(5_000), Some(14), false, VolumeState::Available);
    let rows = [("vol-1", evidence), ("vol-1", evidence)];
    let result = assess_ebs(&rows, ResolvedRates { storage_per_gib_month: Some(8), iops_per_unit_month: Some(1) });
    assert!(matches!(&result, Ok(assessments)
        if assessments.len() == 2
            && assessments[0].check == CheckId::UnattachedVolume
            && assessments[1].check == CheckId::DetachedStaleIops));
    kani::cover!(result.is_ok());
}

#[kani::proof]
#[kani::unwind(8)]
fn unknown_required_field_or_scope_never_prices() {
    let base = example(VolumeType::Io2, Some(5_000), Some(14), false, VolumeState::Available);
    let rates = ResolvedRates { storage_per_gib_month: Some(8), iops_per_unit_month: Some(1) };
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let missing_interval = VolumeEvidence { unattached_days: None, ..base };
        assert!(matches!(classify(check, missing_interval, rates), Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)));
        kani::cover!(matches!(classify(check, missing_interval, rates), Classification::NotAssessed(_)));

        let missing_scope = VolumeEvidence { scope: DependencyScope::Unknown, ..base };
        assert!(matches!(classify(check, missing_scope, rates), Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)));
        kani::cover!(matches!(classify(check, missing_scope, rates), Classification::NotAssessed(_)));
    }
    let missing_iops = VolumeEvidence { provisioned_iops: None, ..base };
    assert!(matches!(classify(CheckId::DetachedStaleIops, missing_iops, rates), Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops)));
    assert!(matches!(classify(CheckId::UnattachedVolume, missing_iops, rates), Classification::Priced { .. }));
}

#[kani::proof]
#[kani::unwind(8)]
fn active_volume_and_retention_never_give_cleanup_guidance() {
    let rates = ResolvedRates { storage_per_gib_month: Some(8), iops_per_unit_month: Some(1) };
    let active = example(VolumeType::Io2, Some(5_000), Some(20), false, VolumeState::InUse);
    assert_eq!(classify(CheckId::UnattachedVolume, active, rates), Classification::NotEligible);
    assert_eq!(classify(CheckId::DetachedStaleIops, active, rates), Classification::NotEligible);
    kani::cover!(classify(CheckId::UnattachedVolume, active, rates) == Classification::NotEligible);
    kani::cover!(classify(CheckId::DetachedStaleIops, active, rates) == Classification::NotEligible);

    let locked_unattached = example(VolumeType::Gp3, None, Some(7), true, VolumeState::Available);
    let locked_stale_iops = example(VolumeType::Io2, Some(5_000), Some(14), true, VolumeState::Available);
    assert!(matches!(classify(CheckId::UnattachedVolume, locked_unattached, rates), Classification::Priced { remediation: None, .. }));
    assert!(matches!(classify(CheckId::DetachedStaleIops, locked_stale_iops, rates), Classification::Priced { remediation: None, .. }));
    kani::cover!(matches!(classify(CheckId::UnattachedVolume, locked_unattached, rates), Classification::Priced { remediation: None, .. }));
    kani::cover!(matches!(classify(CheckId::DetachedStaleIops, locked_stale_iops, rates), Classification::Priced { remediation: None, .. }));
}

#[kani::proof]
#[kani::unwind(8)]
fn invalid_quantities_and_rates_never_price() {
    let base_unattached = example(VolumeType::Gp3, None, Some(7), false, VolumeState::Available);
    let base_iops = example(VolumeType::Io2, Some(5_000), Some(14), false, VolumeState::Available);
    let bad_days = VolumeEvidence { unattached_days: Some(-1), ..base_unattached };
    let bad_gib = VolumeEvidence { provisioned_gib: -1, ..base_unattached };
    let bad_iops = VolumeEvidence { provisioned_iops: Some(-1), ..base_iops };
    let good_rates = ResolvedRates { storage_per_gib_month: Some(8), iops_per_unit_month: Some(1) };
    assert!(matches!(classify(CheckId::UnattachedVolume, bad_days, good_rates), Classification::NotAssessed(_)));
    assert!(matches!(classify(CheckId::UnattachedVolume, bad_gib, good_rates), Classification::NotAssessed(_)));
    assert!(matches!(classify(CheckId::DetachedStaleIops, bad_iops, good_rates), Classification::NotAssessed(_)));
    kani::cover!(matches!(classify(CheckId::UnattachedVolume, bad_days, good_rates), Classification::NotAssessed(_)));
    kani::cover!(matches!(classify(CheckId::UnattachedVolume, bad_gib, good_rates), Classification::NotAssessed(_)));
    kani::cover!(matches!(classify(CheckId::DetachedStaleIops, bad_iops, good_rates), Classification::NotAssessed(_)));

    let missing_storage_rate = ResolvedRates { storage_per_gib_month: None, ..good_rates };
    let missing_iops_rate = ResolvedRates { iops_per_unit_month: None, ..good_rates };
    assert!(matches!(classify(CheckId::UnattachedVolume, base_unattached, missing_storage_rate), Classification::NotAssessed(NotAssessedReason::MissingStorageRate)));
    assert!(matches!(classify(CheckId::DetachedStaleIops, base_iops, missing_iops_rate), Classification::NotAssessed(NotAssessedReason::MissingIopsRate)));
    kani::cover!(matches!(classify(CheckId::UnattachedVolume, base_unattached, missing_storage_rate), Classification::NotAssessed(_)));
    kani::cover!(matches!(classify(CheckId::DetachedStaleIops, base_iops, missing_iops_rate), Classification::NotAssessed(_)));

    let bad_storage_rate = ResolvedRates { storage_per_gib_month: Some(-1), ..good_rates };
    let bad_iops_rate = ResolvedRates { iops_per_unit_month: Some(-1), ..good_rates };
    assert!(matches!(classify(CheckId::UnattachedVolume, base_unattached, bad_storage_rate), Classification::NotAssessed(NotAssessedReason::InvalidRate)));
    assert!(matches!(classify(CheckId::DetachedStaleIops, base_iops, bad_iops_rate), Classification::NotAssessed(NotAssessedReason::InvalidRate)));
    kani::cover!(matches!(classify(CheckId::UnattachedVolume, base_unattached, bad_storage_rate), Classification::NotAssessed(_)));
    kani::cover!(matches!(classify(CheckId::DetachedStaleIops, base_iops, bad_iops_rate), Classification::NotAssessed(_)));
}

#[kani::proof]
#[kani::unwind(8)]
fn repeated_rows_and_conflicts_have_bounded_single_subject_results() {
    let first = example(VolumeType::Io2, Some(5_000), Some(14), false, VolumeState::Available);
    let other = VolumeEvidence { provisioned_gib: 200, ..first };
    let count_raw: u8 = kani::any();
    kani::assume(count_raw <= MAX_PROOF_ROWS as u8);
    let count = usize::from(count_raw);
    let rows = [
        ("vol-1", first),
        ("vol-1", if count > 1 { other } else { first }),
        ("vol-1", first),
        ("vol-1", first),
    ];
    let result = assess_ebs(&rows[..count], ResolvedRates { storage_per_gib_month: Some(8), iops_per_unit_month: Some(1) });
    assert!(matches!(&result, Ok(assessments)
        if assessments.len() == if count == 0 { 0 } else { 2 }));
    if count > 1 {
        assert!(matches!(&result, Ok(assessments)
            if assessments.iter().all(|item| matches!(item.classification, Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)))));
    }
    kani::cover!(count == 0);
    kani::cover!(count == 1);
    kani::cover!(count > 1);
}

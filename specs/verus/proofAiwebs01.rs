#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs01.rs"]
mod webs01;

use vstd::prelude::*;

#[cfg(inventory_verus)]
use webs01::*;

verus! {

exec fn vol(
    state: VolumeState,
    vtype: VolumeType,
    gib: i128,
    iops: Option<i128>,
    days: Option<i128>,
    locked: bool,
) -> (r: VolumeEvidence)
    ensures
        r.volume_type == vtype,
        r.state == state,
        r.provisioned_gib == gib,
        r.provisioned_iops == iops,
        r.unattached_days == days,
        r.retention_locked == locked,
        r.scope == DependencyScope::Ec2DescribeVolumes,
{
    VolumeEvidence {
        volume_type: vtype,
        state,
        provisioned_gib: gib,
        provisioned_iops: iops,
        unattached_days: days,
        retention_locked: locked,
        scope: DependencyScope::Ec2DescribeVolumes,
    }
}

exec fn unattached_example() -> (r: VolumeEvidence)
    ensures
        r.volume_type == VolumeType::Gp3,
        r.state == VolumeState::Available,
        r.provisioned_gib == 100,
        r.provisioned_iops == None::<i128>,
        r.unattached_days == Some(31i128),
        r.retention_locked == false,
        r.scope == DependencyScope::Ec2DescribeVolumes,
{
    vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(31i128), false)
}

exec fn stale_iops_example() -> (r: VolumeEvidence)
    ensures
        r.volume_type == VolumeType::Io2,
        r.state == VolumeState::Available,
        r.provisioned_gib == 100,
        r.provisioned_iops == Some(5000i128),
        r.unattached_days == Some(31i128),
        r.retention_locked == false,
        r.scope == DependencyScope::Ec2DescribeVolumes,
{
    vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000i128), Some(31i128), false)
}

exec fn fully_proven_rates() -> (r: ResolvedRates)
    ensures
        storage_rate(r) == Some(8i128),
        iops_rate(r) == Some(1i128),
{
    ResolvedRates::from_usd_micros(Some(8), Some(1))
}

exec fn witness_unattached_priced() {
    let evidence = unattached_example();
    let rates = fully_proven_rates();
    let result = classify(CheckId::UnattachedVolume, evidence, rates);
    let expected = Classification::Priced {
        monthly_savings: 800,
        remediation: Some(Remediation::DeleteVolume),
    };
    assert(result == expected);
}

exec fn witness_unattached_isolates_id() {
    let result = classify(CheckId::DetachedStaleIops, unattached_example(), fully_proven_rates());
    let expected = Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops);
    assert(result == expected);
}

exec fn witness_stale_iops_priced() {
    let evidence = stale_iops_example();
    let rates = fully_proven_rates();
    let result = classify(CheckId::DetachedStaleIops, evidence, rates);
    let expected = Classification::Priced {
        monthly_savings: 5_000,
        remediation: Some(Remediation::ReduceIopsToBaseline),
    };
    assert(result == expected);
}

exec fn witness_threshold_either_side() {
    let unattached_below = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(30i128), false),
        fully_proven_rates(),
    );
    let unattached_below_expected = Classification::BelowThreshold { unattached_days: 30 };
    assert(unattached_below == unattached_below_expected);
    let unattached_at_30 = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(30i128), false),
        fully_proven_rates(),
    );
    assert(unattached_at_30 == unattached_below_expected);
    let unattached_at_threshold = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(31i128), false),
        fully_proven_rates(),
    );
    let stale_iops_below = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000i128), Some(30i128), false),
        fully_proven_rates(),
    );
    let stale_iops_below_expected = Classification::BelowThreshold { unattached_days: 30 };
    assert(stale_iops_below == stale_iops_below_expected);
    let stale_iops_at_30 = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000i128), Some(30i128), false),
        fully_proven_rates(),
    );
    assert(stale_iops_at_30 == stale_iops_below_expected);
    let stale_iops_at_threshold = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000i128), Some(31i128), false),
        fully_proven_rates(),
    );
    let unattached_expected = Classification::Priced {
        monthly_savings: 800,
        remediation: Some(Remediation::DeleteVolume),
    };
    let stale_iops_expected = Classification::Priced {
        monthly_savings: 5_000,
        remediation: Some(Remediation::ReduceIopsToBaseline),
    };
    assert(unattached_at_threshold == unattached_expected);
    assert(stale_iops_at_threshold == stale_iops_expected);
}

exec fn witness_missing_interval_not_assessed() {
    let unattached = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, Some(5000), None, false),
        fully_proven_rates(),
    );
    let missing_interval = Classification::NotAssessed(
        NotAssessedReason::MissingObservationInterval,
    );
    assert(unattached == missing_interval);
    let stale_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Gp3, 100, Some(5000), None, false),
        fully_proven_rates(),
    );
    assert(stale_iops == missing_interval);
}

exec fn witness_missing_scope_not_assessed() {
    let v = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: 100,
        provisioned_iops: None,
        unattached_days: Some(7),
        retention_locked: false,
        scope: DependencyScope::Unknown,
    };
    let unattached = classify(CheckId::UnattachedVolume, v, fully_proven_rates());
    let missing_scope = Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    assert(unattached == missing_scope);
    let stale_iops = classify(CheckId::DetachedStaleIops, v, fully_proven_rates());
    assert(stale_iops == missing_scope);
}

exec fn witness_missing_rate_or_iops_not_assessed() {
    let no_storage = ResolvedRates::from_usd_micros(None, Some(1));
    let unattached = classify(CheckId::UnattachedVolume, unattached_example(), no_storage);
    let missing_storage = Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
    assert(unattached == missing_storage);
    let no_iops_rate = ResolvedRates::from_usd_micros(Some(8), None);
    let stale_iops = classify(CheckId::DetachedStaleIops, stale_iops_example(), no_iops_rate);
    let missing_iops_rate = Classification::NotAssessed(NotAssessedReason::MissingIopsRate);
    assert(stale_iops == missing_iops_rate);
}

exec fn witness_gp2_stale_iops_not_eligible() {
    let stale_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Gp2, 100, Some(300), Some(31), false),
        fully_proven_rates(),
    );
    let not_eligible = Classification::NotEligible;
    assert(stale_iops == not_eligible);
    let result = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp2, 100, Some(300), Some(31), false),
        fully_proven_rates(),
    );
    match result {
        Classification::Priced { monthly_savings, remediation } => {
            assert(monthly_savings == 800);
            assert(remediation == Some(Remediation::DeleteVolume));
        },
        _ => assert(false),
    }
}

exec fn witness_unknown_volume_type_not_assessed() {
    let evidence = vol(
        VolumeState::Available,
        VolumeType::Unknown,
        100,
        Some(5000),
        Some(31),
        false,
    );
    let expected = Classification::NotAssessed(NotAssessedReason::MissingVolumeType);
    let unattached = classify(CheckId::UnattachedVolume, evidence, fully_proven_rates());
    assert(unattached == expected);
    let stale_iops = classify(CheckId::DetachedStaleIops, evidence, fully_proven_rates());
    assert(stale_iops == expected);
}

exec fn witness_gp3_provisioned_iops_is_not_eligible_at_31_days() {
    let evidence = vol(
        VolumeState::Available,
        VolumeType::Gp3,
        100,
        Some(4000),
        Some(31),
        false,
    );
    let result = classify(CheckId::DetachedStaleIops, evidence, fully_proven_rates());
    assert(result == Classification::NotEligible);
}

exec fn witness_iops_at_threshold_boundaries() {
    let below = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000), Some(30), false),
        fully_proven_rates(),
    );
    let at = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000), Some(31), false),
        fully_proven_rates(),
    );
    assert(below == Classification::BelowThreshold { unattached_days: 30 });
    assert(at == Classification::Priced {
        monthly_savings: 5000,
        remediation: Some(Remediation::ReduceIopsToBaseline),
    });
}

exec fn witness_in_use_no_match() {
    let unattached = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::InUse, VolumeType::Gp3, 100, Some(5000), Some(20), false),
        fully_proven_rates(),
    );
    let not_eligible = Classification::NotEligible;
    assert(unattached == not_eligible);
    let stale_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::InUse, VolumeType::Gp3, 100, Some(5000), Some(20), false),
        fully_proven_rates(),
    );
    assert(stale_iops == not_eligible);
}

exec fn witness_retention_blocks_guidance() {
    let unattached = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(31), true),
        fully_proven_rates(),
    );
    match unattached {
        Classification::Priced { monthly_savings, remediation } => {
            assert(monthly_savings == 800);
            assert(remediation.is_none());
        },
        _ => assert(false),
    }
    let stale_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000), Some(31), true),
        fully_proven_rates(),
    );
    match stale_iops {
        Classification::Priced { monthly_savings, remediation } => {
            assert(monthly_savings == 5_000);
            assert(remediation.is_none());
        },
        _ => assert(false),
    }
}

exec fn witness_negative_quantities_not_assessed() {
    let negative_days = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(-3i128), false),
        fully_proven_rates(),
    );
    let invalid_quantity = Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    assert(negative_days == invalid_quantity);
    let negative_gib = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, -5i128, None, Some(31i128), false),
        fully_proven_rates(),
    );
    assert(negative_gib == invalid_quantity);
    let negative_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(-2i128), Some(20i128), false),
        fully_proven_rates(),
    );
    assert(negative_iops == invalid_quantity);
}

exec fn witness_helper_revalidates_negative_inputs() {
    let unattached = classify(
        CheckId::UnattachedVolume,
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(-1i128), false),
        fully_proven_rates(),
    );
    let invalid_quantity = Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    assert(unattached == invalid_quantity);
    let stale_iops = classify(
        CheckId::DetachedStaleIops,
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(-1000i128), Some(31i128), false),
        fully_proven_rates(),
    );
    assert(stale_iops == invalid_quantity);
}

exec fn witness_core_invariants(check: CheckId, v: VolumeEvidence, rates: ResolvedRates) {
    let result = classify(check, v, rates);
    match result {
        Classification::Priced { monthly_savings, remediation } => {
            assert(monthly_savings > 0);
            match v.unattached_days {
                Some(days) => {
                    let threshold = stale_threshold(check);
                    assert(days >= threshold);
                },
                None => assert(false),
            }
            if v.retention_locked {
                assert(remediation.is_none());
            } else {
                assert(remediation.is_some());
            }
        },
        _ => {},
    }
}

fn main() {
    witness_unattached_priced();
    witness_unattached_isolates_id();
    witness_stale_iops_priced();
    witness_threshold_either_side();
    witness_missing_interval_not_assessed();
    witness_missing_scope_not_assessed();
    witness_missing_rate_or_iops_not_assessed();
    witness_gp2_stale_iops_not_eligible();
    witness_in_use_no_match();
    witness_retention_blocks_guidance();
    witness_negative_quantities_not_assessed();
    witness_helper_revalidates_negative_inputs();
    witness_core_invariants(CheckId::UnattachedVolume, unattached_example(), fully_proven_rates());
    witness_core_invariants(CheckId::DetachedStaleIops, stale_iops_example(), fully_proven_rates());
}

}

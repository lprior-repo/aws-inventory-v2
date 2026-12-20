#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs01.rs"]
mod webs01;

use vstd::prelude::*;
use webs01::*;

verus! {
    pub open spec fn vol(
        state: VolumeState,
        vtype: VolumeType,
        gib: i128,
        iops: Option<i128>,
        days: Option<i128>,
        locked: bool,
    ) -> VolumeEvidence {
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

    pub open spec fn unattached_example() -> VolumeEvidence {
        vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(7), false)
    }

    pub open spec fn stale_iops_example() -> VolumeEvidence {
        vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000), Some(14), false)
    }

    /// Deployed unattached-volume example => priced 800 with delete guidance for
    /// the unattached ID only.
    fn witness_unattached_priced() {
        assert(classify(CheckId::UnattachedVolume, unattached_example(), fully_proven_rates())
            == Classification::Priced {
                monthly_savings: 800,
                remediation: Some(Remediation::DeleteVolume),
            });
    }

    /// The same unattached example does not price the stale IOPS ID (no proven IOPS).
    fn witness_unattached_isolates_id() {
        assert(classify(CheckId::DetachedStaleIops, unattached_example(), fully_proven_rates())
            == Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops));
    }

    /// Deployed detached stale provisioned IOPS example => priced 5000 for the
    /// stale IOPS ID with reduce-to-baseline guidance.
    fn witness_stale_iops_priced() {
        assert(classify(CheckId::DetachedStaleIops, stale_iops_example(), fully_proven_rates())
            == Classification::Priced {
                monthly_savings: 5000,
                remediation: Some(Remediation::ReduceIopsToBaseline),
            });
    }

    /// Exact threshold either side for both IDs.
    fn witness_threshold_either_side() {
        assert(classify(
            CheckId::UnattachedVolume,
            vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(6), false),
            fully_proven_rates(),
        ) == Classification::BelowThreshold { unattached_days: 6 });
        assert(classify(
            CheckId::DetachedStaleIops,
            vol(VolumeState::Available, VolumeType::Io2, 100, Some(5000), Some(13), false),
            fully_proven_rates(),
        ) == Classification::BelowThreshold { unattached_days: 13 });
    }

    /// Remove the observation interval => both IDs not assessed, no savings.
    fn witness_missing_interval_not_assessed() {
        assert(classify(
            CheckId::UnattachedVolume,
            vol(VolumeState::Available, VolumeType::Gp3, 100, Some(5000), None, false),
            fully_proven_rates(),
        )
            == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));
        assert(classify(
            CheckId::DetachedStaleIops,
            vol(VolumeState::Available, VolumeType::Gp3, 100, Some(5000), None, false),
            fully_proven_rates(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));
    }

    /// Remove the dependency scope => both IDs not assessed.
    fn witness_missing_scope_not_assessed() {
        let v = VolumeEvidence {
            volume_type: VolumeType::Gp3,
            state: VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: None,
            unattached_days: Some(7),
            retention_locked: false,
            scope: DependencyScope::Unknown,
        };
        assert(classify(CheckId::UnattachedVolume, v, fully_proven_rates())
            == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
        assert(classify(CheckId::DetachedStaleIops, v, fully_proven_rates())
            == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    }

    /// Missing required rate or IOPS evidence => not assessed, never zero.
    fn witness_missing_rate_or_iops_not_assessed() {
        let no_storage = ResolvedRates {
            storage_per_gib_month: None,
            iops_per_unit_month: Some(1),
        };
        assert(classify(CheckId::UnattachedVolume, unattached_example(), no_storage)
            == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
        let no_iops_rate = ResolvedRates {
            storage_per_gib_month: Some(8),
            iops_per_unit_month: None,
        };
        assert(classify(CheckId::DetachedStaleIops, stale_iops_example(), no_iops_rate)
            == Classification::NotAssessed(NotAssessedReason::MissingIopsRate));
    }

    /// Active counterexample: an in-use volume never matches either ID.
    fn witness_in_use_no_match() {
        assert(classify(
            CheckId::UnattachedVolume,
            vol(VolumeState::InUse, VolumeType::Gp3, 100, Some(5000), Some(20), false),
            fully_proven_rates(),
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::DetachedStaleIops,
            vol(VolumeState::InUse, VolumeType::Gp3, 100, Some(5000), Some(20), false),
            fully_proven_rates(),
        ) == Classification::NotEligible);
    }

    /// Retention lock blocks guidance while pricing stays positive.
    fn witness_retention_blocks_guidance() {
        assert(classify(
            CheckId::UnattachedVolume,
            vol(VolumeState::Available, VolumeType::Gp3, 100, None, Some(7), true),
            fully_proven_rates(),
        ) == Classification::Priced { monthly_savings: 800, remediation: None });
    }

    /// Symbolic invariants of the pure core.
    fn witness_core_invariants(
        check: CheckId,
        v: VolumeEvidence,
        rates: ResolvedRates,
    ) {
        assert(priced_implies_stale(check, v, rates));
        assert(priced_savings_positive(check, v, rates));
        assert(retention_blocks_guidance(check, v, rates));
    }

    fn main() {}
}

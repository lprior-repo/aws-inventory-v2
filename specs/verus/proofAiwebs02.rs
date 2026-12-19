#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs02.rs"]
mod webs02;

use vstd::prelude::*;
use webs02::*;

verus! {
    pub open spec fn gp2_vol(gib: i128) -> VolumeEvidence {
        VolumeEvidence {
            volume_type: VolumeType::Gp2,
            provisioned_gib: gib,
            provisioned_iops: None,
            provisioned_throughput_mbps: None,
        }
    }

    pub open spec fn io1_vol(gib: i128, iops: Option<i128>) -> VolumeEvidence {
        VolumeEvidence {
            volume_type: VolumeType::Io1,
            provisioned_gib: gib,
            provisioned_iops: iops,
            provisioned_throughput_mbps: None,
        }
    }

    /// Deployed gp2 example: 100 GiB gp2 @10/GiB-mo, gp3 @8/GiB-mo => delta 200 >= 100
    /// threshold => Priced(200), the gp2->gp3 ID only.
    fn witness_gp2_priced() {
        assert(classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::Priced { monthly_savings: 200 });
    }

    /// Deployed io1 example: 100 GiB io1 @12/GiB-mo vs io2 @9/GiB-mo => delta 300 >= 100
    /// threshold => Priced(300), the io1->io2 ID only.
    fn witness_io1_priced() {
        assert(classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, None),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::Priced { monthly_savings: 300 });
    }

    /// Removing a required rate (gp2 source price) makes the gp2 check NotAssessed
    /// with MissingSourceRate — no savings claimed.
    fn witness_missing_rate_not_assessed() {
        let rates = ClassRates {
            gp2_per_gib_month: None,
            gp3_per_gib_month: Some(8),
            io1_per_gib_month: Some(12),
            io2_per_gib_month: Some(9),
            io1_iops_rate_per_unit: Some(1),
            io2_iops_rate_per_unit: Some(1),
        };
        assert(classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            rates,
            baseline_default(),
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingSourceRate));
    }

    /// Active counterexample: a gp3 volume run through the gp2 check is NotEligible,
    /// so no savings is fabricated for the wrong class.
    fn witness_wrong_class_not_eligible() {
        let vol = VolumeEvidence {
            volume_type: VolumeType::Gp3,
            provisioned_gib: 100,
            provisioned_iops: None,
            provisioned_throughput_mbps: None,
        };
        assert(classify(
            CheckId::Gp2ToGp3Delta,
            vol,
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::NotEligible);
    }

    /// Core either-side invariant, proven symbolically for every delta/threshold pair:
    /// Priced iff delta >= threshold and savings == delta; BelowThreshold iff delta < threshold.
    fn witness_threshold_either_side_symbolic() {
        assert(forall|delta: int, threshold: int| either_side(delta, threshold));
    }

    /// Boundary exactness on concrete values: == flags, one below does not.
    fn witness_threshold_boundary() {
        assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
        assert(threshold_classification(101, 100) == Classification::Priced { monthly_savings: 101 });
    }

    /// Negative provisioned IOPS on io1 is InvalidQuantity, never a priced delta.
    fn witness_negative_iops_invalid() {
        assert(classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100i128, Some(-1000i128)),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    /// gp2 above the free IOPS baseline with no resolved excess rate is
    /// MissingExcessRate, not priced at a placeholder.
    fn witness_unresolved_excess_rate() {
        let vol = VolumeEvidence {
            volume_type: VolumeType::Gp2,
            provisioned_gib: 100,
            provisioned_iops: Some(4000),
            provisioned_throughput_mbps: None,
        };
        assert(classify(
            CheckId::Gp2ToGp3Delta,
            vol,
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingExcessRate));
    }

    /// A non-positive threshold never turns a zero delta into a savings claim.
    fn witness_zero_delta_zero_threshold() {
        assert(threshold_classification(0, 0) == Classification::BelowThreshold { delta: 0 });
        assert(threshold_classification(-5, -10) == Classification::BelowThreshold { delta: -5 });
    }

    fn main() {}
}

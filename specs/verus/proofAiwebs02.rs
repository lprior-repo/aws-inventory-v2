#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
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

    fn witness_gp2_priced() {
        assert(classify(
            CheckId::Gp2ToGp3Delta,
            gp2_vol(100),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::Priced { monthly_savings: 200 });
    }

    fn witness_io1_priced() {
        assert(classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, None),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::Priced { monthly_savings: 300 });
    }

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

    fn witness_threshold_either_side_symbolic() {
        assert(forall|delta: int, threshold: int| either_side(delta, threshold));
    }

    fn witness_threshold_boundary() {
        assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
        assert(threshold_classification(101, 100) == Classification::Priced { monthly_savings: 101 });
    }

    fn witness_negative_iops_invalid() {
        assert(classify(
            CheckId::Io1ToIo2Delta,
            io1_vol(100, Some(-1000i128)),
            rates_all(),
            baseline_default(),
            100,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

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

    fn witness_zero_delta_zero_threshold() {
        assert(threshold_classification(0, 0) == Classification::BelowThreshold { delta: 0 });
        assert(threshold_classification(-5, -10) == Classification::BelowThreshold { delta: -5 });
    }

    fn main() {}
}

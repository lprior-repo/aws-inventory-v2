#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs03.rs"]
mod webs03;

use vstd::prelude::*;
use webs03::*;

verus! {
    pub open spec fn gp3_vol(
        prov_tp: Option<i128>,
        obs_tp: Option<UtilizationObservation>,
        prov_iops: Option<i128>,
        obs_iops: Option<UtilizationObservation>,
        protection: ProtectionState,
        tp_rate: Option<i128>,
        tp_quote: Option<i128>,
        iops_rate: Option<i128>,
        iops_quote: Option<i128>,
    ) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            volume_id: VolumeId(1),
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: prov_tp,
            provisioned_iops: prov_iops,
            observed_throughput_p95: obs_tp,
            observed_iops_p95: obs_iops,
            protection,
            throughput_rate_per_excess_mbps: tp_rate,
            throughput_quote_quantity_mbps: tp_quote,
            iops_rate_per_excess_unit: iops_rate,
            iops_quote_quantity_units: iops_quote,
        }
    }

    pub open spec fn obs(p95: i128) -> UtilizationObservation {
        UtilizationObservation { p95, window_complete_30d: true }
    }

    fn witness_throughput_priced() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), Some(343), None, None),
        ) == Disposition::Finding {
            removable_quantity: 343,
            monthly_savings: 686,
            guidance: Guidance::Available,
        });
    }

    fn witness_throughput_1000_mbps_priced() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(1_000), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), Some(843), None, None),
        ) == Disposition::Finding {
            removable_quantity: 843,
            monthly_savings: 1_686,
            guidance: Guidance::Available,
        });
    }

    fn witness_iops_priced() {
        assert(classify(
            CheckId::ExcessGp3Iops,
            gp3_vol(None, None, Some(16_000), Some(obs(4_000)), ProtectionState::Unprotected, None, None, Some(1), Some(11_000)),
        ) == Disposition::Finding {
            removable_quantity: 11_000,
            monthly_savings: 11_000,
            guidance: Guidance::Available,
        });
    }

    fn witness_throughput_boundary_either_side() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(399)), None, None, ProtectionState::Unprotected, Some(2), Some(1), None, None),
        ) == Disposition::Finding {
            removable_quantity: 1,
            monthly_savings: 2,
            guidance: Guidance::Available,
        });
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(400)), None, None, ProtectionState::Unprotected, Some(2), None, None, None),
        ) == Disposition::NoFinding(NoFindingReason::NoRemovableCapacity));
    }

    fn witness_missing_observation_not_assessed() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), None, None, None, ProtectionState::Unprotected, Some(2), Some(343), None, None),
        ) == Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence));
    }

    fn witness_incomplete_window_not_assessed() {
        let partial = UtilizationObservation { p95: 125, window_complete_30d: false };
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(partial), None, None, ProtectionState::Unprotected, Some(2), Some(343), None, None),
        ) == Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete));
    }

    fn witness_wrong_class_not_eligible() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            Gp3VolumeEvidence {
                volume_type: VolumeType::Gp2,
                ..gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), Some(343), None, None)
            },
        ) == Disposition::NotEligible);
        assert(classify(
            CheckId::ExcessGp3Iops,
            Gp3VolumeEvidence {
                volume_type: VolumeType::Gp2,
                ..gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), Some(343), None, None)
            },
        ) == Disposition::NotEligible);
    }

    fn witness_missing_quote_no_economic_claim() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), None, None, None),
        ) == Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote));
    }

    fn witness_quote_mismatch_no_economic_claim() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(2), Some(300), None, None),
        ) == Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote));
    }

    fn witness_zero_rate_no_positive_savings() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Unprotected, Some(0), Some(343), None, None),
        ) == Disposition::NoEconomicClaim(NoEconomicReason::NoPositiveSavings));
    }

    fn witness_protection_blocks_guidance() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Protected, Some(2), Some(343), None, None),
        ) == Disposition::Finding {
            removable_quantity: 343,
            monthly_savings: 686,
            guidance: Guidance::BlockedBy(ProtectionState::Protected),
        });
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(125)), None, None, ProtectionState::Retained, Some(2), Some(343), None, None),
        ) == Disposition::Finding {
            removable_quantity: 343,
            monthly_savings: 686,
            guidance: Guidance::BlockedBy(ProtectionState::Retained),
        });
    }

    fn witness_headroom_overflow_not_assessed() {
        assert(classify(
            CheckId::ExcessGp3Throughput,
            gp3_vol(Some(500), Some(obs(i128::MAX)), None, None, ProtectionState::Unprotected, Some(2), Some(375), None, None),
        ) == Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    }

    fn witness_ceiling_exact_symbolic() {
        assert(forall|p95: i128| (p95 >= 0 && p95 as int * 5 + 3 <= i128::MAX as int) ==> ceiling_exact(p95));
    }

    fn witness_zero_boundary_symbolic() {
        assert(forall|prov: i128, p95: i128| (prov >= 0 && p95 >= 0 && p95 as int * 5 + 3 <= i128::MAX as int)
            ==> zero_boundary_exact(prov, p95, gp3_throughput_floor()));
    }

    fn main() {}
}

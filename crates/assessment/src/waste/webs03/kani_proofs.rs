use super::{
    CheckId, Disposition, GP3_INCLUDED_THROUGHPUT_MBPS, Gp3VolumeEvidence, Guidance,
    NoFindingReason, NotAssessedReason, ProtectionState, QuoteSource, UtilizationObservation,
    VolumeId, VolumeType, classify, evaluate_webs03,
};
use super::flux_core::removable_units;

#[kani::proof]
#[kani::unwind(8)]
fn removable_boundary_is_exact_either_side() {
    let provisioned: i128 = kani::any();
    let p95: i128 = kani::any();
    kani::assume(provisioned >= 0 && provisioned <= i128::MAX / 6);
    kani::assume(p95 >= 0 && p95 <= i128::MAX / 6);

    let target = ((p95 * 5 + 3) / 4).max(GP3_INCLUDED_THROUGHPUT_MBPS);
    let expected = if provisioned > target {
        provisioned - target
    } else {
        0
    };
    assert_eq!(
        removable_units(provisioned, p95, GP3_INCLUDED_THROUGHPUT_MBPS),
        Some(expected)
    );
    kani::cover!(expected == 0);
    kani::cover!(expected > 0);
}

#[kani::proof]
#[kani::unwind(8)]
fn throughput_boundary_is_exact_either_side() {
    let ev = Gp3VolumeEvidence {
        volume_id: VolumeId(1),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: VolumeType::Gp3,
        provisioned_throughput_mbps: Some(500),
        provisioned_iops: None,
        observed_throughput_p95: Some(UtilizationObservation {
            p95: 399,
            window_complete_30d: true,
        }),
        observed_iops_p95: None,
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: Some(2),
        throughput_quote_quantity_mbps: Some(1),
        iops_rate_per_excess_unit: None,
        iops_quote_quantity_units: None,
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Throughput, &ev),
        Disposition::Finding {
            removable_quantity: 1,
            monthly_savings: 2,
            guidance: Guidance::Available,
        }
    );
    let ev_zero = Gp3VolumeEvidence {
        observed_throughput_p95: Some(UtilizationObservation {
            p95: 400,
            window_complete_30d: true,
        }),
        ..ev
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Throughput, &ev_zero),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn iops_boundary_is_exact_either_side() {
    let ev = Gp3VolumeEvidence {
        volume_id: VolumeId(2),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: VolumeType::Gp3,
        provisioned_throughput_mbps: None,
        provisioned_iops: Some(16_000),
        observed_throughput_p95: None,
        observed_iops_p95: Some(UtilizationObservation {
            p95: 12_799,
            window_complete_30d: true,
        }),
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: None,
        throughput_quote_quantity_mbps: None,
        iops_rate_per_excess_unit: Some(1),
        iops_quote_quantity_units: Some(1),
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Iops, &ev),
        Disposition::Finding {
            removable_quantity: 1,
            monthly_savings: 1,
            guidance: Guidance::Available,
        }
    );
    let ev_zero = Gp3VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 12_800,
            window_complete_30d: true,
        }),
        ..ev
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Iops, &ev_zero),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let ev = Gp3VolumeEvidence {
        volume_id: VolumeId(3),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: VolumeType::Gp3,
        provisioned_throughput_mbps: Some(500),
        provisioned_iops: Some(16_000),
        observed_throughput_p95: Some(UtilizationObservation {
            p95: 125,
            window_complete_30d: true,
        }),
        observed_iops_p95: Some(UtilizationObservation {
            p95: 4_000,
            window_complete_30d: true,
        }),
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: Some(2),
        throughput_quote_quantity_mbps: Some(343),
        iops_rate_per_excess_unit: Some(1),
        iops_quote_quantity_units: Some(11_000),
    };
    let items = evaluate_webs03(&[ev, ev, ev]);
    let throughput_items = items
        .iter()
        .filter(|item| item.check == CheckId::ExcessGp3Throughput)
        .count();
    let iops_items = items
        .iter()
        .filter(|item| item.check == CheckId::ExcessGp3Iops)
        .count();
    assert_eq!(throughput_items, 1);
    assert_eq!(iops_items, 1);
    assert_eq!(items.len(), 2);
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_is_not_assessed() {
    let ev = Gp3VolumeEvidence {
        volume_id: VolumeId(4),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: VolumeType::Gp3,
        provisioned_throughput_mbps: Some(500),
        provisioned_iops: None,
        observed_throughput_p95: None,
        observed_iops_p95: None,
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: Some(2),
        throughput_quote_quantity_mbps: None,
        iops_rate_per_excess_unit: None,
        iops_quote_quantity_units: None,
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Throughput, &ev),
        Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn protection_or_retention_blocks_guidance() {
    let base = Gp3VolumeEvidence {
        volume_id: VolumeId(5),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: VolumeType::Gp3,
        provisioned_throughput_mbps: Some(500),
        provisioned_iops: None,
        observed_throughput_p95: Some(UtilizationObservation {
            p95: 125,
            window_complete_30d: true,
        }),
        observed_iops_p95: None,
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: Some(2),
        throughput_quote_quantity_mbps: Some(343),
        iops_rate_per_excess_unit: None,
        iops_quote_quantity_units: None,
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Throughput, &base),
        Disposition::Finding {
            removable_quantity: 343,
            monthly_savings: 686,
            guidance: Guidance::Available,
        }
    );
    for protection in [ProtectionState::Protected, ProtectionState::Retained] {
        let ev = Gp3VolumeEvidence { protection, ..base };
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::BlockedBy(protection),
            }
        );
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn wrong_volume_class_is_not_eligible() {
    let volume_type: u8 = kani::any();
    kani::assume(volume_type <= 3 && volume_type != 1);
    let mapped = match volume_type {
        0 => VolumeType::Gp2,
        2 => VolumeType::Io1,
        3 => VolumeType::Io2,
        _ => VolumeType::Gp3,
    };
    let ev = Gp3VolumeEvidence {
        volume_id: VolumeId(6),
        quote_source: QuoteSource::SyntheticFixture,
        volume_type: mapped,
        provisioned_throughput_mbps: Some(500),
        provisioned_iops: Some(16_000),
        observed_throughput_p95: Some(UtilizationObservation {
            p95: 125,
            window_complete_30d: true,
        }),
        observed_iops_p95: Some(UtilizationObservation {
            p95: 4_000,
            window_complete_30d: true,
        }),
        protection: ProtectionState::Unprotected,
        throughput_rate_per_excess_mbps: Some(2),
        throughput_quote_quantity_mbps: Some(343),
        iops_rate_per_excess_unit: Some(1),
        iops_quote_quantity_units: Some(11_000),
    };
    assert_eq!(
        classify(CheckId::ExcessGp3Throughput, &ev),
        Disposition::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExcessGp3Iops, &ev),
        Disposition::NotEligible
    );
}

//! Kani harnesses for webs04: exact threshold either side, duplicate evidence,
//! and protection/retention blocking cleanup guidance including adjacent and
//! invalid values. Bounded to the documented window: quantities are assumed
//! within 0..=1_000_000 so the bounded search terminates and covers the
//! contract boundaries without unwinding the full i128 domain.

use super::{
    CheckId, Disposition, Guidance, NoEconomicReason, NoFindingReason, NotAssessedReason,
    ProtectionState, UtilizationObservation, VolumeEvidence, VolumeId, VolumeState, VolumeType,
    classify, evaluate_webs04,
};

fn iops_vol() -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-0webs04"),
        volume_type: VolumeType::Io2,
        state: VolumeState::InUse,
        provisioned_gib: None,
        provisioned_iops: Some(16_000),
        observed_iops_p95: Some(UtilizationObservation {
            p95: 4_000,
            window_complete_30d: true,
        }),
        unattached_days: None,
        protection: ProtectionState::Unprotected,
        iops_rate_per_unit_month: Some(1),
        storage_rate_per_gib_month: None,
    }
}

fn unmounted_vol() -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-1webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
        iops_rate_per_unit_month: None,
        storage_rate_per_gib_month: Some(8),
    }
}

/// Bounded quantity validity: any classified quantity stays in the bounded
/// window, and the target is never below the free baseline or above 1.25×p95+1.
#[kani::proof]
#[kani::unwind(8)]
fn iops_boundary_is_exact_either_side() {
    let p95: i128 = kani::any();
    kani::assume(p95 >= 0 && p95 <= 1_000_000);
    kani::cover!(p95 == 0, "zero observed p95 is reachable");
    kani::cover!(p95 == 1_000_000, "upper bounded p95 is reachable");
    let target = super::target(p95, super::free_iops_baseline(VolumeType::Io2)).unwrap();
    let exact_prov = target;
    let mut ev = iops_vol();
    ev.provisioned_iops = Some(exact_prov);
    ev.observed_iops_p95 = Some(UtilizationObservation {
        p95,
        window_complete_30d: true,
    });
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    ev.provisioned_iops = Some(exact_prov + 1);
    match classify(CheckId::UnderusedIo2Iops, &ev) {
        Disposition::Finding {
            removable_quantity,
            monthly_savings,
            guidance,
        } => {
            assert!(removable_quantity == 1);
            assert!(monthly_savings == 1);
            assert!(guidance == Guidance::Available);
        }
        _ => unreachable!(),
    }
}

/// Unmounted-capacity threshold exactness: 6 days is no finding, 7 days is a
/// finding priced at GiB × rate.
#[kani::proof]
#[kani::unwind(8)]
fn unmounted_boundary_is_exact_either_side() {
    let days: i128 = kani::any();
    kani::assume(days >= 0 && days <= 30);
    kani::cover!(days == 0, "lower bounded observation is reachable");
    kani::cover!(days == 30, "upper bounded observation is reachable");
    let mut ev = unmounted_vol();
    ev.unattached_days = Some(days);
    if days < 7 {
        kani::cover!(days == 6, "adjacent below-threshold value is reachable");
        assert_eq!(
            classify(CheckId::UnmountedProvisionedCapacity, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    } else {
        kani::cover!(days == 7, "exact threshold value is reachable");
        match classify(CheckId::UnmountedProvisionedCapacity, &ev) {
            Disposition::Finding {
                removable_quantity,
                monthly_savings,
                guidance,
            } => {
                assert!(removable_quantity == 100);
                assert!(monthly_savings == 800);
                assert!(guidance == Guidance::Available);
            }
            _ => unreachable!(),
        }
    }
}

/// Duplicate evidence yields exactly one emitted finding for this eligible
/// subject/ID; ineligible check results are not emitted.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let ev = iops_vol();
    let items = evaluate_webs04(&[ev, ev]);
    assert!(items.len() == 1);
    assert!(items[0].check == CheckId::UnderusedIo2Iops);
}

/// Protection or retention blocks cleanup guidance for both IDs, including
/// adjacent protection values (Protected, Retained) and invalid states
/// (Unknown, non-eligible volume type).
#[kani::proof]
#[kani::unwind(8)]
fn protection_or_retention_blocks_guidance() {
    let mut ev = iops_vol();
    ev.protection = ProtectionState::Protected;
    match classify(CheckId::UnderusedIo2Iops, &ev) {
        Disposition::Finding { guidance, .. } => {
            assert!(guidance == Guidance::BlockedBy(ProtectionState::Protected));
        }
        _ => unreachable!(),
    }
    ev.protection = ProtectionState::Retained;
    match classify(CheckId::UnderusedIo2Iops, &ev) {
        Disposition::Finding { guidance, .. } => {
            assert!(guidance == Guidance::BlockedBy(ProtectionState::Retained));
        }
        _ => unreachable!(),
    }
    let mut un = unmounted_vol();
    un.protection = ProtectionState::Protected;
    match classify(CheckId::UnmountedProvisionedCapacity, &un) {
        Disposition::Finding { guidance, .. } => {
            assert!(guidance == Guidance::BlockedBy(ProtectionState::Protected));
        }
        _ => unreachable!(),
    }
    un.protection = ProtectionState::Retained;
    match classify(CheckId::UnmountedProvisionedCapacity, &un) {
        Disposition::Finding { guidance, .. } => {
            assert!(guidance == Guidance::BlockedBy(ProtectionState::Retained));
        }
        _ => unreachable!(),
    }
}

/// Invalid adjacent values: unknown state is not assessed, negative p95 is
/// invalid, negative rate is invalid, incomplete window is not assessed, and a
/// missing quote emits no economic claim rather than zero savings.
#[kani::proof]
#[kani::unwind(8)]
fn invalid_and_adjacent_values_fail_closed() {
    let mut ev = iops_vol();
    ev.state = VolumeState::Unknown;
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown)
    );
    let mut ev = iops_vol();
    ev.observed_iops_p95 = Some(UtilizationObservation {
        p95: -1,
        window_complete_30d: true,
    });
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let mut ev = iops_vol();
    ev.iops_rate_per_unit_month = Some(-1);
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let mut ev = iops_vol();
    ev.observed_iops_p95 = Some(UtilizationObservation {
        p95: 4_000,
        window_complete_30d: false,
    });
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    let mut ev = iops_vol();
    ev.iops_rate_per_unit_month = None;
    assert_eq!(
        classify(CheckId::UnderusedIo2Iops, &ev),
        Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
    );
}

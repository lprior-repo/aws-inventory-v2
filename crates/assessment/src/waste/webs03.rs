#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessGp3Throughput,
    ExcessGp3Iops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeId(pub i128);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationObservation {
    pub p95: i128,
    pub window_complete_30d: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    Protected,
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3VolumeEvidence {
    pub volume_id: VolumeId,
    pub volume_type: VolumeType,
    pub provisioned_throughput_mbps: Option<i128>,
    pub provisioned_iops: Option<i128>,
    pub observed_throughput_p95: Option<UtilizationObservation>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    pub protection: ProtectionState,
    pub throughput_rate_per_excess_mbps: Option<i128>,
    pub iops_rate_per_excess_unit: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingUtilizationEvidence,
    ObservationIncomplete,
    MissingProvisionedQuantity,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicReason {
    MissingPriceQuote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Available,
    BlockedBy(ProtectionState),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        removable_quantity: i128,
        monthly_savings: i128,
        guidance: Guidance,
    },
    NoFinding(NoFindingReason),
    NoEconomicClaim(NoEconomicReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn gp3_throughput_floor() -> i128 {
    125
}

pub open spec fn gp3_iops_floor() -> i128 {
    3000
}

pub open spec fn headroom(p95: i128) -> i128 {
    ((p95 as int * 5 + 3) / 4) as i128
}

pub open spec fn target(p95: i128, floor: i128) -> i128 {
    if headroom(p95) > floor { headroom(p95) } else { floor }
}

pub open spec fn removable_units(provisioned: i128, p95: i128, floor: i128) -> i128 {
    let diff = provisioned as int - target(p95, floor) as int;
    if diff > 0 { diff as i128 } else { 0 }
}

pub open spec fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        p => Guidance::BlockedBy(p),
    }
}

pub open spec fn classify_metric(
    provisioned: Option<i128>,
    observed: Option<UtilizationObservation>,
    floor: i128,
    rate: Option<i128>,
    protection: ProtectionState,
) -> Disposition {
    match observed {
        None => Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence),
        Some(obs) => {
            if !obs.window_complete_30d {
                Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
            } else {
                match provisioned {
                    None => Disposition::NotAssessed(NotAssessedReason::MissingProvisionedQuantity),
                    Some(prov) => {
                        if prov < 0 || obs.p95 < 0 {
                            Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if match rate {
                            Some(r) => r < 0,
                            None => false,
                        } {
                            Disposition::NotAssessed(NotAssessedReason::InvalidRate)
                        } else {
                            let rem = removable_units(prov, obs.p95, floor);
                            if rem == 0 {
                                Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
                            } else {
                                match rate {
                                    None => Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote),
                                    Some(r) => Disposition::Finding {
                                        removable_quantity: rem,
                                        monthly_savings: (rem as int * r as int) as i128,
                                        guidance: guidance_for(protection),
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub open spec fn classify(
    check: CheckId,
    ev: Gp3VolumeEvidence,
) -> Disposition {
    if ev.volume_type != VolumeType::Gp3 {
        Disposition::NotEligible
    } else {
        match check {
            CheckId::ExcessGp3Throughput => classify_metric(
                ev.provisioned_throughput_mbps,
                ev.observed_throughput_p95,
                gp3_throughput_floor(),
                ev.throughput_rate_per_excess_mbps,
                ev.protection,
            ),
            CheckId::ExcessGp3Iops => classify_metric(
                ev.provisioned_iops,
                ev.observed_iops_p95,
                gp3_iops_floor(),
                ev.iops_rate_per_excess_unit,
                ev.protection,
            ),
        }
    }
}

pub open spec fn ceiling_exact(p95: i128) -> bool {
    let x = p95 as int * 5 + 3;
    let head = x / 4;
    head * 4 >= p95 as int * 5 && head * 4 < p95 as int * 5 + 4
}

pub open spec fn zero_boundary_exact(provisioned: i128, p95: i128, floor: i128) -> bool {
    (removable_units(provisioned, p95, floor) == 0) <==> (provisioned <= target(p95, floor))
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessGp3Throughput,
    ExcessGp3Iops,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExcessGp3Throughput => "webs03.excess_gp3_throughput",
            CheckId::ExcessGp3Iops => "webs03.excess_gp3_iops",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VolumeId(pub i128);

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationObservation {
    pub p95: i128,
    pub window_complete_30d: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    Protected,
    Retained,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3VolumeEvidence {
    pub volume_id: VolumeId,
    pub volume_type: VolumeType,
    pub provisioned_throughput_mbps: Option<i128>,
    pub provisioned_iops: Option<i128>,
    pub observed_throughput_p95: Option<UtilizationObservation>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    pub protection: ProtectionState,
    pub throughput_rate_per_excess_mbps: Option<i128>,
    pub iops_rate_per_excess_unit: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingUtilizationEvidence,
    ObservationIncomplete,
    MissingProvisionedQuantity,
    ArithmeticOverflow,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicReason {
    MissingPriceQuote,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Available,
    BlockedBy(ProtectionState),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        removable_quantity: i128,
        monthly_savings: i128,
        guidance: Guidance,
    },
    NoFinding(NoFindingReason),
    NoEconomicClaim(NoEconomicReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub volume_id: VolumeId,
    pub check: CheckId,
    pub disposition: Disposition,
}

#[cfg(not(inventory_verus))]
pub const GP3_INCLUDED_THROUGHPUT_MBPS: i128 = 125;

#[cfg(not(inventory_verus))]
pub const GP3_INCLUDED_IOPS: i128 = 3000;

#[cfg(not(inventory_verus))]
fn headroom(p95: i128) -> Result<i128, NotAssessedReason> {
    p95.checked_mul(5)
        .and_then(|scaled| scaled.checked_add(3))
        .map(|numerator| numerator / 4)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(not(inventory_verus))]
fn target(p95: i128, floor: i128) -> Result<i128, NotAssessedReason> {
    let head = headroom(p95)?;
    Ok(if head > floor { head } else { floor })
}

#[cfg(not(inventory_verus))]
fn removable_units(provisioned: i128, p95: i128, floor: i128) -> Result<i128, NotAssessedReason> {
    let target = target(p95, floor)?;
    Ok(provisioned.saturating_sub(target).max(0))
}

#[cfg(not(inventory_verus))]
fn monthly_savings(removable: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    removable
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(not(inventory_verus))]
pub fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        other => Guidance::BlockedBy(other),
    }
}

#[cfg(not(inventory_verus))]
fn classify_metric(
    provisioned: Option<i128>,
    observed: Option<UtilizationObservation>,
    floor: i128,
    rate: Option<i128>,
    protection: ProtectionState,
) -> Disposition {
    let obs = match observed {
        Some(obs) => obs,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence),
    };
    if !obs.window_complete_30d {
        return Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete);
    }
    let provisioned = match provisioned {
        Some(prov) => prov,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingProvisionedQuantity),
    };
    if provisioned < 0 || obs.p95 < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if rate.is_some_and(|rate| rate < 0) {
        return Disposition::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let removable = match removable_units(provisioned, obs.p95, floor) {
        Ok(removable) => removable,
        Err(reason) => return Disposition::NotAssessed(reason),
    };
    if removable == 0 {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    let rate = match rate {
        Some(rate) => rate,
        None => return Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote),
    };
    match monthly_savings(removable, rate) {
        Ok(savings) => Disposition::Finding {
            removable_quantity: removable,
            monthly_savings: savings,
            guidance: guidance_for(protection),
        },
        Err(reason) => Disposition::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: &Gp3VolumeEvidence) -> Disposition {
    if ev.volume_type != VolumeType::Gp3 {
        return Disposition::NotEligible;
    }
    match check {
        CheckId::ExcessGp3Throughput => classify_metric(
            ev.provisioned_throughput_mbps,
            ev.observed_throughput_p95,
            GP3_INCLUDED_THROUGHPUT_MBPS,
            ev.throughput_rate_per_excess_mbps,
            ev.protection,
        ),
        CheckId::ExcessGp3Iops => classify_metric(
            ev.provisioned_iops,
            ev.observed_iops_p95,
            GP3_INCLUDED_IOPS,
            ev.iops_rate_per_excess_unit,
            ev.protection,
        ),
    }
}

#[cfg(not(inventory_verus))]
pub fn evaluate_webs03(volumes: &[Gp3VolumeEvidence]) -> Vec<Finding> {
    let mut items: Vec<Finding> = Vec::with_capacity(volumes.len().saturating_mul(2));
    let mut seen: Vec<(i128, CheckId)> = Vec::with_capacity(volumes.len().saturating_mul(2));
    for ev in volumes {
        for check in [CheckId::ExcessGp3Throughput, CheckId::ExcessGp3Iops] {
            let key = (ev.volume_id.0, check);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            items.push(Finding {
                volume_id: ev.volume_id,
                check,
                disposition: classify(check, ev),
            });
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(p95: i128) -> UtilizationObservation {
        UtilizationObservation {
            p95,
            window_complete_30d: true,
        }
    }

    fn incomplete_obs(p95: i128) -> UtilizationObservation {
        UtilizationObservation {
            p95,
            window_complete_30d: false,
        }
    }

    fn throughput_evidence(
        provisioned: Option<i128>,
        p95: Option<UtilizationObservation>,
    ) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            volume_id: VolumeId(1),
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: provisioned,
            provisioned_iops: None,
            observed_throughput_p95: p95,
            observed_iops_p95: None,
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            iops_rate_per_excess_unit: None,
        }
    }

    fn iops_evidence(
        provisioned: Option<i128>,
        p95: Option<UtilizationObservation>,
    ) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            volume_id: VolumeId(2),
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: None,
            provisioned_iops: provisioned,
            observed_throughput_p95: None,
            observed_iops_p95: p95,
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: None,
            iops_rate_per_excess_unit: Some(1),
        }
    }

    #[test]
    fn contract_vector_throughput_priced() {
        let ev = throughput_evidence(Some(500), Some(obs(125)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn contract_vector_throughput_no_finding() {
        let ev = throughput_evidence(Some(500), Some(obs(400)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn contract_vector_throughput_boundary_exact_one() {
        let ev = throughput_evidence(Some(500), Some(obs(399)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 1,
                monthly_savings: 2,
                guidance: Guidance::Available,
            }
        );
        let ev_zero = throughput_evidence(Some(500), Some(obs(400)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev_zero),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn contract_vector_iops_priced() {
        let ev = iops_evidence(Some(16_000), Some(obs(4_000)));
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::Finding {
                removable_quantity: 11_000,
                monthly_savings: 11_000,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn contract_vector_iops_no_finding() {
        let ev = iops_evidence(Some(16_000), Some(obs(12_800)));
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn contract_vector_iops_boundary_exact_one() {
        let ev = iops_evidence(Some(16_000), Some(obs(12_799)));
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::Finding {
                removable_quantity: 1,
                monthly_savings: 1,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn incomplete_window_is_not_assessed() {
        let ev = throughput_evidence(Some(500), Some(incomplete_obs(125)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn missing_observation_is_not_assessed() {
        let ev = throughput_evidence(Some(500), None);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
        );
    }

    #[test]
    fn missing_provisioned_quantity_is_not_assessed() {
        let ev = throughput_evidence(None, Some(obs(125)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::MissingProvisionedQuantity)
        );
    }

    #[test]
    fn positive_removable_without_quote_has_no_economic_claim() {
        let mut ev = throughput_evidence(Some(500), Some(obs(125)));
        ev.throughput_rate_per_excess_mbps = None;
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn zero_removable_has_no_economic_claim_path() {
        let mut ev = throughput_evidence(Some(500), Some(obs(400)));
        ev.throughput_rate_per_excess_mbps = Some(2);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn non_gp3_volumes_are_not_eligible_for_either_id() {
        for volume_type in [VolumeType::Gp2, VolumeType::Io1, VolumeType::Io2] {
            let ev = Gp3VolumeEvidence {
                volume_type,
                ..throughput_evidence(Some(500), Some(obs(125)))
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
    }

    #[test]
    fn each_id_is_isolated_to_its_own_metric() {
        let ev = Gp3VolumeEvidence {
            volume_id: VolumeId(7),
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: Some(500),
            provisioned_iops: Some(16_000),
            observed_throughput_p95: Some(obs(125)),
            observed_iops_p95: Some(obs(12_800)),
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            iops_rate_per_excess_unit: Some(1),
        };
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::Available,
            }
        );
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn negative_quantities_are_invalid() {
        let ev = throughput_evidence(Some(-1), Some(obs(125)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let ev = throughput_evidence(Some(500), Some(obs(-5)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid() {
        let mut ev = throughput_evidence(Some(500), Some(obs(125)));
        ev.throughput_rate_per_excess_mbps = Some(-3);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn protection_blocks_guidance() {
        let mut ev = throughput_evidence(Some(500), Some(obs(125)));
        ev.protection = ProtectionState::Protected;
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::BlockedBy(ProtectionState::Protected),
            }
        );
        ev.protection = ProtectionState::Retained;
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::BlockedBy(ProtectionState::Retained),
            }
        );
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_id() {
        let ev = throughput_evidence(Some(500), Some(obs(125)));
        let items = evaluate_webs03(&[ev, ev]);
        let throughput_items: Vec<_> = items
            .iter()
            .filter(|item| item.check == CheckId::ExcessGp3Throughput)
            .collect();
        assert_eq!(throughput_items.len(), 1);
        assert_eq!(throughput_items[0].volume_id, VolumeId(1));
        let keys: Vec<(i128, CheckId)> = items
            .iter()
            .map(|item| (item.volume_id.0, item.check))
            .collect();
        let mut dedup = keys.clone();
        dedup.dedup();
        assert_eq!(keys.len(), dedup.len());
    }

    #[test]
    fn evaluate_emits_both_ids_for_one_gp3_volume() {
        let ev = Gp3VolumeEvidence {
            volume_id: VolumeId(9),
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: Some(500),
            provisioned_iops: Some(16_000),
            observed_throughput_p95: Some(obs(125)),
            observed_iops_p95: Some(obs(4_000)),
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            iops_rate_per_excess_unit: Some(1),
        };
        let items = evaluate_webs03(&[ev]);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|item| item.volume_id == VolumeId(9)));
        assert_eq!(items[0].check, CheckId::ExcessGp3Throughput);
        assert_eq!(items[1].check, CheckId::ExcessGp3Iops);
    }

    #[test]
    fn p95_zero_leaves_only_floor_headroom_removable() {
        let ev = throughput_evidence(Some(200), Some(obs(0)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 75,
                monthly_savings: 150,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn p95_above_provisioned_yields_no_finding() {
        let ev = throughput_evidence(Some(500), Some(obs(1_000)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
        );
    }

    #[test]
    fn arithmetic_overflow_is_not_assessed() {
        let ev = throughput_evidence(Some(i128::MAX), Some(obs(i128::MAX)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn savings_overflow_is_not_assessed() {
        let ev = throughput_evidence(Some(1_000_000_000), Some(obs(0)));
        let mut ev = ev;
        ev.throughput_rate_per_excess_mbps = Some(i128::MAX);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn headroom_is_exact_ceiling_of_one_point_two_five() {
        assert_eq!(headroom(125).unwrap(), 157);
        assert_eq!(headroom(399).unwrap(), 499);
        assert_eq!(headroom(400).unwrap(), 500);
        assert_eq!(headroom(4_000).unwrap(), 5_000);
        assert_eq!(headroom(12_799).unwrap(), 15_999);
        assert_eq!(headroom(12_800).unwrap(), 16_000);
        assert_eq!(headroom(0).unwrap(), 0);
        assert_eq!(headroom(1).unwrap(), 2);
    }

    #[test]
    fn check_ids_are_stable_literals() {
        assert_eq!(
            CheckId::ExcessGp3Throughput.as_str(),
            "webs03.excess_gp3_throughput"
        );
        assert_eq!(CheckId::ExcessGp3Iops.as_str(), "webs03.excess_gp3_iops");
    }
}

#[cfg(kani)]
mod kani_proofs;

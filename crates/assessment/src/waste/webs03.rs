#[path = "webs03/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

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
    pub throughput_quote_quantity_mbps: Option<i128>,
    pub iops_rate_per_excess_unit: Option<i128>,
    pub iops_quote_quantity_units: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingUtilizationEvidence,
    ObservationIncomplete,
    MissingProvisionedQuantity,
    ArithmeticOverflow,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicReason {
    MissingPriceQuote,
    NoPositiveSavings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Available,
    BlockedBy(ProtectionState),
}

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
    quote: Option<i128>,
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
                        } else if obs.p95 as int * 5 + 3 > i128::MAX as int {
                            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                        } else {
                            let rem = removable_units(prov, obs.p95, floor);
                            if rem == 0 {
                                Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
                            } else {
                                match rate {
                                    None => Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote),
                                    Some(r) => {
                                        if quote != Some(rem) {
                                            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
                                        } else if rem as int * r as int > i128::MAX as int {
                                            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                        } else if rem as int * r as int == 0 {
                                            Disposition::NoEconomicClaim(NoEconomicReason::NoPositiveSavings)
                                        } else {
                                            Disposition::Finding {
                                                removable_quantity: rem,
                                                monthly_savings: (rem as int * r as int) as i128,
                                                guidance: guidance_for(protection),
                                            }
                                        }
                                    }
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
                ev.throughput_quote_quantity_mbps,
                ev.protection,
            ),
            CheckId::ExcessGp3Iops => classify_metric(
                ev.provisioned_iops,
                ev.observed_iops_p95,
                gp3_iops_floor(),
                ev.iops_rate_per_excess_unit,
                ev.iops_quote_quantity_units,
                ev.protection,
            ),
        }
    }
}

pub open spec fn ceiling_exact(p95: i128) -> bool {
    let head = headroom(p95) as int;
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
labels! { CheckId(&self)
    ExcessGp3Throughput => "webs03.excess_gp3_throughput",
    ExcessGp3Iops => "webs03.excess_gp3_iops",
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
    pub quote_source: QuoteSource,
    pub volume_type: VolumeType,
    pub provisioned_throughput_mbps: Option<i128>,
    pub provisioned_iops: Option<i128>,
    pub observed_throughput_p95: Option<UtilizationObservation>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    pub protection: ProtectionState,
    pub throughput_rate_per_excess_mbps: Option<i128>,
    pub throughput_quote_quantity_mbps: Option<i128>,
    pub iops_rate_per_excess_unit: Option<i128>,
    pub iops_quote_quantity_units: Option<i128>,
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
    ConflictingEvidence,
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
    NoPositiveSavings,
    NoVerifiedOpportunity,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicUnit {
    MibPerSecond,
    Iops,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        quantity: i128,
        unit: EconomicUnit,
        monthly_savings: i128,
        source: QuoteSource,
    },
    NoEconomicClaim(NoEconomicReason),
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
    pub economic_effect: EconomicEffect,
}

#[cfg(not(inventory_verus))]
pub const GP3_INCLUDED_THROUGHPUT_MBPS: i128 = 125;

#[cfg(not(inventory_verus))]
pub const GP3_INCLUDED_IOPS: i128 = 3000;

#[cfg(not(inventory_verus))]
#[must_use]
pub fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        other @ (ProtectionState::Protected | ProtectionState::Retained) => {
            Guidance::BlockedBy(other)
        }
    }
}

#[cfg(not(inventory_verus))]
struct MetricInput {
    provisioned: Option<i128>,
    observed: Option<UtilizationObservation>,
    floor: i128,
    rate: Option<i128>,
    quote: Option<i128>,
    protection: ProtectionState,
}

#[cfg(not(inventory_verus))]
fn classify_metric(input: &MetricInput) -> Disposition {
    let Some(obs) = input.observed else {
        return Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence);
    };
    if !obs.window_complete_30d {
        return Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete);
    }
    let Some(provisioned) = input.provisioned else {
        return Disposition::NotAssessed(NotAssessedReason::MissingProvisionedQuantity);
    };
    if provisioned < 0 || obs.p95 < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if input.rate.is_some_and(|rate| rate < 0) {
        return Disposition::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let Some(removable) = flux_core::removable_units(provisioned, obs.p95, input.floor) else {
        return Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if removable == 0 {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    let Some(rate) = input.rate else {
        return Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote);
    };
    if input.quote != Some(removable) {
        return Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote);
    }
    let Some(savings) = flux_core::monthly_savings(removable, rate) else {
        return Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if savings == 0 {
        return Disposition::NoEconomicClaim(NoEconomicReason::NoPositiveSavings);
    }
    Disposition::Finding {
        removable_quantity: removable,
        monthly_savings: savings,
        guidance: guidance_for(input.protection),
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(check: CheckId, ev: &Gp3VolumeEvidence) -> Disposition {
    if ev.volume_type != VolumeType::Gp3 {
        return Disposition::NotEligible;
    }
    match check {
        CheckId::ExcessGp3Throughput => classify_metric(&MetricInput {
            provisioned: ev.provisioned_throughput_mbps,
            observed: ev.observed_throughput_p95,
            floor: GP3_INCLUDED_THROUGHPUT_MBPS,
            rate: ev.throughput_rate_per_excess_mbps,
            quote: ev.throughput_quote_quantity_mbps,
            protection: ev.protection,
        }),
        CheckId::ExcessGp3Iops => classify_metric(&MetricInput {
            provisioned: ev.provisioned_iops,
            observed: ev.observed_iops_p95,
            floor: GP3_INCLUDED_IOPS,
            rate: ev.iops_rate_per_excess_unit,
            quote: ev.iops_quote_quantity_units,
            protection: ev.protection,
        }),
    }
}

#[cfg(not(inventory_verus))]
fn economic_effect_for(
    check: CheckId,
    disposition: &Disposition,
    source: QuoteSource,
) -> EconomicEffect {
    match disposition {
        Disposition::Finding {
            removable_quantity,
            monthly_savings,
            ..
        } => EconomicEffect::AvoidableSavings {
            quantity: *removable_quantity,
            unit: match check {
                CheckId::ExcessGp3Throughput => EconomicUnit::MibPerSecond,
                CheckId::ExcessGp3Iops => EconomicUnit::Iops,
            },
            monthly_savings: *monthly_savings,
            source,
        },
        Disposition::NoEconomicClaim(reason) => EconomicEffect::NoEconomicClaim(*reason),
        Disposition::NoFinding(_) | Disposition::NotAssessed(_) | Disposition::NotEligible => {
            EconomicEffect::NoEconomicClaim(NoEconomicReason::NoVerifiedOpportunity)
        }
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn evaluate_webs03(volumes: &[Gp3VolumeEvidence]) -> Vec<Finding> {
    try_evaluate_webs03(volumes).unwrap_or_default()
}

#[cfg(not(inventory_verus))]
pub fn try_evaluate_webs03(
    volumes: &[Gp3VolumeEvidence],
) -> Result<Vec<Finding>, super::batch::BatchError> {
    super::batch::validate(volumes.len())?;
    let mut first: BTreeMap<VolumeId, Gp3VolumeEvidence> = BTreeMap::new();
    let mut conflicted: BTreeSet<VolumeId> = BTreeSet::new();
    for ev in volumes {
        record_volume(&mut first, &mut conflicted, ev);
    }
    let mut items: Vec<Finding> = super::batch::output(first.len(), 2)?;
    for (volume_id, ev) in &first {
        push_volume_findings(&mut items, *volume_id, ev, &conflicted);
    }
    Ok(items)
}

#[cfg(not(inventory_verus))]
fn record_volume(
    first: &mut BTreeMap<VolumeId, Gp3VolumeEvidence>,
    conflicted: &mut BTreeSet<VolumeId>,
    ev: &Gp3VolumeEvidence,
) {
    match first.entry(ev.volume_id) {
        Entry::Vacant(slot) => {
            slot.insert(*ev);
        }
        Entry::Occupied(slot) => {
            if slot.get() != ev {
                conflicted.insert(ev.volume_id);
            }
        }
    }
}

#[cfg(not(inventory_verus))]
fn push_volume_findings(
    items: &mut Vec<Finding>,
    volume_id: VolumeId,
    ev: &Gp3VolumeEvidence,
    conflicted: &BTreeSet<VolumeId>,
) {
    for check in [CheckId::ExcessGp3Throughput, CheckId::ExcessGp3Iops] {
        let disposition = if conflicted.contains(&volume_id) {
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
        } else {
            classify(check, ev)
        };
        let economic_effect = economic_effect_for(check, &disposition, ev.quote_source);
        items.push(Finding {
            volume_id,
            check,
            disposition,
            economic_effect,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_limit_gp3_batch_is_rejected_before_deduplication() {
        let rows =
            vec![throughput_evidence(Some(100), None); crate::waste::batch::MAX_BATCH_ROWS + 1];
        assert!(try_evaluate_webs03(&rows).is_err());
        assert!(evaluate_webs03(&rows).is_empty());
    }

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
            quote_source: QuoteSource::SyntheticFixture,
            provisioned_throughput_mbps: provisioned,
            provisioned_iops: None,
            observed_throughput_p95: p95,
            observed_iops_p95: None,
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            throughput_quote_quantity_mbps: None,
            iops_rate_per_excess_unit: None,
            iops_quote_quantity_units: None,
        }
    }

    fn iops_evidence(
        provisioned: Option<i128>,
        p95: Option<UtilizationObservation>,
    ) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            volume_id: VolumeId(2),
            volume_type: VolumeType::Gp3,
            quote_source: QuoteSource::SyntheticFixture,
            provisioned_throughput_mbps: None,
            provisioned_iops: provisioned,
            observed_throughput_p95: None,
            observed_iops_p95: p95,
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: None,
            throughput_quote_quantity_mbps: None,
            iops_rate_per_excess_unit: Some(1),
            iops_quote_quantity_units: None,
        }
    }

    fn quote_throughput(ev: &Gp3VolumeEvidence, quantity: i128) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            throughput_quote_quantity_mbps: Some(quantity),
            ..*ev
        }
    }

    fn quote_iops(ev: &Gp3VolumeEvidence, quantity: i128) -> Gp3VolumeEvidence {
        Gp3VolumeEvidence {
            iops_quote_quantity_units: Some(quantity),
            ..*ev
        }
    }

    #[test]
    fn contract_vector_throughput_priced() {
        let ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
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
        let ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(399))), 1);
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
        let ev = quote_iops(&iops_evidence(Some(16_000), Some(obs(4_000))), 11_000);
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
        let ev = quote_iops(&iops_evidence(Some(16_000), Some(obs(12_799))), 1);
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
    fn gp3_1000_mbps_volume_is_priced_not_rejected() {
        let ev = quote_throughput(&throughput_evidence(Some(1_000), Some(obs(125))), 843);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 843,
                monthly_savings: 1_686,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn observed_p95_above_500_on_1000_mbps_volume_is_priced() {
        let ev = quote_throughput(&throughput_evidence(Some(1_000), Some(obs(600))), 250);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::Finding {
                removable_quantity: 250,
                monthly_savings: 500,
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
    fn incomplete_iops_window_is_not_assessed() {
        let ev = iops_evidence(Some(16_000), Some(incomplete_obs(4_000)));
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
        );
    }

    #[test]
    fn missing_iops_observation_is_not_assessed() {
        let ev = iops_evidence(Some(16_000), None);
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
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
    fn positive_removable_without_rate_has_no_economic_claim() {
        let mut ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        ev.throughput_rate_per_excess_mbps = None;
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn positive_removable_without_quote_quantity_has_no_economic_claim() {
        let ev = throughput_evidence(Some(500), Some(obs(125)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn quote_quantity_mismatch_has_no_economic_claim() {
        let ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 300);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn iops_quote_quantity_mismatch_has_no_economic_claim() {
        let ev = quote_iops(&iops_evidence(Some(16_000), Some(obs(4_000))), 10_000);
        assert_eq!(
            classify(CheckId::ExcessGp3Iops, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn zero_rate_with_matching_quote_has_no_positive_savings() {
        let mut ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        ev.throughput_rate_per_excess_mbps = Some(0);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::NoPositiveSavings)
        );
    }

    #[test]
    fn zero_removable_without_quote_is_no_finding_not_no_economic_claim() {
        let ev = throughput_evidence(Some(500), Some(obs(400)));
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
            quote_source: QuoteSource::SyntheticFixture,
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: Some(500),
            provisioned_iops: Some(16_000),
            observed_throughput_p95: Some(obs(125)),
            observed_iops_p95: Some(obs(12_800)),
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            throughput_quote_quantity_mbps: Some(343),
            iops_rate_per_excess_unit: Some(1),
            iops_quote_quantity_units: None,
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
        let next_ev = throughput_evidence(Some(500), Some(obs(-5)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &next_ev),
            Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid() {
        let mut ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        ev.throughput_rate_per_excess_mbps = Some(-3);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn protection_annotates_guidance_without_excluding_the_finding() {
        let mut ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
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
    fn identical_duplicate_evidence_yields_one_item_per_subject_and_id() {
        let ev = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        let items = evaluate_webs03(&[ev, ev]);
        assert_eq!(items.len(), 2);
        let throughput_items: Vec<_> = items
            .iter()
            .filter(|item| item.check == CheckId::ExcessGp3Throughput)
            .collect();
        assert_eq!(throughput_items.len(), 1);
        assert_eq!(throughput_items[0].volume_id, VolumeId(1));
        assert_eq!(
            throughput_items[0].disposition,
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn conflicting_duplicate_evidence_is_not_assessed_for_both_ids() {
        let first = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        let second = quote_throughput(&throughput_evidence(Some(600), Some(obs(125))), 343);
        let items = evaluate_webs03(&[first, second]);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|item| item.disposition
            == Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)));
    }

    #[test]
    fn evaluate_emits_both_ids_for_one_gp3_volume() {
        let ev = Gp3VolumeEvidence {
            volume_id: VolumeId(9),
            quote_source: QuoteSource::SyntheticFixture,
            volume_type: VolumeType::Gp3,
            provisioned_throughput_mbps: Some(500),
            provisioned_iops: Some(16_000),
            observed_throughput_p95: Some(obs(125)),
            observed_iops_p95: Some(obs(4_000)),
            protection: ProtectionState::Unprotected,
            throughput_rate_per_excess_mbps: Some(2),
            throughput_quote_quantity_mbps: Some(343),
            iops_rate_per_excess_unit: Some(1),
            iops_quote_quantity_units: Some(11_000),
        };
        let items = evaluate_webs03(&[ev]);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|item| item.volume_id == VolumeId(9)));
        assert_eq!(items[0].check, CheckId::ExcessGp3Throughput);
        assert_eq!(items[1].check, CheckId::ExcessGp3Iops);
    }

    #[test]
    fn conflict_on_one_volume_does_not_taint_another_and_output_is_ordered() {
        let first = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        let second = quote_throughput(&throughput_evidence(Some(600), Some(obs(125))), 343);
        let clean = Gp3VolumeEvidence {
            volume_id: VolumeId(2),
            provisioned_iops: Some(16_000),
            observed_iops_p95: Some(obs(4_000)),
            iops_rate_per_excess_unit: Some(1),
            iops_quote_quantity_units: Some(11_000),
            ..first
        };
        let items = evaluate_webs03(&[clean, first, second]);
        let keys: Vec<(VolumeId, CheckId)> = items
            .iter()
            .map(|item| (item.volume_id, item.check))
            .collect();
        assert_eq!(
            keys,
            vec![
                (VolumeId(1), CheckId::ExcessGp3Throughput),
                (VolumeId(1), CheckId::ExcessGp3Iops),
                (VolumeId(2), CheckId::ExcessGp3Throughput),
                (VolumeId(2), CheckId::ExcessGp3Iops),
            ]
        );
        assert_eq!(
            items[0].disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert_eq!(
            items[1].disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert_eq!(
            items[2].disposition,
            Disposition::Finding {
                removable_quantity: 343,
                monthly_savings: 686,
                guidance: Guidance::Available,
            }
        );
        assert_eq!(
            items[3].disposition,
            Disposition::Finding {
                removable_quantity: 11_000,
                monthly_savings: 11_000,
                guidance: Guidance::Available,
            }
        );
    }

    #[test]
    fn boundary_one_unit_without_quote_has_no_economic_claim() {
        let ev = throughput_evidence(Some(500), Some(obs(399)));
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
    }

    #[test]
    fn p95_zero_leaves_only_floor_headroom_removable() {
        let ev = quote_throughput(&throughput_evidence(Some(200), Some(obs(0))), 75);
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
        let mut ev = quote_throughput(
            &throughput_evidence(Some(1_000_000_000), Some(obs(0))),
            999_999_875,
        );
        ev.throughput_rate_per_excess_mbps = Some(i128::MAX);
        assert_eq!(
            classify(CheckId::ExcessGp3Throughput, &ev),
            Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn headroom_is_exact_ceiling_of_one_point_two_five() {
        assert_eq!(flux_core::headroom(125), Some(157));
        assert_eq!(flux_core::headroom(399), Some(499));
        assert_eq!(flux_core::headroom(400), Some(500));
        assert_eq!(flux_core::headroom(4_000), Some(5_000));
        assert_eq!(flux_core::headroom(12_799), Some(15_999));
        assert_eq!(flux_core::headroom(12_800), Some(16_000));
        assert_eq!(flux_core::headroom(0), Some(0));
        assert_eq!(flux_core::headroom(1), Some(2));
        assert_eq!(flux_core::headroom(-1), None);
    }

    #[test]
    fn monthly_savings_rejects_products_beyond_i128() {
        assert_eq!(flux_core::monthly_savings(3, 2), Some(6));
        assert_eq!(flux_core::monthly_savings(0, i128::MAX), Some(0));
        assert_eq!(flux_core::monthly_savings(1, i128::MAX), Some(i128::MAX));
        assert_eq!(flux_core::monthly_savings(2, i128::MAX), None);
    }

    fn effect_for(ev: &Gp3VolumeEvidence, check: CheckId) -> EconomicEffect {
        economic_effect_for(check, &classify(check, ev), ev.quote_source)
    }

    #[test]
    fn priced_findings_carry_avoidable_savings_with_quote_source() {
        let tp = quote_throughput(&throughput_evidence(Some(500), Some(obs(125))), 343);
        assert_eq!(
            effect_for(&tp, CheckId::ExcessGp3Throughput),
            EconomicEffect::AvoidableSavings {
                quantity: 343,
                unit: EconomicUnit::MibPerSecond,
                monthly_savings: 686,
                source: QuoteSource::SyntheticFixture,
            }
        );
        let iops = quote_iops(&iops_evidence(Some(16_000), Some(obs(4_000))), 11_000);
        assert_eq!(
            effect_for(&iops, CheckId::ExcessGp3Iops),
            EconomicEffect::AvoidableSavings {
                quantity: 11_000,
                unit: EconomicUnit::Iops,
                monthly_savings: 11_000,
                source: QuoteSource::SyntheticFixture,
            }
        );
    }

    #[test]
    fn no_verified_opportunity_for_n_and_i_on_both_ids() {
        let cases = [
            (
                throughput_evidence(Some(500), Some(obs(400))),
                CheckId::ExcessGp3Throughput,
            ),
            (
                throughput_evidence(Some(500), Some(incomplete_obs(125))),
                CheckId::ExcessGp3Throughput,
            ),
            (
                iops_evidence(Some(16_000), Some(obs(12_800))),
                CheckId::ExcessGp3Iops,
            ),
            (
                iops_evidence(Some(16_000), Some(incomplete_obs(4_000))),
                CheckId::ExcessGp3Iops,
            ),
        ];
        for (ev, check) in cases {
            assert_eq!(
                effect_for(&ev, check),
                EconomicEffect::NoEconomicClaim(NoEconomicReason::NoVerifiedOpportunity)
            );
        }
    }

    #[test]
    fn positive_removable_without_matching_quote_is_missing_price_quote() {
        let ev = throughput_evidence(Some(500), Some(obs(125)));
        assert_eq!(
            effect_for(&ev, CheckId::ExcessGp3Throughput),
            EconomicEffect::NoEconomicClaim(NoEconomicReason::MissingPriceQuote)
        );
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

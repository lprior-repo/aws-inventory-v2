use std::collections::BTreeMap;

use crate::ops::networking_cost::{NetworkingEvidence, resolve_networking_price};
use crate::prices::p01::{Currency as PriceCurrency, Unit as PriceUnit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{NetworkingFixedPrice, VariableTraffic};
use inventory_core::inventory::ResourceKey;

#[path = "wnetwork08/core.rs"]
mod core;

pub use core::{
    Assessment, Currency, DependencyScope, EvidenceSource, Finding, NetworkPricing,
    NotAssessedReason, ObservationInterval, POLICY, Policy, PolicyId, PriceSource, Remediation,
    ResourceKind, SubjectEvidence, Unit, UnpricedReason,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpecification {
    pub id: &'static str,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_bytes: i128,
    pub lookback_ms: i128,
    pub exclusions: &'static str,
    pub protection: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_SPECIFICATION: PolicySpecification = PolicySpecification {
    id: "unnecessary_cross_zone_nat_bytes",
    eligible_kind: "AWS::EC2::NatGateway",
    aws_source: "AWS::VPC::FlowLogs",
    units: "bytes",
    evidenced_signal: "sum of accepted cross-zone NAT flow-log bytes for one NAT gateway and interval",
    threshold_bytes: POLICY.threshold_bytes,
    lookback_ms: POLICY.lookback_ms,
    exclusions: "active counterexamples; non-NAT kinds; other sources or dependency scopes; invalid or outside-lookback intervals",
    protection: "protection or retention blocks cleanup guidance and never becomes a billing claim",
    remediation: "Review cross-zone routing and remove unnecessary NAT hairpins after ownership review",
};

#[derive(Clone, Copy, Debug)]
pub struct NetworkingObservation<'a> {
    pub evidence: SubjectEvidence,
    pub resource: &'a ResourceKey,
    pub at: PriceInstant,
}

fn networking_price(
    price: &NetworkingFixedPrice<'_>,
    observed_bytes: Option<i128>,
) -> Option<NetworkPricing> {
    const DECIMAL_SCALE: i128 = 10_000_000_000;
    let VariableTraffic::Bytes { quantity, priced } = price.variable() else {
        return None;
    };
    let scaled_observed = observed_bytes?.checked_mul(DECIMAL_SCALE)?;
    if quantity.unit() != PriceUnit::Bytes
        || priced.unit() != PriceUnit::Bytes
        || priced.amount().currency() != PriceCurrency::USD
        || priced.amount().scaled_units() < 0
        || quantity.amount().scaled_units() != scaled_observed
    {
        return None;
    }
    Some(NetworkPricing {
        amount_minor: priced.amount().scaled_units(),
        currency: Currency::Usd,
        unit: Unit::Bytes,
        source: PriceSource::AwsPriceList,
    })
}

fn proven_price(
    observation: NetworkingObservation<'_>,
    index: &PriceIndex,
    input: Option<NetworkingEvidence<'_>>,
) -> Option<NetworkPricing> {
    let input = input?;
    if input.at != observation.at {
        return None;
    }
    let resource_is_nat = observation.resource.kind.as_str() == "AWS::EC2::NatGateway";
    if input.resource != observation.resource
        || !core::resource_kind_matches(resource_is_nat, observation.evidence.kind)
    {
        return None;
    }
    let price = resolve_networking_price(index, input).ok()?;
    networking_price(&price, observation.evidence.cross_zone_nat_bytes)
}

fn assessment_time_matches(observation: NetworkingObservation<'_>) -> bool {
    instant_unix_millis(observation.at)
        .is_some_and(|millis| observation.evidence.assessment_at_unix_ms == millis)
}

fn assess_observation(
    observation: NetworkingObservation<'_>,
    price: Option<NetworkPricing>,
) -> Assessment {
    let resource_is_nat = observation.resource.kind.as_str() == "AWS::EC2::NatGateway";
    if observation.evidence.kind.is_none() {
        if !resource_is_nat {
            return Assessment::NoMatch;
        }
        return core::assess(POLICY, observation.evidence, None);
    }
    if !core::resource_kind_matches(resource_is_nat, observation.evidence.kind) {
        return Assessment::NoMatch;
    }
    if !assessment_time_matches(observation) {
        return Assessment::NotAssessed {
            subject: observation.evidence.subject,
            reason: NotAssessedReason::InvalidInterval,
        };
    }
    core::assess(POLICY, observation.evidence, price)
}

fn instant_unix_millis(at: PriceInstant) -> Option<i128> {
    let date = at.date();
    let year = i128::from(date.year());
    let month = i128::from(date.month());
    let day = i128::from(date.day());
    let adjusted_year = year.checked_sub(i128::from(month <= 2))?;
    let era = adjusted_year.checked_div(400)?;
    let year_of_era = adjusted_year.checked_sub(era.checked_mul(400)?)?;
    let adjusted_month = if month > 2 {
        month.checked_sub(3)?
    } else {
        month.checked_add(9)?
    };
    let day_of_year = 153_i128
        .checked_mul(adjusted_month)?
        .checked_add(2)?
        .checked_div(5)?
        .checked_add(day)?
        .checked_sub(1)?;
    let day_of_era = year_of_era
        .checked_mul(365)?
        .checked_add(year_of_era.checked_div(4)?)?
        .checked_sub(year_of_era.checked_div(100)?)?
        .checked_add(day_of_year)?;
    let days_since_epoch = era
        .checked_mul(146_097)?
        .checked_add(day_of_era)?
        .checked_sub(719_468)?;
    days_since_epoch
        .checked_mul(86_400_000)?
        .checked_add(i128::from(at.second_of_day()).checked_mul(1_000)?)
}

pub fn assess_networking(
    observation: NetworkingObservation<'_>,
    index: &PriceIndex,
    input: Option<NetworkingEvidence<'_>>,
) -> Assessment {
    if observation.resource.kind.as_str() == "AWS::EC2::NatGateway"
        && !assessment_time_matches(observation)
    {
        return Assessment::NotAssessed {
            subject: observation.evidence.subject,
            reason: NotAssessedReason::InvalidInterval,
        };
    }
    let proven = proven_price(observation, index, input);
    assess_observation(observation, proven)
}

fn canonicalize<'a>(
    evidence: &[NetworkingObservation<'a>],
) -> BTreeMap<u64, Option<NetworkingObservation<'a>>> {
    let mut subjects: BTreeMap<u64, Option<NetworkingObservation<'a>>> = BTreeMap::new();
    let mut resource_subjects = BTreeMap::new();
    for observation in evidence {
        let subject = observation.evidence.subject;
        if let Some(previous_subject) = resource_subjects.get(observation.resource).copied() {
            if previous_subject != subject {
                subjects.insert(previous_subject, None);
                subjects.insert(subject, None);
                continue;
            }
        } else {
            resource_subjects.insert(observation.resource, subject);
        }
        subjects
            .entry(subject)
            .and_modify(|current| {
                if current.is_some_and(|previous| {
                    previous.evidence != observation.evidence
                        || previous.resource != observation.resource
                        || previous.at != observation.at
                }) {
                    *current = None;
                }
            })
            .or_insert_with(|| Some(*observation));
    }
    subjects
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkWasteReportItem<'a> {
    subject: u64,
    resource: Option<&'a ResourceKey>,
    assessment: Assessment,
}

impl<'a> NetworkWasteReportItem<'a> {
    pub const fn subject(&self) -> u64 {
        self.subject
    }

    pub const fn resource(&self) -> Option<&'a ResourceKey> {
        self.resource
    }

    pub const fn assessment(&self) -> Assessment {
        self.assessment
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkWasteReport<'a> {
    items: Vec<NetworkWasteReportItem<'a>>,
}

impl<'a> NetworkWasteReport<'a> {
    pub fn items(&self) -> &[NetworkWasteReportItem<'a>] {
        &self.items
    }

    pub fn assessment_for(&self, subject: u64) -> Option<Assessment> {
        self.items
            .binary_search_by_key(&subject, |item| item.subject())
            .ok()
            .and_then(|index| self.items.get(index))
            .map(|item| item.assessment)
    }

    pub fn published_amounts(&self) -> BTreeMap<u64, i128> {
        self.items
            .iter()
            .filter_map(|item| {
                item.assessment
                    .priced_amount()
                    .map(|amount| (item.subject, amount))
            })
            .collect()
    }
}

fn assess_batch_item<'a>(
    subject: u64,
    observation: Option<NetworkingObservation<'a>>,
    index: &PriceIndex,
    inputs: &BTreeMap<ResourceKey, NetworkingEvidence<'_>>,
) -> NetworkWasteReportItem<'a> {
    match observation {
        Some(observation) => {
            let proven = if assessment_time_matches(observation) {
                proven_price(
                    observation,
                    index,
                    inputs.get(observation.resource).copied(),
                )
            } else {
                None
            };
            NetworkWasteReportItem {
                subject,
                resource: Some(observation.resource),
                assessment: assess_observation(observation, proven),
            }
        }
        None => NetworkWasteReportItem {
            subject,
            resource: None,
            assessment: Assessment::NotAssessed {
                subject,
                reason: NotAssessedReason::ConflictingEvidence,
            },
        },
    }
}

fn assess_canonical<'a>(
    evidence: &[NetworkingObservation<'a>],
    index: &PriceIndex,
    inputs: &BTreeMap<ResourceKey, NetworkingEvidence<'_>>,
) -> BTreeMap<u64, NetworkWasteReportItem<'a>> {
    canonicalize(evidence)
        .into_iter()
        .map(|(subject, observation)| {
            (
                subject,
                assess_batch_item(subject, observation, index, inputs),
            )
        })
        .collect()
}

pub fn assess(
    evidence: &[NetworkingObservation<'_>],
    index: &PriceIndex,
    inputs: &BTreeMap<ResourceKey, NetworkingEvidence<'_>>,
) -> BTreeMap<u64, Assessment> {
    assess_canonical(evidence, index, inputs)
        .into_iter()
        .map(|(subject, item)| (subject, item.assessment))
        .collect()
}

pub fn assess_report<'a>(
    evidence: &[NetworkingObservation<'a>],
    index: &PriceIndex,
    inputs: &BTreeMap<ResourceKey, NetworkingEvidence<'_>>,
) -> NetworkWasteReport<'a> {
    NetworkWasteReport {
        items: assess_canonical(evidence, index, inputs)
            .into_values()
            .collect(),
    }
}

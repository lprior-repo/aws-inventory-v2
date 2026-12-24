mod decision;

pub use decision::*;

use crate::prices::p01::{
    DecimalScaled, Money, PriceDate, Rate, Unit, UsageQuantity, price_quantity,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkPrice {
    pub subject: SubjectId,
    pub interval_ms: u64,
    pub source: AwsSource,
    pub provenance: Option<PriceProvenance>,
    pub rate: Rate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkObservation {
    pub policy_id: PolicyId,
    pub evidence: NetworkEvidence,
    pub price: Option<NetworkPrice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedComponent {
    pub subject: SubjectId,
    pub interval_ms: u64,
    pub source: AwsSource,
    pub unit: Unit,
    pub quantity_scaled: i128,
    pub provenance: PriceProvenance,
    pub amount: Money,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub policy_id: PolicyId,
    pub subject: Option<SubjectId>,
    pub decision: Decision,
    pub evidence: Option<EvidenceSummary>,
    pub priced: Option<PricedComponent>,
    pub unknown_reason: Option<UnknownReason>,
    pub no_match_reason: Option<NoMatchReason>,
    pub excluded_reason: Option<ExcludedReason>,
    pub unpriced_reason: Option<UnpricedReason>,
    pub remediation: Remediation,
}

fn production_price(id: PolicyId, evidence: &NetworkEvidence, price: NetworkPrice) -> CorePrice {
    let bindings_match = Some(price.subject) == evidence.subject
        && Some(price.interval_ms) == evidence.interval_ms
        && Some(price.source) == evidence.source
        && price.rate.unit() == Unit::Hours;
    let amount_minor = if hourly_quote_applies(id) && bindings_match && price.provenance.is_some() {
        evidence.quantity_scaled.and_then(|quantity| {
            UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(quantity))
                .ok()
                .and_then(|usage| price_quantity(price.rate, usage).ok())
                .map(|amount| amount.amount().scaled_units())
        })
    } else {
        None
    };
    CorePrice {
        subject: price.subject,
        interval_ms: price.interval_ms,
        source: price.source,
        unit: if price.rate.unit() == Unit::Hours {
            PricingUnit::Hours
        } else {
            PricingUnit::Other
        },
        provenance: price.provenance,
        amount_minor,
    }
}

fn public_assessment(core: CoreAssessment, price: Option<NetworkPrice>) -> Assessment {
    let priced = match (core.amount_minor, core.evidence, core.provenance, price) {
        (Some(amount), Some(evidence), Some(provenance), Some(price)) => Some(PricedComponent {
            subject: evidence.subject,
            interval_ms: evidence.interval_ms,
            source: evidence.source,
            unit: price.rate.unit(),
            quantity_scaled: evidence.quantity_scaled,
            provenance,
            amount: Money::new(amount, price.rate.amount().currency()),
        }),
        _ => None,
    };
    Assessment {
        policy_id: core.policy_id,
        subject: core.subject,
        decision: core.decision,
        evidence: core.evidence,
        priced,
        unknown_reason: core.unknown_reason,
        no_match_reason: core.no_match_reason,
        excluded_reason: core.excluded_reason,
        unpriced_reason: core.unpriced_reason,
        remediation: core.remediation,
    }
}

/// An hourly quote prices only a quantity measured in hours. The hosted-zone
/// quantity is a count of VPC associations and queries, so it is never quote-backed.
fn hourly_quote_applies(id: PolicyId) -> bool {
    matches!(id, PolicyId::UnreferencedResolverEndpoint)
}

pub fn assess(observation: &NetworkObservation) -> Assessment {
    let preliminary = evaluate(observation.policy_id, observation.evidence, None);
    if preliminary.decision == Decision::Match
        && preliminary.unpriced_reason == Some(UnpricedReason::MissingPrice)
        && let Some(price) = observation.price
    {
        let core_price = production_price(observation.policy_id, &observation.evidence, price);
        let checked = evaluate(
            observation.policy_id,
            observation.evidence,
            Some(core_price),
        );
        // A quote that cannot price the policy stays unpriced; only a binding conflict overrides.
        let keep_checked =
            hourly_quote_applies(observation.policy_id) || checked.decision == Decision::Unknown;
        let core = if keep_checked { checked } else { preliminary };
        return public_assessment(core, observation.price);
    }
    public_assessment(preliminary, observation.price)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_table_keeps_stable_id_kind_source_scope_and_remediation_bindings() {
        assert_eq!(POLICIES.len(), 2);
        let resolver = policy(PolicyId::UnreferencedResolverEndpoint);
        assert_eq!(
            resolver.id.as_str(),
            "network.unreferenced_resolver_endpoint"
        );
        assert_eq!(resolver.kind, NetworkKind::ResolverEndpoint);
        assert_eq!(resolver.source, AwsSource::Route53Resolver);
        assert_eq!(resolver.unit, PricingUnit::Hours);
        assert_eq!(
            resolver.dependency_scope,
            DependencyScope::ResolverRuleAndVpcAssociations
        );
        let hosted = policy(PolicyId::UnusedPrivateHostedZone);
        assert_eq!(hosted.id.as_str(), "network.unused_private_hosted_zone");
        assert_eq!(hosted.kind, NetworkKind::PrivateHostedZone);
        assert_eq!(hosted.source, AwsSource::Route53HostedZones);
        assert_eq!(hosted.unit, PricingUnit::Hours);
        assert_eq!(
            hosted.dependency_scope,
            DependencyScope::HostedZoneQueryLogsAndVpcAssociations
        );
    }
}

pub fn assess_many(observations: &[NetworkObservation]) -> Vec<Assessment> {
    let mut grouped: BTreeMap<(u8, u8, u64), (NetworkObservation, bool)> = BTreeMap::new();
    for observation in observations {
        let subject = observation.evidence.subject;
        let key = (
            observation.policy_id.code(),
            if subject.is_some() { 1 } else { 0 },
            subject.map_or(0, |value| value.0),
        );
        match grouped.get_mut(&key) {
            Some((existing, conflict)) => {
                if *existing != *observation {
                    *conflict = true;
                }
            }
            None => {
                grouped.insert(key, (*observation, false));
            }
        }
    }
    grouped
        .into_values()
        .map(|(observation, conflict)| {
            if conflict {
                public_assessment(
                    decision::unknown(
                        observation.policy_id,
                        observation.evidence.subject,
                        UnknownReason::ConflictingEvidence,
                    ),
                    None,
                )
            } else {
                assess(&observation)
            }
        })
        .collect()
}

pub fn price_date(
    year: u16,
    month: u8,
    day: u8,
) -> Result<PriceDate, crate::prices::p01::PriceError> {
    PriceDate::new(year, month, day)
}

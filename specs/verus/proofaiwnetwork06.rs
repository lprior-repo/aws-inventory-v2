#![forbid(unsafe_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wnetwork06/decision.rs"]
mod network06_decision;

#[cfg(inventory_verus)]
verus! {

fn main() {
    let resolver = network06_decision::resolver_priced_witness();
    assert(resolver.policy_id == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(resolver.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver.decision == network06_decision::Decision::Match);
    assert(resolver.evidence.is_some());
    assert(resolver.amount_minor == Some(42));
    assert(resolver.provenance == Some(network06_decision::PriceProvenance::AwsPriceList));

    let hosted_zone = network06_decision::hosted_zone_unpriced_witness();
    assert(hosted_zone.policy_id == network06_decision::PolicyId::UnusedPrivateHostedZone);
    assert(hosted_zone.decision == network06_decision::Decision::Match);
    assert(hosted_zone.evidence.is_some());
    assert(hosted_zone.amount_minor.is_none());
    assert(hosted_zone.unpriced_reason == Some(network06_decision::UnpricedReason::MissingPrice));
    assert(!network06_decision::verified_savings_admitted(
        hosted_zone.decision,
        hosted_zone.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_zone.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));

    let missing_required = network06_decision::missing_required_witness();
    assert(missing_required.decision == network06_decision::Decision::Unknown);
    assert(missing_required.unknown_reason == Some(
        network06_decision::UnknownReason::MissingRequiredField,
    ));
    assert(missing_required.amount_minor.is_none());
    assert(missing_required.evidence.is_none());
    assert(!network06_decision::verified_savings_admitted(
        missing_required.decision,
        missing_required.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_required.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));

    let missing_interval = network06_decision::missing_interval_witness();
    assert(missing_interval.decision == network06_decision::Decision::Unknown);
    assert(missing_interval.unknown_reason == Some(
        network06_decision::UnknownReason::MissingObservationInterval,
    ));
    assert(missing_interval.amount_minor.is_none());
    assert(missing_interval.evidence.is_none());
    assert(!network06_decision::verified_savings_admitted(
        missing_interval.decision,
        missing_interval.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_interval.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));

    let missing_scope = network06_decision::missing_scope_witness();
    assert(missing_scope.decision == network06_decision::Decision::Unknown);
    assert(missing_scope.unknown_reason == Some(
        network06_decision::UnknownReason::MissingDependencyScope,
    ));
    assert(missing_scope.amount_minor.is_none());
    assert(!network06_decision::verified_savings_admitted(
        missing_scope.decision,
        missing_scope.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_scope.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));
    let resolver_missing_scope = network06_decision::resolver_missing_scope_active_witness();
    assert(resolver_missing_scope.decision == network06_decision::Decision::Unknown);
    assert(resolver_missing_scope.unknown_reason == Some(
        network06_decision::UnknownReason::MissingDependencyScope,
    ));
    assert(resolver_missing_scope.amount_minor.is_none());
    assert(resolver_missing_scope.evidence.is_none());
    assert(!network06_decision::verified_savings_admitted(
        resolver_missing_scope.decision,
        resolver_missing_scope.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        resolver_missing_scope.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));

    let active = network06_decision::active_counterexample_witness();
    assert(active.decision == network06_decision::Decision::NoMatch);
    assert(active.no_match_reason == Some(network06_decision::NoMatchReason::ActiveCounterexample));
    assert(active.amount_minor.is_none());
    assert(active.evidence.is_none());

    let hosted_active = network06_decision::hosted_zone_active_counterexample_witness();
    assert(hosted_active.decision == network06_decision::Decision::NoMatch);
    assert(hosted_active.no_match_reason == Some(
        network06_decision::NoMatchReason::ActiveCounterexample,
    ));
    assert(hosted_active.amount_minor.is_none());
    assert(!network06_decision::verified_savings_admitted(
        active.decision,
        active.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        active.subject,
        network06_decision::SubjectId(42),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));
    assert(!network06_decision::verified_savings_admitted(
        hosted_active.decision,
        hosted_active.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_active.subject,
        network06_decision::SubjectId(42),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42,
    ));

    let resolver_recovered = network06_decision::resolver_priced_witness();
    assert(resolver_recovered.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver_recovered.decision == network06_decision::Decision::Match);
    assert(resolver_recovered.amount_minor == Some(42));
    assert(resolver_recovered.provenance == Some(
        network06_decision::PriceProvenance::AwsPriceList,
    ));
    assert(network06_decision::verified_savings_admitted(
        resolver_recovered.decision,
        resolver_recovered.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        resolver_recovered.subject,
        network06_decision::SubjectId(7),
        resolver_recovered.provenance,
        42,
    ));

    let hosted_recovered = network06_decision::hosted_zone_priced_witness();
    assert(hosted_recovered.subject == Some(network06_decision::SubjectId(7)));
    assert(hosted_recovered.decision == network06_decision::Decision::Match);
    assert(hosted_recovered.amount_minor == Some(42));
    assert(hosted_recovered.provenance == Some(network06_decision::PriceProvenance::AwsPriceList));
    assert(network06_decision::verified_savings_admitted(
        hosted_recovered.decision,
        hosted_recovered.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_recovered.subject,
        network06_decision::SubjectId(7),
        hosted_recovered.provenance,
        42,
    ));
    assert(!network06_decision::verified_savings_admitted(
        network06_decision::Decision::Match,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        Some(network06_decision::SubjectId(42)),
        network06_decision::SubjectId(42),
        Some(network06_decision::PriceProvenance::CostAndUsageReport),
        999,
    ));

    let protected = network06_decision::protected_witness();
    assert(protected.decision == network06_decision::Decision::Excluded);
    assert(protected.excluded_reason == Some(network06_decision::ExcludedReason::Protection));
    assert(protected.remediation == network06_decision::Remediation::NoneBlocked);
    assert(protected.amount_minor.is_none());
}

fn verify_threshold_boundaries() {
    let quantity: i128 = network06_decision::THRESHOLD_QUANTITY_SCALED;
    let lookback: u64 = network06_decision::LOOKBACK_MS;
    assert(quantity > 0);
    assert(lookback > 0);
    let below_quantity: i128 = quantity - 1i128;
    let before_lookback: u64 = lookback - 1u64;
    assert(below_quantity < quantity);
    assert(before_lookback < lookback);
    assert(network06_decision::threshold_met(quantity, lookback, lookback, lookback, quantity));
    assert(!network06_decision::threshold_met(
        below_quantity,
        lookback,
        lookback,
        lookback,
        quantity,
    ));
    assert(!network06_decision::threshold_met(
        quantity,
        before_lookback,
        lookback,
        lookback,
        quantity,
    ));
    assert(!network06_decision::threshold_met(
        quantity,
        lookback,
        before_lookback,
        lookback,
        quantity,
    ));
}

} // verus!

#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing01.rs"]
mod wbalancing01;

use vstd::prelude::*;
use wbalancing01::*;

verus! {

pub open spec fn witness_interval() -> Interval {
    Interval { start_ms: 100, end_ms: 100 + LOOKBACK_MS, complete: true }
}

pub open spec fn witness_provenance(value: u64) -> Provenance {
    Provenance { evidence_id: value, scope_digest: value + 1, observation_digest: value + 2 }
}

pub open spec fn witness_observation<S>(id: CheckId, subject: S) -> Observation<S> {
    match id {
        CheckId::LoadBalancerNoTargets => Observation {
            id,
            subject,
            kind: Kind::Elbv2LoadBalancer,
            source: Some(AwsSource::DescribeTargetGroups),
            dependency_source: Some(AwsSource::DescribeTargetHealth),
            provenance: Some(witness_provenance(7)),
            interval: Some(witness_interval()),
            scope: EvidenceScope::Complete,
            signal: Some(Signal { unit: SignalUnit::RegisteredTargets, count: 0 }),
            protection: Protection::None,
        },
        CheckId::LoadBalancerEmptyListeners => Observation {
            id,
            subject,
            kind: Kind::Elbv2LoadBalancer,
            source: Some(AwsSource::DescribeLoadBalancers),
            dependency_source: Some(AwsSource::DescribeListeners),
            provenance: Some(witness_provenance(7)),
            interval: Some(witness_interval()),
            scope: EvidenceScope::Complete,
            signal: Some(Signal { unit: SignalUnit::Listeners, count: 0 }),
            protection: Protection::None,
        },
    }
}

pub open spec fn witness_price<S>(observation: Observation<S>) -> Price<S> {
    Price {
        id: observation.id,
        subject: observation.subject,
        interval: witness_interval(),
        unit: PriceUnit::LoadBalancerHours,
        source: PriceSource::AwsPriceList,
        provenance: observation.provenance,
        quantity_scaled: 3 * MONEY_SCALE,
        rate_minor_per_scaled_hour: 2 * MONEY_SCALE,
        amount_minor: 6 * MONEY_SCALE,
    }
}

fn witness_no_targets_only_id_evidence_and_price<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let price = witness_price(observation);
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerNoTargets,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );
    let result = classify(observation, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected) by (nonlinear_arith);
        }
}

fn witness_empty_listeners_only_id_evidence_and_price<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerEmptyListeners, subject);
    let price = witness_price(observation);
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerEmptyListeners,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );
    let result = classify(observation, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected) by (nonlinear_arith);
        }
}

fn witness_missing_price_is_explicitly_unpriced<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerNoTargets,
            subject,
            evidence: observation,
            pricing: Pricing::Unpriced(UnpricedReason::MissingPrice),
            decision: Decision::NotAssessed,
        },
    );
    let result = classify(observation, None);
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected);
        }
}

fn witness_provenance_mismatch_is_explicitly_unpriced<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let mut price = witness_price(observation);
    price.provenance = Some(witness_provenance(99));
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerNoTargets,
            subject,
            evidence: observation,
            pricing: Pricing::Unpriced(UnpricedReason::ProvenanceMismatch),
            decision: Decision::NotAssessed,
        },
    );
    let result = classify(observation, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected) by (nonlinear_arith);
        }
}

fn witness_no_targets_missing_signal_immediately_after_success_is_unknown<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let price = witness_price(observation);
    let successful = classify(observation, Some(price));
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerNoTargets,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );
    let mut missing = observation;
    missing.signal = None;
    let rejected = classify(missing, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == expected) by (nonlinear_arith);
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingSignal));
        }
}

fn witness_empty_listeners_missing_signal_immediately_after_success_is_unknown<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerEmptyListeners, subject);
    let price = witness_price(observation);
    let successful = classify(observation, Some(price));
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerEmptyListeners,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );
    let mut missing = observation;
    missing.signal = None;
    let rejected = classify(missing, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == expected) by (nonlinear_arith);
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingSignal));
        }
}

fn witness_removed_interval_immediately_after_success_is_unknown<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerEmptyListeners, subject);
    let price = witness_price(observation);
    let successful = classify(observation, Some(price));
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerEmptyListeners,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );
    let mut removed = observation;
    removed.interval = None;
    let rejected = classify(removed, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == expected) by (nonlinear_arith);
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingInterval));
        }
}

fn witness_active_counterexample_is_no_match<S: Copy + PartialEq>(subject: S) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let price = witness_price(observation);
    let mut active = observation;
    active.signal = Some(Signal { unit: SignalUnit::RegisteredTargets, count: 1 });
    let result = classify(active, Some(price));
    proof! {
            reveal(classify_spec);
            reveal(observation_fault_spec);
            reveal(eligible_spec);
            reveal(matched_spec);
            reveal(price_fault_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == Classification::NoMatch);
        }
}

} // verus!

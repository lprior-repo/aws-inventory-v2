#![feature(proc_macro_hygiene)]
use vstd::prelude::*;
#[macro_use]
#[path = "../../crates/assessment/src/read_fields.rs"]
mod read_fields;
#[path = "../../crates/assessment/src/evidence/fact/decision.rs"]
mod fact_decision;
pub mod evidence {
    pub mod fact {
        pub use crate::fact_decision::{
            ObservationKey, observation_key_fields, observation_key_from_parts,
            observation_keys_match,
        };
    }
}
use crate::evidence::fact::{ObservationKey, observation_key_from_parts};
#[path = "../../crates/assessment/src/waste/wbalancing01.rs"]
mod wbalancing01;
use wbalancing01::*;

verus! {

fn witness_interval() -> (result: Interval)
    ensures
        result.start_ms == 0,
        result.end_ms == 2592000000,
        result.complete,
{
    Interval { start_ms: 0i128, end_ms: 2592000000i128, complete: true }
}

fn witness_provenance(value: u64) -> (result: Provenance)
    ensures
        result.evidence_id == value,
        result.scope_digest == value,
        result.observation_digest == value,
{
    Provenance { evidence_id: value, scope_digest: value, observation_digest: value }
}

fn witness_observation(id: CheckId, subject: u64) -> (result: Observation<u64>)
    ensures
        result.id == id,
        result.subject == subject,
        result.kind == Kind::Elbv2LoadBalancer,
        result.source == Some(
            match id {
                CheckId::LoadBalancerNoTargets => AwsSource::DescribeTargetGroups,
                CheckId::LoadBalancerEmptyListeners => AwsSource::DescribeLoadBalancers,
            },
        ),
        result.dependency_source == Some(
            match id {
                CheckId::LoadBalancerNoTargets => AwsSource::DescribeTargetHealth,
                CheckId::LoadBalancerEmptyListeners => AwsSource::DescribeListeners,
            },
        ),
        result.provenance.is_some(),
        result.provenance->Some_0.evidence_id == 7,
        result.provenance->Some_0.scope_digest == 7,
        result.provenance->Some_0.observation_digest == 7,
        result.interval.is_some(),
        result.interval->Some_0.start_ms == 0,
        result.interval->Some_0.end_ms == 2592000000,
        result.interval->Some_0.complete,
        result.scope == EvidenceScope::Complete,
        result.signal == Some(
            match id {
                CheckId::LoadBalancerNoTargets => Signal {
                    unit: SignalUnit::RegisteredTargets,
                    count: 0,
                },
                CheckId::LoadBalancerEmptyListeners => Signal {
                    unit: SignalUnit::Listeners,
                    count: 0,
                },
            },
        ),
        result.role_evidence == RoleEvidence::Applicable,
{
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
            role_evidence: RoleEvidence::Applicable,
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
            role_evidence: RoleEvidence::Applicable,
        },
    }
}

fn witness_price(observation: Observation<u64>) -> (result: Price<u64>)
    ensures
        result.id == observation.id,
        result.subject == observation.subject,
        result.interval.start_ms == 0,
        result.interval.end_ms == 2592000000,
        result.interval.complete,
        result.unit == PriceUnit::LoadBalancerHours,
        result.source == PriceSource::AwsPriceList,
        result.provenance == observation.provenance,
        result.quantity_scaled == 30000000000i128,
        result.rate_minor_per_scaled_hour == 20000000000i128,
        result.amount_minor == 60000000000i128,
{
    Price {
        id: observation.id,
        subject: observation.subject,
        interval: witness_interval(),
        unit: PriceUnit::LoadBalancerHours,
        source: PriceSource::AwsPriceList,
        provenance: observation.provenance,
        quantity_scaled: 30000000000i128,
        rate_minor_per_scaled_hour: 20000000000i128,
        amount_minor: 60000000000i128,
    }
}

fn witness_key_observation(id: CheckId, subject: ObservationKey) -> (result: Observation<
    ObservationKey,
>)
    ensures
        result.id == id,
        result.subject == subject,
        result.kind == Kind::Elbv2LoadBalancer,
        result.source == Some(
            match id {
                CheckId::LoadBalancerNoTargets => AwsSource::DescribeTargetGroups,
                CheckId::LoadBalancerEmptyListeners => AwsSource::DescribeLoadBalancers,
            },
        ),
        result.dependency_source == Some(
            match id {
                CheckId::LoadBalancerNoTargets => AwsSource::DescribeTargetHealth,
                CheckId::LoadBalancerEmptyListeners => AwsSource::DescribeListeners,
            },
        ),
        result.provenance.is_some(),
        result.provenance->Some_0.evidence_id == 7,
        result.provenance->Some_0.scope_digest == 7,
        result.provenance->Some_0.observation_digest == 7,
        result.interval.is_some(),
        result.interval->Some_0.start_ms == 0,
        result.interval->Some_0.end_ms == 2592000000,
        result.interval->Some_0.complete,
        result.scope == EvidenceScope::Complete,
        result.signal == Some(
            match id {
                CheckId::LoadBalancerNoTargets => Signal {
                    unit: SignalUnit::RegisteredTargets,
                    count: 0,
                },
                CheckId::LoadBalancerEmptyListeners => Signal {
                    unit: SignalUnit::Listeners,
                    count: 0,
                },
            },
        ),
        result.role_evidence == RoleEvidence::Applicable,
{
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
            role_evidence: RoleEvidence::Applicable,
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
            role_evidence: RoleEvidence::Applicable,
        },
    }
}

fn witness_key_price(observation: Observation<ObservationKey>) -> (result: Price<ObservationKey>)
    ensures
        result.id == observation.id,
        result.subject == observation.subject,
        result.interval.start_ms == 0,
        result.interval.end_ms == 2592000000,
        result.interval.complete,
        result.unit == PriceUnit::LoadBalancerHours,
        result.source == PriceSource::AwsPriceList,
        result.provenance == observation.provenance,
        result.quantity_scaled == 30000000000i128,
        result.rate_minor_per_scaled_hour == 20000000000i128,
        result.amount_minor == 60000000000i128,
{
    Price {
        id: observation.id,
        subject: observation.subject,
        interval: witness_interval(),
        unit: PriceUnit::LoadBalancerHours,
        source: PriceSource::AwsPriceList,
        provenance: observation.provenance,
        quantity_scaled: 30000000000i128,
        rate_minor_per_scaled_hour: 20000000000i128,
        amount_minor: 60000000000i128,
    }
}

fn witness_observation_key_identity_for(id: CheckId) {
    let subject = observation_key_from_parts([1u8; 32], 17);
    let observation = witness_key_observation(id, subject);
    let price = witness_key_price(observation);
    let accepted = classify(observation, Some(price));
    let expected_accepted = Classification::Match(
        Assessment {
            id,
            subject,
            evidence: observation,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
        },
    );

    let changed_period = observation_key_from_parts([1u8; 32], 18);
    let period_substitution = witness_key_observation(id, changed_period);
    let period_result = classify(period_substitution, Some(price));
    let expected_period = Classification::Match(
        Assessment {
            id,
            subject: changed_period,
            evidence: period_substitution,
            pricing: Pricing::Unpriced(UnpricedReason::SubjectMismatch),
            decision: Decision::NotAssessed,
        },
    );

    let mut changed_bytes = [1u8; 32];
    changed_bytes[0] = 2;
    let changed_stable_id = observation_key_from_parts(changed_bytes, 17);
    let stable_id_substitution = witness_key_observation(id, changed_stable_id);
    let stable_id_result = classify(stable_id_substitution, Some(price));
    let expected_stable_id = Classification::Match(
        Assessment {
            id,
            subject: changed_stable_id,
            evidence: stable_id_substitution,
            pricing: Pricing::Unpriced(UnpricedReason::SubjectMismatch),
            decision: Decision::NotAssessed,
        },
    );

    proof! {
        reveal(classify_spec);
        reveal(observation_fault_spec);
        reveal(eligible_spec);
        reveal(matched_spec);
        reveal(price_fault_spec);
        reveal(checked_price_product_spec);
        reveal(decision_spec);
        reveal(policy_core_spec);
        assert(accepted == expected_accepted);
        assert(period_result == expected_period);
        assert(stable_id_result == expected_stable_id);
    }
}

fn witness_observation_key_identity_for_both_policy_ids() {
    witness_observation_key_identity_for(CheckId::LoadBalancerNoTargets);
    witness_observation_key_identity_for(CheckId::LoadBalancerEmptyListeners);
}

fn witness_amount_overflow_is_explicitly_unpriced(subject: u64) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let mut price = witness_price(observation);
    price.quantity_scaled = 18446744073709551616i128;
    price.rate_minor_per_scaled_hour = 18446744073709551616i128;
    let result = classify(observation, Some(price));
    let expected = Classification::Match(
        Assessment {
            id: CheckId::LoadBalancerNoTargets,
            subject,
            evidence: observation,
            pricing: Pricing::Unpriced(UnpricedReason::AmountOverflow),
            decision: Decision::NotAssessed,
        },
    );
    proof! {
        reveal(classify_spec);
        reveal(observation_fault_spec);
        reveal(eligible_spec);
        reveal(matched_spec);
        reveal(price_fault_spec);
        reveal(checked_price_product_spec);
        reveal(decision_spec);
        reveal(policy_core_spec);
        assert(result == classify_spec(observation, Some(price)));
        assert(result == expected);
    }
}

fn witness_no_targets_only_id_evidence_and_price(subject: u64) {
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
        reveal(checked_price_product_spec);
        reveal(decision_spec);
        reveal(policy_core_spec);
        assert(result == classify_spec(observation, Some(price)));
        assert(classify_spec(observation, Some(price)) == expected);
        assert(result == expected);
    }
}

fn witness_empty_listeners_only_id_evidence_and_price(subject: u64) {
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
        reveal(checked_price_product_spec);
        reveal(decision_spec);
        reveal(policy_core_spec);
        assert(result == classify_spec(observation, Some(price)));
        assert(classify_spec(observation, Some(price)) == expected);
        assert(result == expected);
    }
}

fn witness_missing_price_is_explicitly_unpriced(subject: u64) {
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
            reveal(checked_price_product_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected);
        }
}

fn witness_provenance_mismatch_is_explicitly_unpriced(subject: u64) {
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
            reveal(checked_price_product_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(result == expected);
        }
}

fn witness_no_targets_missing_signal_immediately_after_success_is_unknown(subject: u64) {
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
            reveal(checked_price_product_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == classify_spec(observation, Some(price)));
            assert(classify_spec(observation, Some(price)) == expected);
            assert(successful == expected);
            assert(rejected == classify_spec(missing, Some(price)));
            assert(classify_spec(missing, Some(price)) == Classification::Unknown(NotAssessedReason::MissingSignal));
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingSignal));
        }
}

fn witness_empty_listeners_missing_signal_immediately_after_success_is_unknown(subject: u64) {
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
            reveal(checked_price_product_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == classify_spec(observation, Some(price)));
            assert(classify_spec(observation, Some(price)) == expected);
            assert(successful == expected);
            assert(rejected == classify_spec(missing, Some(price)));
            assert(classify_spec(missing, Some(price)) == Classification::Unknown(NotAssessedReason::MissingSignal));
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingSignal));
        }
}

fn witness_removed_interval_immediately_after_success_is_unknown(subject: u64) {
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
            reveal(checked_price_product_spec);
            reveal(decision_spec);
            reveal(policy_core_spec);
            assert(successful == classify_spec(observation, Some(price)));
            assert(classify_spec(observation, Some(price)) == expected);
            assert(successful == expected);
            assert(rejected == classify_spec(removed, Some(price)));
            assert(classify_spec(removed, Some(price)) == Classification::Unknown(NotAssessedReason::MissingInterval));
            assert(rejected == Classification::Unknown(NotAssessedReason::MissingInterval));
        }
}

fn witness_incomplete_scope_has_no_savings(subject: u64) {
    let mut observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    observation.scope = EvidenceScope::Partial;
    let result = classify(observation, None);
    proof! {
        reveal(classify_spec);
        reveal(observation_fault_spec);
        assert(result == classify_spec(observation, None));
        assert(classify_spec(observation, None) == Classification::Unknown(NotAssessedReason::IncompleteScope));
        assert(result == Classification::Unknown(NotAssessedReason::IncompleteScope));
    }
}

fn witness_short_interval_has_no_savings(subject: u64) {
    let mut observation = witness_observation(CheckId::LoadBalancerEmptyListeners, subject);
    observation.interval = Some(Interval { start_ms: 0, end_ms: 1, complete: true });
    let result = classify(observation, None);
    proof! {
        reveal(classify_spec);
        reveal(observation_fault_spec);
        assert(result == classify_spec(observation, None));
        assert(classify_spec(observation, None) == Classification::Unknown(NotAssessedReason::InsufficientLookback));
        assert(result == Classification::Unknown(NotAssessedReason::InsufficientLookback));
    }
}

fn witness_active_counterexample_is_no_match(subject: u64) {
    let observation = witness_observation(CheckId::LoadBalancerNoTargets, subject);
    let price = witness_price(observation);
    let mut active = observation;
    active.signal = Some(Signal { unit: SignalUnit::RegisteredTargets, count: 1 });
    let result = classify(active, Some(price));
    proof! {
        reveal(classify_spec);
        reveal(observation_fault_spec);
        reveal(eligible_spec);
        assert(result == classify_spec(active, Some(price)));
        assert(result == Classification::NoMatch);
    }
}

}

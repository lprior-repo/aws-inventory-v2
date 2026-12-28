#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wnetwork04.rs"]
mod wnetwork04;

#[cfg(inventory_verus)]
use vstd::prelude::*;
use wnetwork04::*;

verus! {

spec fn expected_state(id: CheckId) -> SignalState {
    match id {
        CheckId::FirewallEndpoint => SignalState::Unattached,
        CheckId::Accelerator => SignalState::Unused,
    }
}

exec fn valid_input(policy: Policy, amount: Option<i128>) -> (result: CoreInput)
    ensures
        result.subject_present,
        result.kind == policy.kind,
        result.signal == Some(CoreSignal { kind: policy.kind, state: expected_state(policy.id) }),
        result.source == EvidenceState::Valid,
        result.provenance == EvidenceState::Valid,
        result.interval == Some(CoreInterval { start_ms: 0, end_ms: policy.lookback_ms }),
        result.scope == Some(ScopeState::Complete),
        result.protection == Some(Protection::Unprotected),
        result.quantity == QuantityState::Valid,
        result.price == PriceState::Valid,
        result.amount == amount,
{
    let state = match policy.id {
        CheckId::FirewallEndpoint => SignalState::Unattached,
        CheckId::Accelerator => SignalState::Unused,
    };
    CoreInput {
        subject_present: true,
        kind: policy.kind,
        signal: Some(CoreSignal { kind: policy.kind, state }),
        source: EvidenceState::Valid,
        provenance: EvidenceState::Valid,
        interval: Some(CoreInterval { start_ms: 0, end_ms: policy.lookback_ms }),
        scope: Some(ScopeState::Complete),
        protection: Some(Protection::Unprotected),
        quantity: QuantityState::Valid,
        price: PriceState::Valid,
        amount,
    }
}

exec fn witness_firewall_exact_threshold() -> (result: CoreDecision)
    ensures
        result == (CoreDecision::Priced { amount: 100 }),
{
    let input = valid_input(FIREWALL_POLICY, Some(100));
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == (CoreDecision::Priced { amount: 100 }));
    result
}

exec fn witness_firewall_one_below_threshold() -> (result: CoreDecision)
    ensures
        result == (CoreDecision::BelowThreshold { amount: 99 }),
{
    let input = valid_input(FIREWALL_POLICY, Some(99));
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == (CoreDecision::BelowThreshold { amount: 99 }));
    result
}

exec fn witness_firewall_credible_zero() -> (result: CoreDecision)
    ensures
        result == CoreDecision::CredibleZero,
{
    let input = valid_input(FIREWALL_POLICY, Some(0));
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::CredibleZero);
    result
}

exec fn witness_accelerator_exact_threshold() -> (result: CoreDecision)
    ensures
        result == (CoreDecision::Priced { amount: 100 }),
{
    let input = valid_input(ACCELERATOR_POLICY, Some(100));
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == (CoreDecision::Priced { amount: 100 }));
    result
}

exec fn witness_accelerator_one_below_threshold() -> (result: CoreDecision)
    ensures
        result == (CoreDecision::BelowThreshold { amount: 99 }),
{
    let input = valid_input(ACCELERATOR_POLICY, Some(99));
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == (CoreDecision::BelowThreshold { amount: 99 }));
    result
}

exec fn witness_accelerator_credible_zero() -> (result: CoreDecision)
    ensures
        result == CoreDecision::CredibleZero,
{
    let input = valid_input(ACCELERATOR_POLICY, Some(0));
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::CredibleZero);
    result
}

exec fn witness_threshold_symbolic(amount: i128, threshold: i128) -> (result: CoreDecision)
    requires
        amount >= 0,
    ensures
        result == if amount == 0 {
            CoreDecision::CredibleZero
        } else if amount >= threshold {
            (CoreDecision::Priced { amount })
        } else {
            (CoreDecision::BelowThreshold { amount })
        },
{
    let policy = Policy {
        id: CheckId::FirewallEndpoint,
        kind: NetworkKind::FirewallEndpoint,
        threshold_minor: threshold,
        lookback_ms: FIREWALL_POLICY.lookback_ms,
    };
    let input = valid_input(policy, Some(amount));
    let result = evaluate_core(policy, input);
    assert(evaluate_spec(policy, input) == if amount == 0 {
        CoreDecision::CredibleZero
    } else if amount >= threshold {
        (CoreDecision::Priced { amount })
    } else {
        (CoreDecision::BelowThreshold { amount })
    });
    result
}

exec fn witness_negative_amount_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
{
    let input = valid_input(FIREWALL_POLICY, Some(-1));
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice));
    result
}

exec fn witness_missing_amount_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
{
    let input = valid_input(ACCELERATOR_POLICY, None);
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice));
    result
}

exec fn witness_missing_price() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::MissingPrice),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.price = PriceState::Missing;
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::MissingPrice));
    result
}

exec fn witness_invalid_price() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.price = PriceState::Invalid;
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice));
    result
}

exec fn witness_missing_signal() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::MissingSignal),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.signal = None;
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::MissingSignal));
    result
}

exec fn witness_attached_firewall_counterexample() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.signal = Some(CoreSignal { kind: NetworkKind::FirewallEndpoint, state: SignalState::Attached });
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample));
    result
}

exec fn witness_active_accelerator_counterexample() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.signal = Some(CoreSignal { kind: NetworkKind::Accelerator, state: SignalState::Active });
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample));
    result
}

exec fn witness_unknown_signal() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.signal = Some(CoreSignal { kind: NetworkKind::FirewallEndpoint, state: SignalState::Unknown });
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal));
    result
}

exec fn witness_ineligible_kind() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NoMatch(NoMatchReason::IneligibleKind),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.kind = NetworkKind::Accelerator;
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NoMatch(NoMatchReason::IneligibleKind));
    result
}

exec fn witness_missing_subject() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::MissingSubject),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.subject_present = false;
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::MissingSubject));
    result
}

exec fn witness_missing_source() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::MissingSource),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.source = EvidenceState::Missing;
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::MissingSource));
    result
}

exec fn witness_invalid_provenance() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.provenance = EvidenceState::Invalid;
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance));
    result
}

exec fn witness_zero_interval_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.interval = Some(CoreInterval { start_ms: 0, end_ms: 0 });
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval));
    result
}

exec fn witness_partial_scope_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.scope = Some(ScopeState::Partial);
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
    result
}

exec fn witness_unknown_protection_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::UnknownProtection),
{
    let mut input = valid_input(ACCELERATOR_POLICY, Some(100));
    input.protection = Some(Protection::Unknown);
    let result = evaluate_core(ACCELERATOR_POLICY, input);
    assert(evaluate_spec(ACCELERATOR_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::UnknownProtection));
    result
}

exec fn witness_invalid_unit_not_assessed() -> (result: CoreDecision)
    ensures
        result == CoreDecision::NotAssessed(NotAssessedReason::InvalidUnit),
{
    let mut input = valid_input(FIREWALL_POLICY, Some(100));
    input.quantity = QuantityState::InvalidUnit;
    let result = evaluate_core(FIREWALL_POLICY, input);
    assert(evaluate_spec(FIREWALL_POLICY, input) == CoreDecision::NotAssessed(NotAssessedReason::InvalidUnit));
    result
}

exec fn witness_savings_projection_only_for_priced()
{
    let priced = savings_amount((CoreDecision::Priced { amount: 100 }));
    let below = savings_amount((CoreDecision::BelowThreshold { amount: 99 }));
    assert(priced == Some(100));
    assert(below == None::<i128>);
}

exec fn main() {
}

}

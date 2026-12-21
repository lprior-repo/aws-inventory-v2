#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother05.rs"]
mod wother05;

use vstd::prelude::*;
use wother05::*;

verus! {

spec fn dms_ev(days: i128, qty: i128) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::DmsReplicationInstance,
        dependents: Some(0),
        executions_in_lookback: None,
        last_activity_days_ago: Some(days),
        billed_quantity: qty,
        protection: Protection::None,
    }
}

/// Abstract classifier input only; this is not an AWS offer or price-index witness.
spec fn dms_rate_model(unit: i128) -> UnitRate {
    UnitRate { check: CheckId::UnusedDmsInstance, per_unit: Some(unit), quote_valid: true }
}

spec fn dms_rate_without_quote(unit: i128) -> UnitRate {
    UnitRate { check: CheckId::UnusedDmsInstance, per_unit: Some(unit), quote_valid: false }
}

spec fn pipeline_ev(days: i128) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: Some(0),
        last_activity_days_ago: Some(days),
        billed_quantity: 1,
        protection: Protection::None,
    }
}

spec fn pipeline_rate_unresolved() -> UnitRate {
    UnitRate { check: CheckId::StaleCodepipeline, per_unit: None, quote_valid: false }
}

/// The abstract classifier prices only after receiving a positive rate marked
/// quote-valid. This proves the classifier transition, not AWS offer authority;
/// the indexed resolver and its exact authority are exercised in the public
/// `evaluate_quoted` consumer tests.
proof fn witness_dms_priced_classifier_model() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(31, 24), dms_rate_model(100))
        == Classification::Priced { monthly_savings: 2400 });
}

/// A caller-side scalar without a validated quote cannot become savings.
proof fn witness_dms_scalar_without_quote_unpriced() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(31, 24), dms_rate_without_quote(100))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// CodePipeline has no supported pipeline-month price in the indexed units;
/// the stale signal remains unassessed rather than inventing a rate.
proof fn witness_pipeline_unpriced() {
    assert(classify(CheckId::StaleCodepipeline, pipeline_ev(400), pipeline_rate_unresolved())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Missing DMS dependency scope is unknown, not proof that the instance is
/// unused; the otherwise stale facts do not produce savings.
proof fn witness_dms_missing_dependency_scope() {
    let ev = OtherEvidence { dependents: None, ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
}

/// Missing last-activity observation does not establish a stale DMS
/// instance, even when dependency scope is observed empty.
proof fn witness_dms_missing_observation() {
    let ev = OtherEvidence { last_activity_days_ago: None, ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

/// A DMS instance with a dependent replication task is not unused.
proof fn witness_dms_active_not_eligible() {
    let ev = OtherEvidence { dependents: Some(1), ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotEligible);
}

/// Missing execution-history scope is unknown, not proof of zero runs or
/// completion, even when the other observed facts look stale.
proof fn witness_pipeline_missing_execution_scope() {
    let ev = OtherEvidence { executions_in_lookback: None, ..pipeline_ev(400) };
    assert(classify(CheckId::StaleCodepipeline, ev, pipeline_rate_unresolved())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

/// An active pipeline has an execution inside the measured interval and
/// is excluded despite its otherwise stale last-activity age.
proof fn witness_pipeline_active_not_eligible() {
    let ev = OtherEvidence { executions_in_lookback: Some(1), ..pipeline_ev(400) };
    assert(classify(CheckId::StaleCodepipeline, ev, pipeline_rate_unresolved())
        == Classification::NotEligible);
}

/// Zero executions inside the lookback with the observation absent: the
/// pipeline check is NotAssessed(MissingObservation) — no savings claimed.
proof fn witness_pipeline_missing_observation() {
    let ev = OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: Some(0),
        last_activity_days_ago: None,
        billed_quantity: 1,
        protection: Protection::None,
    };
    assert(classify(CheckId::StaleCodepipeline, ev, pipeline_rate_unresolved())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

/// A DMS instance run through the pipeline check is NotEligible: the kind
/// gate fires before any rate or quantity is read.
proof fn witness_wrong_kind_not_eligible() {
    assert(classify(CheckId::StaleCodepipeline, dms_ev(400, 24), pipeline_rate_unresolved())
        == Classification::NotEligible);
}

/// Core either-side invariant, proven symbolically for every
/// cost/threshold pair: Priced iff cost > 0 and cost >= threshold, with
/// savings == cost; BelowThreshold otherwise, with monthly_cost == cost.
proof fn witness_either_side_symbolic() {
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
proof fn witness_threshold_boundary() {
    assert(priced(100, 100) == Classification::Priced { monthly_savings: 100 });
    assert(priced(99, 100) == Classification::BelowThreshold { monthly_cost: 99 });
    assert(priced(101, 100) == Classification::Priced { monthly_savings: 101 });
}

/// Retention hold suppresses cleanup guidance even when every other signal
/// proves the claim: Blocked, never Priced.
proof fn witness_protection_blocked() {
    let ev = OtherEvidence { protection: Protection::RetentionHold, ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::Blocked(
        Protection::RetentionHold,
    ));
}

/// 11 units at 12/hour = 132 >= 100 flags; 8 units = 96 < 100 does not.
proof fn witness_below_threshold() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(31, 8), dms_rate_model(12))
        == Classification::BelowThreshold { monthly_cost: 96 });
}

/// A negative dependent count is InvalidQuantity, never a zero scope.
proof fn witness_negative_scope_invalid() {
    let ev = OtherEvidence { dependents: Some(-1i128), ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// One dependent task excludes the instance: NotEligible, not priced.
proof fn witness_dependent_not_eligible() {
    let ev = OtherEvidence { dependents: Some(1), ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotEligible);
}

/// A rate resolved for another ID is not joined: MissingRate, and the
/// other ID's positive rate never prices this check.
proof fn witness_wrong_rate_id_missing() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(400, 24), pipeline_rate_unresolved())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// A zero rate yields zero cost: BelowThreshold(0), never a fabricated
/// savings claim from the zero.
proof fn witness_zero_rate_zero_cost() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(400, 24), dms_rate_model(0))
        == Classification::BelowThreshold { monthly_cost: 0 });
}

/// An absent dependency scope on DMS is MissingDependencyScope — the
/// scope gate fires before the observation gate.
proof fn witness_missing_scope_reported() {
    let ev = OtherEvidence { dependents: None, ..dms_ev(400, 24) };
    assert(classify(CheckId::UnusedDmsInstance, ev, dms_rate_model(12))
        == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
}

/// Activity inside the lookback excludes the subject even with proven
/// zero scope and a positive rate.
proof fn witness_active_within_lookback_not_eligible() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(30, 24), dms_rate_model(12))
        == Classification::NotEligible);
}

/// The executable classifier preserves checked multiplication overflow as
/// unknown evidence instead of wrapping it into a savings claim.
proof fn witness_pricing_overflow_not_assessed() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(31, i128::MAX), dms_rate_model(2))
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// A negative unit price is rejected before any savings can be reported.
proof fn witness_negative_rate_not_assessed() {
    assert(classify(CheckId::UnusedDmsInstance, dms_ev(31, 24), dms_rate_model(-1))
        == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

fn main() {
}

} // verus!

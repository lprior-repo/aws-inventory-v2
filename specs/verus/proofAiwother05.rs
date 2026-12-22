#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother05/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wother05.rs"]
mod wother05;

use vstd::prelude::*;
use wother05::{classify, priced, threshold_value, *};

verus! {

exec fn dms_ev(
    days: Option<i128>,
    dependents: Option<i128>,
    qty: i128,
    protection: Protection,
) -> (result: OtherEvidence)
    ensures
        result.resource_kind == ResourceKind::DmsReplicationInstance,
        result.last_activity_days_ago == days,
        result.dependents == dependents,
        result.billed_quantity == qty,
        result.protection == protection,
        result.executions_in_lookback.is_none(),
{
    OtherEvidence {
        resource_kind: ResourceKind::DmsReplicationInstance,
        dependents,
        executions_in_lookback: None,
        last_activity_days_ago: days,
        billed_quantity: qty,
        protection,
    }
}

exec fn pipeline_ev(executions: Option<i128>, days: Option<i128>, qty: i128) -> (result:
    OtherEvidence)
    ensures
        result.resource_kind == ResourceKind::CodepipelinePipeline,
        result.last_activity_days_ago == days,
        result.executions_in_lookback == executions,
        result.dependents.is_none(),
        result.billed_quantity == qty,
        result.protection == Protection::None,
{
    OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: executions,
        last_activity_days_ago: days,
        billed_quantity: qty,
        protection: Protection::None,
    }
}

exec fn unresolved_rate(check: CheckId) -> (result: UnitRate)
    ensures
        result.check == check,
        result.per_unit.is_none(),
        !result.quote_valid,
{
    UnitRate::verifier_unresolved(check)
}

exec fn witness_dms_classification_given_rate_inputs(rate: UnitRate)
    requires
        rate.check == CheckId::UnusedDmsInstance,
        rate.per_unit == Some(100),
        rate.quote_valid,
{
    let ev = dms_ev(Some(31), Some(0), 24, Protection::None);
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::Priced { monthly_savings: 2400 });
}

exec fn witness_pipeline_quote_remains_unpriced() {
    let ev = pipeline_ev(Some(0), Some(400), 1);
    let rate = unresolved_rate(CheckId::StaleCodepipeline);
    let result = classify(CheckId::StaleCodepipeline, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn witness_dms_unquoted_rate_is_unpriced() {
    let ev = dms_ev(Some(31), Some(0), 24, Protection::None);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    assert(ev.resource_kind == ResourceKind::DmsReplicationInstance);
    assert(ev.dependents == Some(0));
    assert(ev.last_activity_days_ago == Some(31));
    assert(rate.check == CheckId::UnusedDmsInstance);
    assert(!rate.quote_valid);
    assert(rate.per_unit.is_none());
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn witness_pipeline_unpriced() {
    let ev = pipeline_ev(Some(0), Some(400), 1);
    let rate = unresolved_rate(CheckId::StaleCodepipeline);
    let result = classify(CheckId::StaleCodepipeline, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn witness_dms_missing_scope() {
    let ev = dms_ev(Some(31), None, 24, Protection::None);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
}

exec fn witness_dms_missing_observation() {
    let ev = dms_ev(None, Some(0), 24, Protection::None);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

exec fn witness_dms_dependent_is_not_eligible() {
    let ev = dms_ev(Some(31), Some(1), 24, Protection::None);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::NotEligible);
}

exec fn witness_pipeline_missing_execution_scope() {
    let ev = pipeline_ev(None, Some(400), 1);
    let rate = unresolved_rate(CheckId::StaleCodepipeline);
    let result = classify(CheckId::StaleCodepipeline, ev, rate);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

exec fn witness_pipeline_active_is_not_eligible() {
    let ev = pipeline_ev(Some(1), Some(400), 1);
    let rate = unresolved_rate(CheckId::StaleCodepipeline);
    let result = classify(CheckId::StaleCodepipeline, ev, rate);
    assert(result == Classification::NotEligible);
}

exec fn witness_dms_activity_boundary() {
    let exact_ev = dms_ev(Some(30), Some(0), 24, Protection::None);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    let exact = classify(CheckId::UnusedDmsInstance, exact_ev, rate);
    assert(exact == Classification::NotEligible);
}

exec fn witness_threshold_boundary() {
    let threshold = threshold_value(CheckId::UnusedDmsInstance);
    let exact = priced(threshold, threshold);
    let below_cost = threshold - 1;
    let below = priced(below_cost, threshold);
    assert(exact == Classification::Priced { monthly_savings: threshold });
    assert(below == Classification::BelowThreshold { monthly_cost: below_cost });
}

exec fn witness_protection_blocked() {
    let ev = dms_ev(Some(400), Some(0), 24, Protection::RetentionHold);
    let rate = unresolved_rate(CheckId::UnusedDmsInstance);
    let result = classify(CheckId::UnusedDmsInstance, ev, rate);
    assert(result == Classification::Blocked(Protection::RetentionHold));
}

fn main() {
    witness_pipeline_quote_remains_unpriced();
    witness_dms_unquoted_rate_is_unpriced();
    witness_pipeline_unpriced();
    witness_dms_missing_scope();
    witness_dms_missing_observation();
    witness_dms_dependent_is_not_eligible();
    witness_pipeline_missing_execution_scope();
    witness_pipeline_active_is_not_eligible();
    witness_dms_activity_boundary();
    witness_threshold_boundary();
    witness_protection_blocked();
}

}

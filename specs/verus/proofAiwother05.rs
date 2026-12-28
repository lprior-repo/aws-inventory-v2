#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wother05.rs"]
mod wother05;

use vstd::prelude::*;
use wother05::usd_micros_from_scaled_spec;
use wother05::*;

verus! {
    proof fn witness_usd_micros_quote_conversion() {
        assert(usd_micros_from_scaled_spec(1_000_000) == Some(100i128));
        assert(usd_micros_from_scaled_spec(1_000_001) == None);
        assert(usd_micros_from_scaled_spec(-1_000_000i128) == None);
    }
}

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

spec fn dms_rate_model(unit: i128) -> UnitRate {
    UnitRate { check: CheckId::UnusedDmsInstance, per_unit: Some(unit), quote_valid: true }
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

spec fn pipeline_rate_unavailable() -> UnitRate {
    UnitRate { check: CheckId::StaleCodepipeline, per_unit: None, quote_valid: false }
}

proof fn witness_dms_priced_classifier_model() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24), dms_rate_model(100))
        == Classification::Priced { monthly_savings: 2_400 });
}

proof fn witness_dms_scalar_without_quote_unpriced_spec() {
    let rate = UnitRate {
        check: CheckId::UnusedDmsInstance,
        per_unit: Some(100),
        quote_valid: false,
    };
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24), rate)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}
spec fn dms_quote_gate(
    sku_matches: bool,
    dimension_matches: bool,
    service_matches: bool,
    region_matches: bool,
    currency_matches: bool,
    unit_matches: bool,
    term_matches: bool,
    tier_matches: bool,
    dates_match: bool,
    source_snapshot_matches: bool,
) -> bool {
    sku_matches && dimension_matches && service_matches && region_matches
        && currency_matches && unit_matches && term_matches && tier_matches && dates_match
        && source_snapshot_matches
}

spec fn dms_rate_from_quote(
    unit: i128,
    sku_matches: bool,
    dimension_matches: bool,
    service_matches: bool,
    region_matches: bool,
    currency_matches: bool,
    unit_matches: bool,
    term_matches: bool,
    tier_matches: bool,
    dates_match: bool,
    source_snapshot_matches: bool,
) -> UnitRate {
    UnitRate {
        check: CheckId::UnusedDmsInstance,
        per_unit: Some(unit),
        quote_valid: dms_quote_gate(
            sku_matches, dimension_matches, service_matches, region_matches,
            currency_matches, unit_matches, term_matches, tier_matches, dates_match,
            source_snapshot_matches,
        ),
    }
}

proof fn witness_quote_gate_rejects_any_identity_mismatch() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, false, true, true, true, true, true, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, false, true, true, true, true, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, false, true, true, true, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, false, true, true, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, false, true, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, false, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, false, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, true, false, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

proof fn witness_quote_gate_recovery_restores_only_exact_quote() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, false, true, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, false, true, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, false, true, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, true, true, true))
        == Classification::Priced { monthly_savings: 2_400 });
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, true, false, true))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24),
        dms_rate_from_quote(100, true, true, true, true, true, true, true, true, true, false))
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

proof fn witness_pipeline_without_quote_unpriced_spec() {
    assert(classify_spec(CheckId::StaleCodepipeline, pipeline_ev(400),
        pipeline_rate_unavailable())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

proof fn witness_dms_missing_dependency_scope() {
    let ev = OtherEvidence { dependents: None, ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
}

proof fn witness_dms_missing_observation() {
    let ev = OtherEvidence { last_activity_days_ago: None, ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
}

proof fn witness_dms_active_not_eligible() {
    let ev = OtherEvidence { dependents: Some(1), ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotEligible);
}

proof fn witness_pipeline_missing_execution_scope() {
    let ev = OtherEvidence { executions_in_lookback: None, ..pipeline_ev(400) };
    assert(classify_spec(CheckId::StaleCodepipeline, ev, pipeline_rate_unavailable())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

proof fn witness_pipeline_active_not_eligible() {
    let ev = OtherEvidence { executions_in_lookback: Some(1), ..pipeline_ev(400) };
    assert(classify_spec(CheckId::StaleCodepipeline, ev, pipeline_rate_unavailable())
        == Classification::NotEligible);
}

proof fn witness_pipeline_missing_observation() {
    let ev = OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: Some(0),
        last_activity_days_ago: None,
        billed_quantity: 1,
        protection: Protection::None,
    };
    assert(classify_spec(CheckId::StaleCodepipeline, ev, pipeline_rate_unavailable())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

proof fn witness_wrong_kind_not_eligible() {
    assert(classify_spec(CheckId::StaleCodepipeline, dms_ev(400, 24), pipeline_rate_unavailable())
        == Classification::NotEligible);
}

proof fn witness_either_side_symbolic() {
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

proof fn witness_threshold_boundary() {
    assert(priced_spec(100, 100) == Classification::Priced { monthly_savings: 100 });
    assert(priced_spec(99, 100) == Classification::BelowThreshold { monthly_cost: 99 });
    assert(priced_spec(101, 100) == Classification::Priced { monthly_savings: 101 });
}

proof fn witness_protection_blocked() {
    let ev = OtherEvidence { protection: Protection::RetentionHold, ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::Blocked(
        Protection::RetentionHold,
    ));
}

proof fn witness_below_threshold() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 8), dms_rate_model(12))
        == Classification::BelowThreshold { monthly_cost: 96 });
}

proof fn witness_negative_scope_invalid() {
    let ev = OtherEvidence { dependents: Some(-1i128), ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}

proof fn witness_dependent_not_eligible() {
    let ev = OtherEvidence { dependents: Some(1), ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotEligible);
}

proof fn witness_wrong_rate_id_missing() {
    assert(classify_spec(
        CheckId::UnusedDmsInstance,
        dms_ev(400, 24),
        UnitRate { check: CheckId::StaleCodepipeline, per_unit: Some(150), quote_valid: true },
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

proof fn witness_zero_rate_zero_cost() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(400, 24), dms_rate_model(0))
        == Classification::BelowThreshold { monthly_cost: 0 });
}

proof fn witness_missing_scope_reported() {
    let ev = OtherEvidence { dependents: None, ..dms_ev(400, 24) };
    assert(classify_spec(CheckId::UnusedDmsInstance, ev, dms_rate_model(12)) == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
}

proof fn witness_active_within_lookback_not_eligible() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(30, 24), dms_rate_model(12))
        == Classification::NotEligible);
}

proof fn witness_pricing_overflow_not_assessed() {
    assert(classify_spec(
        CheckId::UnusedDmsInstance,
        dms_ev(31, i128::MAX),
        dms_rate_model(2),
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

proof fn witness_negative_rate_not_assessed() {
    assert(classify_spec(CheckId::UnusedDmsInstance, dms_ev(31, 24), dms_rate_model(-1i128))
        == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

fn main() {
}
}

//! Verus witnesses for the real ws307 production boundary.
//!
//! This file imports `crates/assessment/src/waste/ws307.rs` directly. It does
//! not restate the decision in a shadow type or shadow spec: every witness
//! calls the production `assess`, `classify`, or `consume` function and uses
//! the contracts attached to those functions.
#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/ws307.rs"]
mod ws307;

#[cfg(inventory_verus)]
verus! {

use ws307::{
    assess_with_rate,
    classify,
    consume,
    AssessmentInput,
    CheckId,
    Classification,
    CollectedResult,
    Consumed,
    DependencyScope,
    HygieneEvidence,
    NotAssessedReason,
    NotEligibleReason,
    ResourceKind,
};

fn deployed_input(check: CheckId, subject_key: [u8; 16]) -> (result: AssessmentInput)
    ensures
        result == (AssessmentInput {
            subject_key: subject_key,
            kind: ResourceKind::S3Bucket,
            dependency_scope: Some(ws307::required_scope(check)),
            evidence: HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            },
        }),
{
    reveal(ws307::required_scope);
    AssessmentInput {
        subject_key: subject_key,
        kind: ResourceKind::S3Bucket,
        dependency_scope: Some(
            match check {
                CheckId::InventoryDestination => DependencyScope::InventoryDestination,
                CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
            },
        ),
        evidence: HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        },
    }
}

fn verify_public_assess_no_rate_consumes_both_ids() -> (result: (Consumed, Consumed))
    ensures
        match result.0 {
            Consumed::Deduplicated { result, duplicates } => {
                &&& duplicates == 0
                &&& result.subject_key() == [40u8;16]
                &&& result.check() == CheckId::InventoryDestination
                &&& result.evidence() == deployed_input(
                    CheckId::InventoryDestination,
                    [40u8;16],
                ).evidence
                &&& result.rate_per_gib_month() == None
                &&& result.classification() == Classification::NotAssessed(
                    NotAssessedReason::MissingRate,
                )
            },
            _ => false,
        },
        match result.1 {
            Consumed::Deduplicated { result, duplicates } => {
                &&& duplicates == 0
                &&& result.subject_key() == [40u8;16]
                &&& result.check() == CheckId::AnalyticsExport
                &&& result.evidence() == deployed_input(
                    CheckId::AnalyticsExport,
                    [40u8;16],
                ).evidence
                &&& result.rate_per_gib_month() == None
                &&& result.classification() == Classification::NotAssessed(
                    NotAssessedReason::MissingRate,
                )
            },
            _ => false,
        },
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::required_scope);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::consume_spec);
    reveal(ws307::scan_prefix);
    let inventory = ws307::assess(
        CheckId::InventoryDestination,
        deployed_input(CheckId::InventoryDestination, [40u8;16]),
    );
    let analytics = ws307::assess(
        CheckId::AnalyticsExport,
        deployed_input(CheckId::AnalyticsExport, [40u8;16]),
    );
    (
        consume(&[inventory], [40u8;16], CheckId::InventoryDestination),
        consume(&[analytics], [40u8;16], CheckId::AnalyticsExport),
    )
}

fn verify_inventory_deployed_witness() -> (result: CollectedResult)
    ensures
        result.subject_key() == [21u8;16],
        result.check() == CheckId::InventoryDestination,
        result.evidence() == (HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        }),
        result.rate_per_gib_month() == Some(2),
        result.classification() == (Classification::Priced { monthly_savings: 60 }),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    assess_with_rate(
        CheckId::InventoryDestination,
        deployed_input(CheckId::InventoryDestination, [21u8;16]),
        Some(2),
    )
}

fn verify_analytics_deployed_witness() -> (result: CollectedResult)
    ensures
        result.subject_key() == [22u8;16],
        result.check() == CheckId::AnalyticsExport,
        result.evidence() == (HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        }),
        result.rate_per_gib_month() == Some(2),
        result.classification() == (Classification::Priced { monthly_savings: 60 }),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    assess_with_rate(
        CheckId::AnalyticsExport,
        deployed_input(CheckId::AnalyticsExport, [22u8;16]),
        Some(2),
    )
}

fn verify_public_classify_witnesses() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::Priced { monthly_savings: 60 }),
        result.1 == (Classification::Priced { monthly_savings: 60 }),
{
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    let evidence = deployed_input(CheckId::InventoryDestination, [23u8;16]).evidence;
    (
        classify(CheckId::InventoryDestination, evidence, Some(2), 10),
        classify(CheckId::AnalyticsExport, evidence, Some(2), 10),
    )
}

fn verify_consumer_preserves_inventory_witness() -> (result: Consumed)
    ensures
        match result {
            Consumed::Deduplicated { result, duplicates } => {
                &&& duplicates == 1
                &&& result.subject_key() == [24u8;16]
                &&& result.check() == CheckId::InventoryDestination
                &&& result.classification() == (Classification::Priced { monthly_savings: 60 })
            },
            _ => false,
        },
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    reveal(ws307::consume_spec);
    reveal(ws307::scan_prefix);
    let inventory = assess_with_rate(
        CheckId::InventoryDestination,
        deployed_input(CheckId::InventoryDestination, [24u8;16]),
        Some(2),
    );
    let analytics = assess_with_rate(
        CheckId::AnalyticsExport,
        deployed_input(CheckId::AnalyticsExport, [24u8;16]),
        Some(2),
    );
    consume(&[inventory, inventory, analytics], [24u8;16], CheckId::InventoryDestination)
}

fn verify_consumer_preserves_analytics_witness() -> (result: Consumed)
    ensures
        match result {
            Consumed::Deduplicated { result, duplicates } => {
                &&& duplicates == 1
                &&& result.subject_key() == [25u8;16]
                &&& result.check() == CheckId::AnalyticsExport
                &&& result.classification() == (Classification::Priced { monthly_savings: 60 })
            },
            _ => false,
        },
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    reveal(ws307::consume_spec);
    reveal(ws307::scan_prefix);
    let inventory = assess_with_rate(
        CheckId::InventoryDestination,
        deployed_input(CheckId::InventoryDestination, [25u8;16]),
        Some(2),
    );
    let analytics = assess_with_rate(
        CheckId::AnalyticsExport,
        deployed_input(CheckId::AnalyticsExport, [25u8;16]),
        Some(2),
    );
    consume(&[inventory, analytics, analytics], [25u8;16], CheckId::AnalyticsExport)
}

fn verify_missing_required_field() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::MissingObservation)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        evidence: HygieneEvidence {
            successful_deliveries: None,
            ..deployed_input(CheckId::InventoryDestination, [26u8;16]).evidence
        },
        ..deployed_input(CheckId::InventoryDestination, [26u8;16])
    };
    assess_with_rate(CheckId::InventoryDestination, input, Some(2)).classification()
}

fn verify_missing_observation_window() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        evidence: HygieneEvidence {
            lookback_days: 0,
            ..deployed_input(CheckId::AnalyticsExport, [27u8;16]).evidence
        },
        ..deployed_input(CheckId::AnalyticsExport, [27u8;16])
    };
    assess_with_rate(CheckId::AnalyticsExport, input, Some(2)).classification()
}

fn verify_missing_dependency_scope() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        dependency_scope: None,
        ..deployed_input(CheckId::InventoryDestination, [28u8;16])
    };
    assess_with_rate(CheckId::InventoryDestination, input, Some(2)).classification()
}

fn verify_cross_id_scope_is_rejected() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        dependency_scope: Some(DependencyScope::AnalyticsExport),
        ..deployed_input(CheckId::InventoryDestination, [29u8;16])
    };
    assess_with_rate(CheckId::InventoryDestination, input, Some(2)).classification()
}

fn verify_missing_rate_is_explicitly_unpriced() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::MissingRate)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    assess_with_rate(
        CheckId::AnalyticsExport,
        deployed_input(CheckId::AnalyticsExport, [30u8;16]),
        None,
    ).classification()
}

fn verify_active_counterexample_does_not_match() -> (result: Classification)
    ensures
        result == (Classification::NotEligible(NotEligibleReason::Active)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        evidence: HygieneEvidence {
            export_reads: Some(1),
            ..deployed_input(CheckId::AnalyticsExport, [31u8;16]).evidence
        },
        ..deployed_input(CheckId::AnalyticsExport, [31u8;16])
    };
    assess_with_rate(CheckId::AnalyticsExport, input, Some(2)).classification()
}

fn verify_protection_blocks_cleanup_guidance() -> (result: Classification)
    ensures
        result == (Classification::NotEligible(NotEligibleReason::Protected)),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let input = AssessmentInput {
        evidence: HygieneEvidence {
            retention_lock: true,
            ..deployed_input(CheckId::InventoryDestination, [32u8;16]).evidence
        },
        ..deployed_input(CheckId::InventoryDestination, [32u8;16])
    };
    assess_with_rate(CheckId::InventoryDestination, input, Some(2)).classification()
}

fn verify_rejection_immediately_after_success_publishes_no_result() -> (result: Consumed)
    ensures
        result == (Consumed::Conflict { count: 2 }),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    reveal(ws307::consume_spec);
    reveal(ws307::scan_prefix);
    let valid = assess_with_rate(
        CheckId::InventoryDestination,
        deployed_input(CheckId::InventoryDestination, [33u8;16]),
        Some(2),
    );
    let rejected = assess_with_rate(
        CheckId::InventoryDestination,
        AssessmentInput {
            dependency_scope: None,
            ..deployed_input(CheckId::InventoryDestination, [33u8;16])
        },
        Some(2),
    );
    consume(&[valid, rejected], [33u8;16], CheckId::InventoryDestination)
}

fn verify_threshold_either_side() -> (result: (Classification, Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { monthly_savings: 9 }),
        result.1 == (Classification::Priced { monthly_savings: 10 }),
        result.2 == (Classification::Priced { monthly_savings: 11 }),
{
    reveal(ws307::assess_classification_spec);
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    reveal(ws307::threshold_spec);
    reveal(ws307::lookback_spec);
    reveal(ws307::required_scope);
    let base = deployed_input(CheckId::InventoryDestination, [34u8;16]);
    let below = AssessmentInput {
        evidence: HygieneEvidence { retained_gib: 9, ..base.evidence },
        ..base
    };
    let exact = AssessmentInput {
        evidence: HygieneEvidence { retained_gib: 10, ..base.evidence },
        ..base
    };
    let above = AssessmentInput {
        evidence: HygieneEvidence { retained_gib: 11, ..base.evidence },
        ..base
    };
    (
        assess_with_rate(CheckId::InventoryDestination, below, Some(1)).classification(),
        assess_with_rate(CheckId::InventoryDestination, exact, Some(1)).classification(),
        assess_with_rate(CheckId::InventoryDestination, above, Some(1)).classification(),
    )
}

fn verify_arithmetic_overflow_is_not_assessed() -> (result: Classification)
    ensures
        result == (Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)),
{
    reveal(ws307::classify_spec);
    reveal(ws307::product_spec);
    reveal(ws307::threshold_met_spec);
    let evidence = HygieneEvidence {
        successful_deliveries: Some(0),
        export_reads: Some(0),
        retained_gib: i128::MAX,
        lookback_days: 14,
        retention_lock: false,
    };
    classify(CheckId::InventoryDestination, evidence, Some(2), 10)
}

fn main() {
    verify_public_assess_no_rate_consumes_both_ids();
    let inventory = verify_inventory_deployed_witness();
    assert(inventory.classification() == (Classification::Priced { monthly_savings: 60 }));
    let analytics = verify_analytics_deployed_witness();
    assert(analytics.classification() == (Classification::Priced { monthly_savings: 60 }));
    verify_public_classify_witnesses();
    verify_consumer_preserves_inventory_witness();
    verify_consumer_preserves_analytics_witness();
    verify_missing_required_field();
    verify_missing_observation_window();
    verify_missing_dependency_scope();
    verify_cross_id_scope_is_rejected();
    verify_missing_rate_is_explicitly_unpriced();
    verify_active_counterexample_does_not_match();
    verify_protection_blocks_cleanup_guidance();
    verify_rejection_immediately_after_success_publishes_no_result();
    verify_threshold_either_side();
    verify_arithmetic_overflow_is_not_assessed();
}

} // verus!

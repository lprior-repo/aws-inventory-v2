#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{AmountBasis, CoverageClass, ReasonCode, ResourceScope};
use inventory_assessment::waste::wcloudwatch01::{
    BILLING_SOURCE, CHECK_TABLE, CheckId, DAILY_METRIC_SOURCE, DailyIncomingObservation,
    Disposition, EconomicEffect, FindingClass, FindingReason, LOG_GROUP_SOURCE, LOG_STREAM_SOURCE,
    LogGroupEvidence, MAX_EVIDENCE_ROWS, NoEconomicClaimReason, NoFindingReason, NotAssessedReason,
    Observed, PredicateObserved, PriceQuote, QuotePartition, QuoteService, QuoteSource, QuoteUnit,
    Retention, STALE_LOOKBACK_DAYS, evaluate_pack,
};

fn evidence() -> LogGroupEvidence {
    LogGroupEvidence {
        account: "synthetic-account".to_owned(),
        resource_id: "log-group:app".to_owned(),
        region: "us-east-1".to_owned(),
        evidence_reference: inventory_assessment::evidence::fact::EvidenceReference::from_bytes(
            [1; 32],
        ),
        observed_at_ms: 1_797_724_800_000,
        billing_period: 202_612,
        log_group_source: LOG_GROUP_SOURCE,
        log_stream_source: LOG_STREAM_SOURCE,
        daily_metric_source: DAILY_METRIC_SOURCE,
        observation_window_end_day_utc: Observed::Known(20_089),
        billed_quantity_source: Observed::Known(BILLING_SOURCE),
        retention: Observed::Known(Retention::NeverExpire),
        stored_bytes: Observed::Known(1_048_576),
        billed_bytes: Observed::Known(1_048_576),
        retention_exemption: Observed::Known(false),
        security_or_audit: Observed::Known(false),
        daily_incoming_bytes: (0..STALE_LOOKBACK_DAYS)
            .map(|day| DailyIncomingObservation {
                day_utc: 20_000 + (day as u64).cast_signed(),
                incoming_bytes: Observed::Known(0),
            })
            .collect(),
        billed_gib_month_micros: Observed::Known(2_000_000),
        price_quote: Some(PriceQuote {
            source: QuoteSource::SyntheticFixture,
            partition: QuotePartition::Aws,
            service: QuoteService::CloudWatchLogs,
            region: "us-east-1".to_owned(),
            unit: QuoteUnit::GibMonth,
            currency: "USD".to_owned(),
            price_microusd_per_gib_month: 1_000_000,
        }),
    }
}

#[test]
fn public_pack_emits_independent_check_ids_and_exact_positive_effects() {
    let rows = evaluate_pack(&[evidence()]).expect("single complete evidence row");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id.as_str(), "cloudwatch.infinite_log_retention");
    assert_eq!(rows[1].id.as_str(), "cloudwatch.stale_billed_log_storage");
    assert_eq!(
        rows[0].disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );
    assert_eq!(
        rows[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    assert_eq!(
        rows[1].disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleBilledLogStorage,
        }
    );
    assert!(rows.iter().all(|row| row.finding.is_some()));
    assert_eq!(
        rows[0].finding.as_ref().unwrap().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        rows[1].finding.as_ref().unwrap().envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 2_000_000
        }
    );
    assert!(matches!(
        rows[1].economic_effect,
        EconomicEffect::AvoidableSavings {
            quote_source: QuoteSource::SyntheticFixture,
            quantity_gib_month_micros: 2_000_000,
            quantity_unit: "GiB-month",
            baseline_microusd: 2_000_000,
            alternative_microusd: 0,
            delta_microusd: 2_000_000,
            currency: "USD",
            period: "month",
            ..
        }
    ));
}

#[test]
fn public_pack_near_miss_and_insufficient_evidence_have_check_exact_reasons() {
    let mut near_miss = evidence();
    near_miss.retention = Observed::Known(Retention::Days(365));
    near_miss.daily_incoming_bytes[STALE_LOOKBACK_DAYS - 1].incoming_bytes = Observed::Known(1);
    let rows = evaluate_pack(&[near_miss]).expect("complete adjacent near miss");
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::FiniteRetentionDays(365),
            threshold_or_counterexample: PredicateObserved::FiniteRetentionDays(365),
        })
    );
    assert_eq!(
        rows[1].disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::IncomingBytes(1),
            threshold_or_counterexample: PredicateObserved::IncomingBytes(0),
        })
    );
    assert_eq!(
        rows[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut zero_stored = evidence();
    zero_stored.stored_bytes = Observed::Known(0);
    let zero_stored_rows = evaluate_pack(&[zero_stored]).expect("stored bytes are required");
    assert!(matches!(
        zero_stored_rows[1].disposition,
        Disposition::NoFinding(_)
    ));

    let mut missing_billed = evidence();
    missing_billed.billed_bytes = Observed::Missing;
    missing_billed.billed_quantity_source = Observed::Missing;
    missing_billed.billed_gib_month_micros = Observed::Missing;
    let missing_billed_rows =
        evaluate_pack(&[missing_billed]).expect("missing billing is explicitly unpriced");
    assert!(matches!(
        missing_billed_rows[1].disposition,
        Disposition::Finding { .. }
    ));
    assert_eq!(
        missing_billed_rows[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut insufficient = evidence();
    insufficient.daily_incoming_bytes[STALE_LOOKBACK_DAYS - 1].incoming_bytes = Observed::Missing;
    let rows = evaluate_pack(&[insufficient]).expect("incomplete daily metric row");
    assert_eq!(rows.len(), 2);
    assert!(matches!(rows[0].disposition, Disposition::Finding { .. }));
    assert_eq!(
        rows[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: "cloudwatch:GetMetricData IncomingBytes",
            window_days: STALE_LOOKBACK_DAYS,
        })
    );
    let stale = rows[1].finding.as_ref().unwrap();
    assert_eq!(stale.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(stale.envelope().reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(
        stale.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        rows[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn public_pack_does_not_reuse_findings_or_price_after_complete_then_incomplete() {
    let mut incomplete = evidence();
    incomplete.daily_incoming_bytes[0].incoming_bytes = Observed::Missing;
    let rows = evaluate_pack(&[incomplete]).expect("incomplete daily metric evidence");
    assert_eq!(
        rows[1].evidence.daily_observation_count,
        STALE_LOOKBACK_DAYS
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, CheckId::InfiniteLogRetention);
    assert_eq!(rows[1].id, CheckId::StaleBilledLogStorage);
    assert_eq!(
        rows[0].disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );
    assert_eq!(
        rows[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: DAILY_METRIC_SOURCE,
            window_days: STALE_LOOKBACK_DAYS,
        })
    );
    let finding = rows[1].finding.as_ref().unwrap();
    assert_eq!(finding.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(
        finding.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    assert_eq!(
        finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        rows[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn consumer_deduplicates_identical_rows_and_bounds_input_before_evaluation() {
    let row = evidence();
    let findings = evaluate_pack(&[row.clone(), row]).unwrap();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|result| {
        result.finding.as_ref().is_some_and(|finding| {
            finding.subject_key() == result.evidence.resource_id.as_bytes()
                && matches!(finding.selected_context().scope(), ResourceScope::Known(_))
        })
    }));
    let mut oversized_window = evidence();
    oversized_window
        .daily_incoming_bytes
        .push(oversized_window.daily_incoming_bytes[0].clone());
    let oversized_result = evaluate_pack(&[oversized_window]).unwrap();
    assert!(matches!(
        oversized_result[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
    assert_eq!(
        oversized_result[1].evidence.daily_observation_count,
        STALE_LOOKBACK_DAYS
    );
    assert_eq!(
        oversized_result[1].evidence.daily_incoming_bytes.len(),
        STALE_LOOKBACK_DAYS
    );
    let mut missing_scope = evidence();
    let mut missing_reference = evidence();
    missing_reference.evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([0; 32]);
    assert_eq!(
        evaluate_pack(&[missing_reference]),
        Err(inventory_assessment::waste::wcloudwatch01::PackError::MissingEvidenceReference)
    );
    missing_scope.account.clear();
    assert_eq!(
        evaluate_pack(&[missing_scope]),
        Err(inventory_assessment::waste::wcloudwatch01::PackError::MissingIdentity)
    );
    let many = vec![evidence(); MAX_EVIDENCE_ROWS + 1];
    assert_eq!(
        evaluate_pack(&many),
        Err(inventory_assessment::waste::wcloudwatch01::PackError::TooManyRows)
    );
    assert!(evaluate_pack(&[]).unwrap().is_empty());
    assert_eq!(CHECK_TABLE.len(), 2);
}

#[test]
fn consumer_rejects_mixed_account_or_region_batches() {
    let row = evidence();
    let mut other_account = row.clone();
    other_account.account = "synthetic-account-other".to_owned();
    assert_eq!(
        evaluate_pack(&[row.clone(), other_account]),
        Err(inventory_assessment::waste::wcloudwatch01::PackError::MixedScope)
    );
    let mut other_region = row.clone();
    other_region.region = "us-west-2".to_owned();
    assert_eq!(
        evaluate_pack(&[row, other_region]),
        Err(inventory_assessment::waste::wcloudwatch01::PackError::MixedScope)
    );
}

#[test]
fn consumer_emits_one_finding_for_each_check_and_resource_with_conflict_not_partial() {
    let first = evidence();
    let second = evidence();
    let rows =
        evaluate_pack(&[first.clone(), second]).expect("deduplicates identical observations");
    assert_eq!(rows.len(), 2);
    let mut conflict = first;
    conflict.retention = Observed::Known(Retention::Days(90));
    let rows = evaluate_pack(&[evidence(), conflict]).expect("conflicts remain scoped and typed");
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| {
        matches!(
            row.disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
        ) && row.finding.as_ref().is_some_and(|finding| {
            finding.envelope().coverage_class() == CoverageClass::Unreadable
                && finding.envelope().reason_code() == ReasonCode::SourceUnreadable
        })
    }));
}

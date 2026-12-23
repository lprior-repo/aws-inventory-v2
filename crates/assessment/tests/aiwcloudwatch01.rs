use inventory_assessment::evidence::fact::{AmountBasis, CoverageClass, ReasonCode, ResourceScope};
use inventory_assessment::waste::wcloudwatch01::{
    evaluate_pack, CheckId, DailyIncomingObservation, Disposition, EconomicEffect, FindingClass,
    FindingReason, LogGroupEvidence, NoEconomicClaimReason, NoFindingReason, NotAssessedReason,
    Observed, PriceQuote, PredicateObserved, QuotePartition, QuoteService, QuoteSource, QuoteUnit,
    Retention, CHECK_TABLE, DAILY_METRIC_SOURCE, LOG_GROUP_SOURCE, MAX_EVIDENCE_ROWS,
    STALE_LOOKBACK_DAYS, BILLING_SOURCE, LOG_STREAM_SOURCE,
};

fn evidence() -> LogGroupEvidence {
    LogGroupEvidence {
        account: "synthetic-account".to_owned(),
        resource_id: "log-group:app".to_owned(),
        evidence_reference: inventory_assessment::evidence::fact::EvidenceReference::from_bytes([1; 32]),
        observed_at_ms: 1_797_724_800_000,
        billing_period: 202_612,
    assert!(rows.iter().all(|row| row.finding.is_some()));
    assert_eq!(
        rows[0].finding.as_ref().unwrap().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        rows[1].finding.as_ref().unwrap().envelope().amount_basis(),
        AmountBasis::Gross { usd_micros: 2_000_000 }
    );
    let mut zero_billed = evidence();
    zero_billed.billed_bytes = Observed::Known(0);
    let zero_billed_rows = evaluate_pack(&[zero_billed]).expect("billed bytes are required");
    assert!(matches!(zero_billed_rows[1].disposition, Disposition::NoFinding(_)));

    let mut missing_billed = evidence();
    missing_billed.billed_bytes = Observed::Missing;
    let missing_billed_rows = evaluate_pack(&[missing_billed]).expect("missing billed byte input is typed");
    assert_eq!(
        missing_billed_rows[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            inventory_assessment::waste::wcloudwatch01::MissingField::BilledBytes
        ))
    );

    let stale = rows[1].finding.as_ref().unwrap();
    assert_eq!(stale.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(stale.envelope().reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(stale.envelope().amount_basis(), AmountBasis::Uncertain { usd_micros: 0 });
    assert_eq!(rows[1].evidence.daily_observation_count, STALE_LOOKBACK_DAYS);
    let finding = rows[1].finding.as_ref().unwrap();
    assert_eq!(finding.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(finding.envelope().reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(finding.envelope().amount_basis(), AmountBasis::Uncertain { usd_micros: 0 });
    let findings = evaluate_pack(&[row.clone(), row]).unwrap();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|result| {
        result.finding.as_ref().is_some_and(|finding| {
            finding.subject_key() == result.evidence.resource_id.as_bytes()
                && matches!(finding.selected_context().scope(), ResourceScope::Known(_))
        })
    }));
    let mut oversized_window = evidence();
    oversized_window.daily_incoming_bytes.push(oversized_window.daily_incoming_bytes[0].clone());
    let oversized_result = evaluate_pack(&[oversized_window]).unwrap();
    assert!(matches!(
        oversized_result[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
    assert_eq!(oversized_result[1].evidence.daily_observation_count, STALE_LOOKBACK_DAYS);
    assert_eq!(oversized_result[1].evidence.daily_incoming_bytes.len(), STALE_LOOKBACK_DAYS);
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
    let rows = evaluate_pack(&[first.clone(), second]).expect("deduplicates identical observations");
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

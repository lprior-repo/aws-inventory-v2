        account: "synthetic-account".to_owned(),
        resource_id: "log-group:app".to_owned(),
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([1; 32]),
        observed_at_ms: 1_797_724_800_000,
        billing_period: 202_612,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );

fn stale_billed_storage_rejects_daily_window_end_mismatch() {
    let mut mismatched = evidence();
    mismatched.observation_window_end_day_utc = Observed::Known(20_090);
    assert_eq!(
        evaluate_stale_billed_log_storage(&mismatched).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: DAILY_METRIC_SOURCE,
            window_days: STALE_LOOKBACK_DAYS,
        })
    );
    let summary = evidence_summary(&mismatched);
    assert!(!summary.daily_window_complete);
}
#[test]
    no_billing.price_quote = None;
    let mut zero_price = evidence();
    assert_eq!(
        evaluate_stale_billed_log_storage(&zero_price).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

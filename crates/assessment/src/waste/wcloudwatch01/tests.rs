use super::*;

#[test]
fn stale_storage_qualification_uses_positive_stored_bytes_and_zero_window() {
    assert!(!flux_core::stale_storage_qualifies(0, true));
    assert!(!flux_core::stale_storage_qualifies(1, false));
    assert!(flux_core::stale_storage_qualifies(1, true));
    assert!(flux_core::stale_storage_qualifies(u64::MAX, true));
}

#[test]
fn stale_storage_arithmetic_overflow_is_not_assessed() {
    let mut overflow = evidence();
    overflow.billed_gib_month_micros = Observed::Known(u64::MAX);
    overflow.price_quote = Some(PriceQuote {
        source: QuoteSource::SyntheticFixture,
        partition: QuotePartition::Aws,
        service: QuoteService::CloudWatchLogs,
        region: "us-east-1".to_owned(),
        unit: QuoteUnit::GibMonth,
        currency: "USD".to_owned(),
        price_microusd_per_gib_month: u64::MAX,
    });
    assert_eq!(
        evaluate_stale_billed_log_storage(&overflow).disposition,
        Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn exclusion_uses_the_proven_predicate_at_both_sites() {
    let exclusion_disposition = Disposition::Finding {
        class: FindingClass::Exclusion,
        reason: FindingReason::ProtectedResource,
    };
    for exemption in [true, false] {
        for audit in [true, false] {
            let mut evidence = evidence();
            evidence.retention_exemption = Observed::Known(exemption);
            evidence.security_or_audit = Observed::Known(audit);
            let excluded = flux_core::is_excluded(exemption, audit);
            assert_eq!(
                evaluate_infinite_log_retention(&evidence).disposition == exclusion_disposition,
                excluded
            );
            assert_eq!(
                evaluate_stale_billed_log_storage(&evidence).disposition == exclusion_disposition,
                excluded
            );
        }
    }
}

fn evidence() -> LogGroupEvidence {
    LogGroupEvidence {
        account: "synthetic-account".to_owned(),
        resource_id: "log-group:app".to_owned(),
        region: "us-east-1".to_owned(),
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([1; 32]),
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
                day_utc: 20_000 + i64::try_from(day).expect("fixture day fits i64"),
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
fn check_ids_and_specs_are_stable_and_contract_bound() {
    assert_eq!(
        CheckId::all().map(CheckId::as_str),
        [
            "cloudwatch.infinite_log_retention",
            "cloudwatch.stale_billed_log_storage"
        ]
    );
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_eq!(CHECK_TABLE[0].lookback_days, 0);
    assert_eq!(CHECK_TABLE[1].lookback_days, 90);
}

#[test]
fn infinite_retention_positive_and_adjacent_near_miss_are_independent() {
    let positive = evaluate_infinite_log_retention(&evidence());
    assert_eq!(positive.id.as_str(), "cloudwatch.infinite_log_retention");
    assert_eq!(
        positive.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );
    assert_eq!(
        positive.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );

    let mut near_miss = evidence();
    near_miss.retention = Observed::Known(Retention::Days(365));
    let negative = evaluate_infinite_log_retention(&near_miss);
    assert_eq!(negative.id.as_str(), "cloudwatch.infinite_log_retention");
    assert_eq!(
        negative.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::FiniteRetentionDays(365),
            threshold_or_counterexample: PredicateObserved::FiniteRetentionDays(365),
        })
    );
    assert_eq!(
        negative.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn infinite_retention_requires_all_exclusion_and_storage_evidence() {
    let mut missing = evidence();
    missing.billed_bytes = Observed::Missing;
    assert_eq!(
        evaluate_infinite_log_retention(&missing).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::BilledBytes
        ))
    );

    let mut missing_retention = evidence();
    missing_retention.retention = Observed::Missing;
    assert_eq!(
        evaluate_infinite_log_retention(&missing_retention).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::Retention))
    );

    let mut partial_retention = evidence();
    partial_retention.retention = Observed::Partial;
    assert_eq!(
        evaluate_infinite_log_retention(&partial_retention).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::Retention))
    );

    let known_retention = evidence();
    assert_eq!(
        evaluate_infinite_log_retention(&known_retention).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );

    let mut audit = evidence();
    audit.security_or_audit = Observed::Known(true);
    assert_eq!(
        evaluate_infinite_log_retention(&audit).disposition,
        Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        }
    );
    assert_eq!(
        evaluate_infinite_log_retention(&audit).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut zero_billed = evidence();
    zero_billed.billed_bytes = Observed::Known(0);
    assert_eq!(
        evaluate_infinite_log_retention(&zero_billed).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::BilledBytes(0),
            threshold_or_counterexample: PredicateObserved::BilledBytes(1),
        })
    );

    let mut no_storage = evidence();
    no_storage.stored_bytes = Observed::Known(0);
    assert_eq!(
        evaluate_infinite_log_retention(&no_storage).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::InfiniteLogRetention,
        }
    );

    let mut unpriced = evidence();
    unpriced.billed_quantity_source = Observed::Missing;
    assert_eq!(
        evaluate_infinite_log_retention(&unpriced).disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch(BILLING_SOURCE))
    );
}

#[test]
fn stale_billed_storage_positive_requires_complete_90_day_evidence_and_quote() {
    let positive = evaluate_stale_billed_log_storage(&evidence());
    assert_eq!(positive.id.as_str(), "cloudwatch.stale_billed_log_storage");
    assert_eq!(
        positive.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleBilledLogStorage,
        }
    );
    assert!(matches!(
        positive.economic_effect,
        EconomicEffect::AvoidableSavings {
            quote_source: QuoteSource::SyntheticFixture,
            quantity_unit: "GiB-month",
            baseline_microusd: 2_000_000,
            alternative_microusd: 0,
            delta_microusd: 2_000_000,
            currency: "USD",
            period: "month",
            ..
        }
    ));

    let mut active = evidence();
    active.daily_incoming_bytes[STALE_LOOKBACK_DAYS - 1].incoming_bytes = Observed::Known(1);
    let negative = evaluate_stale_billed_log_storage(&active);
    assert_eq!(negative.id.as_str(), "cloudwatch.stale_billed_log_storage");
    assert!(matches!(
        negative.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::IncomingBytes(1),
            threshold_or_counterexample: PredicateObserved::IncomingBytes(0),
        })
    ));
    assert_eq!(
        negative.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn stale_billed_storage_requires_positive_stored_bytes() {
    let mut zero_stored = evidence();
    zero_stored.stored_bytes = Observed::Known(0);
    assert_eq!(
        evaluate_stale_billed_log_storage(&zero_stored).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::StoredBytes(0),
            threshold_or_counterexample: PredicateObserved::StoredBytes(1),
        })
    );
}

#[test]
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
fn stale_billed_storage_requires_every_daily_observation_and_billed_basis() {
    let mut positive_before_gap = evidence();
    positive_before_gap.daily_incoming_bytes[10].incoming_bytes = Observed::Known(1);
    positive_before_gap.daily_incoming_bytes[11].incoming_bytes = Observed::Missing;
    assert_eq!(
        evaluate_stale_billed_log_storage(&positive_before_gap).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: DAILY_METRIC_SOURCE,
            window_days: STALE_LOOKBACK_DAYS,
        })
    );
    let mut incomplete = evidence();
    incomplete.daily_incoming_bytes[STALE_LOOKBACK_DAYS - 1].incoming_bytes = Observed::Missing;
    assert_eq!(
        evaluate_stale_billed_log_storage(&incomplete).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: "cloudwatch:GetMetricData IncomingBytes",
            window_days: STALE_LOOKBACK_DAYS,
        })
    );

    let mut no_billing = evidence();
    no_billing.billed_gib_month_micros = Observed::Missing;
    no_billing.price_quote = None;
    let without_billing = evaluate_stale_billed_log_storage(&no_billing);
    assert_eq!(
        without_billing.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleBilledLogStorage,
        }
    );
    assert_eq!(
        without_billing.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut missing_quote = evidence();
    missing_quote.price_quote = None;
    assert_eq!(
        evaluate_stale_billed_log_storage(&missing_quote).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
    );

    let mut zero_price = evidence();
    zero_price
        .price_quote
        .as_mut()
        .expect("fixture quote")
        .price_microusd_per_gib_month = 0;
    assert_eq!(
        evaluate_stale_billed_log_storage(&zero_price).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut nonconsecutive = evidence();
    nonconsecutive.daily_incoming_bytes[20].day_utc += 1;
    assert_eq!(
        evaluate_stale_billed_log_storage(&nonconsecutive).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: DAILY_METRIC_SOURCE,
            window_days: STALE_LOOKBACK_DAYS,
        })
    );
}

#[test]
fn stale_billed_storage_excludes_retention_exemptions_and_has_no_stale_state() {
    let mut excluded_evidence = evidence();
    excluded_evidence.retention_exemption = Observed::Known(true);
    let excluded = evaluate_stale_billed_log_storage(&excluded_evidence);
    assert_eq!(
        excluded.disposition,
        Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        }
    );
    assert_eq!(
        excluded.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let positive = evaluate_stale_billed_log_storage(&evidence());
    let mut insufficient = evidence();
    insufficient.daily_incoming_bytes.pop();
    let second = evaluate_stale_billed_log_storage(&insufficient);
    assert!(matches!(positive.disposition, Disposition::Finding { .. }));
    assert!(matches!(second.disposition, Disposition::NotAssessed(_)));
    assert_eq!(
        second.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn wrong_quote_dimensions_do_not_create_a_savings_claim() {
    let mut invalid = evidence();
    invalid.price_quote.as_mut().expect("fixture quote").region = "us-west-2".to_owned();
    assert_eq!(
        evaluate_stale_billed_log_storage(&invalid).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch)
    );

    let mut wrong_unit = evidence();
    wrong_unit.price_quote.as_mut().expect("fixture quote").unit = QuoteUnit::Other;
    assert_eq!(
        evaluate_stale_billed_log_storage(&wrong_unit).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::UnitMismatch)
    );
}

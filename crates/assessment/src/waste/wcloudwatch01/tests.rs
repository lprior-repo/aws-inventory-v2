use super::*;
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
    price_item_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const RETAIN_THRESHOLD: i128 = 100;
const STALE_THRESHOLD: i128 = 100;
const LOOKBACK: i128 = 90;
const QUOTED_LOG_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"CW-LOG-STORAGE":{"sku":"CW-LOG-STORAGE","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-LOG-STORAGE":{"CW-LOG-STORAGE.ONDEMAND":{"sku":"CW-LOG-STORAGE","offerTermCode":"ONDEMAND","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"CW-LOG-STORAGE.ONDEMAND.GBMONTH":{"rateCode":"CW-LOG-STORAGE.ONDEMAND.GBMONTH","description":"CloudWatch Logs storage fixture","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.00"}}}}}}}}"#;

fn quote_index() -> PriceIndex {
    let region = Region::parse("us-east-1").expect("fixture region");
    ingest_offer_file(Partition::Aws, region, QUOTED_LOG_OFFER).expect("valid price offer fixture")
}

fn quote_query<'a>(region: &'a Region, currency: Currency, at: PriceInstant) -> ItemRateQuery<'a> {
    const CANDIDATES: &[RateCandidate<'static>] = &[RateCandidate {
        sku: "CW-LOG-STORAGE",
        dimension_code: "CW-LOG-STORAGE.ONDEMAND.GBMONTH",
    }];
    const DIMENSIONS: &[(&str, &str)] = &[
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonCloudWatch"),
    ];
    ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: "AmazonCloudWatch",
        dimensions: DIMENSIONS,
        candidates: CANDIDATES,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency,
        at,
        tier: 0,
    }
}

fn quote_rates() -> LogRates {
    let index = quote_index();
    let region = Region::parse("us-east-1").expect("fixture region");
    let query = quote_query(
        &region,
        Currency::USD,
        PriceInstant::parse("2026-03-01").expect("fixture instant"),
    );
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .expect("one GiB-month");
    let quote = price_item_quantity(&index, query, quantity).expect("resolved CloudWatch quote");
    let selected = quote.selected();
    let amount = quote.priced().amount();
    assert_eq!(selected.source().partition(), Partition::Aws);
    assert_eq!(selected.source().region(), &region);
    assert_eq!(selected.offer().sku(), "CW-LOG-STORAGE");
    assert_eq!(selected.candidate().dimension_code, "CW-LOG-STORAGE.ONDEMAND.GBMONTH");
    assert_eq!(selected.rate().unit(), "GB-Mo");
    assert_eq!(amount.unit(), Unit::GBMonth);
    assert_eq!(amount.amount().currency(), Currency::USD);
    assert_eq!(amount.rate_date(), crate::prices::p01::PriceDate::parse("2026-01-01").expect("rate date"));
    assert_eq!(amount.amount().scaled_units(), 20_000_000_000);
    LogRates::from_quote(quote, quantity, &region, FIXTURE_PERIOD).expect("validated quote authority")
}

fn policy() -> CloudWatchPolicy {
    CloudWatchPolicy::default_policy()
}

fn no_rates() -> LogRates {
    LogRates::unresolved(FIXTURE_PERIOD)
}


fn group(
    retention: Option<i128>,
    days_ago: Option<i128>,
    gib: i128,
    locked: bool,
) -> LogGroupEvidence {
    LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: retention,
        last_ingestion_days_ago: days_ago,
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: locked,
    }
}

fn group_unlocked(retention: Option<i128>, days_ago: Option<i128>, gib: i128) -> LogGroupEvidence {
    group(retention, days_ago, gib, false)
}

fn stream(gib: i128) -> LogGroupEvidence {
    LogGroupEvidence {
        resource_kind: ResourceKind::LogStream,
        retention_in_days: None,
        last_ingestion_days_ago: Some(0),
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    }
}

// ---- happy paths: one priced ID per satisfied signal ----

#[test]
fn quote_authority_rejects_wrong_currency_unit_and_ineffective_date() {
    let index = quote_index();
    let region = Region::parse("us-east-1").expect("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .expect("one GiB-month");
    let wrong_currency = quote_query(
        &region,
        Currency::EUR,
        PriceInstant::parse("2026-03-01").expect("fixture instant"),
    );
    assert_eq!(
        price_item_quantity(&index, wrong_currency, quantity).err(),
        Some(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::CurrencyAbsent,
        )))
    );
    let before_rate = quote_query(
        &region,
        Currency::USD,
        PriceInstant::parse("2025-12-31").expect("fixture instant"),
    );
    assert_eq!(
        price_item_quantity(&index, before_rate, quantity).err(),
        Some(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::EffectiveDateAbsent,
        )))
    );

    let wrong_unit_quantity = UsageQuantity::new(
        Unit::Hours,
        DecimalScaled::from_scaled(10_000_000_000),
    )
    .expect("one hour");
    let current_rate = quote_query(
        &region,
        Currency::USD,
        PriceInstant::parse("2026-03-01").expect("fixture instant"),
    );
    assert_eq!(
        price_item_quantity(&index, current_rate, wrong_unit_quantity).err(),
        Some(ItemPricingError::Selection(ItemRateError::UnitMismatch))
    );

    let valid_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").expect("fixture instant"),
        ),
        quantity,
    )
    .expect("resolved one GiB-month quote");
    let wrong_region = Region::parse("us-west-2").expect("wrong region");
    assert_eq!(
        LogRates::from_quote(valid_quote, quantity, &wrong_region, FIXTURE_PERIOD),
        Err(LogRateResolutionError::InvalidQuoteAuthority),
    );

    let valid_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").expect("fixture instant"),
        ),
        quantity,
    )
    .expect("resolved one GiB-month quote");
    let two_gib_months = UsageQuantity::new(
        Unit::GBMonth,
        DecimalScaled::from_scaled(20_000_000_000),
    )
    .expect("two GiB-months");
    assert_eq!(
        LogRates::from_quote(valid_quote, two_gib_months, &region, FIXTURE_PERIOD),
        Err(LogRateResolutionError::InvalidQuoteAuthority),
    );
}

#[test]
fn quote_recovery_keeps_priced_evidence_bound_to_the_same_subject() {
    let index = quote_index();
    let region = Region::parse("us-east-1").expect("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .expect("one GiB-month rate basis");
    let evidence = group_unlocked(Some(365), Some(200), 100);
    let unavailable = quote_query(
        &region,
        Currency::EUR,
        PriceInstant::parse("2026-03-01").expect("fixture instant"),
    );
    let unavailable_quote = price_item_quantity(&index, unavailable, quantity);
    assert!(unavailable_quote.is_err());
    let unpriced = assess_log_groups(&[("same-log-group", evidence)], policy(), no_rates())
        .expect("bounded missing-rate evidence");
    let unpriced = project_savings(&unpriced, FIXTURE_PERIOD).expect("bounded unpriced projection");
    assert_eq!(unpriced[1].subject(), "same-log-group");
    assert_eq!(unpriced[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(unpriced[1].evidence(), evidence);
    assert_eq!(
        unpriced[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::MissingRate))
    );

    let recovered_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").expect("fixture instant"),
        ),
        quantity,
    )
    .expect("resolved quote after rate recovery");
    assert_eq!(recovered_quote.priced().amount().scaled_units(), 20_000_000_000);
    let recovery_rates = LogRates::from_quote(
        recovered_quote,
        quantity,
        &region,
        FIXTURE_PERIOD,
    )
    .expect("validated recovered quote authority");
    let assessments = assess_log_groups(&[("same-log-group", evidence)], policy(), recovery_rates)
        .expect("bounded recovered evidence");
    let projected = project_savings(&assessments, FIXTURE_PERIOD).expect("bounded projection");
    assert_eq!(projected.len(), 2);
    assert_eq!(projected[0].subject(), "same-log-group");
    assert_eq!(projected[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(projected[0].outcome(), SavingsOutcome::Unpriced(Classification::NotEligible));
    assert_eq!(projected[1].subject(), "same-log-group");
    assert_eq!(projected[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(projected[1].evidence(), evidence);
    assert_ne!(unpriced[1].outcome(), projected[1].outcome());
    assert_eq!(projected[1].evidence_period(), FIXTURE_PERIOD);
    assert_eq!(
        projected[1].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn quote_consumer_projects_subject_bound_ids_and_fails_closed_on_authority() {
    let index = quote_index();
    let region = Region::parse("us-east-1").expect("fixture region");
    let other_region = Region::parse("us-west-2").expect("other region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .expect("one GiB-month");
    let stale = group_unlocked(Some(365), Some(200), 100);
    let infinite = group_unlocked(None, Some(5), 100);
    let rows = [RegionalLogGroupEvidence { subject: "stale-log", region: &region, evidence: stale }];
    let wrong_region = [RegionalLogGroupEvidence { subject: "stale-log", region: &other_region, evidence: stale }];
    let at = PriceInstant::parse("2026-03-01").expect("fixture instant");

    let wrong_sku = [RateCandidate {
        sku: "unrelated-sku",
        dimension_code: "CW-LOG-STORAGE.ONDEMAND.GBMONTH",
    }];
    assert_eq!(
        assess_and_project_log_groups(
            &rows, policy(), &index,
            ItemRateQuery { candidates: &wrong_sku, ..quote_query(&region, Currency::USD, at) },
            quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
        ),
        Err(CloudWatchAssessmentError::InvalidQuote(LogRateResolutionError::InvalidQuoteAuthority)),
    );
    assert_eq!(
        assess_and_project_log_groups(
            &wrong_region, policy(), &index, quote_query(&region, Currency::USD, at),
            quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
        ),
        Err(CloudWatchAssessmentError::RegionMismatch),
    );

    let priced = assess_and_project_log_groups(
        &rows, policy(), &index, quote_query(&region, Currency::USD, at),
        quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
    ).expect("consumer projection");
    assert_eq!(priced.len(), 2);
    assert_eq!(priced[0].subject(), "stale-log");
    assert_eq!(priced[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(priced[0].evidence(), stale);
    assert_eq!(priced[0].outcome(), SavingsOutcome::Unpriced(Classification::NotEligible));
    assert_eq!(priced[1].subject(), "stale-log");
    assert_eq!(priced[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(priced[1].evidence(), stale);
    assert_eq!(priced[1].outcome(), SavingsOutcome::Priced {
        monthly_savings: 200,
        remediation: Some(Remediation::DeleteStaleGroup),
    });

    let both = [rows[0], RegionalLogGroupEvidence {
        subject: "infinite-log", region: &region, evidence: infinite,
    }];
    let isolated = assess_and_project_log_groups(
        &both, policy(), &index, quote_query(&region, Currency::USD, at),
        quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
    ).expect("independent subjects");
    assert_eq!(isolated.len(), 4);
    assert_eq!(isolated[2].subject(), "infinite-log");
    assert_eq!(isolated[2].check(), CheckId::InfiniteLogRetention);
    assert_eq!(isolated[2].evidence(), infinite);
    assert_eq!(isolated[2].outcome(), SavingsOutcome::Priced {
        monthly_savings: 200,
        remediation: Some(Remediation::SetRetention),
    });
    assert_eq!(isolated[3].check(), CheckId::StaleBilledStorage);
    assert_eq!(isolated[3].outcome(), SavingsOutcome::Unpriced(Classification::NotEligible));

    let missing_currency = assess_and_project_log_groups(
        &rows, policy(), &index, quote_query(&region, Currency::EUR, at),
        quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
    ).expect("missing currency is explicit");
    assert_eq!(missing_currency[1].subject(), priced[1].subject());
    assert_eq!(missing_currency[1].check(), priced[1].check());
    assert_eq!(missing_currency[1].evidence(), priced[1].evidence());
    assert_eq!(missing_currency[1].outcome(), SavingsOutcome::Unpriced(
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
    let before_effective_date = PriceInstant::parse("2025-12-01").expect("before rate date");
    let unavailable_date = assess_and_project_log_groups(
        &rows, policy(), &index, quote_query(&region, Currency::USD, before_effective_date),
        quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
    ).expect("ineffective price remains unknown");
    assert_eq!(unavailable_date[1].subject(), priced[1].subject());
    assert_eq!(unavailable_date[1].check(), priced[1].check());
    assert_eq!(unavailable_date[1].evidence(), priced[1].evidence());
    assert_eq!(unavailable_date[1].outcome(), SavingsOutcome::Unpriced(
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
    let recovered = assess_and_project_log_groups(
        &rows, policy(), &index, quote_query(&region, Currency::USD, at),
        quantity, &region, FIXTURE_PERIOD, FIXTURE_PERIOD,
    ).expect("recovery quote resolves");
    assert_eq!(recovered[1].subject(), unavailable_date[1].subject());
    assert_eq!(recovered[1].check(), unavailable_date[1].check());
    assert_eq!(recovered[1].evidence(), unavailable_date[1].evidence());
    assert_eq!(recovered[1].outcome(), SavingsOutcome::Priced {
        monthly_savings: 200,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
}

#[test]
fn infinite_retention_priced_when_cost_meets_threshold() {
    // None retention = indefinite; quote-backed 100 GiB @2 = 200 >= 100.
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
}

#[test]
fn stale_priced_when_inactive_beyond_lookback() {
    // Finite retention keeps the infinite check out; 200 days > 90 lookback.
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

// ---- threshold exactness, both sides, both checks ----

#[test]
fn infinite_threshold_exact_equality_flags() {
    // 50 GiB @2 = 100 == threshold.
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 50),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::SetRetention),
        }
    );
}

#[test]
fn infinite_threshold_one_below_does_not_flag() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 49),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { monthly_cost: 98 });
}

#[test]
fn infinite_threshold_one_above_flags() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 101),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 202,
            remediation: Some(Remediation::SetRetention),
        }
    );
}

#[test]
fn stale_threshold_exact_equality_flags() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 50),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn stale_threshold_one_below_does_not_flag() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 49),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { monthly_cost: 98 });
}

// ---- eligibility isolation ----

#[test]
fn finite_retention_is_not_eligible_for_infinite_check() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(Some(30), Some(5), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn group_exactly_at_lookback_is_active_not_stale() {
    // days == stale_after_days => still active, strictly-older required.
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(90), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn days_one_over_lookback_is_assessed() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(91), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn log_stream_is_not_eligible_for_both_checks() {
    for check in [CheckId::InfiniteLogRetention, CheckId::StaleBilledStorage] {
        assert_eq!(
            classify(check, stream(100), policy(), quote_rates()),
            Classification::NotEligible
        );
    }
}

#[test]
fn stale_group_with_finite_retention_priced_only_by_stale_check() {
    let ev = group_unlocked(Some(365), Some(200), 100);
    assert_eq!(
        classify(CheckId::InfiniteLogRetention, ev, policy(), quote_rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::StaleBilledStorage, ev, policy(), quote_rates()),
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn active_infinite_group_priced_only_by_infinite_check() {
    let ev = group_unlocked(None, Some(10), 100);
    assert_eq!(
        classify(CheckId::InfiniteLogRetention, ev, policy(), quote_rates()),
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
    assert_eq!(
        classify(CheckId::StaleBilledStorage, ev, policy(), quote_rates()),
        Classification::NotEligible
    );
}

// ---- not-assessed gating (adverse cases) ----

#[test]
fn missing_rate_is_not_assessed_for_infinite_check() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::MissingRate));
}

#[test]
fn missing_rate_is_not_assessed_for_stale_check() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::MissingRate));
}

#[test]
fn missing_observation_is_not_assessed_for_stale_check() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), None, 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_observation_does_not_block_infinite_check() {
    // The infinite check needs retention semantics and pricing only.
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, None, 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
}

#[test]
fn negative_storage_is_invalid_quantity_infinite_check() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), -5),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_observation_is_invalid_quantity_stale_check() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(-1), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}


#[test]
fn zero_lookback_is_invalid_policy_for_stale_check() {
    let p = CloudWatchPolicy {
        stale_after_days: 0,
        ..policy()
    };
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(1), 100),
        p,
        quote_rates(),
    );
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
}

#[test]
fn negative_recommended_retention_is_invalid_policy_infinite_check() {
    let p = CloudWatchPolicy {
        recommended_retention_days: -1,
        ..policy()
    };
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        p,
        quote_rates(),
    );
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), i128::MAX),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );

    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), i128::MAX),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- hygiene flag alone never claims billing ----

#[test]
fn hygiene_flag_alone_makes_no_billing_claim() {
    // Indefinite retention with no resolved rate: not assessed, no savings.
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::MissingRate));
}

#[test]
fn zero_cost_below_positive_threshold_is_not_priced() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 0),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::BelowThreshold { monthly_cost: 0 });
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold { monthly_cost: -5 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced {
            monthly_savings: 1,
            remediation: None,
        }
    );
}

// ---- protection / retention locks guidance, not pricing ----

#[test]
fn retention_lock_blocks_guidance_but_not_pricing() {
    let locked = group(None, Some(5), 100, true);
    assert_eq!(
        classify(CheckId::InfiniteLogRetention, locked, policy(), quote_rates()),
        Classification::Priced {
            monthly_savings: 200,
            remediation: None,
        }
    );
    let locked_stale = group(Some(365), Some(200), 100, true);
    assert_eq!(
        classify(CheckId::StaleBilledStorage, locked_stale, policy(), quote_rates()),
        Classification::Priced {
            monthly_savings: 200,
            remediation: None,
        }
    );
}

#[test]
fn unlocked_groups_keep_their_check_remediation() {
    let infinite = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        infinite,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
    let stale = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        stale,
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

// ---- policy table documents source, units, signal, lookback, exclusions ----

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::InfiniteLogRetention.as_str(),
        "wcloudwatch01.infinite_log_retention"
    );
    assert_eq!(
        CheckId::StaleBilledStorage.as_str(),
        "wcloudwatch01.stale_billed_storage"
    );
}

#[test]
fn policy_table_documents_source_units_signal_lookback_and_remediation() {
    let infinite = spec_for(CheckId::InfiniteLogRetention);
    assert_eq!(infinite.id, CheckId::InfiniteLogRetention);
    assert_eq!(
        infinite.eligible_kind,
        "evidenced CloudWatch Logs log group"
    );
    assert_eq!(infinite.quantity_unit, "GiB-month");
    assert!(
        infinite
            .aws_source
            .contains("retentionInDays")
    );
    assert!(infinite.evidenced_signal.contains("indefinite"));
    assert_eq!(infinite.remediation, Remediation::SetRetention);
    assert!(infinite.exclusions.contains("finite retention"));

    let stale = spec_for(CheckId::StaleBilledStorage);
    assert_eq!(stale.id, CheckId::StaleBilledStorage);
    assert_eq!(
        stale.eligible_kind,
        "evidenced CloudWatch Logs log group still billed for storage"
    );
    assert_eq!(stale.quantity_unit, "GiB-month");
    assert!(stale.aws_source.contains("lastIngestionTime"));
    assert!(stale.evidenced_signal.contains("strictly older"));
    assert_eq!(stale.stale_days_threshold, LOOKBACK);
    assert_eq!(stale.lookback_days, LOOKBACK);
    assert_eq!(stale.remediation, Remediation::DeleteStaleGroup);
    assert!(stale.exclusions.contains("active"));
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_ne!(CHECK_TABLE[0].id, CHECK_TABLE[1].id);
}

#[test]
fn stale_threshold_rows_use_the_ninety_day_lookback() {
    assert_eq!(spec_for(CheckId::StaleBilledStorage).stale_days_threshold, 90);
    assert_eq!(spec_for(CheckId::StaleBilledStorage).lookback_days, 90);
    assert_eq!(spec_for(CheckId::InfiniteLogRetention).remediation, Remediation::SetRetention);
}

// ---- consumer boundary: dedupe, conflict fail-closed, bound ----

#[test]
fn consumer_emits_one_item_per_subject_and_id() {
    let rows = [
        ("log-1", group_unlocked(None, Some(5), 100)),
        ("log-1", group_unlocked(None, Some(5), 100)),
    ];
    let out = assess_log_groups(&rows, policy(), quote_rates()).expect("bounded rows");
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].subject(), "log-1");
    assert_eq!(out[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(
        out[0].classification(),
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
    assert_eq!(out[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(out[1].classification(), Classification::NotEligible);
}

#[test]
fn consumer_rejects_conflicting_evidence_without_savings() {
    let rows = [
        ("log-1", group_unlocked(None, Some(5), 100)),
        ("log-1", group_unlocked(None, Some(5), 200)),
    ];
    let out = assess_log_groups(&rows, policy(), quote_rates()).expect("bounded rows");
    assert_eq!(out.len(), 2);
    for item in out {
        assert_eq!(
            item.classification(),
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
}

#[test]
fn consumer_preserves_its_valid_result_after_a_rejected_subject() {
    let rows = [
        ("log-1", group_unlocked(None, Some(5), 100)),
        ("log-2", group_unlocked(Some(365), None, 100)),
    ];
    let out = assess_log_groups(&rows, policy(), quote_rates()).expect("bounded rows");
    assert_eq!(out.len(), 4);
    assert_eq!(
        out[0].classification(),
        Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
    // log-2 carries missing-observation evidence for the stale ID only; the
    // infinite ID of log-1 is untouched by the later rejection.
    assert_eq!(out[1].classification(), Classification::NotEligible);
    assert_eq!(
        out[2].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        out[3].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn consumer_rejects_over_bound_rows() {
    let evidence = group_unlocked(None, Some(5), 100);
    let rows: Vec<(&str, LogGroupEvidence)> = (0..=MAX_EVIDENCE_ROWS)
        .map(|_| ("log-1", evidence))
        .collect();
    assert_eq!(
        assess_log_groups(&rows, policy(), quote_rates()).err(),
        Some(ConsumerError::TooManyRows)
    );
}

#[test]
fn consumer_zero_rows_is_empty_not_an_error() {
    let out = assess_log_groups(&[], policy(), quote_rates()).expect("bounded rows");
    assert!(out.is_empty());
}

#[test]
fn consumer_locked_group_prices_without_guidance() {
    let rows = [("log-1", group(None, Some(5), 100, true))];
    let out = assess_log_groups(&rows, policy(), quote_rates()).expect("bounded rows");
    assert_eq!(out.len(), 2);
    assert_eq!(
        out[0].classification(),
        Classification::Priced {
            monthly_savings: 200,
            remediation: None,
        }
    );
}

#[test]
fn rate_and_evidence_must_share_the_same_period() {
    let evidence = LogGroupEvidence {
        observed_period: 8,
        ..group_unlocked(None, Some(5), 100)
    };
    let rates = quote_rates();
    for check in CheckId::all() {
        assert_eq!(
            classify(check, evidence, policy(), rates),
            Classification::NotAssessed(NotAssessedReason::StaleRatePeriod)
        );
    }
}

#[test]
fn savings_projection_prices_only_the_matching_period_and_keeps_reasons() {
    let current = [
        Assessment {
            subject: "current-log",
            check: CheckId::InfiniteLogRetention,
            evidence: group_unlocked(None, Some(5), 100),
            evidence_period: 7,
            classification: Classification::Priced {
                monthly_savings: 200,
                remediation: Some(Remediation::SetRetention),
            },
        },
        Assessment {
            subject: "current-log",
            check: CheckId::StaleBilledStorage,
            evidence: group_unlocked(Some(365), Some(5), 100),
            evidence_period: 7,
            classification: Classification::NotEligible,
        },
        Assessment {
            subject: "old-log",
            check: CheckId::StaleBilledStorage,
            evidence: group_unlocked(Some(365), Some(200), 200),
            evidence_period: 6,
            classification: Classification::Priced {
                monthly_savings: 400,
                remediation: Some(Remediation::DeleteStaleGroup),
            },
        },
        Assessment {
            subject: "unknown-log",
            check: CheckId::InfiniteLogRetention,
            evidence: group_unlocked(None, Some(5), 100),
            evidence_period: 7,
            classification: Classification::NotAssessed(NotAssessedReason::MissingRate),
        },
    ];
    let projected = project_savings(&current, 7).expect("bounded projection");
    assert_eq!(projected.len(), current.len());
    assert_eq!(projected[0].subject(), "current-log");
    assert_eq!(projected[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(projected[0].evidence(), current[0].evidence());
    assert_eq!(projected[0].evidence_period(), 7);
    assert_eq!(projected[0].outcome(), SavingsOutcome::Priced {
        monthly_savings: 200,
        remediation: Some(Remediation::SetRetention),
    });
    assert_eq!(
        projected[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(projected[2].subject(), "old-log");
    assert_eq!(projected[2].evidence_period(), 6);
    assert_eq!(projected[2].outcome(), SavingsOutcome::OutOfProjectionPeriod);
    assert_eq!(
        projected[3].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::MissingRate))
    );

    let forged = Assessment {
        evidence: LogGroupEvidence {
            observed_period: 6,
            ..current[0].evidence
        },
        evidence_period: 7,
        classification: Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        },
        ..current[0]
    };
    let forged_projection = project_savings(&[forged], 7).expect("bounded projection");
    assert_eq!(
        forged_projection[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::StaleRatePeriod
        ))
    );

    let wrong_remediation = Assessment {
        evidence: group_unlocked(None, Some(5), 100),
        classification: Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        },
        ..current[0]
    };
    let invalid_projection = project_savings(&[wrong_remediation], 7)
        .expect("bounded projection");
    assert_eq!(
        invalid_projection[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))
    );
}

#[test]
fn accepted_then_rejected_boundary_call_has_no_stale_projection() {
    let policy = policy();
    let infinite = group_unlocked(None, Some(5), 100);
    let accepted = assess_log_groups(&[("infinite", infinite)], policy, quote_rates())
        .expect("bounded infinite-retention input");
    let accepted_savings = project_savings(&accepted, FIXTURE_PERIOD)
        .expect("bounded accepted projection");
    assert_eq!(accepted_savings.len(), CHECK_TABLE.len());
    assert_eq!(accepted_savings[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(accepted_savings[0].evidence(), infinite);
    assert_eq!(
        accepted_savings[0].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
    assert_eq!(accepted_savings[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(accepted_savings[1].evidence(), infinite);
    assert_eq!(
        accepted_savings[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let stale = group_unlocked(Some(365), Some(200), 100);
    let accepted = assess_log_groups(&[("stale", stale)], policy, quote_rates())
        .expect("bounded stale-storage input");
    let accepted_savings = project_savings(&accepted, FIXTURE_PERIOD)
        .expect("bounded accepted projection");
    assert_eq!(accepted_savings[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(accepted_savings[0].evidence(), stale);
    assert_eq!(
        accepted_savings[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(accepted_savings[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(accepted_savings[1].evidence(), stale);
    assert_eq!(
        accepted_savings[1].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );

    let rejected = LogGroupEvidence {
        observed_period: FIXTURE_PERIOD + 1,
        ..stale
    };
    let rejected_assessments = assess_log_groups(&[("stale", rejected)], policy, quote_rates())
        .expect("bounded rejected input");
    let rejected_savings = project_savings(&rejected_assessments, FIXTURE_PERIOD + 1)
        .expect("bounded rejected projection");
    assert_eq!(rejected_savings.len(), CHECK_TABLE.len());
    assert!(rejected_savings.iter().all(|item| matches!(
        item.outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::StaleRatePeriod
        ))
    )));

    let recovered = assess_log_groups(&[("stale", stale)], policy, quote_rates())
        .expect("bounded recovered input");
    let recovered_savings = project_savings(&recovered, FIXTURE_PERIOD)
        .expect("bounded recovered projection");
    assert_eq!(recovered_savings, accepted_savings);
    assert_eq!(
        recovered_savings[1].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn savings_projection_preserves_locked_remediation_boundary() {
    let locked = group(None, Some(5), 100, true);
    let assessments = assess_log_groups(&[("log", locked)], policy(), quote_rates())
        .expect("bounded consumer input");
    let projected = project_savings(&assessments, FIXTURE_PERIOD)
        .expect("bounded savings projection");
    assert_eq!(projected.len(), CHECK_TABLE.len());
    assert_eq!(
        projected[0].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: None,
        }
    );

    let unlocked = group(None, Some(5), 100, false);
    let assessments = assess_log_groups(&[("log", unlocked)], policy(), quote_rates())
        .expect("bounded consumer input");
    let projected = project_savings(&assessments, FIXTURE_PERIOD)
        .expect("bounded savings projection");
    assert_eq!(
        projected[0].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        }
    );
}

#[test]
fn savings_projection_deduplicates_identical_rows_and_fails_closed_on_conflicts() {
    let valid = Assessment {
        subject: "log",
        check: CheckId::InfiniteLogRetention,
        evidence: group_unlocked(None, Some(5), 100),
        evidence_period: 7,
        classification: Classification::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        },
    };
    let identical = project_savings(&[valid, valid], 7).expect("bounded projection");
    assert_eq!(identical.len(), 1);
    assert_eq!(identical[0].outcome, SavingsOutcome::Priced {
            monthly_savings: 200,
            remediation: Some(Remediation::SetRetention),
        });

    let conflict = Assessment {
        evidence: group_unlocked(Some(365), Some(5), 100),
        evidence_period: valid.evidence_period,
        ..valid
    };
    let failed_closed = project_savings(&[valid, conflict], 7).expect("bounded projection");
    assert_eq!(failed_closed.len(), 1);
    assert_eq!(
        failed_closed[0].outcome,
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))
    );
}

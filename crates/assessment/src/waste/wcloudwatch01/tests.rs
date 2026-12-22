use super::*;
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
    price_item_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;

fn test_nth<T>(items: &[T], index: usize) -> &T {
    match items.iter().nth(index) {
        Some(item) => item,
        None => panic!("expected test item at position {index}"),
    }
}

macro_rules! prop_try {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => {
                return Err(proptest::test_runner::TestCaseError::fail(format!(
                    "{error:?}"
                )))
            }
        }
    };
}

trait TestRequire<T> {
    fn require(self, message: &str) -> T;
}

impl<T, E: std::fmt::Debug> TestRequire<T> for Result<T, E> {
    fn require(self, message: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{message}: {error:?}"),
        }
    }
}

impl<T> TestRequire<T> for Option<T> {
    fn require(self, message: &str) -> T {
        match self {
            Some(value) => value,
            None => panic!("{message}"),
        }
    }
}
const LOOKBACK: i128 = 90;
const QUOTED_LOG_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"CW-LOG-STORAGE":{"sku":"CW-LOG-STORAGE","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-LOG-STORAGE":{"CW-LOG-STORAGE.ONDEMAND":{"sku":"CW-LOG-STORAGE","offerTermCode":"ONDEMAND","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"CW-LOG-STORAGE.ONDEMAND.GBMONTH":{"rateCode":"CW-LOG-STORAGE.ONDEMAND.GBMONTH","description":"CloudWatch Logs storage fixture","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.00"}}}}}}}}"#;
const FRACTIONAL_LOG_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"CW-LOG-STORAGE":{"sku":"CW-LOG-STORAGE","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-LOG-STORAGE":{"CW-LOG-STORAGE.ONDEMAND":{"sku":"CW-LOG-STORAGE","offerTermCode":"ONDEMAND","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"CW-LOG-STORAGE.ONDEMAND.GBMONTH":{"rateCode":"CW-LOG-STORAGE.ONDEMAND.GBMONTH","description":"CloudWatch Logs storage fractional fixture","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.03"}}}}}}}}"#;

fn quote_index() -> PriceIndex {
    let region = Region::parse("us-east-1").require("fixture region");
    ingest_offer_file(Partition::Aws, region, QUOTED_LOG_OFFER).require("valid price offer fixture")
}
fn fractional_quote_index() -> PriceIndex {
    let region = Region::parse("us-east-1").require("fixture region");
    ingest_offer_file(Partition::Aws, region, FRACTIONAL_LOG_OFFER)
        .require("valid fractional price offer fixture")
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
    let region = Region::parse("us-east-1").require("fixture region");
    let query = quote_query(
        &region,
        Currency::USD,
        PriceInstant::parse("2026-03-01").require("fixture instant"),
    );
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let quote = price_item_quantity(&index, query, quantity).require("resolved CloudWatch quote");
    let selected = quote.selected();
    let priced = quote.priced();
    let amount = priced.amount();
    assert_eq!(selected.source().partition(), Partition::Aws);
    assert_eq!(selected.source().region(), &region);
    assert_eq!(selected.offer().sku(), "CW-LOG-STORAGE");
    assert_eq!(
        selected.candidate().dimension_code,
        "CW-LOG-STORAGE.ONDEMAND.GBMONTH"
    );
    assert_eq!(selected.rate().unit(), "GB-Mo");
    assert_eq!(priced.unit(), Unit::GBMonth);
    assert_eq!(amount.currency(), Currency::USD);
    assert_eq!(
        priced.rate_date(),
        crate::prices::p01::PriceDate::parse("2026-01-01").require("rate date")
    );
    assert_eq!(amount.scaled_units(), 20_000_000_000);
    LogRates::from_quote(quote, quantity, &region, FIXTURE_PERIOD).require("typed price authority")
}

fn policy() -> CloudWatchPolicy {
    CloudWatchPolicy::default_policy()
}

fn no_rates() -> LogRates {
    LogRates::unresolved(FIXTURE_PERIOD)
}

fn quote_rates_for(period: u64) -> LogRates {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
    )
    .require("resolved CloudWatch quote");
    LogRates::from_quote(quote, quantity, &region, period).require("typed price authority")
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

#[test]
fn threshold_keeps_fractional_currency_until_comparison() {
    assert_eq!(
        threshold_classification(999_999_999_999, 100),
        Classification::BelowThreshold {
            monthly_cost: 999_999_999_999,
        }
    );
    assert_eq!(
        threshold_classification(1_000_000_000_000, 100),
        Classification::Priced {
            monthly_savings: 1_000_000_000_000,
            remediation: None,
        }
    );
}
#[test]
fn fractional_cloudwatch_rate_survives_quote_assessment_and_report() {
    let index = fractional_quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let evidence = group_unlocked(Some(365), Some(200), 4_000);
    let rows = [RegionalLogGroupEvidence {
        subject: "fractional-log",
        region: &region,
        evidence,
    }];
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let projected = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("fractional indexed quote remains valid authority");

    assert_eq!(projected.len(), 2);
    let stale = test_nth(&projected, 1);
    assert_eq!(stale.subject(), "fractional-log");
    assert_eq!(stale.check(), CheckId::StaleBilledStorage);
    assert_eq!(stale.evidence(), evidence);
    assert_eq!(stale.authority().rate_per_gib_month(), 300_000_000);
    assert_eq!(
        threshold_classification(999_000_000_000, 100),
        Classification::BelowThreshold {
            monthly_cost: 999_000_000_000,
        }
    );
    assert_eq!(
        threshold_classification(1_000_200_000_000, 100),
        Classification::Priced {
            monthly_savings: 1_000_200_000_000,
            remediation: None,
        }
    );
    assert_eq!(
        stale.outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 120 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}
#[test]
fn quote_authority_rejects_wrong_currency_and_ineffective_date() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let wrong_currency = quote_query(
        &region,
        Currency::EUR,
        PriceInstant::parse("2026-03-01").require("fixture instant"),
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
        PriceInstant::parse("2025-12-31").require("fixture instant"),
    );
    assert_eq!(
        price_item_quantity(&index, before_rate, quantity).err(),
        Some(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::EffectiveDateAbsent,
        )))
    );
}

#[test]
fn public_infinite_retention_call_recovers_after_quote_rejection() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let evidence = group_unlocked(None, Some(5), 100);
    let rows = [RegionalLogGroupEvidence {
        subject: "same-infinite-group",
        region: &region,
        evidence,
    }];
    let query = || {
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        )
    };
    let accepted = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        query(),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("public caller accepts the indexed quote");
    assert_eq!(accepted.len(), 2);
    assert_eq!(test_nth(&accepted, 0).subject(), "same-infinite-group");
    assert_eq!(
        test_nth(&accepted, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&accepted, 0).evidence(), evidence);
    assert_eq!(
        test_nth(&accepted, 0).authority().subject(),
        test_nth(&accepted, 0).subject()
    );
    assert_eq!(
        test_nth(&accepted, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(test_nth(&accepted, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(
        test_nth(&accepted, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let rejected = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::EUR,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(
        rejected,
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        )),
    );

    let recovered = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        query(),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("public caller recovers after rejected quote");
    assert_eq!(recovered, accepted);
    assert_eq!(test_nth(&recovered, 0).subject(), "same-infinite-group");
    assert_eq!(
        test_nth(&recovered, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&recovered, 0).evidence(), evidence);
    assert_eq!(
        test_nth(&recovered, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(test_nth(&recovered, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(
        test_nth(&recovered, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
}

#[test]
fn infinite_retention_projection_does_not_reuse_stale_success_after_rejection() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let evidence = group_unlocked(None, Some(5), 100);
    let priced_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
    )
    .require("indexed CloudWatch storage quote");
    let rates = LogRates::from_quote(priced_quote, quantity, &region, FIXTURE_PERIOD)
        .require("typed quote authority");

    let accepted_assessments =
        assess_log_groups(&[("same-infinite-group", evidence)], policy(), rates)
            .require("bounded accepted evidence");
    let accepted = project_savings(&accepted_assessments, FIXTURE_PERIOD)
        .require("bounded accepted projection");
    assert_eq!(accepted.len(), 2);
    assert_eq!(test_nth(&accepted, 0).subject(), "same-infinite-group");
    assert_eq!(
        test_nth(&accepted, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&accepted, 0).evidence(), evidence);
    assert_eq!(
        test_nth(&accepted, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(test_nth(&accepted, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(
        test_nth(&accepted, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let rejected_assessments =
        assess_log_groups(&[("same-infinite-group", evidence)], policy(), no_rates())
            .require("bounded rejected dependency");
    let rejected = project_savings(&rejected_assessments, FIXTURE_PERIOD)
        .require("bounded rejected projection");
    assert_eq!(rejected.len(), 2);
    assert_eq!(
        test_nth(&rejected, 0).subject(),
        test_nth(&accepted, 0).subject()
    );
    assert_eq!(
        test_nth(&rejected, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&rejected, 0).evidence(), evidence);
    assert_eq!(
        test_nth(&rejected, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::MissingRate))
    );
    assert_eq!(test_nth(&rejected, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(
        test_nth(&rejected, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let recovered_assessments =
        assess_log_groups(&[("same-infinite-group", evidence)], policy(), rates)
            .require("bounded recovered evidence");
    let recovered = project_savings(&recovered_assessments, FIXTURE_PERIOD)
        .require("bounded recovered projection");
    assert_eq!(recovered.len(), 2);
    assert_eq!(
        test_nth(&recovered, 0).subject(),
        test_nth(&accepted, 0).subject()
    );
    assert_eq!(
        test_nth(&recovered, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&recovered, 0).evidence(), evidence);
    assert_eq!(
        test_nth(&recovered, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(test_nth(&recovered, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(
        test_nth(&recovered, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
}

#[test]
fn quote_recovery_keeps_priced_evidence_bound_to_the_same_subject() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let evidence = group_unlocked(Some(365), Some(200), 100);
    let unavailable = quote_query(
        &region,
        Currency::EUR,
        PriceInstant::parse("2026-03-01").require("fixture instant"),
    );
    assert!(price_item_quantity(&index, unavailable, quantity).is_err());
    let unpriced = assess_log_groups(&[("same-log-group", evidence)], policy(), no_rates())
        .require("bounded missing-rate evidence");
    let unpriced =
        project_savings(&unpriced, FIXTURE_PERIOD).require("bounded unpriced projection");
    assert_eq!(test_nth(&unpriced, 1).subject(), "same-log-group");
    assert_eq!(test_nth(&unpriced, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&unpriced, 1).evidence(), evidence);
    assert_eq!(
        test_nth(&unpriced, 1).evidence_period(),
        evidence.observed_period
    );
    assert_eq!(
        test_nth(&unpriced, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::MissingRate))
    );

    let recovered_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
    )
    .require("resolved quote after rate recovery");
    assert_eq!(
        recovered_quote.priced().amount().scaled_units(),
        20_000_000_000
    );
    let recovery_rates = LogRates::from_quote(recovered_quote, quantity, &region, FIXTURE_PERIOD)
        .require("typed recovered price authority");
    let assessments = assess_log_groups(&[("same-log-group", evidence)], policy(), recovery_rates)
        .require("bounded recovered evidence");
    let projected = project_savings(&assessments, FIXTURE_PERIOD).require("bounded projection");
    assert_eq!(projected.len(), 2);
    assert_eq!(test_nth(&projected, 0).subject(), "same-log-group");
    assert_eq!(
        test_nth(&projected, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(
        test_nth(&projected, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(test_nth(&projected, 1).subject(), "same-log-group");
    assert_eq!(test_nth(&projected, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&projected, 1).evidence(), evidence);
    assert_eq!(
        test_nth(&projected, 1).evidence_period(),
        test_nth(&unpriced, 1).evidence_period()
    );
    assert_eq!(
        test_nth(&projected, 1).check(),
        test_nth(&unpriced, 1).check()
    );
    assert_eq!(
        test_nth(&projected, 1).subject(),
        test_nth(&unpriced, 1).subject()
    );
    assert_ne!(
        test_nth(&unpriced, 1).outcome(),
        test_nth(&projected, 1).outcome()
    );
    assert_eq!(test_nth(&projected, 1).evidence_period(), FIXTURE_PERIOD);
    assert_eq!(
        test_nth(&projected, 1).outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn infinite_retention_hygiene_is_not_a_savings_assessment() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
}

#[test]
fn zero_storage_infinite_retention_is_not_eligible() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 0),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn checked_scale_quotient_is_exact_for_nonnegative_cost_and_positive_scale() {
    for (cost, scale, expected) in [
        (0, 1, 0),
        (100, 10, 10),
        (101, 10, 10),
        (i128::MAX, 2, i128::MAX / 2),
    ] {
        assert_eq!(
            super::flux_core::checked_scale_quotient(cost, scale),
            Some(expected)
        );
    }
}

#[test]
fn stale_priced_when_inactive_beyond_lookback() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn infinite_retention_hygiene_is_independent_of_storage_threshold() {
    for (gib, threshold) in [(49, 100), (50, 0), (51, i128::MAX)] {
        let p = CloudWatchPolicy {
            retention_flag_threshold: threshold,
            ..policy()
        };
        let c = classify(
            CheckId::InfiniteLogRetention,
            group_unlocked(None, Some(5), gib),
            p,
            quote_rates(),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
        );
    }
}

#[test]
fn stale_threshold_exact_equality_prices_stale_storage() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 50),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100 * CLOUDWATCH_MONEY_SCALE,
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
    assert_eq!(
        c,
        Classification::BelowThreshold {
            monthly_cost: 98 * CLOUDWATCH_MONEY_SCALE
        }
    );
}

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
fn classifier_wrapper_returns_deployed_result_for_valid_boundary() {
    let rates = quote_rates();
    let policy = policy();
    let evidence = group_unlocked(Some(365), Some(200), 100);
    assert_eq!(
        super::priced_path(evidence, policy, rates),
        Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
    let at_boundary = group_unlocked(Some(365), Some(90), 100);
    assert_eq!(
        super::priced_path(at_boundary, policy, rates),
        Classification::NotEligible,
    );
    assert_eq!(
        super::priced_path(
            evidence,
            CloudWatchPolicy {
                stale_after_days: 201,
                ..policy
            },
            rates
        ),
        Classification::NotEligible,
    );
    assert_eq!(
        super::priced_path(group(Some(365), Some(200), 100, true), policy, rates),
        Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: None,
        }
    );
    assert_eq!(
        super::priced_path(stream(100), policy, rates),
        Classification::NotEligible,
    );
}

#[test]
fn group_exactly_at_lookback_is_active_not_stale() {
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
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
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
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn active_infinite_group_is_a_hygiene_finding_only() {
    let ev = group_unlocked(None, Some(10), 100);
    assert_eq!(
        classify(CheckId::InfiniteLogRetention, ev, policy(), quote_rates()),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
    assert_eq!(
        classify(CheckId::StaleBilledStorage, ev, policy(), quote_rates()),
        Classification::NotEligible
    );
}

#[test]
fn infinite_retention_hygiene_does_not_require_a_resolved_rate() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
}

#[test]
fn missing_rate_is_not_assessed_for_stale_check() {
    let c = classify(
        CheckId::StaleBilledStorage,
        group_unlocked(Some(365), Some(200), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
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
fn missing_ingestion_does_not_block_infinite_retention_hygiene() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, None, 100),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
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
fn quote_authority_rejects_mismatched_region_and_quantity() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let wrong_region = Region::parse("us-west-2").require("fixture region");
    let quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
    )
    .require("resolved CloudWatch quote");
    assert_eq!(
        LogRates::from_quote(quote, quantity, &wrong_region, FIXTURE_PERIOD),
        Err(LogRateResolutionError::InvalidQuoteAuthority),
    );
    let two_gib = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(20_000_000_000))
        .require("two GiB-month");
    let wrong_quantity_quote = price_item_quantity(
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        two_gib,
    )
    .require("resolved CloudWatch quote for two GiB-months");
    assert_eq!(
        LogRates::from_quote(wrong_quantity_quote, quantity, &region, FIXTURE_PERIOD),
        Err(LogRateResolutionError::InvalidQuoteAuthority),
    );
    let rates = quote_rates();
    assert_eq!(
        classify(
            CheckId::StaleBilledStorage,
            group_unlocked(Some(365), Some(200), 100),
            policy(),
            rates,
        ),
        Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn quote_bound_to_an_old_evidence_period_is_not_assessed() {
    let rates = quote_rates_for(FIXTURE_PERIOD - 1);
    let evidence = group_unlocked(Some(365), Some(200), 100);
    assert_eq!(
        classify(CheckId::StaleBilledStorage, evidence, policy(), rates),
        Classification::NotAssessed(NotAssessedReason::StaleRatePeriod),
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
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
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
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn infinite_retention_hygiene_does_not_price_storage() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), i128::MAX),
        policy(),
        quote_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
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

#[test]
fn hygiene_flag_alone_makes_no_savings_claim() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 100),
        policy(),
        no_rates(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
}

#[test]
fn zero_storage_is_not_eligible_for_infinite_retention_savings() {
    let c = classify(
        CheckId::InfiniteLogRetention,
        group_unlocked(None, Some(5), 0),
        policy(),
        quote_rates(),
    );
    assert_eq!(c, Classification::NotEligible);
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

#[test]
fn retention_lock_does_not_create_an_avoidable_storage_savings_claim() {
    let locked = group(None, Some(5), 100, true);
    assert_eq!(
        classify(
            CheckId::InfiniteLogRetention,
            locked,
            policy(),
            quote_rates()
        ),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
    let locked_stale = group(Some(365), Some(200), 100, true);
    assert_eq!(
        classify(
            CheckId::StaleBilledStorage,
            locked_stale,
            policy(),
            quote_rates()
        ),
        Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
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
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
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
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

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
    assert!(infinite.aws_source.contains("retentionInDays"));
    assert!(infinite.aws_source.contains("storedBytes"));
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
    assert!(stale.aws_source.contains("storedBytes"));
    assert!(stale.evidenced_signal.contains("strictly older"));
    assert_eq!(stale.stale_days_threshold, LOOKBACK);
    assert_eq!(stale.lookback_days, LOOKBACK);
    assert_eq!(stale.remediation, Remediation::DeleteStaleGroup);
    assert!(stale.exclusions.contains("active"));
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_ne!(test_nth(&CHECK_TABLE, 0).id, test_nth(&CHECK_TABLE, 1).id);
}

#[test]
fn stale_threshold_rows_use_the_ninety_day_lookback() {
    assert_eq!(
        spec_for(CheckId::StaleBilledStorage).stale_days_threshold,
        90
    );
    assert_eq!(spec_for(CheckId::StaleBilledStorage).lookback_days, 90);
    assert_eq!(
        spec_for(CheckId::InfiniteLogRetention).remediation,
        Remediation::SetRetention
    );
}

#[test]
fn consumer_emits_one_item_per_subject_and_id() {
    let rows = [
        ("log-1", group_unlocked(None, Some(5), 100)),
        ("log-1", group_unlocked(None, Some(5), 100)),
    ];
    let out = assess_log_groups(&rows, policy(), quote_rates()).require("bounded rows");
    assert_eq!(out.len(), 2);
    assert_eq!(test_nth(&out, 0).subject(), "log-1");
    assert_eq!(test_nth(&out, 0).check(), CheckId::InfiniteLogRetention);
    assert_eq!(
        test_nth(&out, 0).classification(),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
    assert_eq!(test_nth(&out, 1).subject(), "log-1");
    assert_eq!(test_nth(&out, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&out, 1).evidence(), test_nth(&rows, 0).1);
    assert_eq!(
        test_nth(&out, 1).classification(),
        Classification::NotEligible
    );
}

#[test]
fn consumer_rejects_conflicting_evidence_without_savings() {
    let rows = [
        ("log-1", group_unlocked(None, Some(5), 100)),
        ("log-1", group_unlocked(None, Some(5), 200)),
    ];
    let out = assess_log_groups(&rows, policy(), quote_rates()).require("bounded rows");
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
    let out = assess_log_groups(&rows, policy(), quote_rates()).require("bounded rows");
    assert_eq!(out.len(), 4);
    assert_eq!(
        test_nth(&out, 0).classification(),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
    assert_eq!(
        test_nth(&out, 1).classification(),
        Classification::NotEligible
    );
    assert_eq!(test_nth(&out, 1).subject(), "log-1");
    assert_eq!(test_nth(&out, 1).evidence(), test_nth(&rows, 0).1);
    assert_eq!(
        test_nth(&out, 2).classification(),
        Classification::NotEligible
    );
    assert_eq!(
        test_nth(&out, 3).classification(),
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
    let out = assess_log_groups(&[], policy(), quote_rates()).require("bounded rows");
    assert!(out.is_empty());
}

#[test]
fn consumer_locked_group_has_no_avoidable_storage_savings() {
    let rows = [("log-1", group(None, Some(5), 100, true))];
    let out = assess_log_groups(&rows, policy(), quote_rates()).require("bounded rows");
    assert_eq!(out.len(), 2);
    assert_eq!(
        test_nth(&out, 0).classification(),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
}

#[test]
fn rate_and_evidence_must_share_the_same_period() {
    let evidence = LogGroupEvidence {
        observed_period: 8,
        ..group_unlocked(None, Some(5), 100)
    };
    let rates = quote_rates();
    assert_eq!(
        classify(CheckId::InfiniteLogRetention, evidence, policy(), rates),
        Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    );
    assert_eq!(
        classify(CheckId::StaleBilledStorage, evidence, policy(), rates),
        Classification::NotAssessed(NotAssessedReason::StaleRatePeriod)
    );
}

#[test]
fn savings_projection_prices_only_the_matching_period_and_keeps_reasons() {
    let current = [
        Assessment {
            subject: "current-log",
            check: CheckId::InfiniteLogRetention,
            evidence: group_unlocked(None, Some(5), 100),
            evidence_period: 7,
            classification: Classification::NotAssessed(
                NotAssessedReason::AvoidableStorageNotProven,
            ),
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
                monthly_savings: 400 * CLOUDWATCH_MONEY_SCALE,
                remediation: Some(Remediation::DeleteStaleGroup),
            },
        },
        Assessment {
            subject: "unknown-log",
            check: CheckId::StaleBilledStorage,
            evidence: group_unlocked(Some(365), Some(200), 100),
            evidence_period: 7,
            classification: Classification::NotAssessed(NotAssessedReason::MissingRate),
        },
    ];
    let projected = project_savings(&current, 7).require("bounded projection");
    assert_eq!(projected.len(), current.len());
    assert_eq!(test_nth(&projected, 0).subject(), "current-log");
    assert_eq!(
        test_nth(&projected, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(
        test_nth(&projected, 0).evidence(),
        test_nth(&current, 0).evidence()
    );
    assert_eq!(test_nth(&projected, 0).evidence_period(), 7);
    assert_eq!(
        test_nth(&projected, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(
        test_nth(&projected, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(test_nth(&projected, 2).subject(), "old-log");
    assert_eq!(test_nth(&projected, 2).evidence_period(), 6);
    assert_eq!(
        test_nth(&projected, 2).outcome(),
        SavingsOutcome::OutOfProjectionPeriod
    );
    assert_eq!(
        test_nth(&projected, 3).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::MissingRate))
    );

    let forged = Assessment {
        evidence: test_nth(&current, 0).evidence,
        evidence_period: 7,
        classification: Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::SetRetention),
        },
        ..*test_nth(&current, 0)
    };
    let forged_projection = project_savings(&[forged], 7).require("bounded projection");
    assert_eq!(
        test_nth(&forged_projection, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );

    let wrong_remediation = Assessment {
        check: CheckId::StaleBilledStorage,
        evidence: group_unlocked(Some(365), Some(200), 100),
        classification: Classification::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::SetRetention),
        },
        ..*test_nth(&current, 0)
    };
    let invalid_projection = project_savings(&[wrong_remediation], 7).require("bounded projection");
    assert_eq!(
        test_nth(&invalid_projection, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))
    );
}

#[test]
fn quote_consumer_rejects_unavailable_authority_and_binds_recovery() {
    let index = quote_index();
    let region = Region::parse("us-east-1").require("fixture region");
    let other_region = Region::parse("us-west-2").require("other fixture region");
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .require("one GiB-month");
    let evidence = group_unlocked(Some(365), Some(200), 100);
    let rows = [RegionalLogGroupEvidence {
        subject: "group-a",
        region: &region,
        evidence,
    }];
    let mismatch_rows = [RegionalLogGroupEvidence {
        subject: "group-a",
        region: &other_region,
        evidence,
    }];
    assert_eq!(
        assess_and_project_log_groups(
            &rows,
            policy(),
            &index,
            quote_query(
                &other_region,
                Currency::USD,
                PriceInstant::parse("2026-03-01").require("fixture instant"),
            ),
            quantity,
            &region,
            CloudWatchAssessmentPeriods {
                storage_rate: FIXTURE_PERIOD,
                projection: FIXTURE_PERIOD
            },
        ),
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority
        )),
    );
    let wrong_sku = [RateCandidate {
        sku: "unrelated-sku",
        dimension_code: "CW-LOG-STORAGE.ONDEMAND.GBMONTH",
    }];
    assert_eq!(
        assess_and_project_log_groups(
            &rows,
            policy(),
            &index,
            ItemRateQuery {
                candidates: &wrong_sku,
                ..quote_query(
                    &region,
                    Currency::USD,
                    PriceInstant::parse("2026-03-01").require("fixture instant"),
                )
            },
            quantity,
            &region,
            CloudWatchAssessmentPeriods {
                storage_rate: FIXTURE_PERIOD,
                projection: FIXTURE_PERIOD
            },
        ),
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority
        )),
    );

    assert_eq!(
        assess_and_project_log_groups(
            &mismatch_rows,
            policy(),
            &index,
            quote_query(
                &region,
                Currency::USD,
                PriceInstant::parse("2026-03-01").require("fixture instant"),
            ),
            quantity,
            &region,
            CloudWatchAssessmentPeriods {
                storage_rate: FIXTURE_PERIOD,
                projection: FIXTURE_PERIOD
            },
        ),
        Err(CloudWatchAssessmentError::RegionMismatch),
    );

    let recovered = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("complete consumer projection");
    assert_eq!(recovered.len(), 2);
    assert_eq!(test_nth(&recovered, 0).subject(), "group-a");
    assert_eq!(
        test_nth(&recovered, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(
        test_nth(&recovered, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(test_nth(&recovered, 1).subject(), "group-a");
    assert_eq!(test_nth(&recovered, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&recovered, 1).evidence(), evidence);
    assert_eq!(test_nth(&recovered, 1).evidence_period(), FIXTURE_PERIOD);
    assert_eq!(
        test_nth(&recovered, 1).outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
    let second_evidence = group_unlocked(None, Some(5), 100);
    let second_group = [RegionalLogGroupEvidence {
        subject: "group-b",
        region: &region,
        evidence: second_evidence,
    }];
    let both = [*test_nth(&rows, 0), *test_nth(&second_group, 0)];
    let separate = assess_and_project_log_groups(
        &both,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("independent subject projections");
    assert_eq!(separate.len(), 4);
    assert_eq!(test_nth(&separate, 1).subject(), "group-a");
    assert_eq!(test_nth(&separate, 1).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&separate, 3).subject(), "group-b");
    assert_eq!(test_nth(&separate, 2).subject(), "group-b");
    assert_eq!(
        test_nth(&separate, 2).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&separate, 2).evidence(), second_evidence);
    assert_eq!(
        test_nth(&separate, 2).authority().subject(),
        test_nth(&separate, 2).subject()
    );
    assert_eq!(
        test_nth(&separate, 2).authority().region(),
        test_nth(&separate, 2).region()
    );
    assert_eq!(
        test_nth(&separate, 2).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(test_nth(&separate, 3).subject(), "group-b");
    assert_eq!(test_nth(&separate, 3).check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&separate, 3).evidence(), second_evidence);
    assert_eq!(
        test_nth(&separate, 3).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(test_nth(&recovered, 1).region(), &region);
    let authority = test_nth(&recovered, 1).authority();
    assert_eq!(authority.subject(), test_nth(&recovered, 1).subject());
    assert_eq!(authority.region(), test_nth(&recovered, 1).region());
    assert_eq!(authority.partition(), Partition::Aws);
    assert_eq!(authority.currency(), Currency::USD);
    assert_eq!(authority.unit(), Unit::GBMonth);
    assert_eq!(
        authority.rate_date(),
        crate::prices::p01::PriceDate::parse("2026-01-01").require("fixture rate date"),
    );
    assert_eq!(authority.sku(), "CW-LOG-STORAGE");
    assert_eq!(
        authority.dimension_code(),
        "CW-LOG-STORAGE.ONDEMAND.GBMONTH"
    );
    assert_eq!(authority.rate_per_gib_month(), 2 * CLOUDWATCH_MONEY_SCALE);
    assert_eq!(
        authority.evidence_period(),
        test_nth(&recovered, 1).evidence_period()
    );
    let unavailable_currency = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::EUR,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(
        unavailable_currency,
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        )),
    );
    let expired = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2025-12-01").require("before effective date"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(expired, Err(CloudWatchAssessmentError::QuoteUnavailable));
    let stale_evidence = [RegionalLogGroupEvidence {
        subject: "group-a",
        region: &region,
        evidence: LogGroupEvidence {
            observed_period: FIXTURE_PERIOD + 1,
            ..evidence
        },
    }];
    let stale_period = assess_and_project_log_groups(
        &stale_evidence,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(
        stale_period,
        Err(CloudWatchAssessmentError::EvidencePeriodMismatch)
    );
    let wrong_projection_period = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD + 1,
        },
    );
    assert_eq!(
        wrong_projection_period,
        Err(CloudWatchAssessmentError::EvidencePeriodMismatch)
    );
    let quote_region_missing = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &other_region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &other_region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(
        quote_region_missing,
        Err(CloudWatchAssessmentError::RegionMismatch)
    );
    let no_rows = assess_and_project_log_groups(
        &[],
        policy(),
        &index,
        quote_query(
            &region,
            Currency::EUR,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    assert_eq!(
        no_rows,
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        )),
    );
    let recovered_after_rejections = assess_and_project_log_groups(
        &rows,
        policy(),
        &index,
        quote_query(
            &region,
            Currency::USD,
            PriceInstant::parse("2026-03-01").require("fixture instant"),
        ),
        quantity,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .require("valid quote recovers after rejected calls");
    assert_eq!(
        test_nth(&recovered_after_rejections, 1).subject(),
        test_nth(&recovered, 1).subject()
    );
    assert_eq!(
        test_nth(&recovered_after_rejections, 1).check(),
        test_nth(&recovered, 1).check()
    );
    assert_eq!(
        test_nth(&recovered_after_rejections, 1).evidence(),
        test_nth(&recovered, 1).evidence()
    );
    assert_eq!(
        test_nth(&recovered_after_rejections, 1).authority(),
        test_nth(&recovered, 1).authority()
    );
    assert_eq!(
        test_nth(&recovered_after_rejections, 1).outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        },
    );
}

#[test]
fn accepted_then_rejected_boundary_call_has_no_stale_projection() {
    let policy = policy();
    let infinite = group_unlocked(None, Some(5), 100);
    let accepted = assess_log_groups(&[("infinite", infinite)], policy, quote_rates())
        .require("bounded infinite-retention input");
    let accepted_savings =
        project_savings(&accepted, FIXTURE_PERIOD).require("bounded accepted projection");
    assert_eq!(accepted_savings.len(), CHECK_TABLE.len());
    assert_eq!(
        test_nth(&accepted_savings, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&accepted_savings, 0).evidence(), infinite);
    assert_eq!(
        test_nth(&accepted_savings, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
    assert_eq!(
        test_nth(&accepted_savings, 1).check(),
        CheckId::StaleBilledStorage
    );
    assert_eq!(test_nth(&accepted_savings, 1).evidence(), infinite);
    assert_eq!(
        test_nth(&accepted_savings, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let stale = group_unlocked(Some(365), Some(200), 100);
    let accepted = assess_log_groups(&[("stale", stale)], policy, quote_rates())
        .require("bounded stale-storage input");
    let accepted_savings =
        project_savings(&accepted, FIXTURE_PERIOD).require("bounded accepted projection");
    assert_eq!(
        test_nth(&accepted_savings, 0).check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(test_nth(&accepted_savings, 0).evidence(), stale);
    assert_eq!(
        test_nth(&accepted_savings, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(
        test_nth(&accepted_savings, 1).check(),
        CheckId::StaleBilledStorage
    );
    assert_eq!(test_nth(&accepted_savings, 1).evidence(), stale);
    assert_eq!(
        test_nth(&accepted_savings, 1).outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );

    let rejected = LogGroupEvidence {
        observed_period: FIXTURE_PERIOD + 1,
        ..stale
    };
    let rejected_assessments = assess_log_groups(&[("stale", rejected)], policy, quote_rates())
        .require("bounded rejected input");
    let rejected_savings = project_savings(&rejected_assessments, FIXTURE_PERIOD + 1)
        .require("bounded rejected projection");
    assert_eq!(rejected_savings.len(), CHECK_TABLE.len());
    assert_eq!(
        test_nth(&rejected_savings, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(
        test_nth(&rejected_savings, 1).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::StaleRatePeriod
        ))
    );

    let stale_projection =
        project_savings(&rejected_assessments, FIXTURE_PERIOD).require("stale evidence projection");
    assert_eq!(
        test_nth(&stale_projection, 0).outcome(),
        SavingsOutcome::OutOfProjectionPeriod
    );
    assert_eq!(
        test_nth(&stale_projection, 1).outcome(),
        SavingsOutcome::OutOfProjectionPeriod
    );

    let recovered = assess_log_groups(&[("stale", stale)], policy, quote_rates())
        .require("bounded recovered input");
    let recovered_savings =
        project_savings(&recovered, FIXTURE_PERIOD).require("bounded recovered projection");
    assert_eq!(recovered_savings, accepted_savings);
    assert_eq!(
        test_nth(&recovered_savings, 1).outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );
}

#[test]
fn savings_projection_rejects_forged_retention_savings_but_preserves_stale_boundary() {
    let locked = group(None, Some(5), 100, true);
    let assessments = assess_log_groups(&[("log", locked)], policy(), quote_rates())
        .require("bounded consumer input");
    let projected =
        project_savings(&assessments, FIXTURE_PERIOD).require("bounded savings projection");
    assert_eq!(projected.len(), CHECK_TABLE.len());
    assert_eq!(
        test_nth(&projected, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );

    let unlocked = group(None, Some(5), 100, false);
    let assessments = assess_log_groups(&[("log", unlocked)], policy(), quote_rates())
        .require("bounded consumer input");
    let projected =
        project_savings(&assessments, FIXTURE_PERIOD).require("bounded savings projection");
    assert_eq!(
        test_nth(&projected, 0).outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC10D_0101),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_policy_projection_matches_independent_cloudwatch_signal_oracle(
        gib in 0_i128..=120,
        observation in 0_i128..=140,
    ) {
        let index = prop_try!(ingest_offer_file(
            Partition::Aws,
            prop_try!(Region::parse("us-east-1")),
            QUOTED_LOG_OFFER,
        ));
        let region = prop_try!(Region::parse("us-east-1"));
        let quantity = prop_try!(UsageQuantity::new(
            Unit::GBMonth,
            DecimalScaled::from_scaled(CLOUDWATCH_MONEY_SCALE),
        ));
        for mode in 0_u8..4 {
            let (evidence, expected_infinite, expected_stale) = match mode {
                0 => {
                    let evidence = group_unlocked(None, Some(5), gib);
                    let expected = if gib == 0 {
                        SavingsOutcome::Unpriced(Classification::NotEligible)
                    } else {
                        SavingsOutcome::Unpriced(Classification::NotAssessed(
                            NotAssessedReason::AvoidableStorageNotProven,
                        ))
                    };
                    (evidence, expected, SavingsOutcome::Unpriced(Classification::NotEligible))
                }
                1 => {
                    let days_ago = LOOKBACK + 1 + observation % 50;
                    let evidence = group_unlocked(Some(365), Some(days_ago), gib);
                    let cost = gib * 20_000_000_000;
                    let expected = if cost >= 1_000_000_000_000 {
                        SavingsOutcome::Priced {
                            monthly_savings: cost,
                            remediation: Some(Remediation::DeleteStaleGroup),
                        }
                    } else {
                        SavingsOutcome::Unpriced(Classification::BelowThreshold {
                            monthly_cost: cost,
                        })
                    };
                    (evidence, SavingsOutcome::Unpriced(Classification::NotEligible), expected)
                }
                2 => {
                    let days_ago = observation % (LOOKBACK + 1);
                    let evidence = group_unlocked(Some(365), Some(days_ago), gib);
                    (
                        evidence,
                        SavingsOutcome::Unpriced(Classification::NotEligible),
                        SavingsOutcome::Unpriced(Classification::NotEligible),
                    )
                }
                _ => {
                    let evidence = group_unlocked(Some(365), None, gib);
                    (
                        evidence,
                        SavingsOutcome::Unpriced(Classification::NotEligible),
                        SavingsOutcome::Unpriced(Classification::NotAssessed(
                            NotAssessedReason::MissingObservation,
                        )),
                    )
                }
            };
            let rows = [RegionalLogGroupEvidence {
                subject: "property-log-group",
                region: &region,
                evidence,
            }];
            let projected = assess_and_project_log_groups(
                &rows,
                policy(),
                &index,
                quote_query(
                    &region,
                    Currency::USD,
                    prop_try!(PriceInstant::parse("2026-03-01")),
                ),
                quantity,
                &region,
        CloudWatchAssessmentPeriods { storage_rate: FIXTURE_PERIOD, projection: FIXTURE_PERIOD },
            );
            let projected = prop_try!(projected);

            prop_assert_eq!(projected.len(), 2);
            prop_assert_eq!(test_nth(&projected, 0).subject(), "property-log-group");
            prop_assert_eq!(test_nth(&projected, 0).check(), CheckId::InfiniteLogRetention);
            prop_assert_eq!(test_nth(&projected, 0).evidence(), evidence);
            prop_assert_eq!(test_nth(&projected, 0).evidence_period(), FIXTURE_PERIOD);
            prop_assert_eq!(
                test_nth(&projected, 0).authority().subject(),
                test_nth(&projected, 0).subject()
            );
            prop_assert_eq!(test_nth(&projected, 0).outcome(), expected_infinite);
            prop_assert_eq!(test_nth(&projected, 1).subject(), "property-log-group");
            prop_assert_eq!(test_nth(&projected, 1).check(), CheckId::StaleBilledStorage);
            prop_assert_eq!(test_nth(&projected, 1).evidence(), evidence);
            prop_assert_eq!(test_nth(&projected, 1).evidence_period(), FIXTURE_PERIOD);
            prop_assert_eq!(
                test_nth(&projected, 1).authority().subject(),
                test_nth(&projected, 1).subject()
            );
            prop_assert_eq!(test_nth(&projected, 1).outcome(), expected_stale);
        }
    }
}

#[test]
fn savings_projection_deduplicates_identical_rows_and_fails_closed_on_conflicts() {
    let valid = Assessment {
        subject: "log",
        check: CheckId::InfiniteLogRetention,
        evidence: group_unlocked(None, Some(5), 100),
        evidence_period: 7,
        classification: Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven),
    };
    let identical = project_savings(&[valid, valid], 7).require("bounded projection");
    assert_eq!(identical.len(), 1);
    assert_eq!(test_nth(&identical, 0).subject(), valid.subject);
    assert_eq!(test_nth(&identical, 0).evidence(), valid.evidence);
    assert_eq!(
        test_nth(&identical, 0).evidence_period(),
        valid.evidence_period
    );
    assert_eq!(test_nth(&identical, 0).check(), valid.check);
    assert_eq!(
        test_nth(&identical, 0).outcome,
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven
        ))
    );

    let conflict = Assessment {
        evidence: group_unlocked(Some(365), Some(5), 100),
        evidence_period: valid.evidence_period,
        ..valid
    };
    let failed_closed = project_savings(&[valid, conflict], 7).require("bounded projection");
    assert_eq!(failed_closed.len(), 1);
    assert_eq!(
        test_nth(&failed_closed, 0).outcome,
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))
    );
}

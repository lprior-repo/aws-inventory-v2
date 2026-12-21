//! External regressions for the public CloudWatch assessment consumer.
//!
//! These scenarios deliberately use the public quote-ingestion, assessment,
//! and savings-projection boundaries rather than the module's private tests.

use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate, price_item_quantity};
use inventory_assessment::waste::wcloudwatch01::{
    CHECK_TABLE_LEN, CLOUDWATCH_MONEY_SCALE, CheckId, Classification, CloudWatchAssessmentError,
    CloudWatchPolicy, FIXTURE_PERIOD, LogGroupEvidence, LogRateResolutionError, LogRates,
    RegionalLogGroupEvidence, RegionalSavingsItem, Remediation, ResourceKind, SavingsItem,
    SavingsOutcome, assess_and_project_log_groups, assess_log_groups, project_savings,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const QUOTED_LOG_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"CW-LOG-STORAGE":{"sku":"CW-LOG-STORAGE","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-LOG-STORAGE":{"CW-LOG-STORAGE.ONDEMAND":{"sku":"CW-LOG-STORAGE","offerTermCode":"ONDEMAND","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"CW-LOG-STORAGE.ONDEMAND.GBMONTH":{"rateCode":"CW-LOG-STORAGE.ONDEMAND.GBMONTH","description":"CloudWatch Logs storage fixture","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.00"}}}}}}}}"#;
const FRACTIONAL_LOG_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"CW-LOG-STORAGE":{"sku":"CW-LOG-STORAGE","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-LOG-STORAGE":{"CW-LOG-STORAGE.ONDEMAND":{"sku":"CW-LOG-STORAGE","offerTermCode":"ONDEMAND","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"CW-LOG-STORAGE.ONDEMAND.GBMONTH":{"rateCode":"CW-LOG-STORAGE.ONDEMAND.GBMONTH","description":"CloudWatch Logs storage fractional fixture","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.03"}}}}}}}}"#;

fn group(
    retention_in_days: Option<i128>,
    last_ingestion_days_ago: Option<i128>,
    storage_gib: i128,
) -> LogGroupEvidence {
    LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days,
        last_ingestion_days_ago,
        storage_gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    }
}

fn quantity() -> UsageQuantity {
    UsageQuantity::new(
        Unit::GBMonth,
        DecimalScaled::from_scaled(CLOUDWATCH_MONEY_SCALE),
    )
    .expect("one GiB-month quantity")
}

fn query(region: &Region, currency: Currency) -> ItemRateQuery<'_> {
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
        at: PriceInstant::parse("2026-03-01").expect("fixture price instant"),
        tier: 0,
    }
}

fn index(offer: &[u8]) -> PriceIndex {
    let region = Region::parse("us-east-1").expect("fixture region");
    ingest_offer_file(Partition::Aws, region, offer).expect("valid CloudWatch offer fixture")
}

fn rates(index: &PriceIndex, region: &Region) -> LogRates {
    let quote = price_item_quantity(index, query(region, Currency::USD), quantity())
        .expect("indexed CloudWatch quote");
    LogRates::from_quote(quote, quantity(), region, FIXTURE_PERIOD)
        .expect("typed CloudWatch quote authority")
}

fn combined_projection<'a>(
    rows: &[RegionalLogGroupEvidence<'a>],
    index: &PriceIndex,
    region: &'a Region,
    currency: Currency,
) -> Result<Vec<RegionalSavingsItem<'a>>, CloudWatchAssessmentError> {
    assess_and_project_log_groups(
        rows,
        CloudWatchPolicy::default_policy(),
        index,
        query(region, currency),
        quantity(),
        region,
        FIXTURE_PERIOD,
        FIXTURE_PERIOD,
    )
}

fn consumer_projection<'a>(
    rows: &[(&'a str, LogGroupEvidence)],
    rates: LogRates,
) -> Vec<SavingsItem<'a>> {
    let assessments = assess_log_groups(rows, CloudWatchPolicy::default_policy(), rates)
        .expect("bounded CloudWatch evidence");
    project_savings(&assessments, FIXTURE_PERIOD).expect("bounded CloudWatch savings projection")
}

fn assert_no_priced(items: &[SavingsItem<'_>]) {
    assert!(
        items
            .iter()
            .all(|item| matches!(item.outcome(), SavingsOutcome::Unpriced(_)))
    );
}

fn assert_no_priced_regional(items: &[RegionalSavingsItem<'_>]) {
    assert!(
        items
            .iter()
            .all(|item| matches!(item.outcome(), SavingsOutcome::Unpriced(_)))
    );
}

#[test]
fn public_infinite_retention_valid_repeat_adverse_and_recovery() {
    let index = index(QUOTED_LOG_OFFER);
    let region = Region::parse("us-east-1").expect("fixture region");
    let evidence = group(None, Some(5), 100);
    let subject = "infinite-integration-log";
    let rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence,
    }];

    let accepted = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("accepted infinite-retention quote");
    assert_eq!(accepted.len(), CHECK_TABLE_LEN);
    assert_eq!(accepted[0].subject(), subject);
    assert_eq!(accepted[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(accepted[0].evidence(), evidence);
    assert_eq!(accepted[0].evidence_period(), FIXTURE_PERIOD);
    assert_eq!(accepted[0].authority().subject(), subject);
    assert_eq!(accepted[0].authority().rate_per_gib_month(), 20_000_000_000);
    assert_eq!(
        accepted[0].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::SetRetention),
        }
    );
    assert_eq!(accepted[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(
        accepted[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );

    let repeated = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("repeated accepted quote");
    assert_eq!(repeated, accepted);

    let resolved_rates = rates(&index, &region);
    let consumer = consumer_projection(&[(subject, evidence)], resolved_rates);
    assert_eq!(consumer.len(), CHECK_TABLE_LEN);
    assert_eq!(consumer[0].outcome(), accepted[0].outcome());
    assert_eq!(consumer[1].outcome(), accepted[1].outcome());

    // A missing pricing dependency invalidates the new projection, not the
    // previously accepted result.
    let rejected =
        consumer_projection(&[(subject, evidence)], LogRates::unresolved(FIXTURE_PERIOD));
    assert_eq!(rejected.len(), CHECK_TABLE_LEN);
    assert_eq!(rejected[0].evidence(), evidence);
    assert_eq!(
        rejected[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::MissingRate
        ))
    );
    assert_no_priced(&rejected);

    let rejected_quote = combined_projection(&rows, &index, &region, Currency::EUR);
    assert_eq!(
        rejected_quote,
        Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority
        ))
    );

    // Finite retention is an active counterexample for the infinite check.
    let finite_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: group(Some(365), Some(5), 100),
    }];
    let finite = combined_projection(&finite_rows, &index, &region, Currency::USD)
        .expect("finite-retention counterexample");
    assert_eq!(
        finite[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_no_priced_regional(&finite);

    let recovered = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("recovered infinite-retention quote");
    assert_eq!(recovered, accepted);
    let recovered_consumer = consumer_projection(&[(subject, evidence)], resolved_rates);
    assert_eq!(recovered_consumer, consumer);
}

#[test]
fn public_stale_billed_fractional_rate_adverse_and_recovery() {
    let index = index(FRACTIONAL_LOG_OFFER);
    let region = Region::parse("us-east-1").expect("fixture region");
    let evidence = group(Some(365), Some(200), 4_000);
    let subject = "stale-integration-log";
    let rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence,
    }];

    let accepted = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("accepted fractional CloudWatch quote");
    assert_eq!(accepted.len(), CHECK_TABLE_LEN);
    assert_eq!(accepted[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(
        accepted[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(accepted[1].subject(), subject);
    assert_eq!(accepted[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(accepted[1].evidence(), evidence);
    assert_eq!(accepted[1].evidence_period(), FIXTURE_PERIOD);
    assert_eq!(accepted[1].authority().subject(), subject);
    assert_eq!(accepted[1].authority().rate_per_gib_month(), 300_000_000);
    assert_eq!(
        accepted[1].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 120 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );

    let repeated = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("repeated fractional quote");
    assert_eq!(repeated, accepted);
    let resolved_rates = rates(&index, &region);
    let consumer = consumer_projection(&[(subject, evidence)], resolved_rates);
    assert_eq!(consumer.len(), CHECK_TABLE_LEN);
    assert_eq!(consumer[0].outcome(), accepted[0].outcome());
    assert_eq!(consumer[1].outcome(), accepted[1].outcome());

    // Removing the observation interval makes the stale ID unknown and emits
    // no savings, including no stale successful projection from the valid call.
    let missing_observation = group(Some(365), None, 4_000);
    let adverse_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: missing_observation,
    }];
    let adverse = combined_projection(&adverse_rows, &index, &region, Currency::USD)
        .expect("missing observation remains an explicit unpriced result");
    assert_eq!(adverse.len(), CHECK_TABLE_LEN);
    assert_eq!(adverse[1].evidence(), missing_observation);
    assert_eq!(
        adverse[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::MissingObservation
        ))
    );
    assert_no_priced_regional(&adverse);

    // Exactly ninety days is active, not strictly stale.
    let active_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: group(Some(365), Some(90), 4_000),
    }];
    let active = combined_projection(&active_rows, &index, &region, Currency::USD)
        .expect("active counterexample");
    assert_eq!(
        active[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_no_priced_regional(&active);

    let recovered = combined_projection(&rows, &index, &region, Currency::USD)
        .expect("recovered stale-storage quote");
    assert_eq!(recovered, accepted);
    let recovered_consumer = consumer_projection(&[(subject, evidence)], resolved_rates);
    assert_eq!(recovered_consumer, consumer);
}

#[test]
fn public_consumer_thresholds_duplicates_and_locked_guidance() {
    let index = index(QUOTED_LOG_OFFER);
    let region = Region::parse("us-east-1").expect("fixture region");
    let resolved_rates = rates(&index, &region);
    let cases = [
        (
            group(None, Some(5), 49),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Unpriced(Classification::BelowThreshold {
                monthly_cost: 98 * CLOUDWATCH_MONEY_SCALE,
            }),
        ),
        (
            group(None, Some(5), 50),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Priced {
                monthly_savings: 100 * CLOUDWATCH_MONEY_SCALE,
                remediation: Some(Remediation::SetRetention),
            },
        ),
        (
            group(None, Some(5), 51),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Priced {
                monthly_savings: 102 * CLOUDWATCH_MONEY_SCALE,
                remediation: Some(Remediation::SetRetention),
            },
        ),
        (
            group(Some(365), Some(200), 49),
            CheckId::StaleBilledStorage,
            SavingsOutcome::Unpriced(Classification::BelowThreshold {
                monthly_cost: 98 * CLOUDWATCH_MONEY_SCALE,
            }),
        ),
        (
            group(Some(365), Some(200), 50),
            CheckId::StaleBilledStorage,
            SavingsOutcome::Priced {
                monthly_savings: 100 * CLOUDWATCH_MONEY_SCALE,
                remediation: Some(Remediation::DeleteStaleGroup),
            },
        ),
        (
            group(Some(365), Some(200), 51),
            CheckId::StaleBilledStorage,
            SavingsOutcome::Priced {
                monthly_savings: 102 * CLOUDWATCH_MONEY_SCALE,
                remediation: Some(Remediation::DeleteStaleGroup),
            },
        ),
    ];

    for (evidence, check, expected) in cases {
        let projected = consumer_projection(&[("threshold-log", evidence)], resolved_rates);
        assert_eq!(projected.len(), CHECK_TABLE_LEN);
        let position = match check {
            CheckId::InfiniteLogRetention => 0,
            CheckId::StaleBilledStorage => 1,
        };
        assert_eq!(projected[position].check(), check);
        assert_eq!(projected[position].evidence(), evidence);
        assert_eq!(projected[position].outcome(), expected);
    }

    let duplicate = group(None, Some(5), 100);
    let identical = consumer_projection(
        &[("duplicate-log", duplicate), ("duplicate-log", duplicate)],
        resolved_rates,
    );
    assert_eq!(identical.len(), CHECK_TABLE_LEN);
    assert_eq!(identical[0].subject(), "duplicate-log");
    assert_eq!(identical[1].subject(), "duplicate-log");
    assert_eq!(identical[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(identical[1].check(), CheckId::StaleBilledStorage);

    let conflicting = consumer_projection(
        &[
            ("conflict-log", duplicate),
            ("conflict-log", group(Some(365), Some(5), 100)),
        ],
        resolved_rates,
    );
    assert_eq!(conflicting.len(), CHECK_TABLE_LEN);
    assert!(conflicting.iter().all(|item| item.outcome()
        == SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::ConflictingEvidence
        ))));
    assert_no_priced(&conflicting);

    let mut locked_infinite = group(None, Some(5), 100);
    locked_infinite.retention_locked = true;
    let locked = consumer_projection(&[("locked-infinite", locked_infinite)], resolved_rates);
    assert_eq!(
        locked[0].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: None,
        }
    );

    let mut locked_stale = group(Some(365), Some(200), 100);
    locked_stale.retention_locked = true;
    let locked = consumer_projection(&[("locked-stale", locked_stale)], resolved_rates);
    assert_eq!(
        locked[1].outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: None,
        }
    );
}

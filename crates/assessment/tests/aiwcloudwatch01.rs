use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate, price_item_quantity};
use inventory_assessment::waste::wcloudwatch01::{
    CHECK_TABLE_LEN, CLOUDWATCH_MONEY_SCALE, CheckId, Classification, CloudWatchAssessmentError,
    CloudWatchAssessmentPeriods, CloudWatchPolicy, FIXTURE_PERIOD, LogGroupEvidence,
    LogRateResolutionError, LogRates, NotAssessedReason, RegionalLogGroupEvidence,
    RegionalSavingsItem, Remediation, ResourceKind, SavingsItem, SavingsOutcome,
    assess_and_project_log_groups, assess_log_groups, project_savings,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

fn test_nth<T>(items: &[T], index: usize) -> Result<&T, String> {
    items
        .get(index)
        .ok_or_else(|| format!("missing test item at position {index}"))
}

trait TestRequire<T> {
    fn require(self, message: &str) -> Result<T, String>;
}

impl<T, E: std::fmt::Debug> TestRequire<T> for Result<T, E> {
    fn require(self, message: &str) -> Result<T, String> {
        self.map_err(|error| format!("{message}: {error:?}"))
    }
}

fn test_assert_eq<T: std::fmt::Debug + PartialEq>(
    left: &T,
    right: &T,
    expression: &str,
) -> Result<(), String> {
    if left == right {
        Ok(())
    } else {
        Err(format!(
            "assertion failed: {expression}; left: {left:?}, right: {right:?}"
        ))
    }
}

fn test_assert(condition: bool, expression: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("assertion failed: {expression}"))
    }
}

macro_rules! assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        test_assert_eq(&$left, &$right, stringify!($left == $right))?;
    }};
}

macro_rules! assert {
    ($condition:expr $(,)?) => {{
        test_assert($condition, stringify!($condition))?;
    }};
}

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

fn quantity() -> Result<UsageQuantity, String> {
    UsageQuantity::new(
        Unit::GBMonth,
        DecimalScaled::from_scaled(CLOUDWATCH_MONEY_SCALE),
    )
    .require("one GiB-month quantity")
}

fn query(region: &Region, currency: Currency) -> Result<ItemRateQuery<'_>, String> {
    const CANDIDATES: &[RateCandidate<'static>] = &[RateCandidate {
        sku: "CW-LOG-STORAGE",
        dimension_code: "CW-LOG-STORAGE.ONDEMAND.GBMONTH",
    }];
    const DIMENSIONS: &[(&str, &str)] = &[
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonCloudWatch"),
    ];
    Ok(ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: "AmazonCloudWatch",
        dimensions: DIMENSIONS,
        candidates: CANDIDATES,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency,
        at: PriceInstant::parse("2026-03-01").require("fixture price instant")?,
        tier: 0,
    })
}

fn index(offer: &[u8]) -> Result<PriceIndex, String> {
    let region = Region::parse("us-east-1").require("fixture region")?;
    ingest_offer_file(Partition::Aws, region, offer).require("valid CloudWatch offer fixture")
}

fn rates(index: &PriceIndex, region: &Region) -> Result<LogRates, String> {
    let quantity = quantity()?;
    let query = query(region, Currency::USD)?;
    let quote = price_item_quantity(index, query, quantity).require("indexed CloudWatch quote")?;
    LogRates::from_quote(quote, quantity, region, FIXTURE_PERIOD)
        .require("typed CloudWatch quote authority")
}

fn combined_projection<'a>(
    rows: &[RegionalLogGroupEvidence<'a>],
    index: &PriceIndex,
    region: &'a Region,
    currency: Currency,
) -> Result<Vec<RegionalSavingsItem<'a>>, String> {
    assess_and_project_log_groups(
        rows,
        CloudWatchPolicy::default_policy(),
        index,
        query(region, currency)?,
        quantity()?,
        region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    )
    .map_err(|error| format!("CloudWatch assessment: {error:?}"))
}

fn consumer_projection<'a>(
    rows: &[(&'a str, LogGroupEvidence)],
    rates: LogRates,
) -> Result<Vec<SavingsItem<'a>>, String> {
    let assessments = assess_log_groups(rows, CloudWatchPolicy::default_policy(), rates)
        .require("bounded CloudWatch evidence")?;
    project_savings(&assessments, FIXTURE_PERIOD).require("bounded CloudWatch savings projection")
}

fn assert_no_priced(items: &[SavingsItem<'_>]) -> Result<(), String> {
    if items
        .iter()
        .all(|item| matches!(item.outcome(), SavingsOutcome::Unpriced(_)))
    {
        Ok(())
    } else {
        Err("expected savings items to remain unpriced".to_owned())
    }
}

fn assert_no_priced_regional(items: &[RegionalSavingsItem<'_>]) -> Result<(), String> {
    if items
        .iter()
        .all(|item| matches!(item.outcome(), SavingsOutcome::Unpriced(_)))
    {
        Ok(())
    } else {
        Err("expected regional savings items to remain unpriced".to_owned())
    }
}

#[test]
fn public_infinite_retention_valid_repeat_adverse_and_recovery() -> Result<(), String> {
    let index = index(QUOTED_LOG_OFFER)?;
    let region = Region::parse("us-east-1").require("fixture region")?;
    let evidence = group(None, Some(5), 100);
    let subject = "infinite-integration-log";
    let rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence,
    }];

    let accepted = combined_projection(&rows, &index, &region, Currency::USD)
        .require("accepted infinite-retention quote")?;
    if accepted.len() != CHECK_TABLE_LEN {
        return Err("accepted quote has unexpected check count".to_owned());
    }
    if test_nth(&accepted, 0)?.subject() != subject
        || test_nth(&accepted, 0)?.check() != CheckId::InfiniteLogRetention
        || test_nth(&accepted, 0)?.evidence() != evidence
        || test_nth(&accepted, 0)?.evidence_period() != FIXTURE_PERIOD
    {
        return Err("accepted infinite-retention result identity mismatch".to_owned());
    }
    assert_eq!(test_nth(&accepted, 0)?.authority().subject(), subject);
    if test_nth(&accepted, 0)?.authority().rate_per_gib_month() != 20_000_000_000 {
        return Err("accepted infinite-retention quote has unexpected rate".to_owned());
    }
    if test_nth(&accepted, 0)?.outcome()
        != SavingsOutcome::Unpriced(Classification::NotAssessed(
            NotAssessedReason::AvoidableStorageNotProven,
        ))
    {
        return Err("accepted infinite-retention result made unsupported savings claim".to_owned());
    }
    if test_nth(&accepted, 1)?.check() != CheckId::StaleBilledStorage
        || test_nth(&accepted, 1)?.outcome()
            != SavingsOutcome::Unpriced(Classification::NotEligible)
    {
        return Err("active group incorrectly met the stale-storage check".to_owned());
    }

    let repeated = combined_projection(&rows, &index, &region, Currency::USD)
        .require("repeated accepted quote")?;
    if repeated != accepted {
        return Err("repeated quote differs from first result".to_owned());
    }

    let resolved_rates = rates(&index, &region)?;
    let consumer = consumer_projection(&[(subject, evidence)], resolved_rates)?;
    if consumer.len() != CHECK_TABLE_LEN {
        return Err("consumer projection has unexpected check count".to_owned());
    }
    assert_eq!(
        test_nth(&consumer, 0)?.outcome(),
        test_nth(&accepted, 0)?.outcome()
    );
    assert_eq!(
        test_nth(&consumer, 1)?.outcome(),
        test_nth(&accepted, 1)?.outcome()
    );

    let rejected =
        consumer_projection(&[(subject, evidence)], LogRates::unresolved(FIXTURE_PERIOD))?;
    if rejected.len() != CHECK_TABLE_LEN {
        return Err("rejected consumer projection has unexpected check count".to_owned());
    }
    if test_nth(&rejected, 0)?.evidence() != evidence {
        return Err("rejected result lost its evidence".to_owned());
    }
    assert_eq!(
        test_nth(&rejected, 0)?.outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::MissingRate
        ))
    );
    assert_no_priced(&rejected)?;

    let rejected_quote = assess_and_project_log_groups(
        &rows,
        CloudWatchPolicy::default_policy(),
        &index,
        query(&region, Currency::EUR)?,
        quantity()?,
        &region,
        CloudWatchAssessmentPeriods {
            storage_rate: FIXTURE_PERIOD,
            projection: FIXTURE_PERIOD,
        },
    );
    if rejected_quote
        != Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        ))
    {
        return Err("expected invalid currency to reject quote authority".to_owned());
    }

    let finite_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: group(Some(365), Some(5), 100),
    }];
    let finite = combined_projection(&finite_rows, &index, &region, Currency::USD)
        .require("finite-retention counterexample")?;
    if test_nth(&finite, 0)?.outcome() != SavingsOutcome::Unpriced(Classification::NotEligible) {
        return Err("finite retention incorrectly triggered infinite retention".to_owned());
    }
    assert_no_priced_regional(&finite)?;

    let recovered = combined_projection(&rows, &index, &region, Currency::USD)
        .require("recovered infinite-retention quote")?;
    if recovered != accepted {
        return Err("recovered quote differs from accepted result".to_owned());
    }
    let recovered_consumer = consumer_projection(&[(subject, evidence)], resolved_rates)?;
    if recovered_consumer != consumer {
        return Err("recovered consumer projection differs from accepted result".to_owned());
    }
    Ok(())
}

#[test]
fn public_stale_billed_fractional_rate_adverse_and_recovery() -> Result<(), String> {
    let index = index(FRACTIONAL_LOG_OFFER)?;
    let region = Region::parse("us-east-1").require("fixture region")?;
    let evidence = group(Some(365), Some(200), 4_000);
    let subject = "stale-integration-log";
    let rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence,
    }];

    let accepted = combined_projection(&rows, &index, &region, Currency::USD)
        .require("accepted fractional CloudWatch quote")?;
    if accepted.len() != CHECK_TABLE_LEN {
        return Err("accepted quote has unexpected check count".to_owned());
    }
    assert_eq!(
        test_nth(&accepted, 0)?.check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(
        test_nth(&accepted, 0)?.outcome(),
        SavingsOutcome::Unpriced(Classification::NotEligible)
    );
    assert_eq!(test_nth(&accepted, 1)?.subject(), subject);
    assert_eq!(test_nth(&accepted, 1)?.check(), CheckId::StaleBilledStorage);
    assert_eq!(test_nth(&accepted, 1)?.evidence(), evidence);
    assert_eq!(test_nth(&accepted, 1)?.evidence_period(), FIXTURE_PERIOD);
    assert_eq!(test_nth(&accepted, 1)?.authority().subject(), subject);
    assert_eq!(
        test_nth(&accepted, 1)?.authority().rate_per_gib_month(),
        300_000_000
    );
    assert_eq!(
        test_nth(&accepted, 1)?.outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 120 * CLOUDWATCH_MONEY_SCALE,
            remediation: Some(Remediation::DeleteStaleGroup),
        }
    );

    let repeated = combined_projection(&rows, &index, &region, Currency::USD)
        .require("repeated fractional quote")?;
    if repeated != accepted {
        return Err("repeated quote differs from first result".to_owned());
    }
    let resolved_rates = rates(&index, &region)?;
    let consumer = consumer_projection(&[(subject, evidence)], resolved_rates)?;
    if consumer.len() != CHECK_TABLE_LEN {
        return Err("consumer projection has unexpected check count".to_owned());
    }
    if test_nth(&consumer, 0)?.subject() != subject
        || test_nth(&consumer, 0)?.check() != CheckId::InfiniteLogRetention
        || test_nth(&consumer, 0)?.evidence() != evidence
        || test_nth(&consumer, 0)?.evidence_period() != FIXTURE_PERIOD
        || test_nth(&consumer, 0)?.outcome() != test_nth(&accepted, 0)?.outcome()
        || test_nth(&consumer, 1)?.subject() != subject
        || test_nth(&consumer, 1)?.check() != CheckId::StaleBilledStorage
        || test_nth(&consumer, 1)?.evidence() != evidence
        || test_nth(&consumer, 1)?.evidence_period() != FIXTURE_PERIOD
        || test_nth(&consumer, 1)?.outcome() != test_nth(&accepted, 1)?.outcome()
    {
        return Err(
            "consumer projection identity or outcome differs from accepted regional result"
                .to_owned(),
        );
    }

    let missing_observation = group(Some(365), None, 4_000);
    let adverse_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: missing_observation,
    }];
    let adverse = combined_projection(&adverse_rows, &index, &region, Currency::USD)
        .require("missing observation remains an explicit unpriced result")?;
    if adverse.len() != CHECK_TABLE_LEN {
        return Err("adverse projection has unexpected check count".to_owned());
    }
    if test_nth(&adverse, 1)?.evidence() != missing_observation {
        return Err("adverse projection lost its evidence".to_owned());
    }
    assert_eq!(
        test_nth(&adverse, 1)?.outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::MissingObservation
        ))
    );
    assert_no_priced_regional(&adverse)?;
    let adverse_consumer = consumer_projection(&[(subject, missing_observation)], resolved_rates)?;
    if adverse_consumer.len() != CHECK_TABLE_LEN
        || test_nth(&adverse_consumer, 1)?.subject() != subject
        || test_nth(&adverse_consumer, 1)?.check() != CheckId::StaleBilledStorage
        || test_nth(&adverse_consumer, 1)?.evidence() != missing_observation
        || test_nth(&adverse_consumer, 1)?.evidence_period() != FIXTURE_PERIOD
        || test_nth(&adverse_consumer, 1)?.outcome()
            != SavingsOutcome::Unpriced(Classification::NotAssessed(
                inventory_assessment::waste::wcloudwatch01::NotAssessedReason::MissingObservation,
            ))
    {
        return Err(
            "consumer projection did not preserve missing-observation result identity".to_owned(),
        );
    }
    assert_no_priced(&adverse_consumer)?;

    let active_rows = [RegionalLogGroupEvidence {
        subject,
        region: &region,
        evidence: group(Some(365), Some(90), 4_000),
    }];
    let active = combined_projection(&active_rows, &index, &region, Currency::USD)
        .require("active counterexample")?;
    if test_nth(&active, 1)?.outcome() != SavingsOutcome::Unpriced(Classification::NotEligible) {
        return Err("active log group was incorrectly marked stale".to_owned());
    }
    assert_no_priced_regional(&active)?;
    let active_evidence = group(Some(365), Some(90), 4_000);
    let active_consumer = consumer_projection(&[(subject, active_evidence)], resolved_rates)?;
    if active_consumer.len() != CHECK_TABLE_LEN
        || test_nth(&active_consumer, 1)?.subject() != subject
        || test_nth(&active_consumer, 1)?.check() != CheckId::StaleBilledStorage
        || test_nth(&active_consumer, 1)?.evidence() != active_evidence
        || test_nth(&active_consumer, 1)?.evidence_period() != FIXTURE_PERIOD
        || test_nth(&active_consumer, 1)?.outcome()
            != SavingsOutcome::Unpriced(Classification::NotEligible)
    {
        return Err("consumer projection did not preserve active-group result identity".to_owned());
    }
    assert_no_priced(&active_consumer)?;

    let recovered = combined_projection(&rows, &index, &region, Currency::USD)
        .require("recovered stale-storage quote")?;
    if recovered != accepted {
        return Err("recovered quote differs from accepted result".to_owned());
    }
    let recovered_consumer = consumer_projection(&[(subject, evidence)], resolved_rates)?;
    if recovered_consumer != consumer {
        return Err("recovered consumer projection differs from accepted result".to_owned());
    }
    Ok(())
}

#[test]
fn public_consumer_thresholds_duplicates_and_locked_guidance() -> Result<(), String> {
    let index = index(QUOTED_LOG_OFFER)?;
    let region = Region::parse("us-east-1").require("fixture region")?;
    let resolved_rates = rates(&index, &region)?;
    let cases = [
        (
            group(None, Some(5), 49),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::AvoidableStorageNotProven,
            )),
        ),
        (
            group(None, Some(5), 50),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::AvoidableStorageNotProven,
            )),
        ),
        (
            group(None, Some(5), 51),
            CheckId::InfiniteLogRetention,
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::AvoidableStorageNotProven,
            )),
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
        let projected = consumer_projection(&[("threshold-log", evidence)], resolved_rates)?;
        if projected.len() != CHECK_TABLE_LEN {
            return Err("threshold projection has unexpected check count".to_owned());
        }
        let position = match check {
            CheckId::InfiniteLogRetention => 0,
            CheckId::StaleBilledStorage => 1,
        };
        assert_eq!(test_nth(&projected, position)?.check(), check);
        assert_eq!(test_nth(&projected, position)?.evidence(), evidence);
        assert_eq!(test_nth(&projected, position)?.outcome(), expected);
    }

    let duplicate = group(None, Some(5), 100);
    let identical = consumer_projection(
        &[("duplicate-log", duplicate), ("duplicate-log", duplicate)],
        resolved_rates,
    )?;
    if identical.len() != CHECK_TABLE_LEN {
        return Err("deduplicated projection has unexpected check count".to_owned());
    }
    assert_eq!(test_nth(&identical, 0)?.subject(), "duplicate-log");
    assert_eq!(test_nth(&identical, 1)?.subject(), "duplicate-log");
    assert_eq!(
        test_nth(&identical, 0)?.check(),
        CheckId::InfiniteLogRetention
    );
    assert_eq!(
        test_nth(&identical, 1)?.check(),
        CheckId::StaleBilledStorage
    );

    let conflicting = consumer_projection(
        &[
            ("conflict-log", duplicate),
            ("conflict-log", group(Some(365), Some(5), 100)),
        ],
        resolved_rates,
    )?;
    if conflicting.len() != CHECK_TABLE_LEN {
        return Err("conflicting projection has unexpected check count".to_owned());
    }
    assert!(conflicting.iter().all(|item| item.outcome()
        == SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::ConflictingEvidence
        ))));
    assert_no_priced(&conflicting)?;

    let mut locked_infinite = group(None, Some(5), 100);
    locked_infinite.retention_locked = true;
    let locked = consumer_projection(&[("locked-infinite", locked_infinite)], resolved_rates)?;
    assert_eq!(
        test_nth(&locked, 0)?.outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(
            inventory_assessment::waste::wcloudwatch01::NotAssessedReason::AvoidableStorageNotProven,
        ))
    );

    let mut locked_stale = group(Some(365), Some(200), 100);
    locked_stale.retention_locked = true;
    let locked = consumer_projection(&[("locked-stale", locked_stale)], resolved_rates)?;
    assert_eq!(
        test_nth(&locked, 1)?.outcome(),
        SavingsOutcome::Priced {
            monthly_savings: 200 * CLOUDWATCH_MONEY_SCALE,
            remediation: None,
        }
    );
    Ok(())
}

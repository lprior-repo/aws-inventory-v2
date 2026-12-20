use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::waste::wother08::{
    Assessment, CheckId, Classification, Environment, MonthlyUsage, NotAssessedReason, PolicyRow,
    Record, StackEvidence, StackPriceEvidence, StackState, assess, assess_table,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const SERVICE: &str = "AWSLambda";
const SKU: &str = "SYNTHETIC-LAMBDA-REQUESTS";
const DIMENSION: &str = "SYNTHETIC-LAMBDA-REQUESTS.RATE.SharedRate";
const QUOTE_AT: &str = "2026-12-02T00:00:00Z";
const TERM_ATTRIBUTES: [(&str, &str); 0] = [];
const APPLICABLE_TO: [&str; 0] = [];
const DIMENSIONS: [(&str, &str); 3] = [
    ("location", "US East (N. Virginia)"),
    ("regionCode", REGION),
    ("servicecode", SERVICE),
];

fn offer_bytes(publication_date: &str, effective_date: &str, currency: &str) -> Vec<u8> {
    let dimension_key = DIMENSION.to_owned();
    let mut currencies = Map::new();
    currencies.insert(currency.to_owned(), json!("0.000001"));
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": publication_date,
        "products": {
            (SKU): {
                "sku": SKU,
                "attributes": {
                    "location": "US East (N. Virginia)",
                    "regionCode": REGION,
                    "servicecode": SERVICE
                }
            }
        },
        "terms": {"OnDemand": {
            (SKU): {
                "SYNTHETIC-LAMBDA-REQUESTS.RATE": {
                    "sku": SKU,
                    "offerTermCode": "RATE",
                    "effectiveDate": effective_date,
                    "termAttributes": {},
                    "priceDimensions": {
                        dimension_key: {
                            "rateCode": DIMENSION,
                            "description": "Synthetic fixture only: Lambda request rate",
                            "unit": "Requests",
                            "beginRange": "0",
                            "endRange": "Inf",
                            "appliesTo": [],
                            "pricePerUnit": currencies
                        }
                    }
                }
            }
        }}
    }))
    .expect("test offer serializes")
}

fn price_evidence(publication_date: &str, effective_date: &str, currency: &str) -> (inventory_assessment::prices::p02::PriceIndex, Region) {
    let region = Region::parse(REGION).expect("fixture region is valid");
    let bytes = offer_bytes(publication_date, effective_date, currency);
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes)
        .expect("fixture offer is accepted by the production price index");
    (index, region)
}

fn stack_evidence(protected: Option<bool>) -> StackEvidence {
    StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: protected,
    }
}

fn record<'a>(
    subject: i128,
    evidence: StackEvidence,
    price: Option<StackPriceEvidence<'a>>,
) -> Record<'a> {
    Record {
        subject,
        stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
        resource_id: "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler",
        resource_service: "lambda",
        resource_service_code: "AWSLambda",
        evidence,
        price,
    }
}

fn quote<'a>(
    index: &'a inventory_assessment::prices::p02::PriceIndex,
    region: &'a Region,
    currency: Currency,
) -> StackPriceEvidence<'a> {
    StackPriceEvidence {
        stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
        resource_id: "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler",
        resource_service: "lambda",
        resource_service_code: "AWSLambda",
        index,
        region,
        service_code: SERVICE,
        sku: SKU,
        dimension_code: DIMENSION,
        dimensions: &DIMENSIONS,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        monthly_usage: Some(
            MonthlyUsage::new(
                UsageQuantity::new(
                    Unit::Requests,
                    DecimalScaled::parse("25000000").expect("fixture quantity is valid"),
                )
                .expect("fixture quantity is nonnegative"),
                PriceInstant::parse("2026-11-01T00:00:00Z").expect("month start is valid"),
                PriceInstant::parse("2026-12-01T00:00:00Z").expect("month end is valid"),
            )
            .expect("fixture has a full calendar month"),
        ),
        assessment_at: PriceInstant::parse(QUOTE_AT).expect("fixture instant is valid"),
        currency,
    }
}

fn consume(records: &[Record<'_>]) -> Vec<Assessment> {
    assess(records)
}

#[test]
fn stable_check_ids_and_table_rows_are_registered() {
    assert_eq!(
        CheckId::SandboxStackExpiredCleanup.as_str(),
        "wother08.sandbox_stack_expired_cleanup"
    );
    assert_eq!(
        CheckId::SandboxStackExpiredRetained.as_str(),
        "wother08.sandbox_stack_expired_retained"
    );
    assert_eq!(PolicyRow::TABLE.len(), 2);
    assert_eq!(PolicyRow::TABLE[0], PolicyRow::CLEANUP);
    assert_eq!(PolicyRow::TABLE[1], PolicyRow::RETAINED);
    assert_eq!(PolicyRow::TABLE[0].expiry_days, 90);
    assert_eq!(PolicyRow::TABLE[0].min_savings_cents, 1000);
}

#[test]
fn production_assessment_prices_only_the_exact_dated_offer_and_rejects_bad_quotes() {
    // Explicit synthetic fixture: $0.000001/request × 25,000,000 requests = $25/month.
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let priced = consume(&[record(
        11,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    )]);
    assert_eq!(
        priced,
        vec![Assessment {
            subject: 11,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::Priced { monthly_savings: 2500 },
        }]
    );

    let (stale_index, stale_region) = price_evidence("2026-10-01T00:00:00Z", "2026-10-01T00:00:00Z", "USD");
    assert_eq!(
        consume(&[record(12, stack_evidence(Some(false)), Some(quote(&stale_index, &stale_region, Currency::USD)))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );

    let (future_index, future_region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-03T00:00:00Z", "USD");
    assert_eq!(
        consume(&[record(17, stack_evidence(Some(false)), Some(quote(&future_index, &future_region, Currency::USD)))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
    let mut before_effective = quote(&index, &region, Currency::USD);
    before_effective.assessment_at = PriceInstant::parse("2026-11-30T00:00:00Z").expect("fixture instant is valid");
    assert_eq!(
        consume(&[record(16, stack_evidence(Some(false)), Some(before_effective))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
    let (foreign_index, foreign_region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "EUR");
    assert_eq!(
        consume(&[record(13, stack_evidence(Some(false)), Some(quote(&foreign_index, &foreign_region, Currency::USD)))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongCurrency)
    );
    assert_eq!(
        consume(&[record(14, stack_evidence(Some(false)), Some(quote(&index, &region, Currency::EUR)))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongCurrency)
    );
    let (no_usd_index, no_usd_region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "EUR");
    assert_eq!(
        consume(&[record(26, stack_evidence(Some(false)), Some(quote(&no_usd_index, &no_usd_region, Currency::USD)))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongCurrency)
    );

    let wrong_dimensions = [
        ("location", "US West (N. California)"),
        ("regionCode", "us-west-2"),
        ("servicecode", SERVICE),
    ];
    let mut wrong_scope_dimensions = quote(&index, &region, Currency::USD);
    wrong_scope_dimensions.dimensions = &wrong_dimensions;
    assert_eq!(
        consume(&[record(27, stack_evidence(Some(false)), Some(wrong_scope_dimensions))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let other_region = Region::parse("us-west-2").expect("fixture region is valid");
    let mut wrong_region = quote(&index, &region, Currency::USD);
    wrong_region.region = &other_region;
    assert_eq!(
        consume(&[record(18, stack_evidence(Some(false)), Some(wrong_region))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut missing_interval = quote(&index, &region, Currency::USD);
    missing_interval.monthly_usage = None;
    assert_eq!(
        consume(&[record(37, stack_evidence(Some(false)), Some(missing_interval))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingUsageInterval)
    );
    assert!(MonthlyUsage::new(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("25000000").expect("fixture quantity is valid"),
        )
        .expect("fixture quantity is nonnegative"),
        PriceInstant::parse("2026-11-01T00:00:00Z").expect("month start is valid"),
        PriceInstant::parse("2026-12-02T00:00:00Z").expect("invalid partial month endpoint parses"),
    ).is_err());
    let mut zero_quantity = quote(&index, &region, Currency::USD);
    zero_quantity.monthly_usage = Some(MonthlyUsage::new(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("0").expect("zero fixture is valid"),
        ).expect("fixture quantity is nonnegative"),
        PriceInstant::parse("2026-11-01T00:00:00Z").expect("month start is valid"),
        PriceInstant::parse("2026-12-01T00:00:00Z").expect("month end is valid"),
    ).expect("fixture has a full calendar month"));
    assert_eq!(
        consume(&[record(28, stack_evidence(Some(false)), Some(zero_quantity))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuote)
    );
    let mut fractional_cent = quote(&index, &region, Currency::USD);
    fractional_cent.monthly_usage = Some(MonthlyUsage::new(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("25000000.0000001").expect("fixture quantity is precise enough"),
        ).expect("fixture quantity is nonnegative"),
        PriceInstant::parse("2026-11-01T00:00:00Z").expect("month start is valid"),
        PriceInstant::parse("2026-12-01T00:00:00Z").expect("month end is valid"),
    ).expect("fixture has a full calendar month"));
    assert_eq!(
        consume(&[record(19, stack_evidence(Some(false)), Some(fractional_cent))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::FractionalCentQuote)
    );
    let mut wrong_sku = quote(&index, &region, Currency::USD);
    wrong_sku.sku = "NONEXISTENT-SYNTHETIC-SKU";
    assert_eq!(
        consume(&[record(32, stack_evidence(Some(false)), Some(wrong_sku))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
    );
    let mut bad_stack_scope = quote(&index, &region, Currency::USD);
    bad_stack_scope.stack_id = "arn:aws:cloudformation:us-west-2:123456789012:stack/sandbox/stack-001";
    assert_eq!(
        consume(&[record(33, stack_evidence(Some(false)), Some(bad_stack_scope))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut wrong_stack_service = quote(&index, &region, Currency::USD);
    wrong_stack_service.stack_id = "arn:aws:ec2:us-east-1:123456789012:stack/sandbox/stack-001";
    assert_eq!(
        consume(&[record(36, stack_evidence(Some(false)), Some(wrong_stack_service))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut wrong_partition = quote(&index, &region, Currency::USD);
    wrong_partition.stack_id = "arn:aws-us-gov:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001";
    wrong_partition.resource_id = "arn:aws-us-gov:lambda:us-east-1:123456789012:function:sandbox-handler";
    assert_eq!(
        consume(&[record(34, stack_evidence(Some(false)), Some(wrong_partition))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut bad_identity = quote(&index, &region, Currency::USD);
    bad_identity.stack_id = "arn:aws:cloudformation:us-east-1:123456789012:stack/other/stack-002";
    assert_eq!(
        consume(&[record(29, stack_evidence(Some(false)), Some(bad_identity))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut bad_resource = quote(&index, &region, Currency::USD);
    let mut bad_resource_service = quote(&index, &region, Currency::USD);
    bad_resource_service.resource_service = "dynamodb";
    assert_eq!(
        consume(&[record(31, stack_evidence(Some(false)), Some(bad_resource_service))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    bad_resource.resource_id = "arn:aws:lambda:us-east-1:123456789012:function:other-handler";
    assert_eq!(
        consume(&[record(30, stack_evidence(Some(false)), Some(bad_resource))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut bad = quote(&index, &region, Currency::USD);
    bad.service_code = "AWSExampleOtherService";
    assert_eq!(
        consume(&[record(15, stack_evidence(Some(false)), Some(bad))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::WrongService)
    );
}

#[test]
fn production_missing_quote_protected_active_and_recovery_paths_are_safe() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let (not_yet_effective_index, not_yet_effective_region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-03T00:00:00Z", "USD");
    let mut not_yet_effective = quote(&not_yet_effective_index, &not_yet_effective_region, Currency::USD);
    not_yet_effective.assessment_at = PriceInstant::parse("2026-12-02T00:00:00Z").expect("fixture instant is valid");
    assert_eq!(
        consume(&[record(35, stack_evidence(Some(false)), Some(not_yet_effective))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
    let good = record(21, stack_evidence(Some(false)), Some(quote(&index, &region, Currency::USD)));
    assert_eq!(
        consume(&[good])[0].classification,
        Classification::Priced { monthly_savings: 2500 }
    );
    assert_eq!(
        consume(&[record(21, stack_evidence(Some(false)), None)])[0].classification,
        Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
    );
    let no_interval = record(23, StackEvidence { age_days: None, ..stack_evidence(Some(false)) }, good.price);
    assert!(consume(&[no_interval]).iter().all(|item| item.classification == Classification::NotAssessed(NotAssessedReason::MissingLastUpdate)));
    let no_protection = consume(&[record(24, stack_evidence(None), good.price)]);
    assert_eq!(no_protection.len(), 2);
    assert!(no_protection.iter().any(|item| item.check == CheckId::SandboxStackExpiredCleanup));
    assert!(no_protection.iter().any(|item| item.check == CheckId::SandboxStackExpiredRetained));
    assert!(no_protection.iter().all(|item| item.classification == Classification::NotAssessed(NotAssessedReason::MissingProtection)));
    let mut wrong_unit = quote(&index, &region, Currency::USD);
    wrong_unit.monthly_usage = Some(MonthlyUsage::new(
        UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::parse("25000000").expect("fixture quantity is valid"),
        ).expect("fixture quantity is nonnegative"),
        PriceInstant::parse("2026-11-01T00:00:00Z").expect("month start is valid"),
        PriceInstant::parse("2026-12-01T00:00:00Z").expect("month end is valid"),
    ).expect("fixture has a full calendar month"));
    assert_eq!(
        consume(&[record(25, stack_evidence(Some(false)), Some(wrong_unit))])[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuoteUnit)
    );
    let mut conflicting_service = good;
    conflicting_service.resource_service = "dynamodb";
    let conflicting = consume(&[good, conflicting_service]);
    assert_eq!(conflicting.len(), 2);
    assert!(conflicting.iter().all(|item| {
        item.classification == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    }));
    let active = record(
        21,
        StackEvidence { status: Some(StackState::InProgress), ..stack_evidence(Some(false)) },
        good.price,
    );
    assert!(consume(&[active]).is_empty());

    let protected = consume(&[record(22, stack_evidence(Some(true)), None)]);
    assert_eq!(
        protected,
        vec![Assessment {
            subject: 22,
            check: CheckId::SandboxStackExpiredRetained,
            classification: Classification::Retained,
        }]
    );

    // A rejected refresh must not retain a previous quote; restoring evidence allows a fresh result.
    let rejected = record(
        21,
        StackEvidence { age_days: None, ..good.evidence },
        good.price,
    );
    let rejected = consume(&[rejected]);
    assert_eq!(rejected.len(), 2);
    assert!(rejected.iter().all(|item| item.classification == Classification::NotAssessed(NotAssessedReason::MissingLastUpdate)));
    let recovered = consume(&[good]);
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].classification, Classification::Priced { monthly_savings: 2500 });
}

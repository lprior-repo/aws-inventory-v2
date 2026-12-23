use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::waste::wother08::{
    Assessment, CheckId, Classification, Environment, InventoryCompleteness, MonthlyUsage,
    NotAssessedReason, OwnerEvidence, PolicyRow, Record, StackEvidence, StackPriceEvidence,
    StackResourceInventory, StackResourceMembership, StackState, assess,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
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

trait FixtureResult<T> {
    fn fixture(self, context: &str) -> T;
}

impl<T, E: std::fmt::Debug> FixtureResult<T> for Result<T, E> {
    fn fixture(self, context: &str) -> T {
        assert!(self.is_ok(), "{context}: {:?}", self.as_ref().err());
        match self {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }
}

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
    .fixture("test offer serializes")
}

fn price_evidence(
    publication_date: &str,
    effective_date: &str,
    currency: &str,
) -> (inventory_assessment::prices::p02::PriceIndex, Region) {
    let region = Region::parse(REGION).fixture("fixture region is valid");
    let bytes = offer_bytes(publication_date, effective_date, currency);
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes)
        .fixture("fixture offer is accepted by the production price index");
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

const STACK_ID: &str = "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001";
const RESOURCE_ID: &str = "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler";

fn record<'a>(
    subject: i128,
    evidence: StackEvidence,
    price: Option<StackPriceEvidence<'a>>,
) -> Record<'a> {
    Record {
        subject,
        stack_id: STACK_ID,
        resource_id: RESOURCE_ID,
        resource_service: "lambda",
        resource_service_code: SERVICE,
        resource_sku: SKU,
        resource_dimension_code: DIMENSION,
        resource_dimensions: &DIMENSIONS,
        evidence,
        membership: Some(StackResourceMembership {
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            scope_complete: true,
            relationship_verified: true,
        }),
        stack_inventory: StackResourceInventory {
            stack_id: STACK_ID,
            resource_ids: &[RESOURCE_ID],
            resource_evidence: InventoryCompleteness::Complete,
            owner_evidence: OwnerEvidence::Complete { exempt: false },
        },
        price,
    }
}

fn quote<'a>(
    index: &'a inventory_assessment::prices::p02::PriceIndex,
    region: &'a Region,
    currency: Currency,
) -> StackPriceEvidence<'a> {
    quote_for(
        STACK_ID,
        RESOURCE_ID,
        "lambda",
        SERVICE,
        index,
        region,
        currency,
    )
}

fn monthly_usage(quantity: UsageQuantity) -> MonthlyUsage {
    MonthlyUsage::new(
        quantity,
        PriceInstant::parse("2026-11-01T00:00:00Z").fixture("month start is valid"),
        PriceInstant::parse("2026-12-01T00:00:00Z").fixture("month end is valid"),
    )
    .fixture("fixture contains a complete calendar month")
}

fn quote_for<'a>(
    stack_id: &'a str,
    resource_id: &'a str,
    resource_service: &'a str,
    resource_service_code: &'a str,
    index: &'a inventory_assessment::prices::p02::PriceIndex,
    region: &'a Region,
    currency: Currency,
) -> StackPriceEvidence<'a> {
    StackPriceEvidence {
        stack_id,
        resource_id,
        resource_service,
        resource_service_code,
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
                    DecimalScaled::parse("25000000").fixture("fixture quantity is valid"),
                )
                .fixture("fixture quantity is nonnegative"),
                PriceInstant::parse("2026-11-01T00:00:00Z").fixture("month starts at midnight"),
                PriceInstant::parse("2026-12-01T00:00:00Z").fixture("month ends at midnight"),
            )
            .fixture("fixture contains a complete calendar month"),
        ),
        assessment_at: PriceInstant::parse(QUOTE_AT).fixture("fixture instant is valid"),
        currency,
    }
}

fn consume<'a>(records: &'a [Record<'a>]) -> Vec<Assessment<'a>> {
    assess(records)
}

#[test]
fn late_same_day_publication_is_not_priced() {
    let (index, region) = price_evidence("2026-12-02T00:00:01Z", "2026-11-01", "USD");
    let record = record(
        1,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    let records = [record];
    let assessments = consume(&records);
    assert_eq!(
        first(&assessments).classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
}

#[test]
fn production_consumer_requires_complete_stack_owner_and_resource_evidence() {
    let complete = record(4, stack_evidence(Some(false)), None);
    let mut missing_resources = complete;
    missing_resources.stack_inventory.resource_evidence = InventoryCompleteness::Missing;
    assert_eq!(
        first(&consume(&[missing_resources])).classification,
        Classification::NotAssessed(NotAssessedReason::MissingStackResourceInventory)
    );

    let mut incomplete_resources = complete;
    incomplete_resources.stack_inventory.resource_evidence = InventoryCompleteness::Incomplete;
    assert_eq!(
        first(&consume(&[incomplete_resources])).classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteStackResourceInventory)
    );

    let mut missing_owner = complete;
    missing_owner.stack_inventory.owner_evidence = OwnerEvidence::Missing;
    assert_eq!(
        first(&consume(&[missing_owner])).classification,
        Classification::NotAssessed(NotAssessedReason::MissingStackOwnerEvidence)
    );

    let mut incomplete_owner = complete;
    incomplete_owner.stack_inventory.owner_evidence = OwnerEvidence::Incomplete;
    assert_eq!(
        first(&consume(&[incomplete_owner])).classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteStackOwnerInventory)
    );

    let mut exempt = complete;
    exempt.stack_inventory.owner_evidence = OwnerEvidence::Complete { exempt: true };
    assert_eq!(
        first(&consume(&[exempt])).classification,
        Classification::NotAssessed(NotAssessedReason::OwnerExempt)
    );
}

#[test]
fn consumer_fails_closed_without_stack_resource_and_owner_evidence() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-11-01", "USD");
    let complete = record(
        5,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    let mut missing = complete;
    missing.stack_inventory.resource_evidence = InventoryCompleteness::Missing;
    missing.stack_inventory.owner_evidence = OwnerEvidence::Missing;
    let records = [missing];
    let assessments = consume(&records);
    assert_eq!(
        assessments,
        vec![
            Assessment {
                subject: 5,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(
                    NotAssessedReason::MissingStackResourceInventory
                ),
            },
            Assessment {
                subject: 5,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(
                    NotAssessedReason::MissingStackResourceInventory
                ),
            },
        ]
    );
    assert!(assessments.iter().all(|assessment| {
        matches!(
            assessment.classification,
            Classification::NotAssessed(NotAssessedReason::MissingStackResourceInventory)
        )
    }));
    assert_eq!(
        first(&consume(&[complete])).classification,
        Classification::Priced {
            monthly_savings: 2500
        }
    );
}

#[test]
fn incomplete_stack_resource_membership_fails_closed() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-11-01", "USD");
    let mut record = record(
        1,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    record.membership = Some(StackResourceMembership {
        stack_id: STACK_ID,
        resource_id: RESOURCE_ID,
        scope_complete: true,
        relationship_verified: false,
    });
    let records = [record];
    let assessments = consume(&records);
    assert_eq!(
        first(&assessments).classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
}

#[test]
fn invalid_or_duplicate_policy_rows_fail_closed_without_duplicate_results() {
    let record = record(1, stack_evidence(Some(false)), None);
    let invalid = [PolicyRow {
        expiry_days: -1,
        ..PolicyRow::CLEANUP
    }];
    let assessments = inventory_assessment::waste::wother08::assess_table(&[record], &invalid);
    assert_eq!(assessments.len(), 1);
    assert_eq!(
        first(&assessments).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );

    let too_many = vec![record; inventory_assessment::waste::wother08::MAX_RECORDS + 1];
    let assessments = inventory_assessment::waste::wother08::assess(&too_many);
    assert_eq!(assessments.len(), 2);
    assert!(assessments.iter().all(|item| {
        item.classification == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    }));

    let duplicate = [PolicyRow::CLEANUP, PolicyRow::CLEANUP];
    let assessments = inventory_assessment::waste::wother08::assess_table(&[record], &duplicate);
    assert_eq!(assessments.len(), 1);
    assert_eq!(
        first(&assessments).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

fn first<T>(items: &[T]) -> &T {
    assert!(!items.is_empty(), "expected at least one result");
    match items.first() {
        Some(item) => item,
        None => std::process::abort(),
    }
}

fn second<T>(items: &[T]) -> &T {
    assert!(items.len() >= 2, "expected at least two results");
    match items.get(1) {
        Some(item) => item,
        None => std::process::abort(),
    }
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
    let cleanup = first(&PolicyRow::TABLE);
    let retained = second(&PolicyRow::TABLE);
    assert_eq!(cleanup, &PolicyRow::CLEANUP);
    assert_eq!(retained, &PolicyRow::RETAINED);
    assert_eq!(cleanup.expiry_days, 90);
    assert_eq!(cleanup.min_savings_cents, 1000);
}

#[test]
fn price_evidence_requires_a_complete_past_calendar_month() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let mut missing = quote(&index, &region, Currency::USD);
    missing.monthly_usage = None;
    assert_eq!(
        first(&consume(&[record(
            91,
            stack_evidence(Some(false)),
            Some(missing)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::MissingUsageInterval),
    );

    let valid_quote = quote(&index, &region, Currency::USD);
    assert!(
        valid_quote.monthly_usage.is_some(),
        "fixture usage is supplied"
    );
    let valid = match valid_quote.monthly_usage {
        Some(usage) => usage,
        None => std::process::abort(),
    };
    let mut assessment_at_interval_end = quote(&index, &region, Currency::USD);
    assessment_at_interval_end.assessment_at = PriceInstant::parse("2026-12-01T00:00:00Z")
        .fixture("assessment instant equals the usage interval end");
    let accepted = record(
        94,
        stack_evidence(Some(false)),
        Some(assessment_at_interval_end),
    );
    let priced = vec![Assessment {
        subject: 94,
        stack_id: STACK_ID,
        resource_id: RESOURCE_ID,
        check: CheckId::SandboxStackExpiredCleanup,
        classification: Classification::Priced {
            monthly_savings: 2500,
        },
    }];
    assert_eq!(consume(&[accepted]), priced);
    assert_eq!(consume(&[accepted, accepted]), priced);
    assert_eq!(
        consume(&[record(94, stack_evidence(Some(false)), Some(missing))]),
        vec![Assessment {
            subject: 94,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::NotAssessed(NotAssessedReason::MissingUsageInterval),
        }]
    );
    assert_eq!(consume(&[accepted]), priced);
    let invalid_start = MonthlyUsage::new(
        valid.quantity(),
        PriceInstant::parse("2026-11-02T00:00:00Z").fixture("date valid"),
        valid.end(),
    );
    assert_eq!(invalid_start, Err(NotAssessedReason::InvalidUsagePeriod));
    let invalid_end = MonthlyUsage::new(
        valid.quantity(),
        valid.start(),
        PriceInstant::parse("2026-11-30T00:00:00Z").fixture("date valid"),
    );
    assert_eq!(invalid_end, Err(NotAssessedReason::InvalidUsagePeriod));

    let future_usage = MonthlyUsage::new(
        valid.quantity(),
        PriceInstant::parse("2026-12-01T00:00:00Z").fixture("date valid"),
        PriceInstant::parse("2027-01-01T00:00:00Z").fixture("date valid"),
    )
    .fixture("full calendar month is a valid interval value");
    let mut future = quote(&index, &region, Currency::USD);
    future.monthly_usage = Some(future_usage);
    assert_eq!(
        first(&consume(&[record(
            92,
            stack_evidence(Some(false)),
            Some(future)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidUsagePeriod),
    );
    let mut assessment_boundary = quote(&index, &region, Currency::USD);
    assessment_boundary.monthly_usage = Some(
        MonthlyUsage::new(
            valid.quantity(),
            PriceInstant::parse("2026-12-01T00:00:00Z").fixture("date valid"),
            PriceInstant::parse("2027-01-01T00:00:00Z").fixture("date valid"),
        )
        .fixture("calendar month is complete"),
    );
    assessment_boundary.assessment_at = PriceInstant::parse("2026-12-31T23:59:59Z")
        .fixture("assessment instant precedes full month's end");
    assert_eq!(
        consume(&[record(
            93,
            stack_evidence(Some(false)),
            Some(assessment_boundary)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidUsagePeriod),
    );
}

#[test]
fn production_assessment_prices_only_the_exact_dated_offer_and_rejects_bad_quotes() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let wrong_resource_service_quote = quote_for(
        STACK_ID,
        RESOURCE_ID,
        "dynamodb",
        "AmazonDynamoDB",
        &index,
        &region,
        Currency::USD,
    );
    let mut mismatched_sku = quote(&index, &region, Currency::USD);
    mismatched_sku.sku = "UNRELATED-METERED-PRODUCT";
    assert_eq!(
        consume(&[record(
            45,
            stack_evidence(Some(false)),
            Some(mismatched_sku),
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut mismatched_dimension = quote(&index, &region, Currency::USD);
    mismatched_dimension.dimension_code = "UNRELATED-METERED-PRODUCT.RATE.OtherRate";
    assert_eq!(
        consume(&[record(
            46,
            stack_evidence(Some(false)),
            Some(mismatched_dimension),
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    assert_eq!(
        consume(&[record(
            35,
            stack_evidence(Some(false)),
            Some(wrong_resource_service_quote)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongService)
    );
    let priced_record = record(
        11,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    let priced_records = [priced_record, priced_record];
    let priced = consume(&priced_records);
    assert_eq!(
        priced,
        vec![Assessment {
            subject: priced_record.subject,
            stack_id: priced_record.stack_id,
            resource_id: priced_record.resource_id,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::Priced {
                monthly_savings: 2500
            },
        }]
    );

    let (stale_index, stale_region) =
        price_evidence("2026-10-01T00:00:00Z", "2026-10-01T00:00:00Z", "USD");
    assert_eq!(
        consume(&[record(
            12,
            stack_evidence(Some(false)),
            Some(quote(&stale_index, &stale_region, Currency::USD))
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );

    let mut quote_at_31_days = quote(&index, &region, Currency::USD);
    quote_at_31_days.assessment_at =
        PriceInstant::parse("2027-01-01T00:00:00Z").fixture("fixture instant is valid");
    let quote_at_31_days_records = [record(
        43,
        stack_evidence(Some(false)),
        Some(quote_at_31_days),
    )];
    let quote_at_31_days_result = consume(&quote_at_31_days_records);
    assert_eq!(quote_at_31_days_result.len(), 1);
    assert_eq!(
        *first(&quote_at_31_days_result),
        Assessment {
            subject: 43,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::Priced {
                monthly_savings: 2500
            },
        }
    );

    let mut quote_at_32_days = quote(&index, &region, Currency::USD);
    quote_at_32_days.assessment_at =
        PriceInstant::parse("2027-01-02T00:00:00Z").fixture("fixture instant is valid");
    let quote_at_32_days_records = [record(
        44,
        stack_evidence(Some(false)),
        Some(quote_at_32_days),
    )];
    let quote_at_32_days_result = consume(&quote_at_32_days_records);
    assert_eq!(quote_at_32_days_result.len(), 1);
    assert_eq!(
        *first(&quote_at_32_days_result),
        Assessment {
            subject: 44,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::NotAssessed(NotAssessedReason::StaleQuote),
        }
    );

    let (future_index, future_region) =
        price_evidence("2026-12-01T00:00:00Z", "2026-12-03T00:00:00Z", "USD");
    assert_eq!(
        consume(&[record(
            17,
            stack_evidence(Some(false)),
            Some(quote(&future_index, &future_region, Currency::USD))
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
    let mut before_effective = quote(&index, &region, Currency::USD);
    before_effective.assessment_at =
        PriceInstant::parse("2026-11-30T00:00:00Z").fixture("fixture instant is valid");
    assert_eq!(
        consume(&[record(
            16,
            stack_evidence(Some(false)),
            Some(before_effective)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::StaleQuote)
    );
    let (foreign_index, foreign_region) =
        price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "EUR");
    assert_eq!(
        consume(&[record(
            13,
            stack_evidence(Some(false)),
            Some(quote(&foreign_index, &foreign_region, Currency::USD))
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongCurrency)
    );
    assert_eq!(
        consume(&[record(
            14,
            stack_evidence(Some(false)),
            Some(quote(&index, &region, Currency::EUR))
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongCurrency)
    );
    let (no_usd_index, no_usd_region) =
        price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "EUR");
    assert_eq!(
        consume(&[record(
            26,
            stack_evidence(Some(false)),
            Some(quote(&no_usd_index, &no_usd_region, Currency::USD))
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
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
        consume(&[record(
            27,
            stack_evidence(Some(false)),
            Some(wrong_scope_dimensions)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let other_region = Region::parse("us-west-2").fixture("fixture region is valid");
    let mut wrong_region = quote(&index, &region, Currency::USD);
    wrong_region.region = &other_region;
    assert_eq!(
        first(&consume(&[record(
            18,
            stack_evidence(Some(false)),
            Some(wrong_region)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut zero_quantity = quote(&index, &region, Currency::USD);
    zero_quantity.monthly_usage = Some(monthly_usage(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("0").fixture("zero fixture is valid"),
        )
        .fixture("fixture quantity is nonnegative"),
    ));
    assert_eq!(
        first(&consume(&[record(
            28,
            stack_evidence(Some(false)),
            Some(zero_quantity)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuote)
    );
    let mut fractional_cent = quote(&index, &region, Currency::USD);
    fractional_cent.monthly_usage = Some(monthly_usage(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("0.0001").fixture("fixture quantity is precise enough"),
        )
        .fixture("fixture quantity is nonnegative"),
    ));
    assert_eq!(
        consume(&[record(
            19,
            stack_evidence(Some(false)),
            Some(fractional_cent)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::FractionalCentQuote)
    );
    let mut bad = quote(&index, &region, Currency::USD);
    bad.service_code = "AWSExampleOtherService";
    assert_eq!(
        first(&consume(&[record(
            15,
            stack_evidence(Some(false)),
            Some(bad)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongService)
    );
    let mut wrong_dimension = quote(&index, &region, Currency::USD);
    wrong_dimension.dimension_code = "SYNTHETIC-LAMBDA-REQUESTS.RATE.OtherRate";
    assert_eq!(
        consume(&[record(
            29,
            stack_evidence(Some(false)),
            Some(wrong_dimension)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );

    let mut mismatched_record_sku = record(
        31,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    mismatched_record_sku.resource_sku = "UNRELATED-METERED-PRODUCT";
    assert_eq!(
        consume(&[mismatched_record_sku]),
        vec![Assessment {
            subject: 31,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::NotAssessed(NotAssessedReason::WrongScope),
        }]
    );
    let mut mismatched_record_dimension = record(
        32,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    mismatched_record_dimension.resource_dimension_code =
        "SYNTHETIC-LAMBDA-REQUESTS.RATE.OtherRate";
    assert_eq!(
        consume(&[mismatched_record_dimension]),
        vec![Assessment {
            subject: 32,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::NotAssessed(NotAssessedReason::WrongScope),
        }]
    );
    let wrong_term_attributes = [("term", "Reserved")];
    let mut wrong_term = quote(&index, &region, Currency::USD);
    wrong_term.term_attributes = &wrong_term_attributes;
    assert_eq!(
        first(&consume(&[record(
            30,
            stack_evidence(Some(false)),
            Some(wrong_term)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
    );
}

#[test]
fn public_consumer_preserves_missing_environment_as_unknown_and_recovers() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let valid = record(
        39,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    let priced = vec![Assessment {
        subject: 39,
        stack_id: STACK_ID,
        resource_id: RESOURCE_ID,
        check: CheckId::SandboxStackExpiredCleanup,
        classification: Classification::Priced {
            monthly_savings: 2500,
        },
    }];
    assert_eq!(consume(&[valid]), priced);

    let missing_environment = record(
        39,
        StackEvidence {
            environment: None,
            ..valid.evidence
        },
        valid.price,
    );
    assert_eq!(consume(&[valid]), priced);
    assert_eq!(
        consume(&[missing_environment]),
        vec![
            Assessment {
                subject: 39,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(
                    NotAssessedReason::MissingEnvironmentTag
                ),
            },
            Assessment {
                subject: 39,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(
                    NotAssessedReason::MissingEnvironmentTag
                ),
            },
        ]
    );
    assert_eq!(consume(&[valid]), priced);
}

#[test]
fn public_assessment_collapses_retained_duplicates_and_recovers_cleanup_at_threshold() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let mut threshold_quote = quote(&index, &region, Currency::USD);
    threshold_quote.monthly_usage = Some(monthly_usage(
        UsageQuantity::new(
            Unit::Requests,
            DecimalScaled::parse("10000000").fixture("fixture quantity is valid"),
        )
        .fixture("fixture quantity is nonnegative"),
    ));
    let good = record(40, stack_evidence(Some(false)), Some(threshold_quote));
    assert_eq!(
        consume(&[good]),
        vec![Assessment {
            subject: 40,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::Priced {
                monthly_savings: 1000
            },
        }]
    );

    let rejected = record(
        40,
        StackEvidence {
            status: None,
            ..stack_evidence(Some(false))
        },
        good.price,
    );
    assert_eq!(
        consume(&[rejected]),
        vec![
            Assessment {
                subject: 40,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(NotAssessedReason::MissingStatus),
            },
            Assessment {
                subject: 40,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(NotAssessedReason::MissingStatus),
            },
        ]
    );
    assert_eq!(
        consume(&[good]),
        vec![Assessment {
            subject: 40,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredCleanup,
            classification: Classification::Priced {
                monthly_savings: 1000
            },
        }]
    );

    let retained = record(41, stack_evidence(Some(true)), None);
    let retained_result = vec![Assessment {
        subject: 41,
        stack_id: STACK_ID,
        resource_id: RESOURCE_ID,
        check: CheckId::SandboxStackExpiredRetained,
        classification: Classification::Retained,
    }];
    assert_eq!(consume(&[retained]), retained_result);
    assert_eq!(consume(&[retained, retained]), retained_result);
    let missing_protection = record(
        41,
        StackEvidence {
            retention_protected: None,
            ..stack_evidence(Some(true))
        },
        None,
    );
    assert_eq!(
        consume(&[missing_protection]),
        vec![
            Assessment {
                subject: 41,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(NotAssessedReason::MissingProtection),
            },
            Assessment {
                subject: 41,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(NotAssessedReason::MissingProtection),
            },
        ]
    );
    assert_eq!(consume(&[retained]), retained_result);
    let protected_with_price = record(
        41,
        stack_evidence(Some(true)),
        Some(quote(&index, &region, Currency::USD)),
    );
    assert_eq!(consume(&[protected_with_price]), retained_result);
}

#[test]
fn public_cleanup_threshold_boundaries_and_duplicate_evidence_are_exact() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    for (quantity, classification) in [
        (
            "9990000",
            Classification::BelowThreshold { monthly_cost: 999 },
        ),
        (
            "10000000",
            Classification::Priced {
                monthly_savings: 1000,
            },
        ),
        (
            "10010000",
            Classification::Priced {
                monthly_savings: 1001,
            },
        ),
    ] {
        let mut priced_quote = quote(&index, &region, Currency::USD);
        priced_quote.monthly_usage = Some(monthly_usage(
            UsageQuantity::new(
                Unit::Requests,
                DecimalScaled::parse(quantity).fixture("boundary quantity is valid"),
            )
            .fixture("boundary quantity is nonnegative"),
        ));
        let case = record(40, stack_evidence(Some(false)), Some(priced_quote));
        assert_eq!(
            consume(&[case, case]),
            vec![Assessment {
                subject: 40,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification,
            }]
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_0B_08),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_policy_expiry_retention_no_charge_and_duplicate_order_laws(
        age_case in 0u8..3,
        protected in any::<bool>(),
        monthly_cents in 0u16..=1100,
    ) {
        let (index, region) = price_evidence(
            "2026-12-01T00:00:00Z",
            "2026-12-01T00:00:00Z",
            "USD",
        );
        let age_days = match age_case {
            0 => 89,
            1 => 90,
            _ => 91,
        };
        let mut evidence = stack_evidence(Some(protected));
        evidence.age_days = Some(age_days);
        let mut priced = quote(&index, &region, Currency::USD);
        let quantity = i128::from(monthly_cents)
            .checked_mul(10_000)
            .ok_or_else(|| TestCaseError::fail("bounded monthly quantity overflows"))?;
        let scaled = DecimalScaled::parse(&quantity.to_string())
            .map_err(|error| TestCaseError::fail(format!("bounded quantity is invalid: {error:?}")))?;
        let quantity = UsageQuantity::new(Unit::Requests, scaled)
            .map_err(|error| TestCaseError::fail(format!("fixture quantity is invalid: {error:?}")))?;
        priced.monthly_usage = Some(monthly_usage(quantity));
        let first = record(50, evidence, Some(priced));
        let second = record(51, evidence, Some(priced));

        let mut expected = Vec::new();
        for subject in [50, 51] {
            if age_days >= 90 {
                if protected {
                    expected.push(Assessment {
                        subject,
                        stack_id: STACK_ID,
                        resource_id: RESOURCE_ID,
                        check: CheckId::SandboxStackExpiredRetained,
                        classification: Classification::Retained,
                    });
                } else {
                    let classification = match monthly_cents {
                        0 => Classification::NotAssessed(NotAssessedReason::InvalidQuote),
                        1..=999 => Classification::BelowThreshold {
                            monthly_cost: i128::from(monthly_cents),
                        },
                        savings => Classification::Priced {
                            monthly_savings: i128::from(savings),
                        },
                    };
                    expected.push(Assessment {
                        subject,
                        stack_id: STACK_ID,
                        resource_id: RESOURCE_ID,
                        check: CheckId::SandboxStackExpiredCleanup,
                        classification,
                    });
                }
            }
        }
        expected.sort_by_key(|item| (item.subject, item.check.as_str()));

        let forward_records = [first, second, first, second];
        let mut forward = consume(&forward_records);
        forward.sort_by_key(|item| (item.subject, item.check.as_str()));
        prop_assert_eq!(&forward, &expected);
        let reverse_records = [second, first, second, first];
        let mut reverse = consume(&reverse_records);
        reverse.sort_by_key(|item| (item.subject, item.check.as_str()));
        prop_assert_eq!(reverse, expected);
    }
}

#[test]
fn production_missing_quote_protected_active_and_recovery_paths_are_safe() {
    let (index, region) = price_evidence("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "USD");
    let good = record(
        21,
        stack_evidence(Some(false)),
        Some(quote(&index, &region, Currency::USD)),
    );
    assert_eq!(
        first(&consume(&[good])).classification,
        Classification::Priced {
            monthly_savings: 2500
        }
    );
    assert_eq!(
        first(&consume(&[record(21, stack_evidence(Some(false)), None)])).classification,
        Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
    );
    let no_interval = record(
        23,
        StackEvidence {
            age_days: None,
            ..stack_evidence(Some(false))
        },
        good.price,
    );
    assert_eq!(
        consume(&[no_interval]),
        vec![
            Assessment {
                subject: 23,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(NotAssessedReason::MissingLastUpdate),
            },
            Assessment {
                subject: 23,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(NotAssessedReason::MissingLastUpdate),
            },
        ]
    );
    let no_protection = record(24, stack_evidence(None), good.price);
    assert_eq!(
        consume(&[no_protection]),
        vec![
            Assessment {
                subject: 24,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(NotAssessedReason::MissingProtection),
            },
            Assessment {
                subject: 24,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(NotAssessedReason::MissingProtection),
            },
        ]
    );
    let unrelated_resource_quote = quote_for(
        STACK_ID,
        "arn:aws:lambda:us-east-1:123456789012:function:unrelated",
        "lambda",
        SERVICE,
        &index,
        &region,
        Currency::USD,
    );
    assert_eq!(
        consume(&[record(
            26,
            stack_evidence(Some(false)),
            Some(unrelated_resource_quote)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let unrelated_stack_quote = quote_for(
        "arn:aws:cloudformation:us-east-1:123456789012:stack/other/stack-999",
        RESOURCE_ID,
        "lambda",
        SERVICE,
        &index,
        &region,
        Currency::USD,
    );
    assert_eq!(
        consume(&[record(
            27,
            stack_evidence(Some(false)),
            Some(unrelated_stack_quote)
        )])
        .first()
        .ok_or("expected nonempty assessment results")
        .fixture("expected nonempty assessment results")
        .classification,
        Classification::NotAssessed(NotAssessedReason::WrongScope)
    );
    let mut wrong_unit = quote(&index, &region, Currency::USD);
    wrong_unit.monthly_usage = Some(monthly_usage(
        UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::parse("25000000").fixture("fixture quantity is valid"),
        )
        .fixture("fixture quantity is nonnegative"),
    ));
    assert_eq!(
        first(&consume(&[record(
            25,
            stack_evidence(Some(false)),
            Some(wrong_unit)
        )]))
        .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuoteUnit)
    );
    let mut conflicting_resource = good;
    conflicting_resource.resource_id = "arn:aws:lambda:us-east-1:123456789012:function:other";
    assert_eq!(
        consume(&[good, conflicting_resource]),
        vec![
            Assessment {
                subject: 21,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
            },
            Assessment {
                subject: 21,
                stack_id: STACK_ID,
                resource_id: RESOURCE_ID,
                check: CheckId::SandboxStackExpiredRetained,
                classification: Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
            }
        ]
    );
    let active = record(
        21,
        StackEvidence {
            status: Some(StackState::InProgress),
            ..stack_evidence(Some(false))
        },
        good.price,
    );
    assert!(consume(&[active]).is_empty());

    let protected_records = [record(22, stack_evidence(Some(true)), None)];
    let protected = consume(&protected_records);
    assert_eq!(
        protected,
        vec![Assessment {
            subject: 22,
            stack_id: STACK_ID,
            resource_id: RESOURCE_ID,
            check: CheckId::SandboxStackExpiredRetained,
            classification: Classification::Retained,
        }]
    );

    let rejected = record(
        21,
        StackEvidence {
            age_days: None,
            ..good.evidence
        },
        good.price,
    );
    let rejected_records = [rejected];
    let rejected = consume(&rejected_records);
    assert_eq!(rejected.len(), 2);
    assert!(rejected.iter().all(|item| item.classification
        == Classification::NotAssessed(NotAssessedReason::MissingLastUpdate)));
    let recovered_records = [good];
    let recovered = consume(&recovered_records);
    assert_eq!(recovered.len(), 1);
    let recovered = first(&recovered);
    assert_eq!(recovered.check, CheckId::SandboxStackExpiredCleanup);
    assert_eq!(recovered.stack_id, STACK_ID);
    assert_eq!(recovered.resource_id, RESOURCE_ID);
    assert_eq!(
        recovered.classification,
        Classification::Priced {
            monthly_savings: 2500
        }
    );
}

use super::{
    CheckId, Classification, DependencyScope, LambdaAssessment, LambdaBinding, LambdaEvidence,
    LambdaInput, LambdaKind, LambdaObservation, LambdaRates, LambdaResult, NotAssessedReason,
    assess_lambda, classify, recommendations, savings_csv, select_priced,
};
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant, ingest_offer_file},
    rate::RateQuery,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const SKU: &str = "PMC9N5C923BP22G8";
const DIMENSION: &str = "PMC9N5C923BP22G8.JRTCKXETXF.SharedRate";
const DIMENSIONS: [(&str, &str); 3] = [
    ("location", "US East (N. Virginia)"),
    ("regionCode", REGION),
    ("servicecode", "AWSLambda"),
];

trait FixtureResult<T> {
    fn fixture(self, context: &str) -> T;
}

impl<T, E: std::fmt::Debug> FixtureResult<T> for Result<T, E> {
    fn fixture(self, context: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{context}: {error:?}"),
        }
    }
}

impl<T> FixtureResult<T> for Option<T> {
    fn fixture(self, context: &str) -> T {
        assert!(self.is_some(), "{context}: missing fixture value");
        match self {
            Some(value) => value,
            None => std::process::abort(),
        }
    }
}

fn resolved_for(check: CheckId) -> LambdaRates {
    resolved_for_amount(check, "0.0000010000")
}

fn resolved_for_amount(check: CheckId, amount: &str) -> LambdaRates {
    let region = Region::parse(REGION).fixture("valid fixture region");
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid fixture instant");
    let query = RateQuery {
        region: &region,
        sku: SKU,
        dimensions: &DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: DIMENSION,
        currency: Currency::USD,
        at,
        tier: 0,
    };
    LambdaRates::resolve(
        &quote_index_with_description(
            amount,
            "Lambda-GB-Second",
            match check {
                CheckId::LowMeasuredMemory => "AWS Lambda compute GB-second",
                CheckId::OverallocatedEphemeralStorage => "AWS Lambda ephemeral storage GB-second",
            },
        ),
        check,
        query,
    )
}

fn resolved() -> LambdaRates {
    resolved_for(CheckId::LowMeasuredMemory)
}

fn missing() -> LambdaRates {
    LambdaRates::unpriced()
}

fn rate_offer_with_date(
    amount: &str,
    unit: &str,
    effective: &str,
    region: &str,
    publication_date: &str,
) -> Vec<u8> {
    rate_offer_with_description_and_date(
        amount,
        unit,
        effective,
        region,
        publication_date,
        "AWS Lambda compute",
    )
}

fn rate_offer_with_description_and_date(
    amount: &str,
    unit: &str,
    effective: &str,
    region: &str,
    publication_date: &str,
    description: &str,
) -> Vec<u8> {
    let mut dimensions = Map::new();
    dimensions.insert("location".into(), json!("US East (N. Virginia)"));
    dimensions.insert("regionCode".into(), json!(region));
    dimensions.insert("servicecode".into(), json!("AWSLambda"));
    let dimension = DIMENSION;
    let mut products = Map::new();
    products.insert(SKU.into(), json!({"sku": SKU, "attributes": dimensions}));
    let mut price_dimensions = Map::new();
    price_dimensions.insert(
        dimension.into(),
        json!({
            "rateCode": dimension,
            "description": description,
            "unit": unit,
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": amount}
        }),
    );
    let mut price_terms = Map::new();
    price_terms.insert(
        format!("{SKU}.JRTCKXETXF"),
        json!({
            "sku": SKU,
            "offerTermCode": "JRTCKXETXF",
            "effectiveDate": effective,
            "termAttributes": {"operation": "", "purchaseOption": "Standard"},
            "priceDimensions": price_dimensions
        }),
    );
    let mut sku_terms = Map::new();
    sku_terms.insert(SKU.into(), json!(price_terms));
    let mut on_demand = Map::new();
    on_demand.insert("OnDemand".into(), json!(sku_terms));
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": publication_date,
        "products": products,
        "terms": on_demand
    }))
    .fixture("the test offer serializes")
}

fn quote_index(amount: &str, unit: &str) -> PriceIndex {
    quote_index_with_description(amount, unit, "AWS Lambda ephemeral storage GB-second")
}

fn quote_index_with_description(amount: &str, unit: &str, description: &str) -> PriceIndex {
    let bytes = rate_offer_with_description_and_date(
        amount,
        unit,
        "2026-01-01T00:00:00Z",
        REGION,
        "2026-03-01T00:00:00Z",
        description,
    );
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).fixture("valid fixture region"),
        &bytes,
    )
    .fixture("the test price offer is valid")
}

fn evidence(billed_gb_seconds: i128, observation_seconds: i128) -> LambdaEvidence {
    LambdaEvidence {
        allocated_memory_mb: 1_024,
        measured_memory_mb: 256,
        allocated_storage_mb: 10_240,
        measured_storage_mb: 2_560,
        billed_gb_seconds,
        observation_seconds,
        expected_metric_samples: 720,
        observed_metric_samples: 720,
    }
}

fn equal_allocation_without_observation() -> LambdaEvidence {
    let mut e = evidence(200, 0);
    e.allocated_memory_mb = e.measured_memory_mb;
    e
}

#[test]
fn memory_remains_unpriced_without_duration_architecture_quote() {
    let result = classify(
        CheckId::LowMeasuredMemory,
        evidence(200, 2_592_000),
        resolved_for(CheckId::LowMeasuredMemory),
    );
    assert_eq!(
        result,
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
}

#[test]
fn non_divisible_storage_delta_rounds_once_after_applying_rate() {
    let mut e = evidence(1, 2_592_000);
    e.allocated_storage_mb = 1_024;
    e.measured_storage_mb = 256;
    let rates = resolved_for_amount(CheckId::OverallocatedEphemeralStorage, "0.0000020000");
    assert_eq!(
        classify(CheckId::OverallocatedEphemeralStorage, e, rates),
        Classification::Priced { monthly_savings: 1 }
    );
    let next_rates = resolved_for_amount(CheckId::OverallocatedEphemeralStorage, "0.0000010000");
    assert_eq!(
        classify(CheckId::OverallocatedEphemeralStorage, e, next_rates),
        Classification::NotEligible
    );
}

#[test]
fn storage_prices_only_when_dimension_description_proves_ephemeral_storage() {
    let e = evidence(200, 2_592_000);
    let result = classify(
        CheckId::OverallocatedEphemeralStorage,
        e,
        resolved_for(CheckId::OverallocatedEphemeralStorage),
    );
    assert_eq!(
        result,
        Classification::Priced {
            monthly_savings: 150
        }
    );
}

#[test]
fn storage_rate_cannot_authorize_memory_or_be_chosen_by_check_id() {
    let memory_rate = LambdaRates::resolve(
        &quote_index_with_description(
            "0.0000010000",
            "Lambda-GB-Second",
            "AWS Lambda compute GB-second",
        ),
        CheckId::LowMeasuredMemory,
        RateQuery {
            region: &Region::parse(REGION).fixture("valid fixture region"),
            sku: SKU,
            dimensions: &DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: DIMENSION,
            currency: Currency::USD,
            at: PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid fixture instant"),
            tier: 0,
        },
    );
    assert!(memory_rate.quote().is_some());
    let storage_quote = resolved_for(CheckId::OverallocatedEphemeralStorage);
    let mut e = evidence(200, 2_592_000);
    e.allocated_storage_mb = 10_240;
    e.measured_storage_mb = 2_560;
    assert!(matches!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            e,
            storage_quote.clone()
        ),
        Classification::Priced { .. }
    ));
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, e, storage_quote),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
}

#[test]
fn contradictory_dimension_description_cannot_authorize_either_lambda_check() {
    let region = Region::parse(REGION).fixture("valid fixture region");
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid fixture instant");
    let query = RateQuery {
        region: &region,
        sku: SKU,
        dimensions: &DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: DIMENSION,
        currency: Currency::USD,
        at,
        tier: 0,
    };
    let contradictory = quote_index_with_description(
        "0.0000010000",
        "Lambda-GB-Second",
        "Lambda compute ephemeral storage GB-second",
    );
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let rates = LambdaRates::resolve(&contradictory, check, query);
        assert!(rates.quote().is_none());
        assert_eq!(
            classify(check, evidence(200, 2_592_000), rates),
            Classification::NotAssessed(match check {
                CheckId::LowMeasuredMemory => NotAssessedReason::MissingDurationArchitectureQuote,
                CheckId::OverallocatedEphemeralStorage => NotAssessedReason::MissingRate,
            })
        );
    }
}

#[test]
fn ambiguous_lambda_dimension_is_unpriced_for_storage_and_publishes_no_savings() {
    let region = Region::parse(REGION).fixture("valid fixture region");
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid fixture instant");
    let query = RateQuery {
        region: &region,
        sku: SKU,
        dimensions: &DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: DIMENSION,
        currency: Currency::USD,
        at,
        tier: 0,
    };
    let ambiguous_rates = LambdaRates::resolve(
        &quote_index_with_description("0.0000010000", "Lambda-GB-Second", "AWS Lambda GB-second"),
        CheckId::OverallocatedEphemeralStorage,
        query,
    );
    let mut input = deployed_input(
        "fn-ambiguous-storage",
        CheckId::OverallocatedEphemeralStorage,
    );
    input.rates = ambiguous_rates.clone();
    let assessment = assess_lambda([input]);
    assert_eq!(
        sole(&assessment).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(sole(&assessment).monthly_savings(), None);
    assert_eq!(assessment.recommendations().count(), 1);
    assert_eq!(assessment.publication().count(), 0);

    let mut ambiguous_repeat = deployed_input(
        "fn-ambiguous-storage",
        CheckId::OverallocatedEphemeralStorage,
    );
    ambiguous_repeat.rates = ambiguous_rates;
    let conflicting_repeat = assess_lambda([ambiguous_repeat, {
        let mut recovery = deployed_input(
            "fn-ambiguous-storage",
            CheckId::OverallocatedEphemeralStorage,
        );
        recovery.rates = resolved_for(CheckId::OverallocatedEphemeralStorage);
        recovery
    }]);
    assert_eq!(
        sole(&conflicting_repeat).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(conflicting_repeat.publication().count(), 0);

    let recovered = assess_lambda([deployed_input(
        "fn-ambiguous-storage",
        CheckId::OverallocatedEphemeralStorage,
    )]);
    assert_eq!(
        sole(&recovered).classification(),
        Classification::Priced {
            monthly_savings: 150
        }
    );
    assert_eq!(sole(&recovered).monthly_savings(), Some(150));
    assert_eq!(recovered.publication().count(), 1);
}

#[test]
fn check_uses_only_its_bound_evidence_dimension() {
    let mut e = evidence(200, 2_592_000);
    e.allocated_memory_mb = 1_024;
    e.measured_memory_mb = 256;
    e.allocated_storage_mb = 4;
    e.measured_storage_mb = 1;
    assert_eq!(
        classify(
            CheckId::LowMeasuredMemory,
            e,
            resolved_for(CheckId::LowMeasuredMemory)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
    e.allocated_storage_mb = 10_240;
    e.measured_storage_mb = 2_560;
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            e,
            resolved_for(CheckId::OverallocatedEphemeralStorage),
        ),
        Classification::Priced {
            monthly_savings: 150
        }
    );
}

#[test]
fn missing_rate_and_observation_never_become_zero_savings() {
    assert_eq!(
        classify(
            CheckId::LowMeasuredMemory,
            evidence(200, 2_592_000),
            missing(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, evidence(200, 0), resolved(),),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_observation_precedes_no_overallocation() {
    assert_eq!(
        classify(
            CheckId::LowMeasuredMemory,
            equal_allocation_without_observation(),
            resolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn malformed_quantities_and_overflow_are_not_assessed() {
    let mut negative = evidence(-1, 2_592_000);
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, negative, resolved()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    negative.billed_gb_seconds = i128::MAX;
    negative.allocated_storage_mb = i128::MAX;
    negative.measured_storage_mb = 0;
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            negative,
            resolved_for(CheckId::OverallocatedEphemeralStorage),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    negative.billed_gb_seconds = i128::MAX / 2;
    negative.allocated_storage_mb = 2;
    negative.measured_storage_mb = 0;
    let overflowing_rate = resolved_for(CheckId::OverallocatedEphemeralStorage);
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            negative,
            overflowing_rate,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn zero_savings_is_not_published_but_positive_savings_is() {
    let mut e = evidence(200, 2_592_000);
    e.allocated_storage_mb = 10_240;
    e.measured_storage_mb = 2_560;
    let rates = resolved_for(CheckId::OverallocatedEphemeralStorage);
    assert_eq!(
        classify(CheckId::OverallocatedEphemeralStorage, e, rates.clone()),
        Classification::Priced {
            monthly_savings: 150
        }
    );
    e.billed_gb_seconds = 0;
    assert_eq!(
        classify(CheckId::OverallocatedEphemeralStorage, e, rates),
        Classification::NotEligible
    );
}

#[test]
fn storage_equal_allocation_is_not_eligible() {
    let mut e = evidence(200, 2_592_000);
    e.allocated_storage_mb = 10_240;
    e.measured_storage_mb = 10_240;
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            e,
            resolved_for(CheckId::OverallocatedEphemeralStorage),
        ),
        Classification::NotEligible
    );
}

#[test]
fn low_memory_without_pricing_still_checks_evidence_validity() {
    let mut e = evidence(200, 2_592_000);
    e.allocated_memory_mb = e.measured_memory_mb;
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, e, resolved()),
        Classification::NotEligible
    );
}

#[test]
fn batch_consumer_uses_validated_deployed_assessment_for_both_ids() {
    let inputs = [
        deployed_input(
            "arn:aws:lambda:us-east-1:123:function:memory",
            CheckId::LowMeasuredMemory,
        ),
        deployed_input(
            "arn:aws:lambda:us-east-1:123:function:storage",
            CheckId::OverallocatedEphemeralStorage,
        ),
    ];
    let report = select_priced(inputs);
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.publication().count(), 1);
    assert_eq!(report.recommendations().count(), 2);
    assert_eq!(
        report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
    assert_eq!(report.items()[0].monthly_savings(), None);
    assert_eq!(report.items()[1].monthly_savings(), Some(150));
}

#[test]
fn batch_consumer_rejects_missing_prerequisites_after_valid_case_and_recovers() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let valid = deployed_input("arn:aws:lambda:us-east-1:123:function:boundary", check);
        let mut adverse = valid.clone();
        adverse.evidence.billed_gb_seconds = None;
        let rejected = select_priced([valid.clone(), adverse.clone()]);
        assert_eq!(sole(&rejected).input().check, check);
        assert_eq!(
            sole(&rejected).classification(),
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        );
        assert_eq!(rejected.recommendations().count(), 1);
        assert_eq!(rejected.publication().count(), 0);

        let same_batch_recovery = select_priced([valid.clone(), adverse.clone(), valid.clone()]);
        assert_eq!(
            sole(&same_batch_recovery).classification(),
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        );
        assert_eq!(same_batch_recovery.publication().count(), 0);
        let recovered = select_priced([valid.clone()]);
        assert_eq!(sole(&recovered).monthly_savings(), expected_savings(check));
        assert_eq!(
            recovered.publication().count(),
            expected_publications(check)
        );

        let mut missing_scope = valid.clone();
        missing_scope.dependency_scope = None;
        let rejected_copy = select_priced([valid.clone(), missing_scope.clone()]);
        assert_eq!(
            sole(&rejected_copy).classification(),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_eq!(rejected_copy.publication().count(), 0);
        let next_same_batch_recovery =
            select_priced([valid.clone(), missing_scope.clone(), valid.clone()]);
        assert_eq!(
            sole(&next_same_batch_recovery).classification(),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_eq!(next_same_batch_recovery.publication().count(), 0);
        let recovered_copy = select_priced([valid.clone()]);
        assert_eq!(
            sole(&recovered_copy).monthly_savings(),
            expected_savings(check)
        );
        assert_eq!(
            recovered_copy.publication().count(),
            expected_publications(check)
        );

        let mut short_lookback = valid.clone();
        short_lookback.evidence.observation_seconds = Some(LOOKBACK_SECONDS - 1);
        let rejected_selection = select_priced([valid.clone(), short_lookback.clone()]);
        assert_eq!(
            sole(&rejected_selection).classification(),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
        assert_eq!(rejected_selection.publication().count(), 0);
        let batch_retry = select_priced([valid.clone(), short_lookback.clone(), valid.clone()]);
        assert_eq!(
            sole(&batch_retry).classification(),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
        assert_eq!(batch_retry.publication().count(), 0);
        let recovered_selection = select_priced([valid.clone()]);
        assert_eq!(
            sole(&recovered_selection).monthly_savings(),
            expected_savings(check)
        );
        assert_eq!(
            recovered_selection.publication().count(),
            expected_publications(check)
        );

        let mut equal_allocation = valid.clone();
        let allocated_observation = allocated_observation(&equal_allocation);
        set_measured_observation(&mut equal_allocation, allocated_observation);
        let invalid_clone = select_priced([valid.clone(), equal_allocation.clone()]);
        assert_eq!(
            sole(&invalid_clone).classification(),
            Classification::NotEligible
        );
        assert_eq!(invalid_clone.recommendations().count(), 0);
        assert_eq!(invalid_clone.publication().count(), 0);

        for rows in [
            [valid.clone(), equal_allocation.clone(), valid.clone()],
            [
                equal_allocation.clone(),
                valid.clone(),
                equal_allocation.clone(),
            ],
        ] {
            let blocked = select_priced(rows);
            assert_eq!(sole(&blocked).classification(), Classification::NotEligible);
            assert_eq!(blocked.recommendations().count(), 0);
            assert_eq!(blocked.publication().count(), 0);
        }
    }
}

#[test]
fn batch_consumer_deduplicates_each_subject_check_and_blocks_excluded_inputs() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let valid = deployed_input("arn:aws:lambda:us-east-1:123:function:duplicate", check);
        let duplicate = select_priced([valid.clone(), valid.clone()]);
        assert_eq!(duplicate.items().len(), 1);
        assert_eq!(
            sole(&duplicate).monthly_savings(),
            if check == CheckId::LowMeasuredMemory {
                None
            } else {
                Some(150)
            }
        );
        assert_eq!(
            duplicate.publication().count(),
            if check == CheckId::LowMeasuredMemory {
                0
            } else {
                1
            }
        );

        let mut protected = valid.clone();
        protected.protected = true;
        let blocked = select_priced([valid.clone(), protected]);
        assert_eq!(sole(&blocked).classification(), Classification::NotEligible);
        assert_eq!(blocked.recommendations().count(), 0);
        assert_eq!(blocked.publication().count(), 0);

        let mut retained = valid.clone();
        retained.retained = true;
        let next_blocked = select_priced([valid, retained]);
        assert_eq!(
            sole(&next_blocked).classification(),
            Classification::NotEligible
        );
        assert_eq!(next_blocked.recommendations().count(), 0);
        assert_eq!(next_blocked.publication().count(), 0);
    }
}

#[test]
fn ephemeral_storage_uses_full_configured_allocation() {
    let rates = resolved_for(CheckId::OverallocatedEphemeralStorage);
    for (allocated, measured, expected) in [
        (10_240, 2_560, 150),
        (10_240, 2_559, 150),
        (10_240, 2_561, 0),
        (10_240, 10_240, 0),
    ] {
        let mut e = evidence(200, 2_592_000);
        e.allocated_storage_mb = allocated;
        e.measured_storage_mb = measured;
        let result = classify(CheckId::OverallocatedEphemeralStorage, e, rates.clone());
        match expected {
            0 => assert_eq!(result, Classification::NotEligible),
            amount => assert_eq!(
                result,
                Classification::Priced {
                    monthly_savings: amount
                }
            ),
        }
    }
}

#[test]
fn lambda_rate_requires_authenticated_quote_bound_to_check() {
    let valid = resolved_for(CheckId::LowMeasuredMemory);
    assert!(valid.quote().is_some());
    let rates = resolved_for(CheckId::OverallocatedEphemeralStorage);
    let quote = rates.quote().fixture("a matching source quote resolves");
    assert_eq!(quote.check(), CheckId::OverallocatedEphemeralStorage);
    assert_eq!(quote.sku(), SKU);
    assert_eq!(
        quote.dimensions(),
        &[
            ("location".to_owned(), "US East (N. Virginia)".to_owned()),
            ("regionCode".to_owned(), REGION.to_owned()),
            ("servicecode".to_owned(), "AWSLambda".to_owned()),
        ]
    );
    assert_eq!(quote.dimension_code(), DIMENSION);
    assert_eq!(quote.region().as_str(), REGION);
    assert_eq!(
        quote.at(),
        PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid instant")
    );
    assert_eq!(quote.published_on().year(), 2026);
    assert_eq!(quote.published_on().month(), 3);
    assert_eq!(quote.published_on().day(), 1);
    assert_eq!(quote.partition(), Partition::Aws);
    assert_eq!(quote.unit(), "Lambda-GB-Second");
    assert_eq!(
        quote.dimension_description(),
        "AWS Lambda ephemeral storage GB-second"
    );
    assert_eq!(quote.currency(), Currency::USD);
    assert_eq!(quote.term_type(), "OnDemand");
    assert_eq!(quote.tier(), 0);
    assert!(quote.source_sha256().iter().any(|byte| *byte != 0));
    assert!(quote.effective_interval().contains_instant(quote.at()));
    assert_eq!(
        rates.quote().map(|q| q.usd_scaled_units_per_gb_second()),
        Some(10_000)
    );

    let matching_evidence = evidence(200, 2_592_000);
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            matching_evidence,
            rates.clone(),
        ),
        Classification::Priced {
            monthly_savings: 150
        }
    );
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, matching_evidence, rates,),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
}

#[test]
fn absent_wrong_unit_or_future_quote_never_prices_and_recovery_is_fresh() {
    let region = Region::parse(REGION).fixture("valid fixture region");
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").fixture("valid fixture instant");
    let query = RateQuery {
        region: &region,
        sku: SKU,
        dimensions: &DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: DIMENSION,
        currency: Currency::USD,
        at,
        tier: 0,
    };
    let active = LambdaRates::resolve(
        &quote_index_with_description(
            "0.0000010000",
            "Lambda-GB-Second",
            "AWS Lambda ephemeral storage GB-second",
        ),
        CheckId::LowMeasuredMemory,
        query,
    );
    let wrong_unit = LambdaRates::resolve(
        &quote_index_with_description(
            "0.0000010000",
            "Requests",
            "AWS Lambda ephemeral storage GB-second",
        ),
        CheckId::LowMeasuredMemory,
        query,
    );
    let future = LambdaRates::resolve(
        &quote_index_with_description(
            "0.0000010000",
            "Lambda-GB-Second",
            "AWS Lambda ephemeral storage GB-second",
        ),
        CheckId::LowMeasuredMemory,
        RateQuery {
            at: PriceInstant::parse("2026-04-01T00:00:00Z").fixture("valid instant"),
            ..query
        },
    );
    let stale = LambdaRates::resolve(
        &ingest_offer_file(
            Partition::Aws,
            region.clone(),
            &rate_offer_with_date(
                "0.0000010000",
                "Lambda-GB-Second",
                "2026-01-01T00:00:00Z",
                REGION,
                "2026-02-28T00:00:00Z",
            ),
        )
        .fixture("stale fixture index is well-formed"),
        CheckId::LowMeasuredMemory,
        query,
    );
    let wrong_dimension = LambdaRates::resolve(
        &quote_index("0.0000010000", "Lambda-GB-Second"),
        CheckId::LowMeasuredMemory,
        RateQuery {
            dimension_code: "other.dimension",
            ..query
        },
    );
    let wrong_currency = LambdaRates::resolve(
        &quote_index("0.0000010000", "Lambda-GB-Second"),
        CheckId::LowMeasuredMemory,
        RateQuery {
            currency: Currency::EUR,
            ..query
        },
    );
    let wrong_region_index = quote_index("0.0000010000", "Lambda-GB-Second");
    let wrong_region_region = Region::parse("us-west-2").fixture("valid fixture region");
    let wrong_region = LambdaRates::resolve(
        &wrong_region_index,
        CheckId::LowMeasuredMemory,
        RateQuery {
            region: &wrong_region_region,
            ..query
        },
    );
    let e = evidence(200, 2_592_000);
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, e, active.clone()),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
    let missing_dependency = LambdaInput {
        dependency_scope: None,
        ..deployed_input("fn-dependency-missing", CheckId::LowMeasuredMemory)
    };
    let unassessed = assess_lambda([missing_dependency]);
    assert_eq!(
        sole(&unassessed).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(unassessed.publication().count(), 0);
    assert_eq!(
        classify(
            CheckId::OverallocatedEphemeralStorage,
            LambdaEvidence {
                measured_storage_mb: 4,
                ..e
            },
            active.clone(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::LowMeasuredMemory,
            LambdaEvidence {
                allocated_memory_mb: i128::MAX,
                measured_memory_mb: 0,
                ..e
            },
            active.clone(),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    for rejected in [
        wrong_unit,
        wrong_dimension,
        future,
        stale,
        wrong_currency,
        wrong_region,
        missing(),
    ] {
        assert_eq!(
            classify(CheckId::LowMeasuredMemory, e, rejected),
            Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
        );
    }
    assert_eq!(
        classify(CheckId::LowMeasuredMemory, e, active),
        Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
    );
}

#[test]
fn missing_required_dependency_scope_and_interval_stay_not_assessed_then_recover() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut input = deployed_input("fn-scope-recovery", check);
        input.rates = resolved_for(check);
        if check == CheckId::LowMeasuredMemory {
            input.evidence.allocated_memory_mb = Some(4);
            input.evidence.measured_memory_mb = Some(1);
        }
        input.dependency_scope = None;
        let missing_scope = assess_lambda([input.clone()]);
        assert_eq!(
            sole(&missing_scope).classification(),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_eq!(missing_scope.publication().count(), 0);

        input.dependency_scope = Some(scope(check));
        input.evidence.observation_seconds = Some(LOOKBACK_SECONDS - 1);
        let incomplete = assess_lambda([input.clone()]);
        assert_eq!(
            sole(&incomplete).classification(),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
        assert_eq!(incomplete.publication().count(), 0);

        input.evidence.observation_seconds = Some(LOOKBACK_SECONDS);
        let recovered = assess_lambda([input]);
        assert_eq!(sole(&recovered).monthly_savings(), expected_savings(check));
        assert_eq!(
            recovered.publication().count(),
            expected_publications(check)
        );
    }
}

#[test]
fn full_interval_with_incomplete_metric_samples_is_not_assessed() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let complete = deployed_input("fn-gapped-metrics", check);
        let complete_result = assess_lambda([complete.clone()]);
        assert_eq!(
            sole(&complete_result).classification(),
            match expected_savings(check) {
                Some(monthly_savings) => Classification::Priced { monthly_savings },
                None =>
                    Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote,),
            }
        );

        let mut gapped = complete;
        gapped.evidence.observed_metric_samples = Some(719);
        gapped.evidence.measured_memory_mb = Some(255);
        gapped.evidence.measured_storage_mb = Some(2_559);
        let result = assess_lambda([gapped]);
        assert_eq!(
            sole(&result).classification(),
            Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
        );
        assert_eq!(sole(&result).monthly_savings(), None);
        assert_eq!(result.publication().count(), 0);
        assert_eq!(result.recommendations().count(), 0);
    }
}

#[test]
fn equal_but_insufficient_metric_samples_are_not_assessed() {
    for (subject, samples) in [
        ("fn-equal-insufficient-samples", 1),
        ("fn-one-sample-short", 719),
    ] {
        for check in [
            CheckId::LowMeasuredMemory,
            CheckId::OverallocatedEphemeralStorage,
        ] {
            let mut equal_insufficient = deployed_input(subject, check);
            equal_insufficient.evidence.expected_metric_samples = Some(samples);
            equal_insufficient.evidence.observed_metric_samples = Some(samples);
            let result = assess_lambda([equal_insufficient]);
            assert_eq!(
                sole(&result).classification(),
                Classification::NotAssessed(NotAssessedReason::IncompleteMetricCoverage)
            );
            assert_eq!(sole(&result).monthly_savings(), None);
            assert_eq!(result.publication().count(), 0);
            assert_eq!(result.recommendations().count(), 0);
        }
    }
}

#[test]
fn metric_samples_at_required_boundary_are_assessed() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut boundary = deployed_input("fn-required-boundary-samples", check);
        boundary.evidence.expected_metric_samples = Some(720);
        boundary.evidence.observed_metric_samples = Some(720);
        let result = assess_lambda([boundary]);
        assert_eq!(
            sole(&result).classification(),
            match expected_savings(check) {
                Some(monthly_savings) => Classification::Priced { monthly_savings },
                None =>
                    Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote,),
            }
        );
    }
}

#[test]
fn equal_allocation_suppresses_pricing_and_later_input_recovers() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut valid = deployed_input("fn-equal-allocation-recovery", check);
        valid.rates = resolved_for(check);
        let mut equal_allocation = valid.clone();
        set_measured_observation(&mut equal_allocation, allocated_observation(&valid));
        for rows in [
            [valid.clone(), equal_allocation.clone()],
            [equal_allocation, valid],
        ] {
            let rejected = assess_lambda(rows);
            assert_eq!(
                sole(&rejected).classification(),
                Classification::NotEligible
            );
            assert_eq!(rejected.publication().count(), 0);
            assert_eq!(rejected.recommendations().count(), 0);
        }

        let recovered = assess_lambda([deployed_input("fn-equal-allocation-recovery", check)]);
        assert_eq!(sole(&recovered).monthly_savings(), expected_savings(check));
        assert_eq!(
            recovered.publication().count(),
            expected_publications(check)
        );
    }
}

#[test]
fn check_ids_and_units_are_stable() {
    assert_eq!(
        CheckId::LowMeasuredMemory.as_str(),
        "lambda.low_measured_memory"
    );
    assert_eq!(
        CheckId::OverallocatedEphemeralStorage.as_str(),
        "lambda.overallocated_ephemeral_storage"
    );
    assert_ne!(
        CheckId::LowMeasuredMemory.as_str(),
        CheckId::OverallocatedEphemeralStorage.as_str()
    );
    assert_eq!(
        CheckId::LowMeasuredMemory.source_unit().0,
        "cloudwatch:Lambda+Lambda:GetFunctionConfiguration"
    );
    assert_eq!(CheckId::LowMeasuredMemory.source_unit().1, "GB-second");
    assert_eq!(
        CheckId::OverallocatedEphemeralStorage.source_unit().0,
        "cloudwatch:Lambda+Lambda:GetFunctionConfiguration"
    );
    assert_eq!(
        CheckId::OverallocatedEphemeralStorage.source_unit().1,
        "GB-second"
    );
}

const LOOKBACK_SECONDS: i128 = 2_592_000;

fn expected_savings(check: CheckId) -> Option<i128> {
    match check {
        CheckId::LowMeasuredMemory => None,
        CheckId::OverallocatedEphemeralStorage => Some(150),
    }
}

fn expected_publications(check: CheckId) -> usize {
    usize::from(check == CheckId::OverallocatedEphemeralStorage)
}

fn observation() -> LambdaObservation {
    LambdaObservation {
        allocated_memory_mb: Some(1_024),
        measured_memory_mb: Some(256),
        allocated_storage_mb: Some(10_240),
        measured_storage_mb: Some(2_560),
        billed_gb_seconds: Some(200),
        observation_seconds: Some(LOOKBACK_SECONDS),
        expected_metric_samples: Some(720),
        observed_metric_samples: Some(720),
    }
}

fn scope(check: CheckId) -> DependencyScope {
    match check {
        CheckId::LowMeasuredMemory => DependencyScope::MemoryGbSecond,
        CheckId::OverallocatedEphemeralStorage => DependencyScope::EphemeralStorageGbSecond,
    }
}

fn deployed_input(subject: &str, check: CheckId) -> LambdaInput {
    LambdaInput {
        subject: subject.to_owned(),
        binding: None,
        check,
        kind: LambdaKind::Function,
        evidence: observation(),
        rates: resolved_for(check),
        dependency_scope: Some(scope(check)),
        retained: false,
        protected: false,
    }
}

fn sole(assessment: &LambdaAssessment) -> &LambdaResult {
    assert_eq!(assessment.items().len(), 1);
    assessment.items().first().fixture("one assessment result")
}

fn set_allocated_observation(input: &mut LambdaInput, value: Option<i128>) {
    match input.check {
        CheckId::LowMeasuredMemory => input.evidence.allocated_memory_mb = value,
        CheckId::OverallocatedEphemeralStorage => {
            input.evidence.allocated_storage_mb = value;
        }
    }
}

fn set_measured_observation(input: &mut LambdaInput, value: Option<i128>) {
    match input.check {
        CheckId::LowMeasuredMemory => input.evidence.measured_memory_mb = value,
        CheckId::OverallocatedEphemeralStorage => {
            input.evidence.measured_storage_mb = value;
        }
    }
}

fn allocated_observation(input: &LambdaInput) -> Option<i128> {
    match input.check {
        CheckId::LowMeasuredMemory => input.evidence.allocated_memory_mb,
        CheckId::OverallocatedEphemeralStorage => input.evidence.allocated_storage_mb,
    }
}

#[test]
fn policy_table_specifies_each_lambda_slice() {
    for (check, id, signal, price_evidence, remediation) in [
        (
            CheckId::LowMeasuredMemory,
            "lambda.low_measured_memory",
            "complete 30-day p99 memory peak is at most the configured allocation threshold",
            "price dimension description contains compute and not ephemeral storage",
            "right-size memory toward the evidenced peak; do not delete the function",
        ),
        (
            CheckId::OverallocatedEphemeralStorage,
            "lambda.overallocated_ephemeral_storage",
            "complete 30-day p99 ephemeral storage use is at most the configured allocation threshold",
            "price dimension description contains ephemeral and storage and not compute",
            "right-size ephemeral storage toward the evidenced peak; retain required /tmp data",
        ),
    ] {
        let policy = check.policy();
        assert_eq!(policy.check, check);
        assert_eq!(check.as_str(), id);
        assert_eq!(policy.eligible_kind, LambdaKind::Function);
        assert_eq!(
            policy.aws_source,
            "AWS Lambda GetFunctionConfiguration + CloudWatch Lambda metrics"
        );
        assert_eq!(policy.allocated_unit, "MB");
        assert_eq!(policy.measured_unit, "MB");
        assert_eq!(policy.billing_unit, "GB-second");
        assert_eq!(policy.savings_unit, "USD micros/month");
        assert_eq!(policy.evidenced_signal, signal);
        assert_eq!(policy.lookback_seconds, LOOKBACK_SECONDS);
        assert_eq!(policy.required_dependency_scope, scope(check));
        assert_eq!(policy.required_price_dimension_evidence, price_evidence);
        assert_eq!(
            policy.exclusions,
            "non-Function kinds, protected or retained functions, headroom and temporary-file peaks, triggers, aliases, event sources, schedules, required concurrency, and untraced dependencies"
        );
        assert_eq!(policy.remediation, remediation);
    }
}

#[test]
fn deployed_boundary_isolates_each_id_evidence_and_price() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut input = deployed_input("arn:aws:lambda:us-east-1:123:function:example", check);
        input.rates = resolved_for(check);
        match check {
            CheckId::LowMeasuredMemory => {
                input.evidence.measured_storage_mb = input.evidence.allocated_storage_mb;
            }
            CheckId::OverallocatedEphemeralStorage => {
                input.evidence.measured_memory_mb = input.evidence.allocated_memory_mb;
            }
        }
        let expected_evidence = input.evidence;
        let assessment = assess_lambda([input]);
        let result = sole(&assessment);
        assert_eq!(result.input().check, check);
        assert_eq!(result.input().evidence, expected_evidence);
        let expected = match check {
            CheckId::LowMeasuredMemory => {
                Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
            }
            CheckId::OverallocatedEphemeralStorage => Classification::Priced {
                monthly_savings: 150,
            },
        };
        assert_eq!(result.classification(), expected);
        assert_eq!(
            result.monthly_savings(),
            if check == CheckId::LowMeasuredMemory {
                None
            } else {
                Some(150)
            }
        );
        assert_eq!(assessment.recommendations().count(), 1);
        assert_eq!(
            assessment.publication().count(),
            if check == CheckId::LowMeasuredMemory {
                0
            } else {
                1
            }
        );
        assert!(
            assessment
                .items()
                .iter()
                .all(|item| item.input().check == check)
        );
    }
}

#[test]
fn deployed_boundary_emits_explicit_unpriced_reason() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut input = deployed_input("fn-unpriced", check);
        input.rates = missing();
        let assessment = assess_lambda([input]);
        let result = sole(&assessment);
        assert_eq!(
            result.classification(),
            Classification::NotAssessed(match check {
                CheckId::LowMeasuredMemory => NotAssessedReason::MissingDurationArchitectureQuote,
                CheckId::OverallocatedEphemeralStorage => NotAssessedReason::MissingRate,
            })
        );
        assert_eq!(result.monthly_savings(), None);
        assert_eq!(assessment.recommendations().count(), 1);
        assert_eq!(assessment.publication().count(), 0);
    }
}

#[test]
fn adverse_rows_immediately_after_valid_never_reuse_success() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        for adverse_case in 0..4 {
            assert_adverse_row_after_valid(check, adverse_case);
        }
    }
}

fn assert_adverse_row_after_valid(check: CheckId, adverse_case: u8) {
    let mut valid = deployed_input("fn-repeated", check);
    valid.rates = resolved_for(check);
    let mut rejected = valid.clone();
    let expected = match adverse_case {
        0 => {
            set_allocated_observation(&mut rejected, None);
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        }
        1 => {
            rejected.evidence.observation_seconds = None;
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        }
        2 => {
            rejected.dependency_scope = None;
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        }
        3 => {
            let allocated = allocated_observation(&rejected);
            set_measured_observation(&mut rejected, allocated);
            Classification::NotEligible
        }
        _ => {
            eprintln!("bounded adverse case index exceeded: {adverse_case}");
            std::process::abort()
        }
    };

    let after_valid = assess_lambda([valid.clone(), rejected.clone()]);
    assert_eq!(after_valid.items().len(), 1);
    assert_eq!(sole(&after_valid).classification(), expected);
    assert_eq!(sole(&after_valid).monthly_savings(), None);
    assert_eq!(sole(&after_valid).input().evidence, rejected.evidence);
    assert_eq!(after_valid.publication().count(), 0);

    let fresh = assess_lambda([rejected]);
    assert_eq!(sole(&fresh).classification(), expected);
    assert_eq!(fresh.publication().count(), 0);
    if expected == Classification::NotEligible {
        assert_eq!(after_valid.recommendations().count(), 0);
        assert_eq!(fresh.recommendations().count(), 0);
    } else {
        assert_eq!(after_valid.recommendations().count(), 1);
        assert_eq!(fresh.recommendations().count(), 1);
    }

    let recovered = assess_lambda([valid]);
    assert_eq!(sole(&recovered).monthly_savings(), expected_savings(check));
    assert_eq!(
        recovered.publication().count(),
        expected_publications(check)
    );
}

#[test]
fn dependency_scope_and_lookback_are_required() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut wrong_scope = deployed_input("fn-scope", check);
        wrong_scope.dependency_scope = Some(match scope(check) {
            DependencyScope::MemoryGbSecond => DependencyScope::EphemeralStorageGbSecond,
            DependencyScope::EphemeralStorageGbSecond => DependencyScope::MemoryGbSecond,
        });
        assert_eq!(
            sole(&assess_lambda([wrong_scope])).classification(),
            Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch)
        );

        let mut short_lookback = deployed_input("fn-lookback", check);
        short_lookback.evidence.observation_seconds = Some(LOOKBACK_SECONDS - 1);
        assert_eq!(
            sole(&assess_lambda([short_lookback])).classification(),
            Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
        );

        let valid = deployed_input("fn-age-not-a-scope", check);
        assert_eq!(
            sole(&assess_lambda([valid])).classification(),
            if check == CheckId::LowMeasuredMemory {
                Classification::NotAssessed(NotAssessedReason::MissingDurationArchitectureQuote)
            } else {
                Classification::Priced {
                    monthly_savings: 150,
                }
            }
        );
    }
}

#[test]
fn zero_storage_delta_is_not_published() {
    let mut input = deployed_input(
        "fn-zero-storage-delta",
        CheckId::OverallocatedEphemeralStorage,
    );
    set_allocated_observation(&mut input, Some(10_240));
    set_measured_observation(&mut input, Some(10_240));
    let assessment = assess_lambda([input]);
    assert_eq!(
        sole(&assessment).classification(),
        Classification::NotEligible
    );
    assert_eq!(assessment.publication().count(), 0);
}

#[test]
fn consuming_boundary_deduplicates_and_conflicting_repeats_fail_closed() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let input = deployed_input("fn-duplicate", check);
        let duplicate = assess_lambda([input.clone(), input.clone()]);
        assert_eq!(duplicate.items().len(), 1);
        assert_eq!(
            duplicate.publication().count(),
            expected_publications(check)
        );
        assert_eq!(sole(&duplicate).monthly_savings(), expected_savings(check));

        let mut changed = input.clone();
        changed.evidence.billed_gb_seconds = Some(202);
        for rows in [[input.clone(), changed.clone()], [changed, input.clone()]] {
            let assessment = assess_lambda(rows);
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                sole(&assessment).classification(),
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
            assert_eq!(sole(&assessment).monthly_savings(), None);
            assert_eq!(assessment.publication().count(), 0);
        }
    }
}

#[test]
fn public_boundary_keys_duplicates_by_subject_and_id() {
    let memory = deployed_input("fn-shared", CheckId::LowMeasuredMemory);
    let storage = deployed_input("fn-shared", CheckId::OverallocatedEphemeralStorage);
    let assessment = assess_lambda([memory.clone(), memory, storage.clone(), storage]);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().count(), 1);
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        assert_eq!(
            assessment
                .items()
                .iter()
                .filter(|item| item.input().check == check)
                .count(),
            1
        );
    }
}

#[test]
fn irrelevant_missing_dimension_does_not_change_the_other_id() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let input = deployed_input("fn-independent", check);
        let mut irrelevant_absent = input.clone();
        match check {
            CheckId::LowMeasuredMemory => {
                irrelevant_absent.evidence.allocated_storage_mb = None;
                irrelevant_absent.evidence.measured_storage_mb = None;
            }
            CheckId::OverallocatedEphemeralStorage => {
                irrelevant_absent.evidence.allocated_memory_mb = None;
                irrelevant_absent.evidence.measured_memory_mb = None;
            }
        }
        let assessment = assess_lambda([input, irrelevant_absent]);
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(sole(&assessment).monthly_savings(), expected_savings(check));
        assert_eq!(
            assessment.publication().count(),
            expected_publications(check)
        );
    }
}

#[test]
fn excluded_adverse_rows_with_missing_rates_are_not_recommended_and_recover() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut valid = deployed_input("fn-excluded-adverse", check);
        valid.rates = resolved_for(check);
        if check == CheckId::LowMeasuredMemory {
            valid.evidence.allocated_memory_mb = Some(4);
            valid.evidence.measured_memory_mb = Some(1);
        }
        for protected_case in [true, false] {
            assert_excluded_adverse_row_recovers(&valid, check, protected_case);
        }
    }
}

fn assert_excluded_adverse_row_recovers(valid: &LambdaInput, check: CheckId, protected_case: bool) {
    let mut rejected = valid.clone();
    rejected.rates = missing();
    if protected_case {
        rejected.protected = true;
    } else {
        rejected.retained = true;
    }

    let after_valid = assess_lambda([valid.clone(), rejected.clone()]);
    assert_eq!(
        sole(&after_valid).classification(),
        Classification::NotEligible
    );
    assert_eq!(after_valid.recommendations().count(), 0);
    assert_eq!(after_valid.publication().count(), 0);

    let fresh = assess_lambda([rejected]);
    assert_eq!(sole(&fresh).classification(), Classification::NotEligible);
    assert_eq!(fresh.recommendations().count(), 0);
    assert_eq!(fresh.publication().count(), 0);

    let recovered = assess_lambda([valid.clone()]);
    assert_eq!(sole(&recovered).monthly_savings(), expected_savings(check));
    assert_eq!(recovered.recommendations().count(), 1);
    assert_eq!(
        recovered.publication().count(),
        expected_publications(check)
    );
}

#[cfg(test)]
mod consumer {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    fn resource(subject: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").fixture("account"),
            region: Region::parse(REGION).fixture("region"),
            kind: Kind::parse("AWS::Lambda::Function").fixture("kind"),
            id: ResourceId::parse(subject).fixture("resource ID"),
        }
    }

    fn finding(check: CheckId, subject: &str, evidence_byte: u8) -> Finding {
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
                .fixture("evidence context"),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
        })
        .fixture("evidence envelope");
        Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: b"cur://lambda",
            evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
            period: 17,
            envelope,
        })
        .fixture("finding")
    }

    fn safe_report<'data>(view: &AssessmentView<'data>) -> ShareSafeReport<'data> {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
        share_view(view, &policy).fixture("share-safe view")
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 48, rng_seed: RngSeed::Fixed(31003), ..ProptestConfig::default() })]

        #[test]
        fn both_public_policy_ids_emit_bound_csv_savings(
            measured in 1_i16..=16,
            delta in 8_i16..=32,
            billed in 1_000_i16..=10_000,
        ) {
            let converted_measured = i128::from(measured);
            let converted_delta = i128::from(delta);
            let allocated = converted_measured * 4 + converted_delta;
            let converted_billed = i128::from(billed);
            for (check, evidence_byte) in [
                (CheckId::LowMeasuredMemory, 41),
                (CheckId::OverallocatedEphemeralStorage, 42),
            ] {
                let subject = match check {
                    CheckId::LowMeasuredMemory => "lambda-memory-property",
                    CheckId::OverallocatedEphemeralStorage => "lambda-storage-property",
                };
                let resource_key = resource(subject);
                let item_finding = finding(check, subject, evidence_byte);
                let findings = [&item_finding];
                let coverage = [ResourceCoverageEvidence::new(
                    &resource_key,
                    Eligibility::Eligible,
                    true,
                    b"cur://lambda",
                )];
                let source: &[u8] = b"cur://lambda";
                let source_links = [(&resource_key, source)];
                let finding_resources = [FindingResourceBinding::new(&item_finding, &resource_key)];
                let mut builder = ViewBuilder::new();
                builder
                    .add_section_with_finding_resources(
                        SectionInput {
                            id: "lambda-property",
                            status: SectionStatus::Complete,
                            findings: &findings,
                            eligible_resources: ResourceDenominator::Known {
                                eligible: 1,
                                observed: 1,
                            },
                            default_resources: ResourceDenominator::Known {
                                eligible: 0,
                                observed: 0,
                            },
                            resource_coverage: &coverage,
                            expected_scopes: ScopeDenominator::Known { expected: 0 },
                            scope_outcomes: &[],
                            source_links: &source_links,
                            scope_explanations: &[],
                            observed_at_ms: 1_735_689_600_000,
                        },
                        &finding_resources,
                    )
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let view = builder.finish();

                let mut input = deployed_input(subject, check);
                input.binding = Some(LambdaBinding {
                    resource: resource_key.clone(),

                    source: "cur://lambda".to_owned(),
                    stable_id: item_finding.stable_id(),
                    evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
                    period: 17,
                });
                input.evidence.billed_gb_seconds = Some(converted_billed);
                input.evidence.observation_seconds = Some(LOOKBACK_SECONDS);
                match check {
                    CheckId::LowMeasuredMemory => {
                        input.evidence.allocated_memory_mb = Some(allocated);
                        input.evidence.measured_memory_mb = Some(i128::from(converted_measured));
                    }
                    CheckId::OverallocatedEphemeralStorage => {
                        input.evidence.allocated_storage_mb = Some(allocated);
                        input.evidence.measured_storage_mb = Some(i128::from(converted_measured));
                    }
                }

                let assessment = assess_lambda([input]);
                let projected = recommendations(&view, &assessment);
                if check == CheckId::LowMeasuredMemory {
                    prop_assert_eq!(
                        assessment.items()[0].classification(),
                        Classification::NotAssessed(
                            NotAssessedReason::MissingDurationArchitectureQuote,
                        ),
                    );
                    prop_assert_eq!(projected.len(), 1);
                    let Some(recommendation) = projected.first() else {
                        return Err(TestCaseError::fail("unpriced memory finding was not projected"));
                    };
                    prop_assert_eq!(recommendation.check_id(), check.as_str());
                    prop_assert_eq!(recommendation.priced_monthly_savings_micros(), None);
                    prop_assert_eq!(assessment.publication().count(), 0);
                    let safe = safe_report(&view);
                    prop_assert!(matches!(
                        savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly),
                        Ok(csv) if csv == SAVINGS_CSV_HEADER
                    ));

                    continue;
                }
                let expected = converted_billed * (allocated - converted_measured) / allocated;
                prop_assert!(expected > 0);
                prop_assert_eq!(projected.len(), 1);
                let Some(recommendation) = projected.first() else {
                    return Err(TestCaseError::fail("priced result was not projected"));
                };
                prop_assert_eq!(recommendation.subject_id(), subject);
                prop_assert_eq!(recommendation.check_id(), check.as_str());
                prop_assert_eq!(recommendation.priced_monthly_savings_micros(), Some(expected));

                let safe = safe_report(&view);
                let csv_result = savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly);
                prop_assert!(csv_result.is_ok(), "bound priced Lambda result failed to encode: {csv_result:?}");
                let csv = match csv_result {
                    Ok(csv) => csv,
                    Err(error) => return Err(TestCaseError::fail(error.to_string())),
                };
                let expected_amount = format!("123456789012,0.{expected:06},USD,monthly,known");
                prop_assert_eq!(csv.matches(&expected_amount).count(), 1);
            }
        }
    }

    #[test]
    fn same_lambda_resource_projects_only_its_scoped_check_findings() {
        let subject = "lambda-projector-01";
        let resource_key = resource(subject);
        let memory_finding = finding(CheckId::LowMeasuredMemory, subject, 31);
        let storage_finding = finding(CheckId::OverallocatedEphemeralStorage, subject, 32);
        let findings = [&memory_finding, &storage_finding];
        let coverage = [ResourceCoverageEvidence::new(
            &resource_key,
            Eligibility::Eligible,
            true,
            b"cur://lambda",
        )];
        let source_links = [(&resource_key, b"cur://lambda".as_slice())];
        let finding_resources = [
            FindingResourceBinding::new(&memory_finding, &resource_key),
            FindingResourceBinding::new(&storage_finding, &resource_key),
        ];
        let mut builder = ViewBuilder::new();
        builder
            .add_section_with_finding_resources(
                SectionInput {
                    id: "lambda-waste",
                    status: SectionStatus::Complete,
                    findings: &findings,
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &source_links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_000,
                },
                &finding_resources,
            )
            .fixture("assessment section");
        let view = builder.finish();

        let mut memory = deployed_input(subject, CheckId::LowMeasuredMemory);
        memory.binding = Some(LambdaBinding {
            resource: resource_key.clone(),
            source: "cur://lambda".to_owned(),
            stable_id: memory_finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([31; 32]),
            period: 17,
        });
        let mut storage = deployed_input(subject, CheckId::OverallocatedEphemeralStorage);
        storage.binding = Some(LambdaBinding {
            resource: resource_key.clone(),
            source: "cur://lambda".to_owned(),
            stable_id: storage_finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([32; 32]),
            period: 17,
        });
        let unbound = assess_lambda([deployed_input(subject, CheckId::LowMeasuredMemory)]);
        assert!(recommendations(&view, &unbound).is_empty());

        let mut wrong_scope = deployed_input(subject, CheckId::LowMeasuredMemory);
        wrong_scope.binding = Some(LambdaBinding {
            resource: ResourceKey {
                account: AccountId::parse("999999999999").fixture("other account"),
                ..resource_key.clone()
            },
            source: "cur://lambda".to_owned(),
            stable_id: memory_finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([31; 32]),
            period: 17,
        });
        assert!(recommendations(&view, &assess_lambda([wrong_scope])).is_empty());

        let assessment = assess_lambda([memory, storage]);
        let recommendations = recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), 2);
        let (Some(memory_recommendation), Some(storage_recommendation)) =
            (recommendations.first(), recommendations.get(1))
        else {
            eprintln!("expected both scoped Lambda recommendations");
            std::process::abort()
        };
        assert_eq!(memory_recommendation.subject_id(), subject);
        assert_eq!(
            memory_recommendation.check_id(),
            "lambda.low_measured_memory"
        );
        assert_eq!(
            memory_recommendation.evidence_reference(),
            EvidenceReference::from_bytes([31; 32])
        );
        assert_eq!(memory_recommendation.priced_monthly_savings_micros(), None);
        assert_eq!(storage_recommendation.subject_id(), subject);
        assert_eq!(
            storage_recommendation.check_id(),
            "lambda.overallocated_ephemeral_storage"
        );
        assert_eq!(
            storage_recommendation.evidence_reference(),
            EvidenceReference::from_bytes([32; 32])
        );
        assert_eq!(
            storage_recommendation.priced_monthly_savings_micros(),
            Some(150)
        );

        let safe = safe_report(&view);
        let csv = savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)
            .fixture("production savings CSV");
        assert_eq!(
            csv.matches("123456789012,0.000150,USD,monthly,known")
                .count(),
            1
        );
        assert!(csv.starts_with(SAVINGS_CSV_HEADER));
        assert!(matches!(
            savings_csv(&view, &safe, &assessment, "EUR", BillingPeriod::Monthly),
            Err(super::super::LambdaReportError::Input(
                crate::report::csv::savings::SavingsInputError::InvalidCurrency
            ))
        ));
    }

    #[test]
    fn priced_savings_require_usd_monthly_metadata() {
        use super::super::{SavingsInputOptions, priced_amount_text, savings_input};
        use crate::report::csv::savings::SavingsInputError;
        let subject = "lambda-usd-monthly";
        let resource_key = resource(subject);
        let item_finding = finding(CheckId::OverallocatedEphemeralStorage, subject, 42);
        let findings = [&item_finding];
        let coverage = [ResourceCoverageEvidence::new(
            &resource_key,
            Eligibility::Eligible,
            true,
            b"cur://lambda",
        )];
        let source_links = [(&resource_key, b"cur://lambda".as_slice())];
        let finding_resources = [FindingResourceBinding::new(&item_finding, &resource_key)];
        let mut builder = ViewBuilder::new();
        builder
            .add_section_with_finding_resources(
                SectionInput {
                    id: "lambda-usd-monthly",
                    status: SectionStatus::Complete,
                    findings: &findings,
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &source_links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_000,
                },
                &finding_resources,
            )
            .fixture("assessment section");
        let view = builder.finish();
        let mut input = deployed_input(subject, CheckId::OverallocatedEphemeralStorage);
        input.binding = Some(LambdaBinding {
            resource: resource_key.clone(),
            source: "cur://lambda".to_owned(),
            stable_id: item_finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([42; 32]),
            period: 17,
        });
        let assessment = assess_lambda([input]);
        let projected = recommendations(&view, &assessment);
        assert_eq!(projected.len(), 1);
        let recommendation = projected.first().fixture("priced recommendation");
        let amount = priced_amount_text(recommendation).fixture("priced amount");
        assert_eq!(amount, "0.000150");
        assert!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                &SavingsInputOptions {
                    amount: Some(&amount),
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly
                }
            )
            .fixture("USD/Monthly accepted")
            .is_some()
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                &SavingsInputOptions {
                    amount: Some(&amount),
                    currency: "EUR",
                    billing_period: BillingPeriod::Annual
                }
            ),
            Err(SavingsInputError::InvalidCurrency)
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                &SavingsInputOptions {
                    amount: Some(&amount),
                    currency: "USD",
                    billing_period: BillingPeriod::Annual
                }
            ),
            Err(SavingsInputError::InvalidAmount)
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                &SavingsInputOptions {
                    amount: Some("999.00"),
                    currency: "EUR",
                    billing_period: BillingPeriod::Annual
                }
            ),
            Err(SavingsInputError::InvalidAmount)
        );
        let unpriced_finding = finding(CheckId::LowMeasuredMemory, subject, 41);
        let unpriced_findings = [&unpriced_finding];
        let unpriced_coverage = [ResourceCoverageEvidence::new(
            &resource_key,
            Eligibility::Eligible,
            true,
            b"cur://lambda",
        )];
        let unpriced_links = [(&resource_key, b"cur://lambda".as_slice())];
        let unpriced_resources = [FindingResourceBinding::new(
            &unpriced_finding,
            &resource_key,
        )];
        let mut unpriced_builder = ViewBuilder::new();
        unpriced_builder
            .add_section_with_finding_resources(
                SectionInput {
                    id: "lambda-usd-monthly-unpriced",
                    status: SectionStatus::Complete,
                    findings: &unpriced_findings,
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &unpriced_coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &unpriced_links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_000,
                },
                &unpriced_resources,
            )
            .fixture("unpriced assessment section");
        let unpriced_view = unpriced_builder.finish();
        let mut unpriced_input = deployed_input(subject, CheckId::LowMeasuredMemory);
        unpriced_input.binding = Some(LambdaBinding {
            resource: resource_key.clone(),
            source: "cur://lambda".to_owned(),
            stable_id: unpriced_finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([41; 32]),
            period: 17,
        });
        let unpriced_assessment = assess_lambda([unpriced_input]);
        let unpriced_projected = recommendations(&unpriced_view, &unpriced_assessment);
        assert_eq!(unpriced_projected.len(), 1);
        let unpriced_recommendation = unpriced_projected
            .first()
            .fixture("unpriced recommendation");
        assert!(
            savings_input(
                &unpriced_view,
                &unpriced_assessment,
                unpriced_recommendation,
                &SavingsInputOptions {
                    amount: None,
                    currency: "EUR",
                    billing_period: BillingPeriod::Annual
                }
            )
            .fixture("unpriced is not an error")
            .is_none()
        );
    }
}

#[test]
fn protection_retention_and_kind_block_cleanup_guidance() {
    for check in [
        CheckId::LowMeasuredMemory,
        CheckId::OverallocatedEphemeralStorage,
    ] {
        let mut valid = deployed_input("fn-retention", check);
        valid.rates = resolved_for(check);
        if check == CheckId::LowMeasuredMemory {
            valid.evidence.allocated_memory_mb = Some(4);
            valid.evidence.measured_memory_mb = Some(1);
            valid.evidence.measured_storage_mb = Some(2_560);
        }
        let mut protected = valid.clone();
        protected.protected = true;
        let mut retained = valid.clone();
        retained.retained = true;
        let mut wrong_kind = valid.clone();
        wrong_kind.kind = LambdaKind::Other;
        for rejected in [protected, retained, wrong_kind] {
            let assessment = assess_lambda([valid.clone(), rejected]);
            assert_eq!(
                sole(&assessment).classification(),
                Classification::NotEligible
            );
            assert_eq!(assessment.recommendations().count(), 0);
            assert_eq!(assessment.publication().count(), 0);
        }

        let eligible = assess_lambda([valid]);
        assert_eq!(
            sole(&eligible).monthly_savings(),
            if check == CheckId::LowMeasuredMemory {
                None
            } else {
                Some(150)
            }
        );
        assert_eq!(eligible.publication().count(), expected_publications(check));
    }
}

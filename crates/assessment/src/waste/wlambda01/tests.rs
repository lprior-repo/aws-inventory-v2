use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, FactError, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsAmount, SavingsInputError, encode_savings_csv,
};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

const RATE: i128 = 25_000_000;
const MEMORY_MIB: i128 = 128;
const MONTHLY_HOURS: i128 = 720;
const GB_SECONDS_PER_CONCURRENCY_HOUR: i128 = 450;
const RATE_CENTS_PER_CONCURRENCY: i128 =
    MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR * RATE / 100_000_000;
const IDLE_METERED: i128 = 10 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR;
const EXCESS_METERED: i128 = 7 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR;
const TWO_UNIT_METERED: i128 = 2 * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR;

fn resolved() -> ResolvedRate {
    let region = Region::parse("us-east-1").expect("valid region");
    let index = lambda_offer_index(&region, "0.0025", "GB-Second");
    resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
        Some(MEMORY_MIB),
    )
}

fn lambda_offer_index(region: &Region, amount: &str, unit: &str) -> crate::prices::p02::PriceIndex {
    lambda_offer_index_with_group(
        region,
        amount,
        unit,
        Some("AWS-Lambda-Provisioned-Concurrency-GB-Second"),
    )
}

fn lambda_offer_index_with_group(
    region: &Region,
    amount: &str,
    unit: &str,
    group: Option<&str>,
) -> crate::prices::p02::PriceIndex {
    lambda_offer_index_with_memory_and_group(region, amount, unit, group, MEMORY_MIB)
}

fn lambda_offer_index_with_memory_and_group(
    region: &Region,
    amount: &str,
    unit: &str,
    group: Option<&str>,
    memory_mib: i128,
) -> crate::prices::p02::PriceIndex {
    let mut attributes = serde_json::json!({
        "regionCode": region.as_str(),
        "memorytype": format!("{memory_mib} MB"),
    });
    if let Some(group) = group {
        attributes["group"] = serde_json::json!(group);
    }
    let source = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            "LAMBDA-TEST": {
                "sku": "LAMBDA-TEST",
                "productFamily": "AWSLambda",
                "attributes": attributes,
            },
        },
        "terms": {
            "OnDemand": {
                "LAMBDA-TEST": {
                    "LAMBDA-TEST.LAMBDA-ONDEMAND": {
                        "sku": "LAMBDA-TEST",
                        "offerTermCode": "LAMBDA-ONDEMAND",
                        "effectiveDate": "2026-01-01T00:00:00Z",
                        "termAttributes": {},
                        "priceDimensions": {
                            "LAMBDA-TEST.LAMBDA-ONDEMAND.GB-Second": {
                                "rateCode": "LAMBDA-TEST.LAMBDA-ONDEMAND.GB-Second",
                                "description": "Lambda GB-second",
                                "unit": unit,
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": amount},
                            },
                        },
                    },
                },
            },
        },
    });
    let source = serde_json::to_vec(&source).expect("serialize Lambda offer file");
    crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), &source)
        .expect("well-formed Lambda offer file")
}

#[test]
fn published_rate_rejects_quote_for_different_memory_size() {
    let region = Region::parse("us-east-1").expect("valid region");
    let index = lambda_offer_index_with_memory_and_group(
        &region,
        "0.0025",
        "GB-Second",
        Some("AWS-Lambda-Provisioned-Concurrency-GB-Second"),
        256,
    );
    let quote = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, None);
    assert_eq!(quote.source_digest, None);
}
#[test]
fn published_rate_rejects_generic_lambda_gb_second_offer() {
    let region = Region::parse("us-east-1").expect("valid region");
    let index = lambda_offer_index_with_group(
        &region,
        "0.0025",
        "GB-Second",
        Some("AWS-Lambda-Execution-GB-Second"),
    );
    let quote = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, None);
    assert_eq!(quote.source_digest, None);
}

#[test]
fn published_rate_rejects_quote_without_provisioned_group() {
    let region = Region::parse("us-east-1").expect("valid region");
    let index = lambda_offer_index_with_group(&region, "0.0025", "GB-Second", None);
    let quote = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, None);
    assert_eq!(quote.source_digest, None);
}

#[test]
fn published_rate_rejects_non_usd_currency() {
    let region = Region::parse("us-east-1").expect("valid region");
    let source = r#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","productFamily":"AWSLambda","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.T":{"sku":"S","offerTermCode":"T","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S.T.D":{"rateCode":"S.T.D","description":"Lambda GB-second","unit":"GB-Second","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"EUR":"0.0025"}}}}}}}}"#;
    let index =
        crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), source.as_bytes())
            .expect("valid offer with non-USD quote");
    let quote = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, None);
    assert_eq!(quote.source_digest, None);
}
#[test]
fn published_rate_rejects_ambiguous_matching_quotes() {
    let region = Region::parse("us-east-1").expect("valid region");
    let sku = "LAMBDA-TEST";
    let code = "LAMBDA-ONDEMAND";
    let source = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{{"{sku}":{{"sku":"{sku}","productFamily":"AWSLambda","attributes":{{"regionCode":"{}"}}}}}},"terms":{{"OnDemand":{{"{sku}":{{"{sku}.{code}":{{"sku":"{sku}","offerTermCode":"{code}","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{{}},"priceDimensions":{{"{sku}.{code}.a":{{"rateCode":"{sku}.{code}.a","description":"Lambda first","unit":"GB-Second","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"0.0025"}}}},"{sku}.{code}.b":{{"rateCode":"{sku}.{code}.b","description":"Lambda second","unit":"GB-Second","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"0.0025"}}}}}}}}}}}}}}}}"#,
        region.as_str(),
    );
    let index =
        crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), source.as_bytes())
            .expect("well-formed ambiguous quote index");
    let quote = resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, None);
    assert_eq!(quote.source_digest, None);
}

#[test]
fn invalid_published_quote_does_not_publish_savings_and_valid_recovery_does() {
    let invalid = unresolved();
    let invalid_assessment = assess_authoritative(&request(
        vec![idle_input("fn-invalid-quote", 10, 720, 0)],
        invalid,
    ));
    assert_eq!(
        invalid_assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );
    assert!(invalid_assessment.publication().is_empty());
    assert_eq!(invalid_assessment.priced_total_monthly_savings(), 0);

    let recovered = assess_authoritative(&request(
        vec![idle_input("fn-recovered-quote", 10, 720, 0)],
        resolved(),
    ));
    assert_eq!(
        recovered.items()[0].classification,
        Classification::Priced {
            monthly_savings: IDLE_METERED * RATE / 10_000
        },
    );
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
}

#[test]
fn caller_supplied_numeric_rate_is_not_authoritative() {
    let region = Region::parse("us-east-1").expect("valid region");
    let forged = ResolvedRate::for_memory(
        Some(RATE),
        Some(MEMORY_MIB),
        Some(region_binding(&region)),
        Some([77; 32]),
    );
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-forged-rate", 10, 720, 0),
            LambdaPolicy::default_policy(),
            forged,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );

    let assessment = assess_authoritative(&request(
        vec![idle_input("fn-forged-publication", 10, 720, 0)],
        forged,
    ));
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);

    let unpriced = unresolved();
    let unpriced_evidence = idle_ev("fn-unpriced", 10, 720, 0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            unpriced_evidence,
            LambdaPolicy::default_policy(),
            unpriced,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );
    let assessment = assess_authoritative(&request(
        vec![idle_input("fn-unpriced-publication", 10, 720, 0)],
        unpriced,
    ));
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}
fn unresolved() -> ResolvedRate {
    let region = Region::parse("us-east-1").expect("valid region");
    let index = lambda_offer_index(&region, "0.0025", "Hrs");
    resolve_published_rate(
        &index,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
        Some(MEMORY_MIB),
    )
}

fn lambda_resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse("AWS::Lambda::Function")?;
    let id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn deployed_digest(id: &str) -> [u8; 32] {
    *lambda_resource(id)
        .expect("valid lambda resource key")
        .digest()
        .as_bytes()
}

fn idle_ev(id: &str, provisioned: i128, lookback: i128, invocations: i128) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        required_floor_excluded: Some(false),
        lookback_hours: Some(lookback),
        observed_invocations: Some(invocations),
        observed_peak_concurrency: None,
        memory_mib: Some(MEMORY_MIB),
        metered_gb_seconds: Some(provisioned * MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR),
        region_digest: Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        deployed_resource_digest: Some(deployed_digest(id)),
    }
}

fn excess_ev(id: &str, provisioned: i128, lookback: i128, peak: Option<i128>) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        required_floor_excluded: Some(false),
        lookback_hours: Some(lookback),
        observed_invocations: Some(120),
        observed_peak_concurrency: peak,
        memory_mib: Some(MEMORY_MIB),
        metered_gb_seconds: Some(
            provisioned
                .saturating_sub(peak.unwrap_or(0))
                .saturating_mul(MONTHLY_HOURS)
                .saturating_mul(GB_SECONDS_PER_CONCURRENCY_HOUR),
        ),
        region_digest: Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        deployed_resource_digest: Some(deployed_digest(id)),
    }
}

fn lambda_binding(check: CheckId, subject: &str, evidence_byte: u8, period: u64) -> LambdaBinding {
    LambdaBinding {
        resource: lambda_resource(subject).expect("valid lambda resource"),
        source: "lambda://provisioned-concurrency".to_string(),
        stable_id: finding_version(
            check.finding_rule_id(),
            b"1",
            subject,
            evidence_byte,
            period,
        )
        .expect("valid lambda stable identity"),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn idle_input(subject: &str, provisioned: i128, lookback: i128, invocations: i128) -> LambdaInput {
    LambdaInput {
        binding: lambda_binding(CheckId::IdleProvisionedConcurrency, subject, 31, 21),
        check: CheckId::IdleProvisionedConcurrency,
        evidence: idle_ev(subject, provisioned, lookback, invocations),
    }
}

fn excess_input(
    subject: &str,
    provisioned: i128,
    lookback: i128,
    peak: Option<i128>,
) -> LambdaInput {
    LambdaInput {
        binding: lambda_binding(CheckId::ExcessProvisionedConcurrency, subject, 32, 22),
        check: CheckId::ExcessProvisionedConcurrency,
        evidence: excess_ev(subject, provisioned, lookback, peak),
    }
}

fn request(inputs: Vec<LambdaInput>, rate: ResolvedRate) -> LambdaRequest {
    LambdaRequest {
        inputs,
        policy: LambdaPolicy::default_policy(),
        rate,
    }
}

#[test]
fn idle_and_excess_happy_paths_isolate_ids() {
    let policy = LambdaPolicy::default_policy();
    let idle = idle_ev("fn-idle", 10, 720, 0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle,
            policy,
            resolved()
        ),
        Classification::Priced {
            monthly_savings: IDLE_METERED * RATE / 10_000
        }
    );
    let excess = excess_ev("fn-excess", 10, 720, Some(8));
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            excess,
            policy,
            resolved()
        ),
        Classification::Priced {
            monthly_savings: TWO_UNIT_METERED * RATE / 10_000
        }
    );
    let mut idle_with_peak = idle;
    idle_with_peak.observed_peak_concurrency = Some(9);
    idle_with_peak.provisioned_concurrency = Some(10);
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            idle_with_peak,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            excess,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
}

#[test]
fn non_lambda_resources_are_not_eligible() {
    let policy = LambdaPolicy::default_policy();
    let mut evidence = idle_ev("not-a-lambda", 10, 720, 0);
    evidence.resource_kind = ResourceKind::Other;
    for check in [
        CheckId::IdleProvisionedConcurrency,
        CheckId::ExcessProvisionedConcurrency,
    ] {
        assert_eq!(
            decision::classify(check, evidence, policy, resolved()),
            Classification::NotEligible
        );
    }
}
#[test]
fn active_functions_are_not_eligible() {
    let policy = LambdaPolicy::default_policy();
    let serving = idle_ev("fn-busy", 10, 720, 5_000);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            serving,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    let over_capacity = excess_ev("fn-surge", 10, 720, Some(12));
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            over_capacity,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn missing_required_fields_are_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let base = idle_ev("fn-idle", 10, 720, 0);
    let mut no_deployed = base;
    no_deployed.deployed_resource_digest = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_deployed,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    let mut no_memory = base;
    no_memory.memory_mib = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_memory,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration)
    );
    let mut no_region = base;
    no_region.region_digest = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_region,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let other_region = Region::parse("us-west-2").expect("valid region");
    let mut wrong_region_rate = resolved();
    wrong_region_rate.region_digest = Some(region_binding(&other_region));
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            base,
            policy,
            wrong_region_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_memory,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMemoryConfiguration)
    );
    let mut no_level = base;
    no_level.provisioned_concurrency = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_level,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProvisionedLevel)
    );
    let mut no_lookback = base;
    no_lookback.lookback_hours = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_lookback,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
    let mut no_invocations = base;
    no_invocations.observed_invocations = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            no_invocations,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
    );
    let excess_base = excess_ev("fn-excess", 10, 720, Some(3));
    let mut no_peak = excess_base;
    no_peak.observed_peak_concurrency = None;
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            no_peak,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
    );
    let mut zero_invocations_missing_peak = excess_base;
    zero_invocations_missing_peak.observed_invocations = Some(0);
    zero_invocations_missing_peak.observed_peak_concurrency = None;
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            zero_invocations_missing_peak,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
    );
}

#[test]
fn unobserved_interval_is_not_zero() {
    let policy = LambdaPolicy::default_policy();
    let mut e = idle_ev("fn-idle", 10, 720, 0);
    e.lookback_hours = None;
    assert_eq!(
        decision::classify(CheckId::IdleProvisionedConcurrency, e, policy, resolved()),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn unresolved_rate_is_not_assessed_not_zero() {
    let policy = LambdaPolicy::default_policy();
    let idle = idle_ev("fn-idle", 10, 720, 0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle,
            policy,
            unresolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn invalid_quantities_and_rate_are_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let mut negative_level = idle_ev("fn-idle", 10, 720, 0);
    let mut empty_interval = idle_ev("fn-empty-interval", 10, 720, 0);
    empty_interval.lookback_hours = Some(0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            empty_interval,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::IncompleteScope)
    );
    negative_level.provisioned_concurrency = Some(-1);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            negative_level,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    for memory in [0, -1] {
        let mut invalid_memory = idle_ev("fn-idle", 10, 720, 0);
        invalid_memory.memory_mib = Some(memory);
        let rate = ResolvedRate::unpriced(Some(memory), invalid_memory.region_digest);
        assert_eq!(
            decision::classify(
                CheckId::IdleProvisionedConcurrency,
                invalid_memory,
                policy,
                rate,
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
    let negative_rate = ResolvedRate::for_memory(
        Some(-5),
        Some(MEMORY_MIB),
        Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        Some([7; 32]),
    );
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 720, 0),
            policy,
            negative_rate,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let policy = LambdaPolicy::default_policy();
    let mut huge = idle_ev("fn-idle", 10, 720, 0);
    huge.metered_gb_seconds = Some(i128::MAX);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            huge,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let mut huge_excess = excess_ev("fn-excess", i128::MAX, 720, Some(0));
    huge_excess.metered_gb_seconds = Some(i128::MAX);
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            huge_excess,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn real_sub_micro_gb_second_rate_is_priced_at_exact_micros() {
    let region = Region::parse("us-east-1").expect("valid region");
    for (amount, metered, expected) in [
        ("0.0000166667", 200, 3_333),
        ("0.00000125", 800_000, 1_000_000),
        ("0.0000000001", 10_000_000_000, 1_000_000),
    ] {
        let index = lambda_offer_index(&region, amount, "GB-Second");
        let quote = resolve_published_rate(
            &index,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
            Some(MEMORY_MIB),
        );
        assert!(quote.usd_scaled_per_gb_second.is_some(), "{amount}");
        let mut evidence = idle_ev("fn-sub-micro", 10, 720, 0);
        evidence.metered_gb_seconds = Some(metered);
        assert_eq!(
            decision::classify(
                CheckId::IdleProvisionedConcurrency,
                evidence,
                LambdaPolicy::default_policy(),
                quote,
            ),
            Classification::Priced {
                monthly_savings: expected
            },
            "{amount}"
        );
    }
}

#[test]
fn zero_and_negative_rates_and_overflow_still_refuse() {
    let region = Region::parse("us-east-1").expect("valid region");
    let zero = lambda_offer_index(&region, "0", "GB-Second");
    let quote = resolve_published_rate(
        &zero,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, Some(0));
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-zero-rate", 10, 720, 0),
            LambdaPolicy::default_policy(),
            quote,
        ),
        Classification::NotEligible
    );

    let negative = ResolvedRate::for_memory(
        Some(-1),
        Some(MEMORY_MIB),
        Some(region_binding(&region)),
        Some([7; 32]),
    );
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-negative-rate", 10, 720, 0),
            LambdaPolicy::default_policy(),
            negative,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );

    let mut huge = idle_ev("fn-overflow-rate", 10, 720, 0);
    huge.metered_gb_seconds = Some(i128::MAX);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            huge,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn exact_metered_quantity_is_priced_without_a_policy_floor() {
    let evidence = idle_ev("fn-idle", 10, 720, 0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::Priced {
            monthly_savings: IDLE_METERED * RATE / 10_000
        }
    );
    let mut one_invocation = evidence;
    one_invocation.observed_invocations = Some(1);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            one_invocation,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn exact_excess_spare_boundary_prices_and_one_unit_less_is_ineligible() {
    let mut evidence = excess_ev("fn-excess", 10, 720, Some(8));
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::Priced {
            monthly_savings: TWO_UNIT_METERED * RATE / 10_000
        }
    );
    evidence.observed_peak_concurrency = Some(9);
    evidence.metered_gb_seconds = Some(MONTHLY_HOURS * GB_SECONDS_PER_CONCURRENCY_HOUR);
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn exact_720_hour_coverage_is_required() {
    let mut evidence = idle_ev("fn-idle", 10, 719, 0);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::IncompleteScope)
    );
    evidence.lookback_hours = Some(720);
    evidence.required_floor_excluded = Some(true);
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn excess_does_not_require_invocation_observations() {
    let mut evidence = excess_ev("fn-excess", 10, 720, Some(8));
    evidence.observed_invocations = None;
    assert_eq!(
        decision::classify(
            CheckId::ExcessProvisionedConcurrency,
            evidence,
            LambdaPolicy::default_policy(),
            resolved(),
        ),
        Classification::Priced {
            monthly_savings: TWO_UNIT_METERED * RATE / 10_000
        }
    );
}

#[test]
fn rejected_case_after_valid_case_has_no_stale_result() {
    let policy = LambdaPolicy::default_policy();
    let valid = idle_ev("fn-idle", 10, 720, 0);
    assert!(matches!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            valid,
            policy,
            resolved()
        ),
        Classification::Priced { .. }
    ));
    let mut rejected = valid;
    rejected.lookback_hours = None;
    assert_eq!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            rejected,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
    assert!(matches!(
        decision::classify(
            CheckId::IdleProvisionedConcurrency,
            valid,
            policy,
            resolved()
        ),
        Classification::Priced { .. }
    ));
}

fn lambda_finding(
    check: CheckId,
    subject: &str,
    evidence_byte: u8,
    period: u64,
) -> Result<Finding, FactError> {
    let scope = b"aws/123456789012";
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Finding::new(
        check.finding_rule_id(),
        b"1",
        subject.as_bytes(),
        b"lambda://provisioned-concurrency",
        EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
        envelope,
    )
}

fn put_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<(), Box<dyn std::error::Error>> {
    let coverage: Vec<ResourceCoverageEvidence> = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                true,
                b"lambda://provisioned-concurrency",
            )
        })
        .collect();
    let source_links: Vec<_> = keys
        .iter()
        .map(|key| (key, b"lambda://provisioned-concurrency" as &[u8]))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let input = SectionInput {
        id,
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
            observed: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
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
    };
    builder.add_section_with_finding_resources(input, &finding_resources)?;
    Ok(())
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    view_for_counted(findings, keys, keys, keys.len())
}

fn view_for_counted<'a>(
    findings: &'a [&'a Finding],
    finding_keys: &'a [ResourceKey],
    coverage_keys: &'a [ResourceKey],
    eligible: usize,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let mut builder = ViewBuilder::new();
    let coverage: Vec<ResourceCoverageEvidence> = coverage_keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                true,
                b"lambda://provisioned-concurrency",
            )
        })
        .collect();
    let source_links: Vec<_> = coverage_keys
        .iter()
        .map(|key| (key, b"lambda://provisioned-concurrency" as &[u8]))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(finding_keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let input = SectionInput {
        id: "lambda-waste",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(eligible).map_err(|_| FactError::AllocationFailed)?,
            observed: u32::try_from(eligible).map_err(|_| FactError::AllocationFailed)?,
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
    };
    builder.add_section_with_finding_resources(input, &finding_resources)?;
    Ok(builder.finish())
}

fn finding_version(
    rule_id: &[u8],
    rule_version: &[u8],
    subject: &str,
    evidence_byte: u8,
    period: u64,
) -> Result<crate::evidence::fact::StableId, FactError> {
    let finding = lambda_finding_with_reference(
        rule_id,
        rule_version,
        subject,
        EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    )?;
    Ok(finding.stable_id())
}

fn lambda_finding_with_reference(
    rule_id: &[u8],
    rule_version: &[u8],
    subject: &str,
    evidence_reference: EvidenceReference,
    period: u64,
) -> Result<Finding, FactError> {
    let scope = b"aws/123456789012";
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Finding::new(
        rule_id,
        rule_version,
        subject.as_bytes(),
        b"lambda://provisioned-concurrency",
        evidence_reference,
        period,
        envelope,
    )
}

fn assess_authoritative(request: &LambdaRequest) -> LambdaAssessment {
    assess_against(request, &request.inputs)
}

fn assess_against(request: &LambdaRequest, authoritative: &[LambdaInput]) -> LambdaAssessment {
    let findings = authoritative
        .iter()
        .map(|input| {
            lambda_finding_with_reference(
                input.check.finding_rule_id(),
                b"1",
                input.binding.resource.id.as_str(),
                input.binding.evidence_reference,
                input.binding.period,
            )
            .expect("valid authoritative finding")
        })
        .collect::<Vec<_>>();
    let mut keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let binding_keys = keys.clone();
    keys.dedup();
    let distinct = keys.len();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = view_for_counted(&finding_refs, &binding_keys, &keys, distinct)
        .expect("valid authoritative view");
    assess_lambda(&view, request)
}

#[test]
fn exact_duplicate_input_with_same_stable_id_is_counted_once() {
    let idle = idle_input("fn-exact-duplicate", 10, 720, 0);
    let assessment = assess_authoritative(&request(vec![idle.clone(), idle], resolved()));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
}

#[test]
fn exact_excess_duplicate_input_is_counted_once() {
    let excess = excess_input("fn-exact-excess-duplicate", 10, 720, Some(3));
    let assessment = assess_authoritative(&request(vec![excess.clone(), excess], resolved()));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        EXCESS_METERED * RATE / 10_000
    );
}

#[test]
fn contradictory_evidence_for_one_subject_and_id_is_not_priced() {
    let idle = idle_input("fn-idle", 10, 720, 0);
    let contradictory = idle_input("fn-idle", 99, 720, 0);
    let request = request(vec![idle.clone(), contradictory.clone()], resolved());
    let authoritative = [idle, contradictory];
    let assessment = assess_against(&request, &authoritative);
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

#[test]
fn same_subject_different_checks_are_distinct_without_double_counting() {
    let idle = idle_input("fn-shared", 10, 720, 0);
    let excess = excess_input("fn-shared", 10, 720, Some(9));
    let request = request(vec![idle, excess], resolved());
    let assessment = assess_authoritative(&request);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::NotEligible
    );
}

#[test]
fn larger_excess_claim_is_kept_when_its_proven_amount_is_greater() {
    let mut idle = idle_input("fn-shared-overlap-excess", 10, 720, 0);
    let mut excess = excess_input("fn-shared-overlap-excess", 10, 720, Some(8));
    idle.evidence.metered_gb_seconds = Some(TWO_UNIT_METERED);
    excess.evidence.metered_gb_seconds = Some(IDLE_METERED);
    let assessment = assess_authoritative(&request(vec![idle, excess], resolved()));

    assert_eq!(
        assessment.items()[0].classification,
        Classification::FindingWithoutSavings
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::Priced {
            monthly_savings: IDLE_METERED * RATE / 10_000,
        }
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
}

#[test]
fn overlapping_idle_and_excess_claims_keep_only_larger_saving() {
    let idle = idle_input("fn-shared-overlap", 10, 720, 0);
    let excess = excess_input("fn-shared-overlap", 10, 720, Some(8));
    let assessment = assess_authoritative(&request(vec![idle, excess], resolved()));

    assert_eq!(assessment.items().len(), 2);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::Priced {
            monthly_savings: IDLE_METERED * RATE / 10_000,
        }
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::FindingWithoutSavings
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
}

#[test]
fn conflicting_cross_check_current_observations_reject_both_claims() {
    let idle = idle_input("fn-contradiction", 10, 720, 0);
    let excess = excess_input("fn-contradiction", 10, 719, Some(3));
    let request = request(vec![idle, excess], resolved());
    let assessment = assess_authoritative(&request);
    assert!(assessment.items().iter().all(|item| {
        item.classification == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    }));
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

#[test]
fn published_lambda_quote_requires_exact_scope_unit_currency_date_and_conversion() {
    let region = Region::parse("us-east-1").expect("valid region");
    let generic_lambda = lambda_offer_index_with_group(&region, "0.0025", "GB-Second", None);
    assert_eq!(
        resolve_published_rate(
            &generic_lambda,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid price instant"),
            Some(MEMORY_MIB),
        )
        .usd_scaled_per_gb_second,
        None,
    );

    let other_region_index = lambda_offer_index(
        &Region::parse("us-west-2").expect("valid region"),
        "0.0025",
        "GB-Second",
    );
    assert_eq!(
        resolve_published_rate(
            &other_region_index,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
            Some(MEMORY_MIB)
        )
        .usd_scaled_per_gb_second,
        None,
    );
    let valid = lambda_offer_index(&region, "0.0025", "GB-Second");
    let quote = resolve_published_rate(
        &valid,
        Partition::Aws,
        &region,
        PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
        Some(MEMORY_MIB),
    );
    assert_eq!(quote.usd_scaled_per_gb_second, Some(25_000_000));
    assert_eq!(quote.memory_mib, Some(MEMORY_MIB));
    assert_eq!(quote.region_digest, Some(region_binding(&region)));
    assert_eq!(quote.source_digest, Some(*valid.source_sha256()));

    let wrong_unit = lambda_offer_index(&region, "0.0025", "Hrs");
    assert_eq!(
        resolve_published_rate(
            &wrong_unit,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
            Some(MEMORY_MIB)
        )
        .usd_scaled_per_gb_second,
        None,
    );
    assert_eq!(
        resolve_published_rate(
            &valid,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-04-01T00:00:00Z").expect("valid instant"),
            Some(MEMORY_MIB)
        )
        .usd_scaled_per_gb_second,
        None,
    );
    assert_eq!(
        resolve_published_rate(
            &valid,
            Partition::Aws,
            &region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
            Some(0)
        )
        .usd_scaled_per_gb_second,
        None,
    );
    let other_region = Region::parse("us-west-2").expect("valid region");
    assert_eq!(
        resolve_published_rate(
            &valid,
            Partition::Aws,
            &other_region,
            PriceInstant::parse("2026-03-01T00:00:00Z").expect("valid instant"),
            Some(MEMORY_MIB)
        )
        .usd_scaled_per_gb_second,
        None,
    );
}

#[test]
fn mismatched_memory_rate_is_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let evidence = idle_ev("fn-rate-mismatch", 10, 720, 0);
    let rate = ResolvedRate::for_memory(
        Some(RATE),
        Some(256),
        Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        Some([7; 32]),
    );
    assert_eq!(
        decision::classify(CheckId::IdleProvisionedConcurrency, evidence, policy, rate),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn same_subject_check_distinct_evidence_reference_and_stable_id_are_rejected() {
    let first = idle_input("fn-conflict", 10, 720, 0);
    let mut conflicting = idle_input("fn-conflict", 10, 720, 0);
    conflicting.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    conflicting.binding.stable_id = finding_version(
        conflicting.check.finding_rule_id(),
        b"1",
        "fn-conflict",
        99,
        conflicting.binding.period,
    )
    .expect("valid conflicting evidence identity");
    let request = request(vec![first.clone(), conflicting.clone()], resolved());
    let assessment = assess_against(&request, &[first, conflicting]);
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

#[test]
fn deployed_digest_must_match_binding_resource_and_valid_case_recovers() {
    let valid = idle_input("fn-digest-bound", 10, 720, 0);
    let mut wrong_deployment = valid.clone();
    wrong_deployment.evidence.deployed_resource_digest =
        Some(deployed_digest("fn-other-deployment"));
    let view_finding = lambda_finding_with_reference(
        valid.check.finding_rule_id(),
        b"1",
        "fn-digest-bound",
        valid.binding.evidence_reference,
        valid.binding.period,
    )
    .expect("finding bound to requested resource");
    let keys = [valid.binding.resource.clone()];
    let findings = [&view_finding];
    let view = view_for(&findings, &keys).expect("valid view");

    let rejected = assess_lambda(&view, &request(vec![wrong_deployment.clone()], resolved()));
    assert_eq!(rejected.publication().len(), 0);
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );

    let recovered = assess_lambda(&view, &request(vec![valid.clone()], resolved()));
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.priced_total_monthly_savings(),
        IDLE_METERED * RATE / 10_000
    );
    let rejected_again = assess_lambda(&view, &request(vec![wrong_deployment], resolved()));
    assert_eq!(rejected_again.publication().len(), 0);
    assert_eq!(
        rejected_again.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert_eq!(rejected_again.priced_total_monthly_savings(), 0);
}

#[test]
fn excess_deployed_digest_must_match_binding_and_recovers_at_consumer() {
    let valid = excess_input("fn-excess-digest-bound", 10, 720, Some(3));
    let mut wrong_deployment = valid.clone();
    wrong_deployment.evidence.deployed_resource_digest =
        Some(deployed_digest("fn-other-excess-deployment"));
    let finding = lambda_finding_with_reference(
        valid.check.finding_rule_id(),
        b"1",
        "fn-excess-digest-bound",
        valid.binding.evidence_reference,
        valid.binding.period,
    )
    .expect("finding bound to requested excess resource");
    let keys = [valid.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("valid excess view");

    let rejected = assess_lambda(&view, &request(vec![wrong_deployment.clone()], resolved()));
    assert_eq!(rejected.items().len(), 1);
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    let rejected_recommendations = current_recommendations(&view, &rejected);
    let rejected_recommendation = rejected_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("explicitly unpriced excess recommendation");
    assert!(matches!(
        rejected_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding
        }
    ));
    assert_eq!(priced_amount_text(rejected_recommendation), None);
    assert!(
        savings_input(
            &view,
            &rejected,
            rejected_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("invalid binding remains an explicit unpriced result")
        .is_none()
    );

    let recovered = assess_lambda(&view, &request(vec![valid], resolved()));
    assert_eq!(recovered.items().len(), 1);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.priced_total_monthly_savings(),
        EXCESS_METERED * RATE / 10_000
    );
    let recovered_recommendations = current_recommendations(&view, &recovered);
    let recovered_recommendation = recovered_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("recovered excess recommendation");
    let amount = priced_amount_text(recovered_recommendation).expect("recovered price");
    assert_eq!(amount, "5670.00");
    let projected = savings_input(
        &view,
        &recovered,
        recovered_recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("recovered excess projects")
    .expect("recovered savings remains visible to consumer");
    assert_eq!(
        projected.amount().map(SavingsAmount::as_str),
        Some("5670.00")
    );
    assert_eq!(projected.billing_period(), BillingPeriod::Monthly);

    let rejected_again = assess_lambda(&view, &request(vec![wrong_deployment], resolved()));
    assert_eq!(rejected_again.items().len(), 1);
    assert!(rejected_again.publication().is_empty());
    assert_eq!(rejected_again.priced_total_monthly_savings(), 0);
    assert!(
        current_recommendations(&view, &rejected_again)
            .iter()
            .filter(|item| item.check == CheckId::ExcessProvisionedConcurrency)
            .all(|item| item.priced_monthly_savings_micros().is_none())
    );
}

#[test]
fn unbound_binding_is_never_priced() {
    let idle = idle_input("fn-idle", 10, 720, 0);
    let request = request(vec![idle.clone()], resolved());
    let other_subject = "fn-other";
    let finding = lambda_finding(CheckId::IdleProvisionedConcurrency, other_subject, 91, 21)
        .expect("valid other finding");
    let key = lambda_resource(other_subject).expect("valid other key");
    let findings = [&finding];
    let keys = [key];
    let view = view_for(&findings, &keys).expect("valid other view");
    let assessment = assess_lambda(&view, &request);
    assert_eq!(assessment.publication().len(), 0);
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(matches!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    ));
}

#[test]
fn distinct_current_stable_ids_reject_single_input_at_csv_boundary() {
    let input = idle_input("fn-ambiguous", 10, 720, 0);
    let first = lambda_finding_with_reference(
        input.check.finding_rule_id(),
        b"1",
        "fn-ambiguous",
        input.binding.evidence_reference,
        input.binding.period,
    )
    .expect("first finding");
    let second = lambda_finding_with_reference(
        input.check.finding_rule_id(),
        b"2",
        "fn-ambiguous",
        EvidenceReference::from_bytes([99; 32]),
        input.binding.period,
    )
    .expect("second finding with distinct stable identity");
    assert_ne!(first.stable_id(), second.stable_id());

    let findings = [&first, &second];
    let duplicated_keys = [
        input.binding.resource.clone(),
        input.binding.resource.clone(),
    ];
    let unique_coverage = [input.binding.resource.clone()];
    let view = view_for_counted(&findings, &duplicated_keys, &unique_coverage, 1)
        .expect("view with competing current findings");
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    assert!(current_recommendations(&view, &assessment).is_empty());

    let forged_from_ambiguous_finding = SavingsRecommendation {
        check: CheckId::IdleProvisionedConcurrency,
        finding: view
            .sections()
            .iter()
            .flat_map(|section| section.findings().iter())
            .next()
            .copied()
            .expect("current ambiguous finding"),
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: IDLE_METERED * RATE / 10_000,
        },
    };
    let amount = "8100.00";
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &forged_from_ambiguous_finding,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
}

#[test]
fn excess_missing_interval_after_valid_has_no_stale_consumer_result() {
    let valid = excess_input("fn-excess-interval", 10, 720, Some(3));
    let finding = lambda_finding_with_reference(
        valid.check.finding_rule_id(),
        b"1",
        "fn-excess-interval",
        valid.binding.evidence_reference,
        valid.binding.period,
    )
    .expect("valid excess finding");
    let keys = [valid.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("valid excess view");

    let accepted = assess_lambda(&view, &request(vec![valid.clone()], resolved()));
    assert_eq!(accepted.publication().len(), 1);
    assert_eq!(
        accepted.priced_total_monthly_savings(),
        EXCESS_METERED * RATE / 10_000
    );
    let accepted_recommendations = current_recommendations(&view, &accepted);
    let accepted_recommendation = accepted_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("accepted excess recommendation");
    assert_eq!(
        priced_amount_text(accepted_recommendation).as_deref(),
        Some("5670.00")
    );
    let accepted_amount = priced_amount_text(accepted_recommendation).expect("accepted amount");
    let projected = savings_input(
        &view,
        &accepted,
        accepted_recommendation,
        Some(&accepted_amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("valid excess projects")
    .expect("priced excess remains visible to consumer");
    assert_eq!(
        projected.amount().map(SavingsAmount::as_str),
        Some("5670.00")
    );
    assert_eq!(projected.currency().as_str(), "USD");
    assert_eq!(projected.billing_period(), BillingPeriod::Monthly);
    assert_eq!(
        savings_input(
            &view,
            &accepted,
            accepted_recommendation,
            Some(&accepted_amount),
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &view,
            &accepted,
            accepted_recommendation,
            Some(&accepted_amount),
            "USD",
            BillingPeriod::Quarterly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );

    let mut missing_interval = valid;
    missing_interval.evidence.lookback_hours = None;
    let rejected = assess_lambda(&view, &request(vec![missing_interval], resolved()));
    assert_eq!(rejected.items().len(), 1);
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    let rejected_recommendations = current_recommendations(&view, &rejected);
    let rejected_recommendation = rejected_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("explicit unpriced excess recommendation");
    assert!(matches!(
        rejected_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingLookbackHours
        }
    ));
    assert_eq!(priced_amount_text(rejected_recommendation), None);
    assert!(
        savings_input(
            &view,
            &rejected,
            rejected_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("unpriced recommendation is not a consumer error")
        .is_none()
    );
}

#[test]
fn rejected_input_after_valid_input_publishes_nothing_stale() {
    let valid = idle_input("fn-idle", 10, 720, 0);
    let mut rejected = valid.clone();
    rejected.evidence.lookback_hours = None;
    let request = request(vec![valid.clone(), rejected], resolved());
    let authoritative = [valid];
    let assessment = assess_against(&request, &authoritative);
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

fn safe_report_with_consent<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

fn project_priced(check: CheckId, subject: &str, cost_consent: bool) -> Result<String, String> {
    let input = match check {
        CheckId::IdleProvisionedConcurrency => idle_input(subject, 10, 720, 0),
        CheckId::ExcessProvisionedConcurrency => excess_input(subject, 10, 720, Some(3)),
    };
    let resource_finding = lambda_finding_with_reference(
        check.finding_rule_id(),
        b"1",
        subject,
        input.binding.evidence_reference,
        input.binding.period,
    )
    .map_err(|error| error.to_string())?;
    let keys = [input.binding.resource.clone()];
    let findings = [&resource_finding];
    let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    let safe = safe_report_with_consent(&view, cost_consent).map_err(|error| error.to_string())?;
    let recommendations = current_recommendations(&view, &assessment);
    let recommendation = recommendations
        .iter()
        .find(|candidate| candidate.check == check)
        .ok_or("no recommendation for check")?;
    let amount = priced_amount_text(recommendation).ok_or("no priced amount")?;
    let savings = savings_input(
        &view,
        &assessment,
        recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|error| error.to_string())?;
    let savings = savings.ok_or("savings input rejected")?;
    encode_savings_csv(&view, &safe, &[savings]).map_err(|error| error.to_string())
}

fn project_unpriced(check: CheckId, subject: &str) -> Result<String, String> {
    let input = idle_input(subject, 10, 720, 0);
    let resource_finding = lambda_finding_with_reference(
        check.finding_rule_id(),
        b"1",
        subject,
        input.binding.evidence_reference,
        input.binding.period,
    )
    .map_err(|error| error.to_string())?;
    let keys = [input.binding.resource.clone()];
    let findings = [&resource_finding];
    let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
    let assessment = assess_lambda(&view, &request(vec![input], unresolved()));
    let safe = safe_report_with_consent(&view, true).map_err(|error| error.to_string())?;
    let recommendations = current_recommendations(&view, &assessment);
    let recommendation = recommendations
        .iter()
        .find(|candidate| candidate.check == check)
        .ok_or("no recommendation for check")?;
    assert!(matches!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidRate,
        }
    ));
    assert_eq!(priced_amount_text(recommendation), None);
    let savings = savings_input(
        &view,
        &assessment,
        recommendation,
        None,
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|error| error.to_string())?;
    assert!(savings.is_none());
    Ok(String::new())
}

#[test]
fn priced_idle_and_excess_project_monthly_savings_through_csv() {
    let csv = project_priced(CheckId::IdleProvisionedConcurrency, "fn-idle", true)
        .expect("priced idle projects");
    assert!(csv.contains("8100.00,USD,monthly,"));
    let excess_csv = project_priced(CheckId::ExcessProvisionedConcurrency, "fn-excess", true)
        .expect("priced excess projects");
    assert!(excess_csv.contains("5670.00,USD,monthly,"));
}

#[test]
fn priced_without_cost_consent_withholds_amount() {
    let excess_withheld = project_priced(CheckId::ExcessProvisionedConcurrency, "fn-excess", false)
        .expect("projection without consent");
    assert!(excess_withheld.contains(",,USD,monthly,"));
    let idle_withheld = project_priced(CheckId::IdleProvisionedConcurrency, "fn-idle", false)
        .expect("projection without consent");
    assert!(idle_withheld.contains(",,USD,monthly,"));
}

#[test]
fn priced_lambda_consumer_rejects_currency_and_period_relabeling() {
    let input = idle_input("fn-currency-period", 10, 720, 0);
    let finding = lambda_finding_with_reference(
        input.check.finding_rule_id(),
        b"1",
        "fn-currency-period",
        input.binding.evidence_reference,
        input.binding.period,
    )
    .expect("finding matches Lambda evidence");
    let keys = [input.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("valid Lambda view");
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    let recommendation = current_recommendations(&view, &assessment)
        .into_iter()
        .find(|item| item.check == CheckId::IdleProvisionedConcurrency)
        .expect("priced idle recommendation");
    let amount = priced_amount_text(&recommendation).expect("authenticated amount");
    assert_eq!(amount, "8100.00");

    let projected = savings_input(
        &view,
        &assessment,
        &recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("canonical consumer input")
    .expect("priced Lambda input");
    assert_eq!(projected.currency().as_str(), "USD");
    assert_eq!(projected.billing_period(), BillingPeriod::Monthly);
    assert_eq!(
        projected.amount().map(SavingsAmount::as_str),
        Some("8100.00")
    );

    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &recommendation,
            Some(&amount),
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &recommendation,
            Some(&amount),
            "USD",
            BillingPeriod::Quarterly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, rng_seed: RngSeed::Fixed(0xA1_0F_01), ..ProptestConfig::default() })]

    #[test]
    fn priced_policy_ids_preserve_independent_monthly_amount_at_consumer(
        concurrency in 1_i128..=8,
        peak in 1_i128..=8,
    ) {
        for check in [
            CheckId::IdleProvisionedConcurrency,
            CheckId::ExcessProvisionedConcurrency,
        ] {
            let subject = "fn-property-consumer";
            let excess_provisioned = peak
                .checked_add(2)
                .ok_or_else(|| TestCaseError::fail("excess provisioned concurrency overflow"))?;
            let input = match check {
                CheckId::IdleProvisionedConcurrency => idle_input(subject, concurrency, 720, 0),
                CheckId::ExcessProvisionedConcurrency => {
                    excess_input(subject, excess_provisioned, 720, Some(peak))
                }
            };
            let finding = lambda_finding_with_reference(
                check.finding_rule_id(),
                b"1",
                subject,
                input.binding.evidence_reference,
                input.binding.period,
            )
            .map_err(|error| TestCaseError::fail(format!("finding construction failed: {error:?}")))?;
            let keys = [input.binding.resource.clone()];
            let findings = [&finding];
            let view = view_for(&findings, &keys)
                .map_err(|error| TestCaseError::fail(format!("view construction failed: {error:?}")))?;
            let assessment = assess_lambda(&view, &request(vec![input], resolved()));
            let recommendations = current_recommendations(&view, &assessment);
            let recommendation = recommendations
                .iter()
                .find(|recommendation| recommendation.check == check)
                .ok_or_else(|| TestCaseError::fail("selected policy has no priced recommendation"))?;

            let saved_concurrency = match check {
                CheckId::IdleProvisionedConcurrency => concurrency,
                CheckId::ExcessProvisionedConcurrency => 2,
            };
            let expected_cents = saved_concurrency
                .checked_mul(RATE_CENTS_PER_CONCURRENCY)
                .ok_or_else(|| TestCaseError::fail("expected amount overflow"))?;
            let expected_amount = format!("{}.{:02}", expected_cents / 100, expected_cents % 100);
            let amount = priced_amount_text(recommendation)
                .ok_or_else(|| TestCaseError::fail("recommendation has no positive priced amount"))?;
            prop_assert_eq!(&amount, &expected_amount);

            let projected = savings_input(
                &view,
                &assessment,
                recommendation,
                Some(&amount),
                "USD",
                BillingPeriod::Monthly,
            )
            .map_err(|error| TestCaseError::fail(format!("consumer rejected recommendation: {error:?}")))?
            .ok_or_else(|| TestCaseError::fail("priced recommendation was omitted by consumer"))?;
            prop_assert_eq!(projected.amount().map(SavingsAmount::as_str), Some(expected_amount.as_str()));
            prop_assert_eq!(projected.currency().as_str(), "USD");
            prop_assert_eq!(projected.billing_period(), BillingPeriod::Monthly);
            let forged_amount_result = savings_input(
                &view,
                &assessment,
                recommendation,
                Some("1.00"),
                "USD",
                BillingPeriod::Monthly,
            );
            prop_assert!(matches!(forged_amount_result, Err(SavingsInputError::InvalidAmount)));
        }
    }
}

#[test]
fn excess_consumer_prices_only_capacity_above_positive_peak() -> Result<(), String> {
    let input = excess_input("fn-excess-positive-peak", 3, 720, Some(1));
    let finding = lambda_finding_with_reference(
        CheckId::ExcessProvisionedConcurrency.finding_rule_id(),
        b"1",
        "fn-excess-positive-peak",
        input.binding.evidence_reference,
        input.binding.period,
    )
    .map_err(|error| format!("finding construction failed: {error:?}"))?;
    let keys = [input.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)
        .map_err(|error| format!("excess view construction failed: {error:?}"))?;
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    let recommendation = current_recommendations(&view, &assessment)
        .into_iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .ok_or_else(|| "excess recommendation missing".to_string())?;
    let amount = priced_amount_text(&recommendation)
        .ok_or_else(|| "positive priced recommendation missing".to_string())?;
    assert_eq!(amount, "1620.00");

    let projected = savings_input(
        &view,
        &assessment,
        &recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    );
    let projected = projected
        .map_err(|error| format!("authentic excess amount rejected: {error:?}"))?
        .ok_or_else(|| "priced excess omitted from consumer".to_string())?;
    assert_eq!(
        projected.amount().map(SavingsAmount::as_str),
        Some("1620.00")
    );
    Ok(())
}

#[test]
fn unpriced_projects_no_amount() {
    let csv = project_unpriced(CheckId::IdleProvisionedConcurrency, "fn-idle")
        .expect("not-assessed is not an error");
    assert!(csv.is_empty());
}

#[test]
fn ineligible_subjects_are_skipped() {
    let check = CheckId::IdleProvisionedConcurrency;
    let resource_key = lambda_resource("fn-busy").expect("valid busy key");
    let resource_finding = lambda_finding(check, "fn-busy", 51, 21).expect("busy finding");
    let keys = [resource_key];
    let findings = [&resource_finding];
    let view = view_for(&findings, &keys).expect("busy view");
    let mut input = idle_input("fn-busy", 10, 720, 5_000);
    input.binding = lambda_binding(check, "fn-busy", 51, 21);
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    assert!(current_recommendations(&view, &assessment).is_empty());
    assert_eq!(assessment.publication().len(), 0);

    let excess_check = CheckId::ExcessProvisionedConcurrency;
    let hot_subject = "fn-hot-consumer";
    let hot_key = lambda_resource(hot_subject).expect("valid hot key");
    let hot_finding = lambda_finding(excess_check, hot_subject, 52, 22).expect("hot finding");
    let hot_keys = [hot_key];
    let hot_findings = [&hot_finding];
    let hot_view = view_for(&hot_findings, &hot_keys).expect("hot view");
    let mut hot_input = excess_input(hot_subject, 10, 720, Some(10));
    hot_input.binding = lambda_binding(excess_check, hot_subject, 52, 22);
    let hot_assessment = assess_lambda(&hot_view, &request(vec![hot_input], resolved()));
    assert_eq!(
        hot_assessment.items()[0].classification,
        Classification::NotEligible
    );
    assert!(current_recommendations(&hot_view, &hot_assessment).is_empty());
    assert!(hot_assessment.publication().is_empty());
}

#[test]
fn forged_projection_is_rejected() {
    let check = CheckId::IdleProvisionedConcurrency;
    let resource_key = lambda_resource("fn-idle").expect("valid key");
    let resource_finding = lambda_finding(check, "fn-idle", 61, 21).expect("finding");
    let keys = [resource_key];
    let findings = [&resource_finding];
    let view = view_for(&findings, &keys).expect("view");
    let input = idle_input("fn-idle", 10, 720, 0);
    let assessment = assess_lambda(&view, &request(vec![input], resolved()));
    let finding = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .next()
        .copied()
        .expect("bound victim finding");
    let forged = SavingsRecommendation {
        check,
        finding,
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: 10,
        },
    };
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &forged,
            Some("0.000010"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
}

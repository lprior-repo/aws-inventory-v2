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

// Every test drives the one real production classifier; the Verus proof
// harness in specs/verus/proofAiwlambda01.rs proves the same symbols, so these
// are regression guards rather than a parallel model.

const RATE: i128 = 1_125_000; // exact conversion of $0.0025/GB-second at 128 MiB
const MEMORY_MIB: i128 = 128;
const MONTHLY_HOURS: i128 = 730;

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
    let group_attribute = group.map_or_else(String::new, |value| format!(",\"group\":\"{value}\""));
    let source = r#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"LAMBDA-TEST":{"sku":"LAMBDA-TEST","productFamily":"AWSLambda","attributes":{"regionCode":"REGION","memorytype":"MEMORY MB","group":"GROUP"}}},"terms":{"OnDemand":{"LAMBDA-TEST":{"LAMBDA-ONDEMAND":{"sku":"LAMBDA-TEST","offerTermCode":"LAMBDA-ONDEMAND","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"LAMBDA-ONDEMAND.gb-second":{"rateCode":"LAMBDA-ONDEMAND.gb-second","description":"Lambda GB-second","unit":"UNIT","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"AMOUNT"}}}}}}}}}"#
        .replace("REGION", region.as_str())
        .replace("UNIT", unit)
        .replace("AMOUNT", amount)
        .replace("MEMORY", &memory_mib.to_string())
        .replace("GROUP", group.unwrap_or("GROUP"))
        .replace(",\"group\":\"GROUP\"", &group_attribute);
    crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), source.as_bytes())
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, None);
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, None);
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, None);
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, None);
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, None);
    assert_eq!(quote.source_digest, None);
}

#[test]
fn invalid_published_quote_does_not_publish_savings_and_valid_recovery_does() {
    let invalid = unresolved();
    let invalid_assessment = assess_authoritative(&request(
        vec![idle_input("fn-invalid-quote", 10, 744, 0)],
        invalid,
    ));
    assert_eq!(
        invalid_assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );
    assert!(invalid_assessment.publication().is_empty());
    assert_eq!(invalid_assessment.priced_total_monthly_savings(), 0);

    let recovered = assess_authoritative(&request(
        vec![idle_input("fn-recovered-quote", 10, 744, 0)],
        resolved(),
    ));
    assert_eq!(
        recovered.items()[0].classification,
        Classification::Priced {
            monthly_savings: 10 * MONTHLY_HOURS * RATE
        },
    );
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.priced_total_monthly_savings(),
        10 * MONTHLY_HOURS * RATE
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
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-forged-rate", 10, 744, 0, 14),
            LambdaPolicy::default_policy(),
            forged,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );

    let assessment = assess_authoritative(&request(
        vec![idle_input("fn-forged-publication", 10, 744, 0)],
        forged,
    ));
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);

    let unpriced = unresolved();
    let unpriced_evidence = idle_ev("fn-unpriced", 10, 744, 0, 14);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            unpriced_evidence,
            LambdaPolicy::default_policy(),
            unpriced,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );
    let assessment = assess_authoritative(&request(
        vec![idle_input("fn-unpriced-publication", 10, 744, 0)],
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

fn idle_ev(
    id: &str,
    provisioned: i128,
    lookback: i128,
    invocations: i128,
    age_days: i128,
) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        lookback_hours: Some(lookback),
        observed_invocations: Some(invocations),
        observed_peak_concurrency: None,
        memory_mib: Some(MEMORY_MIB),
        region_digest: Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        deployed_resource_digest: Some(deployed_digest(id)),
        age_days,
    }
}

fn excess_ev(
    id: &str,
    provisioned: i128,
    lookback: i128,
    peak: Option<i128>,
    age_days: i128,
) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::LambdaFunction,
        provisioned_concurrency: Some(provisioned),
        lookback_hours: Some(lookback),
        observed_invocations: Some(120),
        observed_peak_concurrency: peak,
        memory_mib: Some(MEMORY_MIB),
        region_digest: Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        deployed_resource_digest: Some(deployed_digest(id)),
        age_days,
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
        evidence: idle_ev(subject, provisioned, lookback, invocations, 14),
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
        evidence: excess_ev(subject, provisioned, lookback, peak, 14),
    }
}

fn request(inputs: Vec<LambdaInput>, rate: ResolvedRate) -> LambdaRequest {
    LambdaRequest {
        inputs,
        policy: LambdaPolicy::default_policy(),
        rate,
    }
}

// ---------------------------------------------------------------------
// Pure decision core: ID isolation
// ---------------------------------------------------------------------
#[test]
fn idle_and_excess_happy_paths_isolate_ids() {
    let policy = LambdaPolicy::default_policy();
    let idle = idle_ev("fn-idle", 10, 744, 0, 14);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle,
            policy,
            resolved()
        ),
        Classification::Priced {
            monthly_savings: 10 * MONTHLY_HOURS * RATE
        }
    );
    let excess = excess_ev("fn-excess", 10, 744, Some(3), 14);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            excess,
            policy,
            resolved()
        ),
        Classification::Priced {
            monthly_savings: 7 * MONTHLY_HOURS * RATE
        }
    );
    // Cross-ID evaluation does not infer unused excess capacity from idle
    // evidence; zero invocations make excess capacity ineligible. Excess
    // evidence under the idle check remains ineligible because it serves traffic.
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            idle,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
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
    let mut evidence = idle_ev("not-a-lambda", 10, 744, 0, 14);
    evidence.resource_kind = ResourceKind::Other;
    for check in [
        CheckId::IdleProvisionedConcurrency,
        CheckId::ExcessProvisionedConcurrency,
    ] {
        assert_eq!(
            classify(check, evidence, policy, resolved()),
            Classification::NotEligible
        );
    }
}
#[test]
fn active_functions_are_not_eligible() {
    let policy = LambdaPolicy::default_policy();
    let serving = idle_ev("fn-busy", 10, 744, 5_000, 14);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            serving,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    let at_capacity = excess_ev("fn-hot", 10, 744, Some(10), 14);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            at_capacity,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    let over_capacity = excess_ev("fn-surge", 10, 744, Some(12), 14);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            over_capacity,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
}

// ---------------------------------------------------------------------
// Missing evidence: not-assessed, never zero
// ---------------------------------------------------------------------
#[test]
fn missing_required_fields_are_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let base = idle_ev("fn-idle", 10, 744, 0, 14);
    let mut no_deployed = base;
    no_deployed.deployed_resource_digest = None;
    assert_eq!(
        classify(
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
        classify(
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
        classify(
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
        classify(
            CheckId::IdleProvisionedConcurrency,
            base,
            policy,
            wrong_region_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert_eq!(
        classify(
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
        classify(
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
        classify(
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
        classify(
            CheckId::IdleProvisionedConcurrency,
            no_invocations,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingInvocationObservation)
    );
    let excess_base = excess_ev("fn-excess", 10, 744, Some(3), 14);
    let mut no_peak = excess_base;
    no_peak.observed_peak_concurrency = None;
    assert_eq!(
        classify(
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
        classify(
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
    // Removing the observation interval (lookback) leaves the ID unknown with
    // no savings, never a computed zero.
    let policy = LambdaPolicy::default_policy();
    let mut e = idle_ev("fn-idle", 10, 744, 0, 14);
    e.lookback_hours = None;
    assert_eq!(
        classify(CheckId::IdleProvisionedConcurrency, e, policy, resolved()),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
}

#[test]
fn unresolved_rate_is_not_assessed_not_zero() {
    let policy = LambdaPolicy::default_policy();
    let idle = idle_ev("fn-idle", 10, 744, 0, 14);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle,
            policy,
            unresolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn invalid_quantities_and_policy_are_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let mut negative_level = idle_ev("fn-idle", 10, 744, 0, 14);
    negative_level.provisioned_concurrency = Some(-1);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            negative_level,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let mut negative_age = idle_ev("fn-idle", 10, 744, 0, 14);
    negative_age.age_days = -1;
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            negative_age,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    for memory in [0, -1] {
        let mut invalid_memory = idle_ev("fn-idle", 10, 744, 0, 14);
        invalid_memory.memory_mib = Some(memory);
        let rate = ResolvedRate::unpriced(Some(memory), invalid_memory.region_digest);
        assert_eq!(
            classify(
                CheckId::IdleProvisionedConcurrency,
                invalid_memory,
                policy,
                rate,
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    let bad_policy = LambdaPolicy {
        idle_threshold: -1,
        excess_threshold: 1_000_000,
        retention_days: 7,
    };
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 744, 0, 14),
            bad_policy,
            resolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let negative_rate = ResolvedRate::for_memory(
        Some(-5),
        Some(MEMORY_MIB),
        Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        Some([7; 32]),
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 744, 0, 14),
            policy,
            negative_rate,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn overflow_is_bounded_not_panicked() {
    let policy = LambdaPolicy::default_policy();
    let mut huge = idle_ev("fn-idle", 10, 744, 0, 14);
    huge.provisioned_concurrency = Some(i128::MAX);
    huge.lookback_hours = Some(i128::MAX);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            huge,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let mut huge_excess = excess_ev("fn-excess", i128::MAX, i128::MAX, Some(0), 14);
    huge_excess.provisioned_concurrency = Some(i128::MAX);
    huge_excess.lookback_hours = Some(i128::MAX);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            huge_excess,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---------------------------------------------------------------------
// Threshold boundary: exact either side
// ---------------------------------------------------------------------
#[test]
fn idle_exactly_at_threshold_is_priced() {
    let policy = LambdaPolicy {
        idle_threshold: 10 * MONTHLY_HOURS * RATE,
        excess_threshold: 1_000_000,
        retention_days: 7,
    };
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 744, 0, 14),
            policy,
            resolved(),
        ),
        Classification::Priced {
            monthly_savings: 10 * MONTHLY_HOURS * RATE
        }
    );
}

#[test]
fn idle_just_below_threshold_is_below() {
    let policy = LambdaPolicy {
        idle_threshold: 10 * MONTHLY_HOURS * RATE + 1,
        excess_threshold: 1_000_000,
        retention_days: 7,
    };
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 744, 0, 14),
            policy,
            resolved(),
        ),
        Classification::BelowThreshold {
            delta: 10 * MONTHLY_HOURS * RATE
        }
    );
}

#[test]
fn excess_exactly_at_threshold_is_priced() {
    let delta = 7 * MONTHLY_HOURS * RATE;
    let policy = LambdaPolicy {
        idle_threshold: 1_000_000,
        excess_threshold: delta,
        retention_days: 7,
    };
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            excess_ev("fn-excess", 10, 744, Some(3), 14),
            policy,
            resolved(),
        ),
        Classification::Priced {
            monthly_savings: delta
        }
    );
}

#[test]
fn excess_just_below_threshold_is_below() {
    let delta = 7 * MONTHLY_HOURS * RATE;
    let policy = LambdaPolicy {
        idle_threshold: 1_000_000,
        excess_threshold: delta + 1,
        retention_days: 7,
    };
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            excess_ev("fn-excess", 10, 744, Some(3), 14),
            policy,
            resolved(),
        ),
        Classification::BelowThreshold { delta }
    );
}

#[test]
fn zero_delta_is_below_threshold() {
    let policy = LambdaPolicy::default_policy();
    assert_eq!(
        threshold_classification(0, policy.idle_threshold),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn nonpositive_threshold_never_flags_loss() {
    let policy = LambdaPolicy {
        idle_threshold: -1,
        excess_threshold: -1,
        retention_days: 0,
    };
    // Invalid policy gates to not-assessed before any threshold logic runs.
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            idle_ev("fn-idle", 10, 744, 0, 14),
            policy,
            resolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    // Even with a zero delta, a zero threshold stays below-threshold.
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { delta: 0 }
    );
}

// ---------------------------------------------------------------------
// Retention blocks cleanup guidance
// ---------------------------------------------------------------------
#[test]
fn retention_blocks_cleanup_guidance() {
    let policy = LambdaPolicy::default_policy();
    let fresh_idle = idle_ev("fn-idle", 10, 744, 0, 6);
    let fresh_excess = excess_ev("fn-excess", 10, 744, Some(3), 6);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            fresh_excess,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            fresh_idle,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    let fresh_excess = excess_ev("fn-excess", 10, 744, Some(3), 6);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            fresh_excess,
            policy,
            resolved()
        ),
        Classification::NotEligible
    );
    // Evidence missing before the retention gate is not eaten by it.
    let fresh_no_peak = excess_ev("fn-excess", 10, 744, None, 6);
    assert_eq!(
        classify(
            CheckId::ExcessProvisionedConcurrency,
            fresh_no_peak,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingPeakObservation)
    );
}

// ---------------------------------------------------------------------
// Rejected case immediately after a valid case
// ---------------------------------------------------------------------
#[test]
fn rejected_case_after_valid_case_has_no_stale_result() {
    let policy = LambdaPolicy::default_policy();
    let valid = idle_ev("fn-idle", 10, 744, 0, 14);
    assert!(matches!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            valid,
            policy,
            resolved()
        ),
        Classification::Priced { .. }
    ));
    // Immediately re-run with the observation interval removed: the result is
    // re-derived from scratch and the removed field yields not-assessed, not
    // the previous priced outcome.
    let mut rejected = valid;
    rejected.lookback_hours = None;
    assert_eq!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            rejected,
            policy,
            resolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
    // And the valid evidence still prices deterministically afterwards.
    assert!(matches!(
        classify(
            CheckId::IdleProvisionedConcurrency,
            valid,
            policy,
            resolved()
        ),
        Classification::Priced { .. }
    ));
}

// ---------------------------------------------------------------------
// Batch dedup: one item per subject and ID
// ---------------------------------------------------------------------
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
    // Findings and binding keys pair one-to-one; coverage counts distinct
    // resources.
    view_for_counted(findings, keys, keys, keys.len())
}

/// `eligible` counts distinct covered resources; duplicated coverage entries
/// for the same key are rejected by the view builder.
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

/// Assess `request` against a view whose current findings mirror
/// `authoritative` inputs (deduplication is exercised by passing distinct
/// authoritative rows). Duplicate request rows are assessed but deduped to
/// the first authentic binding.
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
    let idle = idle_input("fn-exact-duplicate", 10, 744, 0);
    let assessment = assess_authoritative(&request(vec![idle.clone(), idle], resolved()));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        10 * MONTHLY_HOURS * RATE
    );
}

#[test]
fn exact_excess_duplicate_input_is_counted_once() {
    let excess = excess_input("fn-exact-excess-duplicate", 10, 744, Some(3));
    let assessment = assess_authoritative(&request(vec![excess.clone(), excess], resolved()));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        7 * MONTHLY_HOURS * RATE
    );
}

#[test]
fn contradictory_evidence_for_one_subject_and_id_is_not_priced() {
    // Distinct current evidence references for the same subject/check are a
    // conflict, not two possible price claims or a first-row-wins decision.
    let idle = idle_input("fn-idle", 10, 744, 0);
    let contradictory = idle_input("fn-idle", 99, 744, 0);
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
    let idle = idle_input("fn-shared", 10, 744, 0);
    let mut excess = excess_input("fn-shared", 10, 744, Some(3));
    excess.evidence.observed_invocations = Some(0);
    let request = request(vec![idle, excess], resolved());
    let assessment = assess_authoritative(&request);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.priced_total_monthly_savings(),
        10 * MONTHLY_HOURS * RATE
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::NotEligible
    );
}

#[test]
fn conflicting_cross_check_current_observations_reject_both_claims() {
    let idle = idle_input("fn-contradiction", 10, 744, 0);
    let mut excess = excess_input("fn-contradiction", 9, 744, Some(3));
    excess.evidence.observed_invocations = Some(0);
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
        .usd_micros_per_concurrency_hour,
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
        .usd_micros_per_concurrency_hour,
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
    assert_eq!(quote.usd_micros_per_concurrency_hour, Some(RATE));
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
        .usd_micros_per_concurrency_hour,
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
        .usd_micros_per_concurrency_hour,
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
        .usd_micros_per_concurrency_hour,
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
        .usd_micros_per_concurrency_hour,
        None,
    );
}

#[test]
fn mismatched_memory_rate_is_not_assessed() {
    let policy = LambdaPolicy::default_policy();
    let evidence = idle_ev("fn-rate-mismatch", 10, 744, 0, 14);
    let rate = ResolvedRate::for_memory(
        Some(RATE),
        Some(256),
        Some(region_binding(
            &Region::parse("us-east-1").expect("valid region"),
        )),
        Some([7; 32]),
    );
    assert_eq!(
        classify(CheckId::IdleProvisionedConcurrency, evidence, policy, rate),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn same_subject_check_distinct_evidence_reference_and_stable_id_are_rejected() {
    let first = idle_input("fn-conflict", 10, 744, 0);
    let mut conflicting = idle_input("fn-conflict", 10, 744, 0);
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
    let valid = idle_input("fn-digest-bound", 10, 744, 0);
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
        10 * MONTHLY_HOURS * RATE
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
    let valid = excess_input("fn-excess-digest-bound", 10, 744, Some(3));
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
        7 * MONTHLY_HOURS * RATE
    );
    let recovered_recommendations = current_recommendations(&view, &recovered);
    let recovered_recommendation = recovered_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("recovered excess recommendation");
    let amount = priced_amount_text(recovered_recommendation).expect("recovered price");
    assert_eq!(amount, "5748.75");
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
        Some("5748.75")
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
    // A priced classification whose identity does not match the current view
    // is downgraded to an explicit unpriced reason, never published.
    let idle = idle_input("fn-idle", 10, 744, 0);
    let request = request(vec![idle.clone()], resolved());
    // Findings in the view belong to a different subject, so the binding
    // cannot validate.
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
    let input = idle_input("fn-ambiguous", 10, 744, 0);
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
        b"1",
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
            monthly_savings_micros: 10 * MONTHLY_HOURS * RATE,
        },
    };
    let amount = "7300.00";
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
    let valid = excess_input("fn-excess-interval", 10, 5, Some(3));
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
        7 * MONTHLY_HOURS * RATE
    );
    let accepted_recommendations = current_recommendations(&view, &accepted);
    let accepted_recommendation = accepted_recommendations
        .iter()
        .find(|item| item.check == CheckId::ExcessProvisionedConcurrency)
        .expect("accepted excess recommendation");
    assert_eq!(
        priced_amount_text(accepted_recommendation).as_deref(),
        Some("5748.75")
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
        Some("5748.75")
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
    // Run a valid case, then immediately the adverse case in the same batch:
    // no stale successful result or partial publication.
    let valid = idle_input("fn-idle", 10, 744, 0);
    let mut rejected = valid.clone();
    rejected.evidence.lookback_hours = None;
    let request = request(vec![valid.clone(), rejected], resolved());
    // The view carries the valid observation only, but a second current row
    // with the same subject/check and contradictory evidence makes the batch
    // ambiguous; neither row can preserve a stale priced result.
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

// ---------------------------------------------------------------------
// Consumer path: full CSV projection
// ---------------------------------------------------------------------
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

/// Drive the full public path: pure assessment -> view findings ->
/// `recommendations` -> `savings_input` -> `encode_savings_csv`. Returns the
/// CSV, or the error string on the expected failure branch.
fn project_priced(check: CheckId, subject: &str, cost_consent: bool) -> Result<String, String> {
    let input = match check {
        CheckId::IdleProvisionedConcurrency => idle_input(subject, 10, 744, 0),
        CheckId::ExcessProvisionedConcurrency => excess_input(subject, 10, 744, Some(3)),
    };
    // The view finding must carry the binding's exact evidence reference and
    // period, mirroring the authoritative production join.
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

/// The adverse branch: unresolved rate, so the recommendation is not-assessed
/// with an explicit unpriced reason and no amount. Returns the projected CSV
/// (empty) or the error string.
fn project_unpriced(check: CheckId, subject: &str) -> Result<String, String> {
    let input = idle_input(subject, 10, 744, 0);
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
    // The unpriced outcome projects no amount through the consumer.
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
    // A 744-hour demand lookback establishes the signal; the independent
    // 730-hour monthly estimate at RATE micros per concurrency-hour is
    // 8,212,500,000 micros = "8212.50".
    let csv = project_priced(CheckId::IdleProvisionedConcurrency, "fn-idle", true)
        .expect("priced idle projects");
    assert!(csv.contains("8212.50,USD,monthly,"));
    let excess_csv = project_priced(CheckId::ExcessProvisionedConcurrency, "fn-excess", true)
        .expect("priced excess projects");
    // (10 - 3) * 730 * 1,125,000 = 5,748,750,000 micros = "5748.75".
    assert!(excess_csv.contains("5748.75,USD,monthly,"));
}

#[test]
fn priced_without_cost_consent_withholds_amount() {
    let excess_withheld = project_priced(CheckId::ExcessProvisionedConcurrency, "fn-excess", false)
        .expect_err("cost-consent is required");
    assert!(excess_withheld.contains("consent"));
    let withheld = project_priced(CheckId::IdleProvisionedConcurrency, "fn-idle", false)
        .expect("projection without consent");
    assert!(withheld.contains(",,USD,monthly,"));
}

#[test]
fn priced_lambda_consumer_rejects_currency_and_period_relabeling() {
    let input = idle_input("fn-currency-period", 10, 744, 0);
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
    assert_eq!(amount, "8212.50");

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
        Some("8212.50")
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
                .checked_add(1)
                .ok_or_else(|| TestCaseError::fail("excess provisioned concurrency overflow"))?;
            let input = match check {
                CheckId::IdleProvisionedConcurrency => idle_input(subject, concurrency, 744, 0),
                CheckId::ExcessProvisionedConcurrency => {
                    excess_input(subject, excess_provisioned, 744, Some(peak))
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

            // RATE is $1.125 per concurrency-hour; at 730 hours, each saved
            // concurrency is 82,125 cents. Excess savings cover only capacity
            // above observed peak; idle savings cover all configured capacity.
            let saved_concurrency = match check {
                CheckId::IdleProvisionedConcurrency => concurrency,
                CheckId::ExcessProvisionedConcurrency => 1,
            };
            let expected_cents = saved_concurrency
                .checked_mul(82_125)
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
    let input = excess_input("fn-excess-positive-peak", 2, 744, Some(1));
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
    assert_eq!(amount, "821.25");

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
        Some("821.25")
    );
    Ok(())
}

#[test]
fn unpriced_projects_no_amount() {
    // Unresolved rate: not-assessed with an explicit unpriced reason, no
    // savings amount and no savings row.
    let csv = project_unpriced(CheckId::IdleProvisionedConcurrency, "fn-idle")
        .expect("not-assessed is not an error");
    assert!(csv.is_empty());
}

#[test]
fn ineligible_subjects_are_skipped() {
    // Active counterexample: the subject is not in the recommendation list at
    // all, so no savings row can exist.
    let check = CheckId::IdleProvisionedConcurrency;
    let resource_key = lambda_resource("fn-busy").expect("valid busy key");
    let resource_finding = lambda_finding(check, "fn-busy", 51, 21).expect("busy finding");
    let keys = [resource_key];
    let findings = [&resource_finding];
    let view = view_for(&findings, &keys).expect("busy view");
    let mut input = idle_input("fn-busy", 10, 744, 5_000);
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
    let mut hot_input = excess_input(hot_subject, 10, 744, Some(10));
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
    let input = idle_input("fn-idle", 10, 744, 0);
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

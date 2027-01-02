#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use proptest::prelude::*;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode, ResourceScope,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wlambda05::consumer::{
    LambdaInput, LambdaRequest, SavingsOutcome, assess_lambda, assess_lambda_with_price_index,
    assess_lambda_with_price_index_and_usage, classify_batch, current_recommendations,
    priced_amount_text, recommendations, savings_input,
};
use inventory_assessment::waste::wlambda05::{
    AccountDurationUsage, Architecture, CheckId, FunctionEvidence, LambdaPolicy, LambdaPriceError,
    LambdaRates, NotAssessedReason,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::json;

const SOURCE: &[u8] = b"lambda://get-function-configuration+cur";
const SUBJECT: &[u8] = b"lambda-function-123";
const RULE: &[u8] = b"lambda.architecture_price_delta";
const ALIAS_RULE: &[u8] = b"lambda.expired_test_aliases";
const ALIAS_SOURCE: &[u8] = b"lambda://list-aliases";
const OBSERVED_AT: u64 = 1_735_689_600_000;
const PRICE_REGION: &str = "us-east-1";

fn lambda_price_index(
    region: &str,
    include_arm: bool,
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    lambda_price_index_with_amounts(region, include_arm, "0.000020000", "0.000018000")
}

fn lambda_price_index_with_amounts(
    region: &str,
    include_arm: bool,
    x86_amount: &str,
    arm_amount: &str,
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    let x86 = [("0", "Inf", x86_amount)];
    let arm = [("0", "Inf", arm_amount)];
    let mut offers = vec![LambdaOffer {
        sku: "LAMBDA-X86-SKU",
        group: "AWS-Lambda-Duration",
        usage_type: "Lambda-GB-Second",
        region,
        tiers: &x86,
    }];
    if include_arm {
        offers.push(LambdaOffer {
            sku: "LAMBDA-ARM-SKU",
            group: "AWS-Lambda-Duration-ARM",
            usage_type: "Lambda-GB-Second-ARM",
            region,
            tiers: &arm,
        });
    }
    lambda_offer_index(region, &offers)
}

struct LambdaOffer<'a> {
    sku: &'a str,
    group: &'a str,
    usage_type: &'a str,
    region: &'a str,
    tiers: &'a [(&'a str, &'a str, &'a str)],
}

fn lambda_offer_index(
    index_region: &str,
    offers: &[LambdaOffer<'_>],
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    let mut products = serde_json::Map::new();
    let mut sku_terms = serde_json::Map::new();
    for offer in offers {
        let sku = offer.sku;
        let term_key = format!("{sku}.OnDemand");
        products.insert(
            sku.to_owned(),
            json!({
                "sku": sku,
                "productFamily": "Serverless",
                "attributes": {
                    "servicecode": "AWSLambda",
                    "location": if offer.region.is_empty() { "Any" } else { "US East (N. Virginia)" },
                    "locationType": "AWS Region",
                    "group": offer.group,
                    "usagetype": offer.usage_type,
                    "operation": "",
                    "regionCode": offer.region,
                    "servicename": "AWS Lambda"
                }
            }),
        );
        let mut dimensions = serde_json::Map::new();
        for (tier, (begin, end, amount)) in offer.tiers.iter().enumerate() {
            let code = format!("{term_key}.TIER{tier}");
            dimensions.insert(
                code.clone(),
                json!({
                    "rateCode": code,
                    "description": "Lambda GB-second",
                    "unit": "Lambda-GB-Second",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }),
            );
        }
        let mut term = serde_json::Map::new();
        term.insert(
            term_key,
            json!({
                "sku": sku,
                "offerTermCode": "OnDemand",
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {},
                "priceDimensions": dimensions
            }),
        );
        sku_terms.insert(sku.to_owned(), serde_json::Value::Object(term));
    }
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2025-01-02T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": sku_terms}
    }))?;
    let index = ingest_offer_file(Partition::Aws, Region::parse(index_region)?, &source)?;
    Ok((index, source))
}

const X86_TIERS: [(&str, &str, &str); 3] = [
    ("0", "6000000000", "0.0000166667"),
    ("6000000000", "15000000000", "0.0000150000"),
    ("15000000000", "Inf", "0.0000133334"),
];
const ARM_TIERS: [(&str, &str, &str); 3] = [
    ("0", "7500000000", "0.0000133334"),
    ("7500000000", "18750000000", "0.0000120001"),
    ("18750000000", "Inf", "0.0000106667"),
];

fn tiered_duration_offers<'a>(
    region: &'a str,
    x86_usage: &'a str,
    arm_usage: &'a str,
) -> Vec<LambdaOffer<'a>> {
    vec![
        LambdaOffer {
            sku: "LAMBDA-X86-SKU",
            group: "AWS-Lambda-Duration",
            usage_type: x86_usage,
            region,
            tiers: &X86_TIERS,
        },
        LambdaOffer {
            sku: "LAMBDA-ARM-SKU",
            group: "AWS-Lambda-Duration-ARM",
            usage_type: arm_usage,
            region,
            tiers: &ARM_TIERS,
        },
    ]
}
macro_rules! require {
    ($condition:expr, $($message:tt)+) => {{
        if !$condition {
            return Err(format!($($message)+).into());
        }
    }};
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("requirement failed: {}", stringify!($condition)).into());
        }
    }};
}

macro_rules! prop_require {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(TestCaseError::fail(stringify!($condition)));
        }
    }};
}

macro_rules! require_eq {
    ($actual:expr, $expected:expr $(,)?) => {{
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(format!("expected {expected:?}, got {actual:?}").into());
        }
    }};
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse("lambda-function-123")?,
    })
}

fn finding_with_context(
    rule: &[u8],
    source: &[u8],
    reference: u8,
    period: u64,
    context: EvidenceContext,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 200 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: rule,
            rule_version: b"1",
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([reference; 32]),
            period,
            envelope,
        },
    )?)
}

fn finding(reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        RULE,
        SOURCE,
        reference,
        period,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
    )
}

fn alias_finding(reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        ALIAS_RULE,
        ALIAS_SOURCE,
        reference,
        period,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
    )
}

fn view_for_findings<'a>(
    findings: &[&'a Finding],
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if findings.is_empty() {
        return Err("at least one finding is required".into());
    }
    let mut builder = ViewBuilder::new();
    for (index, finding) in findings.iter().enumerate() {
        let Some(section_id) = ["lambda-arch", "lambda-alias"].get(index).copied() else {
            return Err("test view has more than two findings".into());
        };
        let status = if matches!(finding.selected_context().scope(), ResourceScope::Unknown) {
            SectionStatus::Partial
        } else {
            SectionStatus::Complete
        };
        let section_findings = [*finding];
        let source_links = [(resource, finding.evidence_source())];
        let coverage = [ResourceCoverageEvidence::new(
            resource,
            Eligibility::Eligible,
            true,
            finding.evidence_source(),
        )];
        builder.add_section(SectionInput {
            id: section_id,
            status,
            findings: &section_findings,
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
            observed_at_ms: OBSERVED_AT,
        })?;
    }
    Ok(builder.finish())
}

fn view_for<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_findings(&[finding], resource)
}

fn arch_evidence() -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::X86_64,
        architecture_compatible: Some(true),
        duration_gb_seconds: Some(200),
        requests: Some(10_000),
        arch_share_scaled: Some(10_000),
        alias_name: None,
        alias_invocations_90d: None,
        alias_references_complete: None,
        alias_has_production_reference: None,
        alias_has_event_source_mapping: None,
    }
}

fn alias_bytes(name: &str) -> [u8; 128] {
    let mut bytes = [0; 128];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    bytes
}

fn alias_evidence(name: &str, _unused_age: Option<i128>) -> FunctionEvidence {
    alias_evidence_with(name, Some(0), Some(true), Some(false), Some(false))
}

fn alias_evidence_with(
    name: &str,
    invocations: Option<i128>,
    references_complete: Option<bool>,
    production_reference: Option<bool>,
    event_source_mapping: Option<bool>,
) -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::Arm64,
        architecture_compatible: None,
        duration_gb_seconds: None,
        requests: None,
        arch_share_scaled: None,
        alias_name: Some(alias_bytes(name)),
        alias_invocations_90d: invocations,
        alias_references_complete: references_complete,
        alias_has_production_reference: production_reference,
        alias_has_event_source_mapping: event_source_mapping,
    }
}

fn request_for(
    finding: &Finding,
    resource: &ResourceKey,
    check: CheckId,
    evidence: FunctionEvidence,
) -> LambdaRequest {
    LambdaRequest {
        inputs: vec![LambdaInput {
            binding: inventory_assessment::waste::wlambda05::consumer::LambdaBinding {
                resource: resource.clone(),
                source: String::from_utf8_lossy(finding.evidence_source()).into_owned(),
                stable_id: finding.stable_id(),
                evidence_reference: finding.selected_provenance().evidence_reference(),
                period: finding.period(),
                observed_architecture: Some(evidence.architecture),
                observed_architecture_compatible: evidence.architecture_compatible,
                observed_duration_gb_seconds: evidence.duration_gb_seconds,
                observed_requests: evidence.requests,
                observed_arch_share_scaled: evidence.arch_share_scaled,
                observed_alias_name: None,
                observed_alias_invocations_90d: None,
                observed_alias_references_complete: None,
                observed_alias_has_production_reference: None,
                observed_alias_has_event_source_mapping: None,
            },
            check,
            evidence,
        }],
        policy: LambdaPolicy::default_policy(),
        rates: LambdaRates::unpriced(),
    }
}

fn request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    request_for(finding, resource, CheckId::ArchPriceDelta, arch_evidence())
}

fn bind_arch_observation(input: &mut LambdaInput) {
    input.binding.observed_architecture = Some(input.evidence.architecture);
    input.binding.observed_architecture_compatible = input.evidence.architecture_compatible;
    input.binding.observed_duration_gb_seconds = input.evidence.duration_gb_seconds;
    input.binding.observed_requests = input.evidence.requests;
    input.binding.observed_arch_share_scaled = input.evidence.arch_share_scaled;
}

fn alias_request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    alias_request_with_policy(finding, resource, LambdaPolicy::default_policy())
}

fn set_alias_evidence(input: &mut LambdaInput, evidence: FunctionEvidence) {
    input.evidence = evidence.clone();
    input.binding.observed_alias_name = evidence.alias_name;
    input.binding.observed_alias_invocations_90d = evidence.alias_invocations_90d;
    input.binding.observed_alias_references_complete = evidence.alias_references_complete;
    input.binding.observed_alias_has_production_reference = evidence.alias_has_production_reference;
    input.binding.observed_alias_has_event_source_mapping = evidence.alias_has_event_source_mapping;
}

fn set_unbound_alias_evidence(input: &mut LambdaInput, evidence: FunctionEvidence) {
    input.evidence = evidence;
}

fn alias_request_with_policy(
    finding: &Finding,
    resource: &ResourceKey,
    policy: LambdaPolicy,
) -> LambdaRequest {
    let mut request = request_for(
        finding,
        resource,
        CheckId::ExpiredTestAlias,
        alias_evidence("test-cleanup", None),
    );
    request.rates = LambdaRates::unpriced();
    request.policy = policy;
    if let Some(input) = request.inputs.first_mut() {
        let evidence = input.evidence.clone();
        set_alias_evidence(input, evidence);
    }
    request
}
#[test]
fn current_evidence_binding_rejects_replaced_observation_then_recovers()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let initial = finding(1, 17)?;
    let initial_view = view_for(&initial, &resource)?;
    let initial_assessment = assess_lambda(&initial_view, &request(&initial, &resource));
    let initial_recommendations = current_recommendations(&initial_view, &initial_assessment);
    require_eq!(initial_recommendations.len(), 1);
    let initial_recommendation = initial_recommendations
        .first()
        .ok_or_else(|| std::io::Error::other("initial recommendation is missing"))?;
    require_eq!(
        initial_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    let initial_amount = priced_amount_text(initial_recommendation);
    require_eq!(initial_amount.as_deref(), None);
    require!(
        savings_input(
            &initial_view,
            &initial_assessment,
            initial_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    let replaced = finding(2, 18)?;
    let replaced_view = view_for(&replaced, &resource)?;
    require!(recommendations(&replaced_view, &initial_assessment).is_empty());
    require!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let recovered_assessment = assess_lambda(&replaced_view, &request(&replaced, &resource));
    let recovered_recommendations = current_recommendations(&replaced_view, &recovered_assessment);
    require_eq!(recovered_recommendations.len(), 1);
    let recovered_recommendation = recovered_recommendations
        .first()
        .ok_or_else(|| std::io::Error::other("recovered recommendation is missing"))?;
    require_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &replaced_view,
            &recovered_assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

fn assert_at<T>(values: &[T], index: usize) -> Result<&T, Box<dyn Error>> {
    values
        .get(index)
        .ok_or_else(|| std::io::Error::other(format!("expected item at index {index}")).into())
}

fn assert_at_mut<T>(values: &mut [T], index: usize) -> Result<&mut T, Box<dyn Error>> {
    values
        .get_mut(index)
        .ok_or_else(|| std::io::Error::other(format!("expected item at index {index}")).into())
}

#[test]
fn missing_pricing_input_is_explicit_and_never_published() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let evidence = finding(4, 20)?;
    let view = view_for(&evidence, &resource)?;
    let mut unknown_request = request(&evidence, &resource);
    let assessment = assess_lambda(&view, &unknown_request);
    let assessed = assessment
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("assessment result is missing"))?;
    require_eq!(assessed.evidence.duration_gb_seconds, Some(200));
    require_eq!(assessed.evidence.requests, Some(10_000));
    require_eq!(assessed.evidence.arch_share_scaled, Some(10_000));
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    let recommendation = assert_at(&projected, 0)?;
    assert_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    assert_eq!(priced_amount_text(assert_at(&projected, 0)?), None);
    require!(
        savings_input(
            &view,
            &assessment,
            assert_at(&projected, 0)?,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let unknown_input = assert_at_mut(&mut unknown_request.inputs, 0)?;
    unknown_input.evidence.duration_gb_seconds = None;
    bind_arch_observation(unknown_input);
    let missing_duration = assess_lambda(&view, &unknown_request);
    let missing_duration_projection = current_recommendations(&view, &missing_duration);
    assert_eq!(missing_duration_projection.len(), 1);
    let missing_duration_recommendation = assert_at(&missing_duration_projection, 0)?;
    assert_eq!(
        missing_duration_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingDuration,
        }
    );
    require!(priced_amount_text(missing_duration_recommendation).is_none());
    require!(
        savings_input(
            &view,
            &missing_duration,
            missing_duration_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_missing_evidence_and_invalid_quantities_keep_precedence() -> Result<(), Box<dyn Error>>
{
    let resource = resource_key()?;
    let arch_finding = finding(35, 75)?;
    let arch_view = view_for(&arch_finding, &resource)?;
    let mut request = request(&arch_finding, &resource);
    let mut input = assert_at_mut(&mut request.inputs, 0)?;
    input.evidence.duration_gb_seconds = None;
    input.evidence.requests = Some(-1);
    bind_arch_observation(input);
    let assessment = assess_lambda(&arch_view, &request);
    require_eq!(
        assert_at(assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingDuration,
        )
    );

    input = assert_at_mut(&mut request.inputs, 0)?;
    input.evidence.duration_gb_seconds = Some(-2);
    bind_arch_observation(input);
    let invalid = assess_lambda(&arch_view, &request);
    require_eq!(
        assert_at(invalid.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity,
        )
    );

    let alias_finding = alias_finding(36, 76)?;
    let alias_view = view_for(&alias_finding, &resource)?;
    let mut alias_request = alias_request(&alias_finding, &resource);
    set_alias_evidence(
        assert_at_mut(&mut alias_request.inputs, 0)?,
        alias_evidence_with("test-cleanup", None, Some(true), Some(false), Some(false)),
    );
    let missing = assess_lambda(&alias_view, &alias_request);
    require_eq!(
        assert_at(missing.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasEvidence,
        )
    );
    set_alias_evidence(
        assert_at_mut(&mut alias_request.inputs, 0)?,
        alias_evidence_with(
            "test-cleanup",
            Some(-1),
            Some(true),
            Some(false),
            Some(false),
        ),
    );
    let invalid = assess_lambda(&alias_view, &alias_request);
    require_eq!(
        assert_at(invalid.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity,
        )
    );
    Ok(())
}

#[test]
fn consumer_regional_lambda_prices_publish_priced_and_missing_results() -> Result<(), Box<dyn Error>>
{
    let resource = resource_key()?;
    let priced_finding = finding(11, 51)?;
    let priced_view = view_for(&priced_finding, &resource)?;
    let mut priced_request = request(&priced_finding, &resource);
    assert_at_mut(&mut priced_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let (priced_index, _priced_source) = lambda_price_index(PRICE_REGION, true)?;
    let priced_assessment =
        assess_lambda_with_price_index(&priced_view, &priced_request, &priced_index);
    let priced_result = assert_at(priced_assessment.items(), 0)?;
    assert_eq!(
        priced_result.classification,
        inventory_assessment::waste::wlambda05::Classification::Priced {
            monthly_savings: 400,
        }
    );
    let priced_recommendations = current_recommendations(&priced_view, &priced_assessment);
    require_eq!(priced_recommendations.len(), 1);
    let priced_recommendation = assert_at(&priced_recommendations, 0)?;
    require_eq!(
        priced_recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 400,
        }
    );
    require_eq!(
        priced_recommendation.priced_monthly_savings_micros(),
        Some(400)
    );

    let missing_finding = finding(12, 52)?;
    let missing_view = view_for(&missing_finding, &resource)?;
    let mut missing_request = request(&missing_finding, &resource);
    assert_at_mut(&mut missing_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let (missing_index, _missing_source) = lambda_price_index(PRICE_REGION, false)?;
    let missing_assessment =
        assess_lambda_with_price_index(&missing_view, &missing_request, &missing_index);
    require_eq!(
        assert_at(missing_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingRate,
        )
    );
    let missing_recommendations = current_recommendations(&missing_view, &missing_assessment);
    require_eq!(missing_recommendations.len(), 1);
    let missing_recommendation = assert_at(&missing_recommendations, 0)?;
    require_eq!(
        missing_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &missing_view,
            &missing_assessment,
            missing_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_real_regional_lambda_rates_are_priced() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(15, 55)?;
    let view = view_for(&finding, &resource)?;
    let mut lambda_request = request(&finding, &resource);
    assert_at_mut(&mut lambda_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let (index, _source) =
        lambda_price_index_with_amounts(PRICE_REGION, true, "0.0000166667", "0.0000133334")?;
    let assessment = assess_lambda_with_price_index(&view, &lambda_request, &index);
    require_eq!(
        assert_at(assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::Priced {
            monthly_savings: 666,
        }
    );
    Ok(())
}

#[test]
fn consumer_arch_quantities_must_match_bound_observation() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let arch_finding = finding(13, 53)?;
    let arch_view = view_for(&arch_finding, &resource)?;
    let (priced_index, _priced_source) = lambda_price_index(PRICE_REGION, true)?;
    let mutations: [fn(&mut FunctionEvidence); 3] = [
        |evidence| evidence.duration_gb_seconds = Some(400),
        |evidence| evidence.requests = Some(20_000),
        |evidence| evidence.arch_share_scaled = Some(5_000),
    ];
    for mutate in mutations {
        let mut replaced = request(&arch_finding, &resource);
        mutate(&mut assert_at_mut(&mut replaced.inputs, 0)?.evidence);
        let assessment = assess_lambda_with_price_index(&arch_view, &replaced, &priced_index);
        require_eq!(
            assert_at(assessment.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                NotAssessedReason::InvalidBinding,
            )
        );
        let projected = current_recommendations(&arch_view, &assessment);
        require_eq!(projected.len(), 1);
        let recommendation = assert_at(&projected, 0)?;
        require_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidBinding,
            }
        );
        require!(priced_amount_text(recommendation).is_none());
    }
    Ok(())
}

#[test]
fn consumer_arch_price_index_must_match_resource_region() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let arch_finding = finding(14, 54)?;
    let arch_view = view_for(&arch_finding, &resource)?;
    let arch_request = request(&arch_finding, &resource);
    let (eu_index, _eu_source) = lambda_price_index("eu-west-1", true)?;
    let assessment = assess_lambda_with_price_index(&arch_view, &arch_request, &eu_index);
    require_eq!(
        assert_at(assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    let projected = current_recommendations(&arch_view, &assessment);
    require_eq!(projected.len(), 1);
    let recommendation = assert_at(&projected, 0)?;
    require_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding,
        }
    );
    require!(priced_amount_text(recommendation).is_none());
    require!(
        savings_input(
            &arch_view,
            &assessment,
            recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn duplicate_classify_batch_collapses_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let arch_finding = finding(20, 60)?;
    let alias_finding = alias_finding(21, 61)?;
    let arch_request = request(&arch_finding, &resource);
    let alias_request = alias_request(&alias_finding, &resource);
    let mut inputs = arch_request.inputs.clone();
    inputs.push(assert_at(&alias_request.inputs, 0)?.clone());
    let mut distinct_arch_duplicate = assert_at(&arch_request.inputs, 0)?.clone();
    distinct_arch_duplicate.evidence.duration_gb_seconds = Some(201);
    bind_arch_observation(&mut distinct_arch_duplicate);
    inputs.push(distinct_arch_duplicate);
    let duplicates = inputs.clone();
    inputs.extend(duplicates);

    let view = view_for_findings(&[&arch_finding, &alias_finding], &resource)?;
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs,
            policy: arch_request.policy,
            rates: LambdaRates::unpriced(),
        },
    );
    assert_eq!(assessment.items().len(), 2);
    let arch_result = assert_at(assessment.items(), 0)?;
    let alias_result = assert_at(assessment.items(), 1)?;
    assert_eq!(arch_result.evidence.duration_gb_seconds, None);
    assert_eq!(arch_result.binding.resource, resource);
    assert_eq!(
        arch_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence,
        )
    );
    assert_eq!(alias_result.check, CheckId::ExpiredTestAlias);
    assert_eq!(alias_result.binding.resource, resource);
    assert_eq!(
        alias_result.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );

    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 2);
    let arch_recommendation = assert_at(&projected, 0)?;
    assert_eq!(arch_recommendation.check_id().as_bytes(), RULE);
    let alias_recommendation = assert_at(&projected, 1)?;
    assert_eq!(alias_recommendation.check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(
        alias_recommendation.subject_id().as_bytes(),
        alias_finding.subject_key()
    );
    assert_eq!(alias_recommendation.finding.resource(), &resource);
    assert_eq!(alias_recommendation.outcome, SavingsOutcome::BelowThreshold);
    assert_eq!(
        arch_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::ConflictingEvidence,
        }
    );
    Ok(())
}

#[test]
fn expired_test_alias_requires_closed_reference_scope_and_ninety_day_zero_invocations()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(39, 79)?;
    let view = view_for(&finding, &resource)?;
    let mut request = alias_request(&finding, &resource);
    let valid = alias_evidence_with(
        "test-cleanup",
        Some(0),
        Some(true),
        Some(false),
        Some(false),
    );
    set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, valid.clone());
    let valid_assessment = assess_lambda(&view, &request);
    assert_eq!(
        assert_at(valid_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );

    for invalid in [
        alias_evidence_with(
            "test-cleanup",
            Some(1),
            Some(true),
            Some(false),
            Some(false),
        ),
        alias_evidence_with("test-cleanup", Some(0), None, Some(false), Some(false)),
        alias_evidence_with(
            "test-cleanup",
            Some(0),
            Some(false),
            Some(false),
            Some(false),
        ),
        alias_evidence_with("test-cleanup", Some(0), Some(true), Some(true), Some(false)),
        alias_evidence_with("test-cleanup", Some(0), Some(true), Some(false), Some(true)),
    ] {
        set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, invalid);
        let assessment = assess_lambda(&view, &request);
        assert_ne!(
            assert_at(assessment.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::BelowThreshold {
                monthly_cost: 0
            }
        );
        assert!(current_recommendations(&view, &assessment).is_empty());
    }

    set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, valid);
    let recovered = assess_lambda(&view, &request);
    assert_eq!(
        assert_at(recovered.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    Ok(())
}

#[test]
fn mismatched_active_alias_duplicate_recovers_to_observed_expired_alias()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(38, 78)?;
    let view = view_for(&finding, &resource)?;
    let mut valid = assert_at(&alias_request(&finding, &resource).inputs, 0)?.clone();
    set_alias_evidence(&mut valid, alias_evidence("test-cleanup", Some(45)));

    let mut active = valid.clone();
    set_unbound_alias_evidence(&mut active, alias_evidence("live", Some(45)));

    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs: vec![active.clone(), valid.clone()],
            policy: LambdaPolicy::default_policy(),
            rates: LambdaRates::unpriced(),
        },
    );
    assert_eq!(assessment.items().len(), 1);
    let result = assert_at(assessment.items(), 0)?;
    assert_eq!(result.check, CheckId::ExpiredTestAlias);
    assert_eq!(result.binding.resource, resource);
    assert_eq!(
        result.evidence.alias_name,
        Some(alias_bytes("test-cleanup"))
    );
    assert_eq!(result.evidence.alias_invocations_90d, Some(0));
    assert_eq!(
        result.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(
        assert_at(&recommendations, 0)?.finding.resource(),
        &resource
    );
    assert_eq!(
        assert_at(&recommendations, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );
    Ok(())
}

#[test]
fn valid_duplicate_recovers_after_invalid_observation_binding() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(25, 65)?;
    let view = view_for(&finding, &resource)?;
    let valid = assert_at(&request(&finding, &resource).inputs, 0)?.clone();
    let mut invalid = valid.clone();
    invalid.binding.evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([99; 32]);

    let results = classify_batch(
        &view,
        &[invalid.clone(), valid.clone()],
        LambdaPolicy::default_policy(),
        LambdaRates::unpriced(),
    );
    assert_eq!(results.len(), 1);
    let result = assert_at(&results, 0)?;
    assert_eq!(
        result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingRate,
        )
    );
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs: vec![invalid, valid],
            policy: LambdaPolicy::default_policy(),
            rates: LambdaRates::unpriced(),
        },
    );
    assert_eq!(assessment.items().len(), 1);
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    let recommendation = assert_at(&projected, 0)?;
    assert_eq!(recommendation.check_id().as_bytes(), RULE);
    assert_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_rejects_invalid_observation_then_recovers() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let evidence = finding(26, 66)?;
    let view = view_for(&evidence, &resource)?;
    let valid_request = request(&evidence, &resource);
    let successful = assess_lambda(&view, &valid_request);
    let initial = current_recommendations(&view, &successful);
    assert_eq!(initial.len(), 1);
    let initial_recommendation = assert_at(&initial, 0)?;
    assert_eq!(
        initial_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );

    let mut invalid_request = valid_request.clone();
    assert_at_mut(&mut invalid_request.inputs, 0)?
        .binding
        .evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([98; 32]);
    let rejected = assess_lambda(&view, &invalid_request);
    let rejected_result = assert_at(rejected.items(), 0)?;
    assert_eq!(
        rejected_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    require!(current_recommendations(&view, &rejected).is_empty());

    let recovered = assess_lambda(&view, &valid_request);
    let recommendation = current_recommendations(&view, &recovered);
    assert_eq!(recommendation.len(), 1);
    let recovered_recommendation = assert_at(&recommendation, 0)?;
    assert_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &view,
            &recovered,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_alias_evidence_requires_contract_and_recovers_after_near_miss()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(32, 72)?;
    let view = view_for(&finding, &resource)?;
    let mut request = alias_request(&finding, &resource);
    let valid = alias_evidence_with(
        "test-cleanup",
        Some(0),
        Some(true),
        Some(false),
        Some(false),
    );
    set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, valid.clone());
    let eligible = assess_lambda(&view, &request);
    require_eq!(
        assert_at(eligible.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    require_eq!(current_recommendations(&view, &eligible).len(), 1);

    let near_misses = [
        alias_evidence_with("production", Some(0), Some(true), Some(false), Some(false)),
        alias_evidence_with(
            "test-cleanup",
            Some(1),
            Some(true),
            Some(false),
            Some(false),
        ),
        alias_evidence_with("test-cleanup", Some(0), Some(true), Some(true), Some(false)),
        alias_evidence_with("test-cleanup", Some(0), Some(true), Some(false), Some(true)),
    ];
    for evidence in near_misses {
        set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, evidence);
        let assessment = assess_lambda(&view, &request);
        require_eq!(
            assert_at(assessment.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotEligible
        );
        require!(current_recommendations(&view, &assessment).is_empty());
    }

    set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, valid);
    let recovered = assess_lambda(&view, &request);
    require_eq!(
        assert_at(recovered.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    require_eq!(current_recommendations(&view, &recovered).len(), 1);
    Ok(())
}

proptest! {
        #![proptest_config(ProptestConfig {
            cases: 24,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_05_4762),
            ..ProptestConfig::default()
        })]

        #[test]
    fn generated_public_lambda_ids_preserve_unpriced_and_hygiene_outcomes(
            (
                reference,
                duration,
                requests,
                share,
                alias_invocations,
            ) in (
                1_u8..=250,
                1_i128..=1_000,
                0_i128..=100_000,
                0_i128..=10_000,
                0_i128..=1,
            ),
        ) {
            let resource = resource_key().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let arch_period = 100_u64
                .checked_add(u64::from(reference))
                .ok_or_else(|| TestCaseError::fail("architecture period overflow"))?;
            let alias_period = 200_u64
                .checked_add(u64::from(reference))
                .ok_or_else(|| TestCaseError::fail("alias period overflow"))?;
            let arch_finding = finding(reference, arch_period)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let alias_finding = alias_finding(reference, alias_period)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let view = view_for_findings(&[&arch_finding, &alias_finding], &resource)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let policy = LambdaPolicy::default_policy();

            let mut arch_request = request(&arch_finding, &resource);
            arch_request.policy = policy;
            let Some(arch_input) = arch_request.inputs.first_mut() else {
                return Err(TestCaseError::fail("architecture request input is missing"));
            };
            arch_input.evidence.duration_gb_seconds = Some(duration);
            arch_input.evidence.requests = Some(requests);
            arch_input.evidence.arch_share_scaled = Some(share);
            bind_arch_observation(arch_input);
            let arch_assessment = assess_lambda(&view, &arch_request);
            prop_assert_eq!(arch_assessment.items().len(), 1);
            let Some(arch_result) = arch_assessment.items().first() else {
                return Err(TestCaseError::fail("architecture assessment result is missing"));
            };
            prop_assert_eq!(
                arch_result.check,
                CheckId::ArchPriceDelta,
            );
            prop_assert_eq!(
                arch_result.evidence.duration_gb_seconds,
                Some(duration),
            );
            prop_assert_eq!(
                arch_result.evidence.requests,
                Some(requests),
            );
            prop_assert_eq!(
                arch_result.evidence.arch_share_scaled,
                Some(share),
            );
            prop_assert_eq!(
                arch_result.classification,
                inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                    NotAssessedReason::MissingRate,
                ),
            );
            let arch_recommendations = current_recommendations(&view, &arch_assessment);
            prop_assert_eq!(arch_recommendations.len(), 1);
            let Some(arch_recommendation) = arch_recommendations.first() else {
                return Err(TestCaseError::fail("architecture recommendation is missing"));
            };
            prop_assert_eq!(arch_recommendation.check_id().as_bytes(), RULE);
            prop_assert_eq!(arch_recommendation.rule_id(), RULE);
            prop_assert_eq!(
                arch_recommendation.evidence_period(),
                arch_finding.period(),
            );
            prop_assert_eq!(
                arch_recommendation.evidence_reference(),
                arch_finding.selected_provenance().evidence_reference(),
            );
            prop_assert_eq!(
                arch_recommendation.outcome,
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::MissingRate,
                },
            );
            prop_assert_eq!(priced_amount_text(arch_recommendation), None);
            prop_require!(
                savings_input(
                    &view,
                    &arch_assessment,
                    arch_recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| TestCaseError::fail(error.to_string()))?
                .is_none()
            );

            let mut alias_request = alias_request_with_policy(&alias_finding, &resource, policy);
            let Some(alias_input) = alias_request.inputs.first_mut() else {
                return Err(TestCaseError::fail("alias request input is missing"));
            };
            if alias_invocations == 0 {
                set_alias_evidence(
                    alias_input,
                    alias_evidence_with("test-cleanup", Some(0), Some(true), Some(false), Some(false)),
                );
            } else {
                set_alias_evidence(
                    alias_input,
                    alias_evidence_with("test-cleanup", Some(1), Some(false), Some(false), Some(false)),
                );
            }
            let alias_assessment = assess_lambda(&view, &alias_request);
            prop_assert_eq!(alias_assessment.items().len(), 1);
            let Some(alias_result) = alias_assessment.items().first() else {
                return Err(TestCaseError::fail("alias assessment result is missing"));
            };
            prop_assert_eq!(
                alias_result.check,
                CheckId::ExpiredTestAlias,
            );
            prop_assert_eq!(
                alias_result.evidence.alias_invocations_90d,
                Some(alias_invocations),
            );
            let expected_alias_classification = if alias_invocations == 0 {
                inventory_assessment::waste::wlambda05::Classification::BelowThreshold {
                    monthly_cost: 0,
                }
            } else {
                inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                    NotAssessedReason::MissingAliasEvidence,
                )
            };
            prop_assert_eq!(alias_result.classification, expected_alias_classification);
            let alias_recommendations = current_recommendations(&view, &alias_assessment);
            let expected_recommendation_count = if matches!(
                expected_alias_classification,
                inventory_assessment::waste::wlambda05::Classification::NotEligible
                    | inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                        NotAssessedReason::MissingAliasEvidence
                            | NotAssessedReason::InvalidQuantity
                    )
            ) {
                0
            } else {
                1
            };
            prop_assert_eq!(alias_recommendations.len(), expected_recommendation_count);
            if expected_recommendation_count == 0 {
                prop_assert!(alias_recommendations.is_empty());
            } else {
                let Some(alias_recommendation) = alias_recommendations.first() else {
                    return Err(TestCaseError::fail("alias recommendation is missing"));
                };
                prop_assert_eq!(alias_recommendation.check_id().as_bytes(), ALIAS_RULE);
                prop_assert_eq!(alias_recommendation.subject_id(), "lambda-function-123");
                prop_assert_eq!(alias_recommendation.rule_id(), ALIAS_RULE);
                prop_assert_eq!(alias_recommendation.evidence_period(), alias_finding.period());
                prop_assert_eq!(
                    alias_recommendation.evidence_reference(),
                    alias_finding.selected_provenance().evidence_reference(),
                );
                prop_assert_eq!(alias_recommendation.outcome, SavingsOutcome::BelowThreshold);
                prop_assert_eq!(priced_amount_text(alias_recommendation), None);
                prop_require!(
                    savings_input(
                        &view,
                        &alias_assessment,
                        alias_recommendation,
                        None,
                        "USD",
                        BillingPeriod::Monthly,
                    )
                    .map_err(|error| TestCaseError::fail(error.to_string()))?
                    .is_none()
                );
            }
        }
}

#[test]
fn consumer_alias_missing_and_invalid_evidence_are_not_published_as_guidance()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(47, 87)?;
    let view = view_for(&finding, &resource)?;
    let mut request = alias_request(&finding, &resource);
    let cases = [
        alias_evidence_with("test-cleanup", None, Some(true), Some(false), Some(false)),
        alias_evidence_with(
            "test-cleanup",
            Some(-1),
            Some(true),
            Some(false),
            Some(false),
        ),
    ];
    for evidence in cases {
        set_alias_evidence(assert_at_mut(&mut request.inputs, 0)?, evidence);
        let assessment = assess_lambda(&view, &request);
        assert!(current_recommendations(&view, &assessment).is_empty());
    }
    Ok(())
}

#[test]
fn consumer_alias_binding_is_verified_before_guidance() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let initial = alias_finding(30, 70)?;
    let initial_view = view_for(&initial, &resource)?;
    let initial_assessment = assess_lambda(&initial_view, &alias_request(&initial, &resource));
    assert_eq!(
        assert_at(initial_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let initial_recommendations = current_recommendations(&initial_view, &initial_assessment);
    assert_eq!(initial_recommendations.len(), 1);
    assert_eq!(
        assert_at(&initial_recommendations, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );

    let mut mismatched_request =
        alias_request_with_policy(&initial, &resource, LambdaPolicy::default_policy());
    set_unbound_alias_evidence(
        assert_at_mut(&mut mismatched_request.inputs, 0)?,
        alias_evidence_with(
            "test-cleanup",
            Some(46),
            Some(true),
            Some(false),
            Some(false),
        ),
    );
    let mismatched_assessment = assess_lambda(&initial_view, &mismatched_request);
    assert_eq!(
        assert_at(mismatched_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    let mismatched_recommendations = current_recommendations(&initial_view, &mismatched_assessment);
    assert_eq!(mismatched_recommendations.len(), 1);
    assert_eq!(
        assert_at(&mismatched_recommendations, 0)?.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding
        }
    );

    let mut active_request =
        alias_request_with_policy(&initial, &resource, LambdaPolicy::default_policy());
    set_unbound_alias_evidence(
        assert_at_mut(&mut active_request.inputs, 0)?,
        alias_evidence_with("live", Some(0), Some(true), Some(false), Some(false)),
    );
    let active_assessment = assess_lambda(&initial_view, &active_request);
    assert_eq!(
        assert_at(active_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    assert_eq!(
        assert_at(
            &current_recommendations(&initial_view, &active_assessment),
            0
        )?
        .outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding,
        }
    );

    let replaced = alias_finding(31, 71)?;
    let replaced_view = view_for(&replaced, &resource)?;
    require!(recommendations(&replaced_view, &initial_assessment).is_empty());
    require!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let mut recovered_request =
        alias_request_with_policy(&replaced, &resource, LambdaPolicy::default_policy());
    set_alias_evidence(
        assert_at_mut(&mut recovered_request.inputs, 0)?,
        alias_evidence("test-cleanup", None),
    );
    let recovered_assessment = assess_lambda(&replaced_view, &recovered_request);
    assert_eq!(
        assert_at(recovered_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let recovered_recommendations = current_recommendations(&replaced_view, &recovered_assessment);
    assert_eq!(recovered_recommendations.len(), 1);
    assert_eq!(
        assert_at(&recovered_recommendations, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );
    Ok(())
}

#[test]
fn consumer_unknown_dependency_scope_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let valid = finding(40, 80)?;
    let valid_view = view_for(&valid, &resource)?;
    let assessment = assess_lambda(&valid_view, &request(&valid, &resource));
    let valid_projected = current_recommendations(&valid_view, &assessment);
    assert_eq!(valid_projected.len(), 1);
    let valid_recommendation = assert_at(&valid_projected, 0)?;
    assert_eq!(
        valid_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );

    let unknown = finding_with_context(
        RULE,
        SOURCE,
        40,
        80,
        EvidenceContext::unknown_scope(Eligibility::Eligible),
    )?;
    let unknown_view = view_for(&unknown, &resource)?;
    require!(current_recommendations(&unknown_view, &assessment).is_empty());

    let recovered = current_recommendations(&valid_view, &assessment);
    assert_eq!(recovered.len(), 1);
    let recovered_recommendation = assert_at(&recovered, 0)?;
    require!(
        savings_input(
            &valid_view,
            &assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_scope_conflicts_reject_in_both_orders_for_both_ids() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    for check in [CheckId::ArchPriceDelta, CheckId::ExpiredTestAlias] {
        let (rule, source, evidence) = match check {
            CheckId::ArchPriceDelta => (RULE, SOURCE, arch_evidence()),
            CheckId::ExpiredTestAlias => (
                ALIAS_RULE,
                ALIAS_SOURCE,
                alias_evidence("test-cleanup", Some(45)),
            ),
        };
        for known_first in [true, false] {
            let (known_period, unknown_period) = if known_first { (80, 81) } else { (81, 80) };
            let known = finding_with_context(
                rule,
                source,
                50,
                known_period,
                EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            )?;
            let unknown = finding_with_context(
                rule,
                source,
                51,
                unknown_period,
                EvidenceContext::unknown_scope(Eligibility::Eligible),
            )?;
            let findings: [&Finding; 2] = if known_first {
                [&known, &unknown]
            } else {
                [&unknown, &known]
            };
            let view = view_for_findings(&findings, &resource)?;
            let assessment = assess_lambda(
                &view,
                &request_for(&known, &resource, check, evidence.clone()),
            );
            let projected = current_recommendations(&view, &assessment);

            for recommendation in &projected {
                let amount = priced_amount_text(recommendation);
                require!(
                    savings_input(
                        &view,
                        &assessment,
                        recommendation,
                        amount.as_deref(),
                        "USD",
                        BillingPeriod::Monthly,
                    )?
                    .is_none()
                );
            }
            require!(
                projected.is_empty(),
                "scope conflict published for {check:?} with known_first={known_first}"
            );
        }
    }
    Ok(())
}

const FULL_RATES: LambdaRates = LambdaRates::resolved(1_000_000, 900_000);

fn conflicting_evidence() -> inventory_assessment::waste::wlambda05::Classification {
    inventory_assessment::waste::wlambda05::Classification::NotAssessed(
        NotAssessedReason::ConflictingEvidence,
    )
}

fn permutations(rows: &[LambdaInput]) -> Vec<Vec<LambdaInput>> {
    let Some((first, rest)) = rows.split_first() else {
        return vec![Vec::new()];
    };
    let mut orders = Vec::new();
    for order in permutations(rest) {
        for position in 0..=order.len() {
            let mut extended = order.clone();
            extended.insert(position, first.clone());
            orders.push(extended);
        }
    }
    orders
}

#[test]
fn disagreeing_rows_fail_closed_identically_in_every_order() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(60, 90)?;
    let view = view_for(&finding, &resource)?;
    let first = assert_at(&request(&finding, &resource).inputs, 0)?.clone();
    let with_duration = |duration| {
        let mut row = first.clone();
        row.evidence.duration_gb_seconds = duration;
        bind_arch_observation(&mut row);
        row
    };
    let larger = with_duration(Some(400));
    let unknown = with_duration(None);
    let mut ineligible = first.clone();
    ineligible.evidence.architecture_compatible = Some(false);
    bind_arch_observation(&mut ineligible);
    let mut arm = first.clone();
    arm.evidence.architecture = Architecture::Arm64;
    bind_arch_observation(&mut arm);
    let not_eligible = inventory_assessment::waste::wlambda05::Classification::NotEligible;

    for (rows, expected) in [
        (vec![first.clone(), larger.clone()], conflicting_evidence()),
        (
            vec![first.clone(), first.clone(), larger.clone()],
            conflicting_evidence(),
        ),
        (
            vec![first.clone(), larger.clone(), unknown.clone()],
            conflicting_evidence(),
        ),
        (
            vec![first.clone(), larger.clone(), unknown, larger.clone()],
            conflicting_evidence(),
        ),
        (vec![first.clone(), arm], not_eligible),
        (vec![first.clone(), larger, ineligible], not_eligible),
    ] {
        let mut outcomes = Vec::new();
        for inputs in permutations(&rows) {
            let assessment = assess_lambda(
                &view,
                &LambdaRequest {
                    inputs,
                    policy: LambdaPolicy::default_policy(),
                    rates: FULL_RATES,
                },
            );
            require_eq!(assessment.items().len(), 1);
            require_eq!(assert_at(assessment.items(), 0)?.classification, expected);
            require!(
                current_recommendations(&view, &assessment)
                    .iter()
                    .all(|row| row.priced_monthly_savings_micros().is_none())
            );
            outcomes.push(assessment);
        }
        require!(
            outcomes
                .iter()
                .all(|outcome| Some(outcome) == outcomes.first())
        );
    }
    Ok(())
}

#[test]
fn exact_duplicates_and_unbound_rows_keep_the_bound_result_in_every_order()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(61, 91)?;
    let view = view_for(&finding, &resource)?;
    let bound = assert_at(&request(&finding, &resource).inputs, 0)?.clone();
    let mut stale = bound.clone();
    stale.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    stale.evidence.duration_gb_seconds = Some(400);
    bind_arch_observation(&mut stale);
    let expected = classify_batch(
        &view,
        std::slice::from_ref(&bound),
        LambdaPolicy::default_policy(),
        FULL_RATES,
    );
    for inputs in permutations(&[bound.clone(), bound, stale]) {
        require_eq!(
            classify_batch(&view, &inputs, LambdaPolicy::default_policy(), FULL_RATES),
            expected
        );
    }
    Ok(())
}

#[test]
fn conflicting_alias_rows_give_no_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(62, 92)?;
    let view = view_for(&finding, &resource)?;
    let first = assert_at(&alias_request(&finding, &resource).inputs, 0)?.clone();
    let mut renamed = first.clone();
    set_alias_evidence(&mut renamed, alias_evidence("test-other", None));
    for inputs in permutations(&[first, renamed]) {
        let assessment = assess_lambda(
            &view,
            &LambdaRequest {
                inputs,
                policy: LambdaPolicy::default_policy(),
                rates: LambdaRates::unpriced(),
            },
        );
        require_eq!(
            assert_at(assessment.items(), 0)?.classification,
            conflicting_evidence()
        );
        require!(current_recommendations(&view, &assessment).is_empty());
    }
    Ok(())
}

#[test]
fn architecture_must_match_the_bound_observation() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(63, 93)?;
    let view = view_for(&finding, &resource)?;
    for observed in [None, Some(Architecture::Arm64)] {
        let mut row = assert_at(&request(&finding, &resource).inputs, 0)?.clone();
        row.binding.observed_architecture = observed;
        let results = classify_batch(&view, &[row], LambdaPolicy::default_policy(), FULL_RATES);
        require_eq!(
            assert_at(&results, 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                NotAssessedReason::InvalidBinding,
            )
        );
    }
    Ok(())
}

#[test]
fn tiered_duration_offers_resolve_to_their_first_tier() -> Result<(), Box<dyn Error>> {
    let expected = LambdaRates::resolved(166_667, 133_334);
    for (region, x86_usage, arm_usage) in [
        ("us-east-1", "Lambda-GB-Second", "Lambda-GB-Second-ARM"),
        (
            "us-west-2",
            "USW2-Lambda-GB-Second",
            "USW2-Lambda-GB-Second-ARM",
        ),
    ] {
        let offers = tiered_duration_offers(region, x86_usage, arm_usage);
        let (index, _source) = lambda_offer_index(region, &offers)?;
        require_eq!(LambdaRates::from_price_index(&index), Ok(expected));
    }
    Ok(())
}

#[test]
fn other_gb_second_offers_do_not_collide_with_standard_duration() -> Result<(), Box<dyn Error>> {
    let flat = |amount| [("0", "Inf", amount)];
    let edge = flat("0.0000500100");
    let provisioned = flat("0.0000097222");
    let provisioned_arm = flat("0.0000077778");
    let concurrency = flat("0.0000041667");
    let concurrency_arm = flat("0.0000033334");
    let free = [("0", "400000", "0.0000000000")];
    let mut offers =
        tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    for (sku, group, usage_type, region, tiers) in [
        (
            "EDGE",
            "AWS-Lambda-Edge-Duration",
            "Lambda-Edge-GB-Second",
            PRICE_REGION,
            &edge,
        ),
        (
            "PROVISIONED",
            "AWS-Lambda-Duration-Provisioned",
            "Lambda-Provisioned-GB-Second",
            PRICE_REGION,
            &provisioned,
        ),
        (
            "PROVISIONED-ARM",
            "AWS-Lambda-Duration-Provisioned-ARM",
            "Lambda-Provisioned-GB-Second-ARM",
            PRICE_REGION,
            &provisioned_arm,
        ),
        (
            "CONCURRENCY",
            "AWS-Lambda-Provisioned-Concurrency",
            "Lambda-Provisioned-Concurrency",
            PRICE_REGION,
            &concurrency,
        ),
        (
            "CONCURRENCY-ARM",
            "AWS-Lambda-Provisioned-Concurrency-ARM",
            "Lambda-Provisioned-Concurrency-ARM",
            PRICE_REGION,
            &concurrency_arm,
        ),
        (
            "FREE",
            "AWS-Lambda-Duration",
            "Global-Lambda-GB-Second",
            "",
            &free,
        ),
    ] {
        offers.push(LambdaOffer {
            sku,
            group,
            usage_type,
            region,
            tiers,
        });
    }
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    require_eq!(
        LambdaRates::from_price_index(&index),
        Ok(LambdaRates::resolved(166_667, 133_334))
    );
    Ok(())
}

#[test]
fn usage_spans_price_the_duration_tiers_they_reach() -> Result<(), Box<dyn Error>> {
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    let usage = |x86: u64, arm: u64| AccountDurationUsage {
        x86_gb_seconds: Some(x86),
        arm_gb_seconds: Some(arm),
    };
    let quote =
        |usage| LambdaRates::from_price_index_for_usage(&index, usage, Some(200), Some(10_000));
    require_eq!(
        quote(usage(2_000_000_000, 8_000_000_000)),
        Ok(LambdaRates::resolved(166_667, 120_001))
    );
    require_eq!(
        quote(usage(7_000_000_000, 20_000_000_000)),
        Ok(LambdaRates::resolved(150_000, 106_667))
    );
    require_eq!(
        quote(usage(16_000_000_000, 1_000_000_000)),
        Ok(LambdaRates::resolved(133_334, 133_334))
    );
    Ok(())
}

#[test]
fn usage_boundaries_and_zero_move_use_half_open_tiers() -> Result<(), Box<dyn Error>> {
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    let usage = |x86: u64, arm: u64| AccountDurationUsage {
        x86_gb_seconds: Some(x86),
        arm_gb_seconds: Some(arm),
    };
    let quote = |usage, duration, share| {
        LambdaRates::from_price_index_for_usage(&index, usage, duration, share)
    };
    require_eq!(
        quote(usage(6_000_000_000, 7_500_000_000), Some(200), Some(10_000)),
        Ok(LambdaRates::resolved(166_667, 120_001))
    );
    require_eq!(
        quote(
            usage(15_000_000_000, 18_750_000_000),
            Some(200),
            Some(10_000)
        ),
        Ok(LambdaRates::resolved(150_000, 106_667))
    );
    require_eq!(
        quote(usage(6_000_000_000, 7_500_000_000), Some(0), Some(10_000)),
        Ok(LambdaRates::resolved(150_000, 120_001))
    );
    require_eq!(
        quote(usage(1_000_000_000, 0), Some(200), Some(5_000)),
        Ok(LambdaRates::resolved(166_667, 133_334))
    );
    Ok(())
}

#[test]
fn a_span_across_a_boundary_quotes_lowest_x86_and_highest_arm_rates() -> Result<(), Box<dyn Error>>
{
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    let usage = AccountDurationUsage {
        x86_gb_seconds: Some(6_000_000_100),
        arm_gb_seconds: Some(7_499_999_900),
    };
    require_eq!(
        LambdaRates::from_price_index_for_usage(&index, usage, Some(200), Some(10_000)),
        Ok(LambdaRates::resolved(150_000, 133_334))
    );
    Ok(())
}

#[test]
fn unknown_usage_keeps_first_tier_rates() -> Result<(), Box<dyn Error>> {
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    require_eq!(
        LambdaRates::from_price_index_for_usage(
            &index,
            AccountDurationUsage::default(),
            Some(200),
            Some(10_000)
        ),
        Ok(LambdaRates::resolved(166_667, 133_334))
    );
    let x86_only = AccountDurationUsage {
        x86_gb_seconds: Some(7_000_000_000),
        arm_gb_seconds: None,
    };
    require_eq!(
        LambdaRates::from_price_index_for_usage(&index, x86_only, Some(200), Some(10_000)),
        Ok(LambdaRates::resolved(150_000, 133_334))
    );
    Ok(())
}

#[test]
fn contradictory_usage_and_broken_tier_spans_fail_closed() -> Result<(), Box<dyn Error>> {
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    let contradictory = AccountDurationUsage {
        x86_gb_seconds: Some(100),
        arm_gb_seconds: Some(0),
    };
    require_eq!(
        LambdaRates::from_price_index_for_usage(&index, contradictory, Some(200), Some(10_000)),
        Err(LambdaPriceError::InvalidRate)
    );

    let index_of = |x86: &[(&str, &str, &str)], arm: &[(&str, &str, &str)]| {
        let offers = [
            LambdaOffer {
                sku: "LAMBDA-X86-SKU",
                group: "AWS-Lambda-Duration",
                usage_type: "Lambda-GB-Second",
                region: PRICE_REGION,
                tiers: x86,
            },
            LambdaOffer {
                sku: "LAMBDA-ARM-SKU",
                group: "AWS-Lambda-Duration-ARM",
                usage_type: "Lambda-GB-Second-ARM",
                region: PRICE_REGION,
                tiers: arm,
            },
        ];
        lambda_offer_index(PRICE_REGION, &offers)
    };
    let arm_tiers = [
        ("0", "7500000000", "0.0000133334"),
        ("7500000000", "Inf", "0.0000120001"),
    ];
    let gap = [
        ("0", "1000000000", "0.0000166667"),
        ("2000000000", "Inf", "0.0000150000"),
    ];
    let (gap_index, _source) = index_of(&gap, &arm_tiers)?;
    let usage = |x86: u64, arm: u64| AccountDurationUsage {
        x86_gb_seconds: Some(x86),
        arm_gb_seconds: Some(arm),
    };
    require_eq!(
        LambdaRates::from_price_index_for_usage(
            &gap_index,
            usage(1_500_000_000, 1_000_000_000),
            Some(200),
            Some(10_000)
        ),
        Err(LambdaPriceError::MissingRate)
    );

    let missing_top = [("0", "6000000000", "0.0000166667")];
    let (missing_top_index, _source) = index_of(&missing_top, &arm_tiers)?;
    require_eq!(
        LambdaRates::from_price_index_for_usage(
            &missing_top_index,
            usage(7_000_000_000, 1_000_000_000),
            Some(200),
            Some(10_000)
        ),
        Err(LambdaPriceError::MissingRate)
    );
    Ok(())
}

#[test]
fn consumer_usage_selects_the_duration_tiers_crossed_by_the_move() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(16, 56)?;
    let view = view_for(&finding, &resource)?;
    let mut lambda_request = request(&finding, &resource);
    assert_at_mut(&mut lambda_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let offers = tiered_duration_offers(PRICE_REGION, "Lambda-GB-Second", "Lambda-GB-Second-ARM");
    let (index, _source) = lambda_offer_index(PRICE_REGION, &offers)?;
    let usage = AccountDurationUsage {
        x86_gb_seconds: Some(7_000_000_000),
        arm_gb_seconds: Some(20_000_000_000),
    };
    let assessment =
        assess_lambda_with_price_index_and_usage(&view, &lambda_request, &index, usage);
    require_eq!(
        assert_at(assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::Priced {
            monthly_savings: 866,
        }
    );
    Ok(())
}

#[test]
fn priced_savings_require_usd_monthly_metadata() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let priced_finding = finding(11, 51)?;
    let priced_view = view_for(&priced_finding, &resource)?;
    let mut priced_request = request(&priced_finding, &resource);
    assert_at_mut(&mut priced_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let (priced_index, _priced_source) = lambda_price_index(PRICE_REGION, true)?;
    let priced_assessment =
        assess_lambda_with_price_index(&priced_view, &priced_request, &priced_index);
    let priced_recommendations = current_recommendations(&priced_view, &priced_assessment);
    require_eq!(priced_recommendations.len(), 1);
    let priced_recommendation = assert_at(&priced_recommendations, 0)?;
    let amount = priced_amount_text(priced_recommendation);
    assert_eq!(amount.as_deref(), Some("0.000400"));
    require!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    require_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            amount.as_deref(),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidCurrency)
    );
    require_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            amount.as_deref(),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidAmount)
    );
    require_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            Some("999.00"),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidAmount)
    );
    let unpriced_finding = finding(12, 52)?;
    let unpriced_view = view_for(&unpriced_finding, &resource)?;
    let mut unpriced_request = request(&unpriced_finding, &resource);
    assert_at_mut(&mut unpriced_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = Some(200);
    let (unpriced_index, _unpriced_source) = lambda_price_index(PRICE_REGION, false)?;
    let unpriced_assessment =
        assess_lambda_with_price_index(&unpriced_view, &unpriced_request, &unpriced_index);
    let unpriced_recommendations = current_recommendations(&unpriced_view, &unpriced_assessment);
    require_eq!(unpriced_recommendations.len(), 1);
    let unpriced_recommendation = assert_at(&unpriced_recommendations, 0)?;
    require!(
        savings_input(
            &unpriced_view,
            &unpriced_assessment,
            unpriced_recommendation,
            None,
            "EUR",
            BillingPeriod::Annual,
        )?
        .is_none()
    );
    Ok(())
}

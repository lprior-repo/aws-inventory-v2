use super::*;
use super::consumer::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::prices::p02::{PriceIndex, ingest_offer_file};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::json;
use std::error::Error;

const SOURCE: &[u8] = b"lambda://get-function-configuration+cur";
const SUBJECT: &[u8] = b"lambda-function-123";
const RULE: &[u8] = b"lambda.architecture_price_delta";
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

fn metadata_resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse("lambda-function-123")?,
    })
}

fn metadata_finding(reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 200 },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: b"1",
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([reference; 32]),
        period,
        envelope,
    })?)
}

fn metadata_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    let section_findings = [finding];
    let source_links = [(resource, SOURCE)];
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    builder.add_section(SectionInput {
        id: "lambda-arch",
        status: SectionStatus::Complete,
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
    Ok(builder.finish())
}

fn metadata_arch_evidence() -> FunctionEvidence {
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

fn metadata_request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    LambdaRequest {
        inputs: vec![LambdaInput {
            binding: LambdaBinding {
                resource: resource.clone(),
                source: String::from_utf8_lossy(finding.evidence_source()).into_owned(),
                stable_id: finding.stable_id(),
                evidence_reference: finding.selected_provenance().evidence_reference(),
                period: finding.period(),
                observed_architecture: Some(metadata_arch_evidence().architecture),
                observed_architecture_compatible: metadata_arch_evidence()
                    .architecture_compatible,
                observed_duration_gb_seconds: metadata_arch_evidence().duration_gb_seconds,
                observed_requests: metadata_arch_evidence().requests,
                observed_arch_share_scaled: metadata_arch_evidence().arch_share_scaled,
                observed_alias_name: None,
                observed_alias_invocations_90d: None,
                observed_alias_references_complete: None,
                observed_alias_has_production_reference: None,
                observed_alias_has_event_source_mapping: None,
            },
            check: CheckId::ArchPriceDelta,
            evidence: metadata_arch_evidence(),
        }],
        policy: LambdaPolicy::default_policy(),
        rates: LambdaRates::unpriced(),
    }
}

#[test]
fn priced_savings_require_usd_monthly_metadata() -> Result<(), Box<dyn Error>> {
    let resource = metadata_resource_key()?;
    let priced_finding = metadata_finding(11, 51)?;
    let priced_view = metadata_view(&priced_finding, &resource)?;
    let mut priced_request = metadata_request(&priced_finding, &resource);
    priced_request.inputs[0].evidence.duration_gb_seconds = Some(200);
    let (priced_index, _priced_source) = lambda_price_index(PRICE_REGION, true)?;
    let priced_assessment =
        assess_lambda_with_price_index(&priced_view, &priced_request, &priced_index);
    let priced_recs = current_recommendations(&priced_view, &priced_assessment);
    assert_eq!(priced_recs.len(), 1);
    let priced_recommendation = &priced_recs[0];
    let amount = priced_amount_text(priced_recommendation);
    assert_eq!(amount.as_deref(), Some("0.000400"));
    let input = savings_input(
        &priced_view,
        &priced_assessment,
        priced_recommendation,
        amount.as_deref(),
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("expected USD/Monthly accepted")?;
    assert_eq!(input.amount().map(|value| value.as_str()), amount.as_deref());
    assert_eq!(input.currency().as_str(), "USD");
    assert_eq!(input.billing_period(), BillingPeriod::Monthly);
    assert_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            amount.as_deref(),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            amount.as_deref(),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &priced_view,
            &priced_assessment,
            priced_recommendation,
            Some("999.00"),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    let unpriced_finding = metadata_finding(12, 52)?;
    let unpriced_view = metadata_view(&unpriced_finding, &resource)?;
    let mut unpriced_request = metadata_request(&unpriced_finding, &resource);
    unpriced_request.inputs[0].evidence.duration_gb_seconds = Some(200);
    let (unpriced_index, _unpriced_source) = lambda_price_index(PRICE_REGION, false)?;
    let unpriced_assessment =
        assess_lambda_with_price_index(&unpriced_view, &unpriced_request, &unpriced_index);
    let unpriced_recs = current_recommendations(&unpriced_view, &unpriced_assessment);
    assert_eq!(unpriced_recs.len(), 1);
    let unpriced_recommendation = &unpriced_recs[0];
    assert!(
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

#![allow(dead_code)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
#[path = "lopdf_extract.rs"]
mod lopdf_extract;
use lopdf_extract::extract_text_lopdf;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::PriceInstant;
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::report::compose::compose_report;
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use std::error::Error;

pub(crate) const SOURCE16: &[u8] = b"synthetic://air16/report";
pub(crate) const DIMENSIONS: [(&str, &str); 3] = [
    ("location", "US East (N. Virginia)"),
    ("regionCode", "us-east-1"),
    ("servicecode", "AWSLambda"),
];
pub(crate) const TERM_ATTRIBUTES: [(&str, &str); 2] =
    [("operation", ""), ("purchaseOption", "Standard")];
pub(crate) const APPLICABLE_TO: [&str; 0] = [];

pub(crate) fn ec2_resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

pub(crate) fn default_ec2_resource() -> Result<ResourceKey, Box<dyn Error>> {
    ec2_resource("i-0abc1234")
}

pub(crate) fn typed_resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub(crate) fn cost_finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 17,
            envelope,
        },
    )?)
}

pub(crate) fn manifest_finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            envelope,
        },
    )?)
}

pub(crate) fn gross_cost_finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            envelope,
        },
    )?)
}

pub(crate) fn finding16(
    subject: &[u8],
    reference: u8,
    rule_id: &[u8],
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 900,
        amount_basis: basis,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id,
            rule_version: b"1",
            subject_key: subject,
            evidence_source: SOURCE16,
            evidence_reference: EvidenceReference::from_bytes([reference; 32]),
            period: u64::from(reference),
            envelope,
        },
    )?)
}

pub(crate) fn add_section16<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    keys: &'a [ResourceKey],
    links: &[(&'a ResourceKey, &'a [u8])],
    coverage: &[ResourceCoverageEvidence<'a>],
    findings: &[&'a Finding],
    bindings: &[FindingResourceBinding<'a>],
    status: SectionStatus,
) -> Result<(), Box<dyn Error>> {
    let count = u32::try_from(keys.len())?;
    let expected_scopes = if status == SectionStatus::Complete {
        ScopeDenominator::Known { expected: 0 }
    } else {
        ScopeDenominator::Unknown
    };
    let input = SectionInput {
        id,
        status,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes,
        scope_outcomes: &[],
        source_links: links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    };
    if bindings.is_empty() {
        builder.add_section(input)?;
    } else {
        builder.add_section_with_finding_resources(input, bindings)?;
    }
    Ok(())
}

pub(crate) fn findings_report_view16<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [Finding],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if findings.len() > keys.len() {
        return Err("finding fixture requires a resource for every finding".into());
    }
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE16))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, SOURCE16)).collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .zip(keys)
        .map(|(item, key)| FindingResourceBinding::new(item, key))
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    add_section16(
        &mut builder,
        "findings",
        keys,
        &links,
        &coverage,
        &finding_refs,
        &bindings,
        SectionStatus::Partial,
    )?;
    Ok(builder.finish())
}

pub(crate) fn presentation16<'view, 'data>(
    view: &'view AssessmentView<'data>,
    names: &[&str],
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    accounts: &[AccountId],
    private_resources: &[ResourceId],
) -> Result<inventory_assessment::report::compose::ReportPresentation, Box<dyn Error>> {
    let policy = RedactionPolicy::new(accounts, private_resources, &[]);
    let template = Template::parse(names)?;
    Ok(compose_report(view, &template, filter, metadata, &policy)?)
}

pub(crate) fn extract_text16(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    Ok(extract_text_lopdf(bytes)?)
}

pub(crate) fn query<'a>(
    region: &'a Region,
    candidates: &'a [RateCandidate<'a>],
    at: PriceInstant,
) -> ItemRateQuery<'a> {
    ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: "AWSLambda",
        dimensions: &DIMENSIONS,
        candidates,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    }
}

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

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

use std::error::Error;
use std::io::Read;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::action_plan::ActionPlanReport;
use inventory_assessment::report::branding::Branding;
use inventory_assessment::report::compose::{ComposeError, compose_report};
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::pdf::{PdfLimits, render_and_publish_pdf};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use serde_json::Value;

const EVIDENCE: &[u8] = b"private-bucket-name";

fn resource() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("private-bucket-name")?,
    })
}

fn make_view<'a>(resource: &'a ResourceKey) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        inventory_assessment::evidence::fact::Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(resource, EVIDENCE)];
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    Ok(builder.finish())
}

fn policy<'a>(account: &'a AccountId, resource: &'a ResourceId) -> RedactionPolicy<'a> {
    RedactionPolicy::new(
        std::slice::from_ref(account),
        std::slice::from_ref(resource),
        &[],
    )
}

fn finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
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

#[test]
fn selected_safe_format_preserves_order_coverage_and_rejects_private_values()
-> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let view = make_view(&resource)?;
    let metadata = [ResourceMetadata::new(&resource, None, None)];
    let template = Template::parse(&["inventory"])?;
    let policy = policy(&resource.account, &resource.id);
    let presentation = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    assert_eq!(presentation.sections().len(), 1);
    assert_eq!(
        presentation
            .safe_json()
            .get("historical_sections")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    let section = presentation
        .sections()
        .first()
        .ok_or("selected section missing")?;
    assert_eq!(section.id().name(), "inventory");
    assert_eq!(section.coverage().status(), SectionStatus::Partial);
    assert!(!section.coverage().coverage_complete());
    assert_eq!(section.resources().len(), 1);
    assert_eq!(section.evidence_links().len(), 1);
    let safe = serde_json::to_string(presentation.safe_json())?;
    assert!(!safe.contains("123456789012"));
    assert!(!safe.contains("private-bucket-name"));
    assert_eq!(
        section.safe_resource(section.resources().first().ok_or("resource row missing")?),
        presentation
            .safe_json()
            .get("sections")
            .and_then(Value::as_array)
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("coverage"))
            .and_then(|row| row.get("resources"))
            .and_then(Value::as_array)
            .and_then(|rows| rows.first())
    );
    let resource_row = section.resources().first().ok_or("resource row missing")?;
    assert_eq!(
        presentation.resolve_resource(resource_row.reference()),
        section.safe_resource(resource_row)
    );
    Ok(())
}

#[test]
fn empty_selection_and_rejected_selection_are_recoverable() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let view = make_view(&resource)?;
    let metadata = [ResourceMetadata::new(&resource, None, None)];
    let policy = policy(&resource.account, &resource.id);
    let empty = compose_report(
        &view,
        &Template::empty(),
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    assert!(empty.sections().is_empty());
    assert_eq!(
        empty
            .safe_json()
            .get("sections")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    assert_eq!(
        empty
            .safe_json()
            .get("coverage_state")
            .and_then(Value::as_str),
        Some("empty")
    );
    assert_eq!(
        empty.safe_json().get("is_green").and_then(Value::as_bool),
        Some(false)
    );
    let empty_json = serde_json::to_string(empty.safe_json())?;
    assert!(!empty_json.contains("123456789012"));
    assert!(!empty_json.contains("private-bucket-name"));
    let unavailable = Template::parse(&["findings"])?;
    assert!(matches!(
        compose_report(
            &view,
            &unavailable,
            ReportFilter::default(),
            &metadata,
            &policy
        ),
        Err(ComposeError::Selection(_))
    ));
    let valid = Template::parse(&["inventory"])?;
    let no_match = ReportFilter::new(Some("210987654321"), None, None, None)?;
    let resolved_empty = compose_report(&view, &valid, no_match, &metadata, &policy)?;
    let empty_section = resolved_empty
        .sections()
        .first()
        .ok_or("selected section missing")?;
    assert!(empty_section.resources().is_empty());
    assert!(empty_section.findings().is_empty());
    assert!(empty_section.evidence_links().is_empty());
    assert_eq!(
        empty_section
            .safe_value()
            .get("findings")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    assert_eq!(
        empty_section
            .safe_value()
            .get("source_links")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    assert_eq!(empty_section.coverage().status(), SectionStatus::Partial);
    assert!(!empty_section.coverage().coverage_complete());
    assert_eq!(
        empty_section.coverage().eligible_resources(),
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    );
    assert_eq!(
        resolved_empty
            .safe_json()
            .get("is_green")
            .and_then(Value::as_bool),
        Some(false)
    );
    let recovered = compose_report(&view, &valid, ReportFilter::default(), &metadata, &policy)?;
    assert_eq!(recovered.sections().len(), 1);
    assert_eq!(
        recovered
            .sections()
            .first()
            .and_then(|section| section.resources().first())
            .map(|row| row.observed()),
        Some(true)
    );
    Ok(())
}

fn findings_view<'a>(
    resource: &'a ResourceKey,
    prior_resource: &'a ResourceKey,
    current: &'a Finding,
    prior: &'a Finding,
    filtered: &'a Finding,
    filtered_resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let prior_coverage = [ResourceCoverageEvidence::new(
        prior_resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let coverage = [
        ResourceCoverageEvidence::new(prior_resource, Eligibility::Eligible, true, EVIDENCE),
        ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, EVIDENCE),
        ResourceCoverageEvidence::new(&filtered_resource, Eligibility::Eligible, true, EVIDENCE),
    ];
    let prior_links = [(prior_resource, EVIDENCE)];
    let links = [
        (prior_resource, EVIDENCE),
        (resource, EVIDENCE),
        (&filtered_resource, EVIDENCE),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "findings",
            status: SectionStatus::Partial,
            findings: &[prior],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &prior_coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &prior_links,
            scope_explanations: &[],
            observed_at_ms: 15,
        },
        &[FindingResourceBinding::new(prior, prior_resource)],
    )?;
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[filtered, current],
            eligible_resources: ResourceDenominator::Known {
                eligible: 3,
                observed: 3,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 15,
        },
        &[
            FindingResourceBinding::new(filtered, &filtered_resource),
            FindingResourceBinding::new(current, resource),
        ],
    )?;
    Ok(builder.finish())
}

#[test]
fn findings_keep_opaque_evidence_links_through_redacted_composition() -> Result<(), Box<dyn Error>>
{
    let resource = resource()?;
    let prior_resource = ResourceKey {
        region: Region::parse("us-west-2")?,
        id: ResourceId::parse("private-other")?,
        ..resource.clone()
    };
    let current = finding(EVIDENCE, b"private-bucket-name")?;
    let prior = finding(EVIDENCE, b"private-other")?;
    let filtered = finding(EVIDENCE, b"filtered-subject")?;
    let filtered_resource = ResourceKey {
        region: Region::parse("ap-south-1")?,
        id: ResourceId::parse("filtered-subject")?,
        ..resource.clone()
    };
    let view = findings_view(
        &resource,
        &prior_resource,
        &current,
        &prior,
        &filtered,
        &filtered_resource,
    )?;
    let metadata = [
        ResourceMetadata::new(&resource, None, None),
        ResourceMetadata::new(&filtered_resource, None, None),
    ];
    let template = Template::parse(&["inventory"])?;
    let policy = policy(&resource.account, &resource.id);
    let filter = ReportFilter::new(None, Some("us-east-1"), None, None)?;
    let presentation = compose_report(&view, &template, filter, &metadata, &policy)?;
    let section = presentation
        .sections()
        .first()
        .ok_or("selected section missing")?;
    let row = section.findings().first().ok_or("finding row missing")?;
    let safe = section
        .safe_finding(row)
        .ok_or("safe finding association missing")?;
    assert_eq!(row.evidence().len(), 2);
    assert_eq!(safe.get("report_local_id").and_then(Value::as_u64), Some(2));
    assert_eq!(row.reference().local_id(), 0);
    assert_eq!(
        presentation.evidence_kind(row.evidence().first().ok_or("source evidence missing")?),
        Some(inventory_assessment::report::compose::EvidenceRefKind::Source)
    );
    assert_eq!(
        presentation.evidence_kind(row.evidence().get(1).ok_or("provenance missing")?),
        Some(inventory_assessment::report::compose::EvidenceRefKind::Provenance)
    );
    assert!(
        presentation.resolves_finding(row.reference())
            && presentation.resolves_resource(row.resource())
    );
    assert!(
        row.evidence()
            .iter()
            .all(|evidence| presentation.resolve_evidence(evidence).is_some())
    );
    assert_eq!(presentation.resolve_finding(row.reference()), Some(safe));
    assert!(!safe.to_string().contains("filtered-subject"));
    assert!(safe.get("stable_id").is_none());
    let output = serde_json::to_string(presentation.safe_json())?;
    for private in [
        "123456789012",
        "private-bucket-name",
        "private-evidence-source",
    ] {
        assert!(!output.contains(private));
    }
    Ok(())
}

#[test]
fn foreign_and_filtered_references_do_not_resolve_to_private_rows() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let prior_resource = ResourceKey {
        region: Region::parse("us-west-2")?,
        id: ResourceId::parse("private-other")?,
        ..resource.clone()
    };
    let current = finding(EVIDENCE, b"private-bucket-name")?;
    let prior = finding(EVIDENCE, b"private-other")?;
    let filtered = finding(EVIDENCE, b"filtered-subject")?;
    let filtered_resource = ResourceKey {
        region: Region::parse("ap-south-1")?,
        id: ResourceId::parse("filtered-subject")?,
        ..resource.clone()
    };
    let view = findings_view(
        &resource,
        &prior_resource,
        &current,
        &prior,
        &filtered,
        &filtered_resource,
    )?;
    let metadata = [
        ResourceMetadata::new(&resource, None, None),
        ResourceMetadata::new(&filtered_resource, None, None),
    ];
    let template = Template::parse(&["inventory"])?;
    let policy = policy(&resource.account, &resource.id);
    let first = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    let filtered_id = first
        .sections()
        .first()
        .and_then(|section| section.findings().first())
        .ok_or("finding missing")?
        .reference()
        .clone();
    let no_match = ReportFilter::new(None, Some("eu-west-3"), None, None)?;
    let second = compose_report(&view, &template, no_match, &metadata, &policy)?;
    assert!(!second.resolves_finding(&filtered_id));
    assert_eq!(
        second
            .sections()
            .first()
            .map(|section| section.findings().len()),
        Some(0)
    );
    let row = first
        .sections()
        .first()
        .and_then(|section| section.resources().first())
        .ok_or("resource missing")?;
    let first_finding = first
        .sections()
        .first()
        .and_then(|section| section.findings().first())
        .ok_or("finding missing")?;
    let foreign = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    assert!(!foreign.resolves_resource(row.reference()));
    assert!(
        foreign
            .sections()
            .first()
            .ok_or("section missing")?
            .safe_resource(row)
            .is_none()
    );
    let foreign_section = foreign
        .sections()
        .first()
        .ok_or("foreign section missing")?;
    assert!(!foreign.resolves_resource_in(foreign_section, row.reference()));
    assert!(!first.resolves_resource_in(foreign_section, row.reference()));
    assert!(!foreign.resolves_finding(first_finding.reference()));
    assert!(
        foreign
            .sections()
            .first()
            .ok_or("section missing")?
            .safe_finding(first_finding)
            .is_none()
    );
    assert!(!foreign.resolves_finding_in(foreign_section, first_finding.reference()));
    assert!(!first.resolves_finding_in(foreign_section, first_finding.reference()));
    let duplicate = Template::parse(&["inventory", "inventory"])?;
    assert!(matches!(
        compose_report(
            &view,
            &duplicate,
            ReportFilter::default(),
            &metadata,
            &policy
        ),
        Err(ComposeError::DuplicateSection)
    ));
    Ok(())
}

#[test]
fn pdf_consumer_replaces_populated_output_with_empty_filtered_report() -> Result<(), Box<dyn Error>>
{
    let resource = resource()?;
    let prior_resource = ResourceKey {
        region: Region::parse("us-west-2")?,
        id: ResourceId::parse("private-other")?,
        ..resource.clone()
    };
    let current = finding(EVIDENCE, b"private-bucket-name")?;
    let prior = finding(EVIDENCE, b"private-other")?;
    let filtered = finding(EVIDENCE, b"filtered-subject")?;
    let filtered_resource = ResourceKey {
        region: Region::parse("ap-south-1")?,
        id: ResourceId::parse("filtered-subject")?,
        ..resource.clone()
    };
    let view = findings_view(
        &resource,
        &prior_resource,
        &current,
        &prior,
        &filtered,
        &filtered_resource,
    )?;
    let metadata = [
        ResourceMetadata::new(&resource, None, None),
        ResourceMetadata::new(&filtered_resource, None, None),
    ];
    let template = Template::parse(&["inventory"])?;
    let policy = policy(&resource.account, &resource.id);
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let directory = tempfile::tempdir()?;
    let valid = compose_report(
        &view,
        &template,
        ReportFilter::new(None, Some("us-east-1"), None, None)?,
        &metadata,
        &policy,
    )?;
    let valid_published = render_and_publish_pdf(
        directory.path(),
        "assessment.pdf",
        &view,
        &valid,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut valid_file = valid_published.open_file()?;
    let mut valid_bytes = Vec::new();
    valid_file.read_to_end(&mut valid_bytes)?;
    let valid_text = inventory_assessment::report::pdf::extract::extract_text_from_mem(&valid_bytes)?;
    check!(valid_text.contains("Showing 1 of 1 findings"));
    check!(valid_text.contains("Coverage status: PARTIAL - incomplete or unknown coverage"));

    let empty = compose_report(
        &view,
        &template,
        ReportFilter::new(None, Some("eu-west-3"), None, None)?,
        &metadata,
        &policy,
    )?;
    let empty_section = empty
        .sections()
        .first()
        .ok_or("empty filtered section missing")?;
    check!(empty_section.resources().is_empty());
    check!(empty_section.findings().is_empty());
    check!(empty_section.evidence_links().is_empty());
    check_eq!(empty_section.coverage().status(), SectionStatus::Partial);
    check!(!empty_section.coverage().coverage_complete());
    let empty_published = render_and_publish_pdf(
        directory.path(),
        "assessment.pdf",
        &view,
        &empty,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut empty_file = empty_published.open_file()?;
    let mut empty_bytes = Vec::new();
    empty_file.read_to_end(&mut empty_bytes)?;
    let empty_text = inventory_assessment::report::pdf::extract::extract_text_from_mem(&empty_bytes)?;
    check!(empty_text.contains("Coverage status: PARTIAL - incomplete or unknown coverage"));
    check!(empty_text.contains("Filtered result: empty (zero rows)"));
    check!(empty_text.contains("Showing 0 of 0 findings"));
    check!(!empty_text.contains("Showing 1 of 1 findings"));
    check!(!empty_text.contains("private-bucket-name"));
    check!(!empty_text.contains("filtered-subject"));
    check!(!empty_text.contains("private-other"));
    Ok(())
}

#[test]
fn pdf_consumer_does_not_promote_unknown_coverage_to_success() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Unknown,
        false,
        b"unknown-source",
    )];
    let links = [(&resource, b"unknown-source".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let view = builder.finish();
    let metadata = [ResourceMetadata::new(&resource, None, None)];
    let template = Template::parse(&["inventory"])?;
    let policy = policy(&resource.account, &resource.id);
    let report = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let directory = tempfile::tempdir()?;
    let published = render_and_publish_pdf(
        directory.path(),
        "assessment.pdf",
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut file = published.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = inventory_assessment::report::pdf::extract::extract_text_from_mem(&bytes)?;
    check!(text.contains("Coverage status: PARTIAL - incomplete or unknown coverage"));
    check!(text.contains("Unknown resources: 1; coverage complete: no"));
    check!(text.contains("Resource [redacted]: eligible Unknown; observed no; evidence available"));
    check!(!text.contains("coverage complete: yes"));
    check!(!text.contains("unknown-source"));
    Ok(())
}

#[test]
fn selected_section_order_is_preserved_by_the_presentation_consumer() -> Result<(), Box<dyn Error>>
{
    let resource = resource()?;
    let mut builder = ViewBuilder::new();
    let inventory = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(&resource, EVIDENCE)];
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &inventory,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let findings_resource = ResourceKey {
        id: ResourceId::parse("private-findings-resource")?,
        ..resource.clone()
    };
    let findings_coverage = [ResourceCoverageEvidence::new(
        &findings_resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let findings_links = [(&findings_resource, EVIDENCE)];
    builder.add_section(SectionInput {
        id: "findings",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &findings_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &findings_links,
        scope_explanations: &[],
        observed_at_ms: 16,
    })?;
    let view = builder.finish();
    let template = Template::parse(&["findings", "inventory"])?;
    let metadata = [ResourceMetadata::new(&resource, None, None)];
    let presentation = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let sections = presentation
        .safe_json()
        .get("sections")
        .and_then(Value::as_array)
        .ok_or("safe sections missing")?;
    assert_eq!(
        sections
            .first()
            .and_then(|section| section.get("id"))
            .and_then(Value::as_str),
        Some("findings")
    );
    assert_eq!(
        sections
            .get(1)
            .and_then(|section| section.get("id"))
            .and_then(Value::as_str),
        Some("inventory")
    );
    assert_eq!(
        presentation
            .sections()
            .first()
            .map(|section| section.coverage().status()),
        Some(SectionStatus::Partial)
    );
    assert_eq!(
        presentation
            .sections()
            .get(1)
            .map(|section| section.coverage().status()),
        Some(SectionStatus::Partial)
    );
    let first = presentation
        .sections()
        .first()
        .ok_or("first section missing")?;
    let second = presentation
        .sections()
        .get(1)
        .ok_or("second section missing")?;
    let first_row = first
        .resources()
        .first()
        .ok_or("first resource row missing")?;
    let second_row = second
        .resources()
        .first()
        .ok_or("second resource row missing")?;
    assert!(presentation.resolves_resource_in(first, first_row.reference()));
    assert!(presentation.resolves_resource_in(second, second_row.reference()));
    assert!(first.safe_resource(first_row).is_some());
    assert!(second.safe_resource(second_row).is_some());
    assert!(first.safe_resource(second_row).is_none());
    assert!(second.safe_resource(first_row).is_none());
    Ok(())
}

#[test]
fn unknown_metadata_is_preserved_as_typed_unknown_not_zero() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let view = make_view(&resource)?;
    let template = Template::parse(&["inventory"])?;
    let filtered = ReportFilter::new(None, None, Some("ec2"), None)?;
    let presentation = compose_report(
        &view,
        &template,
        filtered,
        &[],
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let section = presentation
        .sections()
        .first()
        .ok_or("selected section missing")?;
    assert_eq!(section.resources().len(), 1);
    assert_eq!(section.unknown_resources().len(), 1);
    let unknown = section
        .unknown_resources()
        .first()
        .ok_or("unknown resource missing")?;
    assert!(
        unknown
            .dimensions()
            .contains(&inventory_assessment::report::filter::FilterDimension::Service)
    );
    Ok(())
}

fn rejected_replacement_view<'a>(
    historical: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        historical,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(historical, EVIDENCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let rejected = builder.replace_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 16,
    });
    assert!(rejected.is_err());
    assert!(builder.section("inventory").is_none());
    Ok(builder.finish())
}

fn recovered_replacement_view<'a>(
    historical: &'a ResourceKey,
    current: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let historical_coverage = [ResourceCoverageEvidence::new(
        historical,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let historical_links = [(historical, EVIDENCE)];
    let coverage = [ResourceCoverageEvidence::new(
        current,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(current, EVIDENCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &historical_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &historical_links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let rejected = builder.replace_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &historical_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &historical_links,
        scope_explanations: &[],
        observed_at_ms: 16,
    });
    assert!(rejected.is_err());
    builder.replace_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 17,
    })?;
    Ok(builder.finish())
}

#[test]
fn failed_section_replacement_rejects_stale_data_and_recovers_cleanly() -> Result<(), Box<dyn Error>>
{
    let resource = resource()?;
    let historical = ResourceKey {
        id: ResourceId::parse("private-previous")?,
        ..resource.clone()
    };
    let metadata = [
        ResourceMetadata::new(&historical, None, None),
        ResourceMetadata::new(&resource, None, None),
    ];
    let policy = policy(&resource.account, &resource.id);
    let template = Template::parse(&["inventory"])?;
    let rejected = rejected_replacement_view(&historical)?;
    let rejected_metadata = [ResourceMetadata::new(&historical, None, None)];
    let rejected_empty = compose_report(
        &rejected,
        &Template::empty(),
        ReportFilter::default(),
        &rejected_metadata,
        &policy,
    )?;
    assert!(rejected_empty.sections().is_empty());
    assert_eq!(
        rejected_empty
            .safe_json()
            .get("has_rejected_sections")
            .and_then(Value::as_bool),
        Some(true)
    );
    assert!(
        !rejected_empty
            .safe_json()
            .to_string()
            .contains("private-previous")
    );

    let recovered = recovered_replacement_view(&historical, &resource)?;
    assert_eq!(recovered.historical_sections().len(), 1);
    let empty = compose_report(
        &recovered,
        &Template::empty(),
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    assert!(empty.sections().is_empty());
    assert_eq!(
        empty
            .safe_json()
            .get("historical_sections")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    let empty_json = serde_json::to_string(empty.safe_json())?;
    assert!(!empty_json.contains("private-previous"));
    assert!(!empty_json.contains("private-bucket-name"));
    let presentation = compose_report(
        &recovered,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    assert_ne!(
        presentation
            .safe_json()
            .get("has_rejected_sections")
            .and_then(Value::as_bool),
        Some(true)
    );
    let section = presentation
        .sections()
        .first()
        .ok_or("recovered section missing")?;
    assert_eq!(section.coverage().observed_at_ms(), 17);
    assert_eq!(
        section.resources().first().map(|row| row.observed()),
        Some(true)
    );
    let json = serde_json::to_string(presentation.safe_json())?;
    assert!(!json.contains("123456789012"));
    assert!(!json.contains("private-bucket-name"));
    assert!(!json.contains("private-previous"));
    Ok(())
}

#[test]
fn scope_parent_and_evidence_resolve_only_through_safe_composition() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let scope = ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        Some(resource.clone()),
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(&resource, EVIDENCE)];
    let outcomes = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Partial,
        EVIDENCE,
    )];
    let explanations = [ScopeExplanation::new(
        ScopeOutcome::Partial,
        &scope,
        EVIDENCE,
        b"private explanation",
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 15,
    })?;
    let view = builder.finish();
    let template = Template::parse(&["inventory"])?;
    let metadata = [ResourceMetadata::new(&resource, None, None)];
    let policy = policy(&resource.account, &resource.id);
    let presentation = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    let section = presentation
        .sections()
        .first()
        .ok_or("selected section missing")?;
    let scope_row = section.scopes().first().ok_or("scope row missing")?;
    let parent = scope_row.parent().ok_or("scope parent missing")?;
    let evidence = scope_row.evidence();
    let safe_scope = section
        .safe_scope(scope_row)
        .ok_or("scope safe row missing")?;
    assert!(presentation.resolves_scope(scope_row.reference()));
    assert!(presentation.resolves_resource(parent));
    assert!(presentation.resolves_evidence(evidence));
    assert_eq!(
        presentation.resolve_scope(scope_row.reference()),
        Some(safe_scope)
    );
    assert_eq!(
        presentation.resolve_resource(parent),
        section
            .resources()
            .first()
            .and_then(|row| section.safe_resource(row))
    );
    assert_eq!(
        presentation.evidence_kind(evidence),
        Some(inventory_assessment::report::compose::EvidenceRefKind::Source)
    );
    assert_eq!(section.explanations().len(), 1);
    let explanation = section
        .explanations()
        .first()
        .ok_or("scope explanation missing")?;
    assert_eq!(explanation.scope(), scope_row.reference());
    assert_eq!(
        presentation.resolve_scope(explanation.scope()),
        Some(safe_scope)
    );
    assert!(section.safe_explanation(explanation).is_some());
    let foreign = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy,
    )?;
    let foreign_section = foreign
        .sections()
        .first()
        .ok_or("foreign section missing")?;
    assert!(!foreign.resolves_scope(scope_row.reference()));
    assert!(!foreign.resolves_evidence(evidence));
    assert!(!foreign.resolves_scope_in(foreign_section, scope_row.reference()));
    assert!(!presentation.resolves_scope_in(foreign_section, scope_row.reference()));
    assert!(!foreign.resolves_evidence_in(foreign_section, evidence));
    assert!(!presentation.resolves_evidence_in(foreign_section, evidence));
    let encoded = serde_json::to_string(presentation.safe_json())?;
    assert!(!encoded.contains("123456789012"));
    assert!(!encoded.contains("private-bucket-name"));
    assert!(!encoded.contains("private explanation"));
    Ok(())
}

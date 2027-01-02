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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode, STABLE_ID_BYTES, StableId,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::evidence::{
    EvidenceAvailability, EvidenceCoverageScope, EvidenceRenderScope, EvidenceReport,
    EvidenceResolution, render_evidence_references, render_evidence_report,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

fn finding(
    subject: &'static [u8],
    reference: EvidenceReference,
    account: &'static [u8],
    region: &'static str,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    finding_at(subject, reference, account, region, 1)
}

fn finding_at(
    subject: &'static [u8],
    reference: EvidenceReference,
    account: &'static [u8],
    region: &'static str,
    period: u64,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, account)?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"rule",
        rule_version: b"1",
        subject_key: subject,
        evidence_source: b"source",
        evidence_reference: reference,
        period,
        envelope,
    })?;
    let resolved_account = std::str::from_utf8(account)?;
    let resource = ResourceKey {
        account: AccountId::parse(resolved_account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(std::str::from_utf8(subject)?)?,
    };
    Ok((finding, resource))
}

fn stable_id(subject: &'static [u8]) -> Result<StableId, Box<dyn Error>> {
    let reference = EvidenceReference::from_bytes([0; STABLE_ID_BYTES]);
    finding(subject, reference, b"123456789012", "us-east-1")
        .map(|(finding, _)| finding.stable_id())
}

fn view_with_status<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = b"source";
    let links: Vec<_> = resources
        .iter()
        .map(|resource| (resource, source.as_slice()))
        .collect();
    let coverage: Vec<_> = resources
        .iter()
        .map(|resource| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, source)
        })
        .collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(resources)
        .map(|(finding, resource)| FindingResourceBinding::new(finding, resource))
        .collect();
    let resource_count = u32::try_from(resources.len())?;
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "findings",
            status,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: resource_count,
                observed: resource_count,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn view<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_with_status(
        findings,
        resources,
        if findings.is_empty() {
            SectionStatus::Unknown
        } else {
            SectionStatus::Complete
        },
    )
}

fn section_input(status: SectionStatus) -> SectionInput<'static, 'static> {
    SectionInput {
        id: "findings",
        status,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    }
}

fn view_with_history() -> Result<AssessmentView<'static>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(section_input(SectionStatus::Partial), &[])?;
    builder.replace_section_with_finding_resources(section_input(SectionStatus::Unknown), &[])?;
    Ok(builder.finish())
}

#[test]
fn shared_view_consumer_renders_stable_anchor_and_provenance() -> Result<(), Box<dyn Error>> {
    let (finding, resource) = finding(
        b"instance-1",
        EvidenceReference::from_bytes([1; STABLE_ID_BYTES]),
        b"123456789012",
        "us-east-1",
    )?;
    let findings = [&finding];
    let resources = [resource];
    let view = view(&findings, &resources)?;
    let report = EvidenceReport::from_view_with_scope(&view, EvidenceRenderScope::Private)?;
    let row = report
        .find_finding_at(finding.observation_key())?
        .ok_or("finding row is missing")?;
    assert_eq!(
        report.coverage().scope(),
        EvidenceCoverageScope::CurrentSectionsOnly
    );
    assert_eq!(report.coverage().historical_sections_omitted(), 0);
    assert_eq!(row.availability(), EvidenceAvailability::Linked);
    assert!(row.has_evidence());
    assert!(row.is_linked());
    assert_eq!(row.links().len(), 1);
    assert_eq!(row.finding_id(), Some(finding.stable_id()));
    assert_eq!(row.observation_key(), Some(finding.observation_key()));
    let link = row.links().first().ok_or("evidence link is missing")?;
    assert_eq!(
        link.anchor().reference(),
        EvidenceReference::from_bytes([1; STABLE_ID_BYTES])
    );
    assert_eq!(
        link.label().reference(),
        EvidenceReference::from_bytes([1; STABLE_ID_BYTES])
    );
    assert_eq!(link.resolution(), EvidenceResolution::Unresolved);
    let rendered = render_evidence_report(&view, EvidenceRenderScope::Private)?;
    assert!(rendered.contains("[External evidence reference (unresolved) 0](#evidence-0)"));
    assert!(rendered.contains("<a id=\"evidence-0\"></a>"));
    Ok(())
}

#[test]
fn current_coverage_reports_omitted_historical_sections() -> Result<(), Box<dyn Error>> {
    let view = view_with_history()?;
    let report = EvidenceReport::from_view_with_scope(&view, EvidenceRenderScope::Private)?;
    assert_eq!(
        report.coverage().scope(),
        EvidenceCoverageScope::CurrentSectionsOnly
    );
    assert_eq!(report.coverage().historical_sections_omitted(), 1);
    assert_eq!(report.coverage().sections().len(), 1);
    assert_eq!(
        report.coverage().sections()[0].status(),
        SectionStatus::Unknown
    );
    assert!(!report.coverage().includes_partial());
    assert!(report.coverage().includes_unknown());
    assert!(!report.coverage().is_complete());
    let rendered = render_evidence_report(&view, EvidenceRenderScope::Private)?;
    assert!(
        rendered
            .lines()
            .any(|line| line == "coverage-scope=current-sections-only")
    );
    assert!(
        rendered
            .lines()
            .any(|line| line == "historical-sections-omitted=1")
    );
    assert!(!rendered.lines().any(|line| line == "coverage=complete"));
    assert!(rendered.lines().any(|line| line == "coverage=unknown"));
    Ok(())
}

#[test]
fn withheld_scope_drops_correlatable_identity_and_terminates_rows() -> Result<(), Box<dyn Error>> {
    let reference = EvidenceReference::from_bytes([5; STABLE_ID_BYTES]);
    let (finding, resource) = finding_at(
        b"instance-private",
        reference,
        b"123456789012",
        "us-east-1",
        4242,
    )?;
    let findings = [&finding];
    let resources = [resource];
    let view = view(&findings, &resources)?;
    let report = EvidenceReport::from_view_with_scope(&view, EvidenceRenderScope::Withheld)?;
    let row = report.findings().first().ok_or("withheld row is missing")?;
    assert_eq!(
        report.coverage().scope(),
        EvidenceCoverageScope::CurrentSectionsOnly
    );
    assert_eq!(
        report.coverage().render_scope(),
        EvidenceRenderScope::Withheld
    );
    assert_eq!(row.availability(), EvidenceAvailability::Withheld);
    assert!(row.has_evidence());
    assert!(!row.is_linked());
    assert!(row.is_withheld());
    assert_eq!(row.finding_id(), None);
    assert_eq!(row.observation_key(), None);
    assert!(row.links().is_empty());
    assert_eq!(report.references().count(), 0);
    assert!(report.find_finding(finding.stable_id())?.is_none());
    assert!(report.find_finding_at(finding.observation_key())?.is_none());

    let rendered = render_evidence_report(&view, EvidenceRenderScope::Withheld)?;
    assert!(rendered.ends_with('\n'));
    let finding_rows = rendered
        .lines()
        .filter(|line| line.starts_with("finding="))
        .collect::<Vec<_>>();
    assert_eq!(
        finding_rows,
        ["finding=unidentified resource=unresolved evidence=withheld"]
    );
    assert!(rendered.contains("render-scope=withheld\n"));
    assert!(rendered.contains("historical-sections-omitted=0\n"));
    assert!(!rendered.contains("observation-period=4242"));
    assert!(
        !rendered.contains(
            &finding
                .stable_id()
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        )
    );
    assert!(!rendered.contains("External evidence reference"));
    Ok(())
}

#[test]
fn missing_evidence_after_success_is_explicit_and_does_not_reuse_previous_anchor()
-> Result<(), Box<dyn Error>> {
    assert_success_then_missing_reference()?;
    assert_mixed_reference_locality()?;
    assert_empty_coverage_states()?;
    Ok(())
}

fn assert_success_then_missing_reference() -> Result<(), Box<dyn Error>> {
    assert_linked_view_projection()?;
    assert_reference_api_success_then_missing()
}

fn assert_linked_view_projection() -> Result<(), Box<dyn Error>> {
    let (present, resource) = finding(
        b"instance-1",
        EvidenceReference::from_bytes([1; STABLE_ID_BYTES]),
        b"123456789012",
        "us-east-1",
    )?;
    let findings = [&present];
    let resources = [resource];
    let valid_view = view(&findings, &resources)?;
    let report = EvidenceReport::from_view_with_scope(&valid_view, EvidenceRenderScope::Private)?;
    let rendered = render_evidence_report(&valid_view, EvidenceRenderScope::Private)?;
    let finding_hex = present
        .stable_id()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert!(!rendered.contains(&finding_hex));
    let row = report
        .find_finding_at(present.observation_key())?
        .ok_or("linked view row is missing")?;
    assert_eq!(row.availability(), EvidenceAvailability::Linked);
    assert_eq!(row.links().len(), 1);
    assert!(rendered.contains("[External evidence reference (unresolved) 0](#evidence-0)"));
    assert!(rendered.contains("<a id=\"evidence-0\"></a>"));
    Ok(())
}

fn assert_reference_api_success_then_missing() -> Result<(), Box<dyn Error>> {
    let linked_id = stable_id(b"linked-row")?;
    let missing_id = stable_id(b"missing-row")?;
    let valid_reference = [(
        linked_id,
        Some(EvidenceReference::from_bytes([1; STABLE_ID_BYTES])),
    )];
    let report =
        EvidenceReport::from_references_with_scope(&valid_reference, EvidenceRenderScope::Private)?;
    let rendered = render_evidence_references(&valid_reference, EvidenceRenderScope::Private)?;
    assert!(rendered.contains("[External evidence reference (unresolved) 0](#evidence-0)"));
    assert!(rendered.contains("<a id=\"evidence-0\"></a>"));
    let linked_row = report
        .find_finding(linked_id)?
        .ok_or("linked reference row is missing")?;
    assert_eq!(linked_row.availability(), EvidenceAvailability::Linked);
    assert!(linked_row.has_evidence());
    assert!(linked_row.is_linked());
    assert_eq!(linked_row.links().len(), 1);
    assert!(rendered.contains("coverage=unknown"));
    assert_missing_after_linked_reference(missing_id, linked_row.availability())
}

fn assert_missing_after_linked_reference(
    missing_id: StableId,
    prior_availability: EvidenceAvailability,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(prior_availability, EvidenceAvailability::Linked);
    let adverse = [(missing_id, None)];
    let adverse_report =
        EvidenceReport::from_references_with_scope(&adverse, EvidenceRenderScope::Private)?;
    let adverse_text = render_evidence_references(&adverse, EvidenceRenderScope::Private)?;
    let missing_id_hex = missing_id
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert!(!adverse_text.contains(&missing_id_hex));
    let caller_withheld = render_evidence_references(&adverse, EvidenceRenderScope::Withheld)?;
    assert!(
        caller_withheld
            .contains("finding=unidentified resource=unresolved evidence=lacking-evidence")
    );
    assert!(!caller_withheld.contains("#evidence-"));
    assert!(!caller_withheld.contains("External evidence reference"));
    assert!(
        adverse_text
            .lines()
            .any(|line| line.ends_with("evidence=lacking-evidence"))
    );
    assert!(!adverse_text.contains("#evidence-0"));
    assert!(
        adverse_text.contains("finding=redacted resource=unresolved evidence=lacking-evidence")
    );
    let adverse_after_success =
        EvidenceReport::from_references_with_scope(&adverse, EvidenceRenderScope::Private)?;
    let adverse_after_success_text =
        render_evidence_references(&adverse, EvidenceRenderScope::Private)?;
    let recovered_missing = adverse_after_success
        .find_finding(missing_id)?
        .ok_or("recovered missing row is absent")?;
    assert_eq!(
        recovered_missing.availability(),
        EvidenceAvailability::Missing
    );
    assert!(!recovered_missing.has_evidence());
    assert!(recovered_missing.links().is_empty());
    let adverse_row = adverse_report
        .find_finding(missing_id)?
        .ok_or("missing finding was not represented")?;
    assert_eq!(adverse_row.finding_id(), Some(missing_id));
    assert_eq!(adverse_row.availability(), EvidenceAvailability::Missing);
    assert!(!adverse_row.has_evidence());
    assert!(adverse_row.links().is_empty());
    assert!(
        adverse_text
            .lines()
            .any(|line| line.ends_with("evidence=lacking-evidence"))
    );
    assert!(!adverse_text.contains("evidence=unresolved"));
    assert!(!adverse_text.lines().any(|line| line == "coverage=complete"));
    assert!(!adverse_after_success_text.contains("#evidence-0"));
    assert_eq!(
        adverse_text
            .lines()
            .filter(|line| line.starts_with("finding="))
            .count(),
        1
    );
    assert!(adverse_text.ends_with(char::from(10)));
    Ok(())
}

fn assert_mixed_reference_locality() -> Result<(), Box<dyn Error>> {
    let first = EvidenceReference::from_bytes([1; STABLE_ID_BYTES]);
    let second = EvidenceReference::from_bytes([2; STABLE_ID_BYTES]);
    let rows = [
        (stable_id(b"linked-row")?, Some(first)),
        (stable_id(b"missing-row")?, None),
        (stable_id(b"second-linked")?, Some(second)),
    ];
    let report = EvidenceReport::from_references_with_scope(&rows, EvidenceRenderScope::Private)?;
    let rendered = render_evidence_references(&rows, EvidenceRenderScope::Private)?;
    assert_eq!(
        report.findings().first().map(|row| row.links().len()),
        Some(1)
    );
    assert_eq!(
        report.findings().get(1).map(|row| row.links().len()),
        Some(0)
    );
    assert_eq!(
        report.findings().get(2).map(|row| row.links().len()),
        Some(1)
    );
    assert_eq!(report.anchors().len(), 2);
    assert_eq!(rendered.matches("](#evidence-").count(), 2);
    assert!(rendered.contains("](#evidence-0)"));
    assert!(rendered.contains("](#evidence-1)"));
    assert!(rendered.contains("<a id=\"evidence-0\"></a>"));
    assert!(rendered.contains("<a id=\"evidence-1\"></a>"));
    assert!(!rendered.contains("0101010101010101010101010101010101010101010101010101010101010101"));
    assert!(!rendered.contains("0202020202020202020202020202020202020202020202020202020202020202"));
    assert!(rendered.contains("finding=redacted resource=unresolved evidence=lacking-evidence"));
    Ok(())
}

fn assert_empty_coverage_states() -> Result<(), Box<dyn Error>> {
    let missing_view = view(&[], &[])?;
    let unavailable = view_with_status(&[], &[], SectionStatus::Unavailable)?;
    let unavailable_report =
        EvidenceReport::from_view_with_scope(&unavailable, EvidenceRenderScope::Private)?;
    assert!(unavailable_report.coverage().includes_unavailable());
    assert!(!unavailable_report.coverage().is_complete());
    let unavailable_text = render_evidence_report(&unavailable, EvidenceRenderScope::Private)?;
    assert!(
        unavailable_text
            .lines()
            .any(|line| line == "coverage=unavailable")
    );
    let missing = render_evidence_report(&missing_view, EvidenceRenderScope::Private)?;
    let missing_report =
        EvidenceReport::from_view_with_scope(&missing_view, EvidenceRenderScope::Private)?;
    assert!(missing_report.coverage().includes_unknown());
    assert!(!missing_report.coverage().is_complete());
    assert!(missing.lines().any(|line| line == "coverage=unknown"));
    assert!(missing.lines().any(|line| line == "findings=none"));
    assert!(!missing.lines().any(|line| line == "coverage=complete"));
    let partial = view_with_status(&[], &[], SectionStatus::Partial)?;
    let partial_report =
        EvidenceReport::from_view_with_scope(&partial, EvidenceRenderScope::Private)?;
    let partial_text = render_evidence_report(&partial, EvidenceRenderScope::Private)?;
    assert!(partial_report.coverage().includes_partial());
    assert!(!partial_report.coverage().is_complete());
    assert!(partial_text.lines().any(|line| line == "coverage=partial"));
    let (complete_finding, complete_resource) = finding(
        b"complete-instance",
        EvidenceReference::from_bytes([6; STABLE_ID_BYTES]),
        b"123456789012",
        "us-east-1",
    )?;
    let complete_findings = [&complete_finding];
    let complete_resources = [complete_resource];
    let complete = view_with_status(
        &complete_findings,
        &complete_resources,
        SectionStatus::Complete,
    )?;
    let complete_text = render_evidence_report(&complete, EvidenceRenderScope::Private)?;
    assert!(
        complete_text
            .lines()
            .any(|line| line == "coverage=complete")
    );
    assert!(!complete_text.lines().any(|line| line == "coverage=unknown"));
    assert_ne!(missing, complete_text);
    Ok(())
}

#[test]
fn repeated_references_share_redacted_anchor_without_leaking_source_identity()
-> Result<(), Box<dyn Error>> {
    let first_reference = EvidenceReference::from_bytes([1; STABLE_ID_BYTES]);
    let (first, first_resource) =
        finding(b"instance-1", first_reference, b"123456789012", "us-east-1")?;
    let (second, second_resource) = finding_at(
        b"instance-1",
        first_reference,
        b"123456789012",
        "us-west-2",
        2,
    )?;
    let findings = [&first, &second];
    let resources = [first_resource, second_resource];
    let view = view(&findings, &resources)?;
    let report = EvidenceReport::from_view_with_scope(&view, EvidenceRenderScope::Private)?;
    assert_eq!(first.stable_id(), second.stable_id());
    assert!(report.find_finding(first.stable_id()).is_err());
    assert!(report.find_finding_at(first.observation_key())?.is_some());
    assert!(report.find_finding_at(second.observation_key())?.is_some());
    assert_eq!(report.findings().len(), 2);
    assert_eq!(report.references().count(), 1);
    assert_eq!(report.anchors().len(), 1);
    assert_eq!(
        report
            .find_finding_at(second.observation_key())?
            .and_then(|row| row.observation_key()),
        Some(second.observation_key())
    );
    let first_row = report.findings().first().ok_or("first row is missing")?;
    let second_row = report.findings().get(1).ok_or("second row is missing")?;
    assert_eq!(first_row.links().len(), 1);
    assert_eq!(second_row.links().len(), 1);
    let first_link = first_row.links().first().ok_or("first link is missing")?;
    let second_link = second_row.links().first().ok_or("second link is missing")?;
    assert_eq!(first_link.anchor(), second_link.anchor());
    assert_eq!(first_link.label(), second_link.label());
    let rendered = render_evidence_report(&view, EvidenceRenderScope::Private)?;
    let finding_hex = first
        .stable_id()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let reference_hex = first_reference
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert!(!rendered.contains(&finding_hex));
    assert!(!rendered.contains(&reference_hex));
    assert!(rendered.contains("coverage=complete\n"));
    assert!(!rendered.contains("coverage=unknown\n"));
    assert!(rendered.contains("coverage-scope=current-sections-only\n"));
    assert_eq!(rendered.matches("finding=").count(), 2);
    assert_eq!(
        rendered
            .matches("External evidence reference (unresolved) ")
            .count(),
        3
    );
    assert!(rendered.contains("historical-sections-omitted=0\n"));
    assert_eq!(rendered.matches("<a id=\"evidence-0\"></a>").count(), 1);
    Ok(())
}

#[test]
fn mixed_reference_rendering_keeps_links_local_without_exposing_identity_bytes()
-> Result<(), Box<dyn Error>> {
    let first_bytes = std::array::from_fn(|index| match index {
        0 => b'<',
        1 => b'"',
        2 => b']',
        3 => b'&',
        _ => 0,
    });
    let second_bytes = std::array::from_fn(|index| match index {
        0 => b'&',
        1 => b']',
        2 => b'"',
        3 => b'<',
        _ => 1,
    });
    let first = EvidenceReference::from_bytes(first_bytes);
    let second = EvidenceReference::from_bytes(second_bytes);
    let rows = [
        (stable_id(b"reserved-one")?, Some(first)),
        (stable_id(b"reserved-missing")?, None),
        (stable_id(b"reserved-two")?, Some(second)),
    ];
    let report = EvidenceReport::from_references_with_scope(&rows, EvidenceRenderScope::Private)?;
    let rendered = render_evidence_references(&rows, EvidenceRenderScope::Private)?;
    assert!(rendered.contains("coverage=unknown\n"));
    assert_eq!(report.findings().len(), 3);
    assert_eq!(
        report.findings().first().map(|row| row.links().len()),
        Some(1)
    );
    assert_eq!(
        report.findings().get(1).map(|row| row.links().len()),
        Some(0)
    );
    assert_eq!(
        report.findings().get(2).map(|row| row.links().len()),
        Some(1)
    );
    assert_eq!(report.anchors().len(), 2);
    assert_eq!(rendered.matches("](#evidence-").count(), 2);
    assert!(!rendered.contains("3c225d26"));
    assert!(!rendered.contains("265d223c"));
    assert_eq!(rendered.matches(" (unresolved)\n").count(), 2);
    assert!(!rendered.contains("0101010101010101010101010101010101010101010101010101010101010101"));
    assert!(!rendered.contains("0202020202020202020202020202020202020202020202020202020202020202"));
    assert!(rendered.contains("finding=redacted resource=unresolved evidence=lacking-evidence\n"));
    assert!(!rendered.contains("finding=010101"));
    assert!(!rendered.contains("observation-period="));
    assert!(!rendered.contains("<\" ]&"));
    Ok(())
}

#[test]
fn identical_local_resource_ids_never_infer_account_or_region_targets() -> Result<(), Box<dyn Error>>
{
    let first_reference = EvidenceReference::from_bytes([1; STABLE_ID_BYTES]);
    let (first, first_resource) =
        finding(b"same-id", first_reference, b"123456789012", "us-east-1")?;
    let (other_account, other_account_resource) =
        finding(b"same-id", first_reference, b"210987654321", "us-east-1")?;
    let (other_region, other_region_resource) =
        finding_at(b"same-id", first_reference, b"123456789012", "eu-west-1", 2)?;
    let findings = [&first, &other_account, &other_region];
    let resources = [
        first_resource,
        other_account_resource,
        other_region_resource,
    ];
    let view = view(&findings, &resources)?;
    let report = EvidenceReport::from_view_with_scope(&view, EvidenceRenderScope::Private)?;
    assert_eq!(report.findings().len(), 3);
    assert_eq!(report.anchors().len(), 1);
    for row in report.findings() {
        let link = row
            .links()
            .first()
            .ok_or("identity collision lost a link")?;
        assert_eq!(link.anchor().reference(), first_reference);
        assert_eq!(link.label().reference(), first_reference);
    }
    let rendered = render_evidence_report(&view, EvidenceRenderScope::Private)?;
    assert_eq!(rendered.matches("#evidence-").count(), 3);
    assert_eq!(rendered.matches("<a id=\"evidence-0\"></a>").count(), 1);
    Ok(())
}

proptest! {
    #[test]
    fn public_reference_projection_is_exact_and_missing_never_links(
        first in any::<[u8; STABLE_ID_BYTES]>(),
        second in any::<[u8; STABLE_ID_BYTES]>(),
    ) {
        let id_results = (
            stable_id(b"property-one"),
            stable_id(b"property-missing"),
            stable_id(b"property-two"),
        );
        let (Ok(first_id), Ok(missing_id), Ok(second_id)) = id_results else {
            return Err(proptest::test_runner::TestCaseError::fail("fixture IDs could not be built"));
        };
        let rows = [
            (first_id, Some(EvidenceReference::from_bytes(first))),
            (missing_id, None),
            (second_id, Some(EvidenceReference::from_bytes(second))),
        ];
        let result = EvidenceReport::from_references_with_scope(&rows, EvidenceRenderScope::Private);
        prop_assert!(result.is_ok());
        if let Ok(report) = result {
            prop_assert_eq!(report.findings().len(), rows.len());
            let Some(missing) = report.findings().get(1) else {
                return Err(proptest::test_runner::TestCaseError::fail("missing finding row"));
            };
            prop_assert_eq!(missing.availability(), EvidenceAvailability::Missing);
            prop_assert!(!missing.has_evidence());
            prop_assert!(missing.links().is_empty());
            let withheld_result = EvidenceReport::from_references_with_scope(
                &rows,
                EvidenceRenderScope::Withheld,
            );
            prop_assert!(withheld_result.is_ok());
            if let Ok(withheld) = withheld_result {
                prop_assert!(withheld.anchors().is_empty());
                let withheld_rows_are_redacted = withheld.findings().iter().all(|row| {
                    row.finding_id().is_none()
                        && row.observation_key().is_none()
                        && row.links().is_empty()
                });
                prop_assert!(withheld_rows_are_redacted);
                let rendered = EvidenceReport::render_references_with_scope(
                    &rows,
                    EvidenceRenderScope::Withheld,
                );
                prop_assert!(rendered.is_ok());
                if let Ok(resolved_rendered) = rendered {
                    let rendered_is_share_safe = resolved_rendered.lines().all(|line| {
                        line.starts_with("coverage-")
                            || line.starts_with("render-scope=")
                            || line.starts_with("historical-sections-")
                            || line.starts_with("coverage=")
                            || line.starts_with("finding=unidentified")
                    });
                    prop_assert!(rendered_is_share_safe);
                }
            }
            for (row, (_, reference)) in report.findings().iter().zip(rows) {
                prop_assert_eq!(row.has_evidence(), reference.is_some());
                if let Some(present_reference) = reference {
                    let Some(link) = row.links().first() else {
                        return Err(proptest::test_runner::TestCaseError::fail("linked finding has no link"));
                    };
                    prop_assert_eq!(link.anchor().reference(), present_reference);
                    prop_assert_eq!(link.label().reference(), present_reference);
                    prop_assert_eq!(report.find_anchor(present_reference), Some(link.anchor()));
                }
            }
        }
    }
}

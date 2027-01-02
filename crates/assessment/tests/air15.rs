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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EnvelopeInput, EvidenceContext,
    EvidenceReference, Finding, FindingInput, FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::action_plan::{
    ActionPlanReport, ActionScheduleInput, ActionUrgency,
};
use inventory_assessment::report::branding::{Branding, ContactDetails};
use inventory_assessment::report::compose::compose_report;
use inventory_assessment::report::filter::{LifecycleState, ReportFilter, ResourceMetadata};
use inventory_assessment::report::filter_controls::project_with_controls;
use inventory_assessment::report::html::{StandaloneHtmlError, render_standalone_html};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};

const EVIDENCE: &[u8] = b"private-bucket-source";
const INJECTED: &str = "<script>alert(\"xss & more\")</script>";
static NORMAL_RESOURCE: std::sync::LazyLock<ResourceKey> =
    std::sync::LazyLock::new(|| resource("private-bucket-name").expect("valid fixture resource"));
static NORMAL_FINDING: std::sync::LazyLock<Finding> = std::sync::LazyLock::new(|| {
    finding(EVIDENCE, b"private-bucket-name").expect("valid fixture finding")
});
static HOSTILE_RESOURCE: std::sync::LazyLock<ResourceKey> =
    std::sync::LazyLock::new(|| resource("private-bucket-name").expect("valid fixture resource"));
static HOSTILE_FINDING: std::sync::LazyLock<Finding> = std::sync::LazyLock::new(|| {
    finding(INJECTED.as_bytes(), b"private-bucket-name").expect("valid fixture finding")
});
static QUOTED_RESOURCE: std::sync::LazyLock<ResourceKey> = std::sync::LazyLock::new(|| {
    resource("private-bucket\"name").expect("valid quoted fixture resource")
});
static QUOTED_FINDING: std::sync::LazyLock<Finding> = std::sync::LazyLock::new(|| {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
            .expect("valid fixture context"),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })
    .expect("valid fixture envelope");
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"aws.\"ec2",
        rule_version: b"2",
        subject_key: b"private-bucket\"name",
        evidence_source: EVIDENCE,
        evidence_reference: EvidenceReference::from_bytes([18; 32]),
        period: 17,
        envelope,
    })
    .expect("valid quoted fixture finding")
});

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::gross_cost_finding as finding;

struct Fixture {
    view: AssessmentView<'static>,
    resource: ResourceKey,
    finding: &'static Finding,
    resource_ref: &'static ResourceKey,
}

fn fixture() -> Result<Fixture, Box<dyn Error>> {
    let resource: &'static ResourceKey = &NORMAL_RESOURCE;
    let finding: &'static Finding = &NORMAL_FINDING;
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(resource, EVIDENCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[finding],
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
        },
        &[FindingResourceBinding::new(finding, resource)],
    )?;
    Ok(Fixture {
        view: builder.finish(),
        resource: resource.clone(),
        finding,
        resource_ref: resource,
    })
}

fn policy(resource: &ResourceKey) -> RedactionPolicy<'_> {
    RedactionPolicy::new(
        std::slice::from_ref(&resource.account),
        std::slice::from_ref(&resource.id),
        &[],
    )
}

fn compose(
    fixture: &Fixture,
) -> Result<inventory_assessment::report::compose::ReportPresentation, Box<dyn Error>> {
    let metadata = [ResourceMetadata::new(&fixture.resource, None, None)];
    let template = Template::parse(&["inventory"])?;
    let presentation = compose_report(
        &fixture.view,
        &template,
        ReportFilter::default(),
        &metadata,
        &policy(&fixture.resource),
    )?;
    Ok(presentation)
}

fn actions_for(fixture: &Fixture) -> Result<ActionPlanReport, Box<dyn Error>> {
    let schedules = [ActionScheduleInput::new(
        fixture.finding.stable_id(),
        fixture.resource_ref,
        Some(ActionUrgency::Critical),
        Some(15),
    )];
    Ok(ActionPlanReport::from_view(&fixture.view, &schedules)?)
}

fn controls_for<'a>(
    fixture: &'a Fixture,
) -> Result<inventory_assessment::report::filter_controls::FilterControls<'a, 'a>, Box<dyn Error>> {
    let metadata = [ResourceMetadata::new(&fixture.resource, None, None)];
    let projection = project_with_controls(&fixture.view, ReportFilter::default(), &metadata)?;
    Ok(projection.into_parts().0)
}

fn branding_opted_in() -> Branding<'static> {
    Branding::new(
        true,
        Some("Northstar"),
        None,
        Some(ContactDetails::new(
            Some("Avery Chen"),
            Some("avery@example.invalid"),
            None,
            None,
        )),
    )
}

#[test]
fn rendered_report_is_self_contained_with_sections_anchors_windows_and_controls()
-> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &branding_opted_in(),
    )?;

    check!(document.starts_with("<!doctype html>"));
    check!(document.contains("<style>"));
    check!(document.contains("data-report=\"true\""));
    check!(document.contains("data-section-id=\"inventory\""));
    check!(document.contains("Evidence coverage partial"));
    check!(!document.contains("123456789012"));
    check!(!document.contains("private-bucket-name"));
    check!(document.contains("<td>[redacted]</td><td>us-east-1</td>"));
    check!(document.contains("<td>AWS::S3::Bucket</td><td>[redacted]</td>"));
    check!(document.contains("data-evidence-anchor=\"true\""));
    check!(document.contains("href=\"#evidence-local-0\""));
    check!(document.contains("id=\"evidence-local-0\" data-evidence-target=\"true\""));
    check!(
        document
            .contains("<a data-evidence-anchor=\"true\" href=\"#evidence-local-0\">Evidence</a>")
    );
    check!(document.contains("data-action-window=\"0-30\""));
    check!(document.contains(">Day 15 - Finding "));
    check!(document.contains("critical urgency - assess"));
    check!(document.contains("data-report-filter-controls=\"true\""));
    check!(document.contains("applyReportFilters"));
    check!(document.contains("data-filter-row=\"true\""));
    check!(document.contains("data-filter=\"account\""));
    check!(document.contains("<option value=\"us-east-1\""));
    check!(document.contains("Northstar"));
    check!(document.contains("avery@example.invalid"));
    check!(document.contains("</html>"));
    check!(inventory_assessment::report::html::external_assets_absent_in(&document));
    Ok(())
}

struct SectionFixture<'a> {
    id: &'static str,
    findings: &'a [Finding],
    resources: &'a [ResourceKey],
}

fn add_provenance_section<'a>(
    builder: &mut ViewBuilder<'a>,
    section: &SectionFixture<'a>,
) -> Result<(), Box<dyn Error>> {
    let findings: Vec<&'a Finding> = section.findings.iter().collect();
    let count = u32::try_from(section.resources.len())?;
    let mut coverage = Vec::new();
    let mut links = Vec::new();
    for resource in section.resources {
        coverage.push(ResourceCoverageEvidence::new(
            resource,
            Eligibility::Eligible,
            true,
            EVIDENCE,
        ));
        links.push((resource, EVIDENCE));
    }
    let bindings: Vec<_> = section
        .findings
        .iter()
        .zip(section.resources)
        .map(|(finding, resource)| FindingResourceBinding::new(finding, resource))
        .collect();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: section.id,
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: count,
                observed: count,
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
        &bindings,
    )?;
    Ok(())
}

fn render_provenance_sections(sections: &[SectionFixture<'_>]) -> Result<String, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    let mut ids = Vec::new();
    let mut metadata = Vec::new();
    for section in sections {
        add_provenance_section(&mut builder, section)?;
        ids.push(section.id);
        metadata.extend(
            section
                .resources
                .iter()
                .map(|resource| ResourceMetadata::new(resource, None, None)),
        );
    }
    let view = builder.finish();
    let first = sections
        .first()
        .and_then(|section| section.resources.first())
        .ok_or("a resource is required")?;
    let presentation = compose_report(
        &view,
        &Template::parse(&ids)?,
        ReportFilter::default(),
        &metadata,
        &policy(first),
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let controls = project_with_controls(&view, ReportFilter::default(), &metadata)?
        .into_parts()
        .0;
    Ok(render_standalone_html(
        &view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?)
}

fn provenance_finding(
    subject: &str,
    references: [EvidenceReference; 2],
) -> Result<Finding, Box<dyn Error>> {
    let mut log = FindingLog::new();
    for (reference, observed_at_ms) in references
        .into_iter()
        .zip([1_735_689_600_000, 1_735_689_600_001])
    {
        log.record(&Finding::new(&FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject.as_bytes(),
            evidence_source: EVIDENCE,
            evidence_reference: reference,
            period: 17,
            envelope: Envelope::new(&EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms,
                confidence_permille: 1000,
                amount_basis: AmountBasis::Gross {
                    usd_micros: 125_000_000,
                },
            })?,
        })?)?;
    }
    let [finding] = log.entries() else {
        return Err("observations must merge into one finding".into());
    };
    assert_eq!(finding.provenance().len(), 2);
    Ok(*finding)
}

fn provenance_rows(
    seeds: std::ops::Range<u8>,
) -> Result<(Vec<Finding>, Vec<ResourceKey>), Box<dyn Error>> {
    let mut findings = Vec::new();
    let mut resources = Vec::new();
    for seed in seeds {
        let name = format!("private-bucket-{seed:03}");
        let alternate = seed.saturating_add(100);
        findings.push(provenance_finding(
            &name,
            [
                EvidenceReference::from_bytes([seed; 32]),
                EvidenceReference::from_bytes([alternate; 32]),
            ],
        )?);
        resources.push(resource(&name)?);
    }
    Ok((findings, resources))
}

fn assert_ordered_targets(document: &str, count: usize) {
    let targets: Vec<_> = document
        .lines()
        .filter(|line| line.contains("data-evidence-target=\"true\""))
        .collect();
    let expected: Vec<_> = (0..count)
        .map(|id| {
            format!(
                "<div id=\"evidence-local-{id}\" data-evidence-target=\"true\">Evidence available</div>"
            )
        })
        .collect();
    assert_eq!(targets, expected);
    for id in 0..count {
        let anchor = format!("href=\"#evidence-local-{id}\"");
        assert_eq!(document.matches(&anchor).count(), 1);
    }
}

#[test]
fn findings_sharing_a_provenance_reference_render_with_their_own_ids() -> Result<(), Box<dyn Error>>
{
    let references = [
        EvidenceReference::from_bytes([7; 32]),
        EvidenceReference::from_bytes([8; 32]),
    ];
    let findings = [
        provenance_finding("private-bucket-shared-a", references)?,
        provenance_finding("private-bucket-shared-b", references)?,
    ];
    let resources = [
        resource("private-bucket-shared-a")?,
        resource("private-bucket-shared-b")?,
    ];
    let document = render_provenance_sections(&[SectionFixture {
        id: "inventory",
        findings: &findings,
        resources: &resources,
    }])?;
    assert_ordered_targets(&document, 2);
    Ok(())
}

#[test]
fn many_findings_with_two_provenance_rows_render_one_ordered_target_each()
-> Result<(), Box<dyn Error>> {
    let (findings, resources) = provenance_rows(1..65)?;
    let document = render_provenance_sections(&[SectionFixture {
        id: "inventory",
        findings: &findings,
        resources: &resources,
    }])?;
    assert_ordered_targets(&document, 64);
    Ok(())
}

#[test]
fn evidence_targets_stay_distinct_across_report_sections() -> Result<(), Box<dyn Error>> {
    let (first_findings, first_resources) = provenance_rows(1..3)?;
    let (second_findings, second_resources) = provenance_rows(3..5)?;
    let document = render_provenance_sections(&[
        SectionFixture {
            id: "inventory",
            findings: &first_findings,
            resources: &first_resources,
        },
        SectionFixture {
            id: "findings",
            findings: &second_findings,
            resources: &second_resources,
        },
    ])?;
    assert_ordered_targets(&document, 4);
    Ok(())
}

#[test]
fn unprioritized_html_actions_retain_available_schedule_metadata() -> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let controls = controls_for(&fixture)?;
    for (urgency, day, expected) in [
        (
            None,
            Some(31),
            "Day 31 - Finding 0 - unknown urgency - assess",
        ),
        (
            Some(ActionUrgency::High),
            None,
            "Unscheduled - Finding 0 - high urgency - assess",
        ),
        (
            None,
            None,
            "Unscheduled - Finding 0 - unknown urgency - assess",
        ),
    ] {
        let schedules = [ActionScheduleInput::new(
            fixture.finding.stable_id(),
            fixture.resource_ref,
            urgency,
            day,
        )];
        let actions = ActionPlanReport::from_view(&fixture.view, &schedules)?;
        let document = render_standalone_html(
            &fixture.view,
            &presentation,
            &actions,
            &controls,
            &branding_opted_in(),
        )?;
        check!(document.contains("data-unprioritized-action=\"true\" data-finding-local-id=\"0\""));
        check!(document.contains(expected));
    }
    Ok(())
}

#[test]
fn stale_views_are_rejected_after_valid_render_and_recovery_succeeds() -> Result<(), Box<dyn Error>>
{
    let other = fixture()?;
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let accepted = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(accepted.contains("</html>"));

    let stale_presentation = compose(&other)?;
    let presentation_error = render_standalone_html(
        &fixture.view,
        &stale_presentation,
        &actions,
        &controls,
        &Branding::default(),
    );
    assert_eq!(
        presentation_error,
        Err(StandaloneHtmlError::ViewPresentationMismatch)
    );
    let stale_actions = actions_for(&other)?;
    let action_error = render_standalone_html(
        &fixture.view,
        &presentation,
        &stale_actions,
        &controls,
        &Branding::default(),
    );
    assert_eq!(
        action_error,
        Err(StandaloneHtmlError::ActionPlanViewMismatch)
    );

    let recovered = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(recovered.contains("</html>"));
    check!(recovered.contains("<td>AWS::S3::Bucket</td><td>[redacted]</td>"));
    check!(!recovered.contains("private-bucket-name"));
    Ok(())
}

#[test]
fn offline_asset_check_distinguishes_local_anchors_from_network_references() {
    use inventory_assessment::report::html::external_assets_absent_in;
    assert!(external_assets_absent_in(
        "<a href = '#evidence-local-7'>here</a>"
    ));
    for external in [
        "<a href = 'https://example.invalid'>link</a>",
        "<img src='https://example.invalid/photo'>",
        "<img SRC=//example.invalid/photo>",
        "<script src = '/bundle.js'></script>",
        "<img srcset='small.png 1x, https://example.invalid/large.png 2x, data:image/png;base64,AAAA 3x'>",
        "<style>div{background:url(https://example.invalid/a)}</style>",
        "<style>@import 'https://example.invalid/a.css';</style>",
        "<base href='https://example.invalid/'>",
        "<link href=style.css>",
        "<a href=''>empty</a>",
    ] {
        assert!(!external_assets_absent_in(external), "{external}");
    }
}

#[test]
fn empty_selection_does_not_render_actions() -> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let presentation = compose_report(
        &fixture.view,
        &Template::empty(),
        ReportFilter::default(),
        &[ResourceMetadata::new(&fixture.resource, None, None)],
        &policy(&fixture.resource),
    )?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(document.contains("data-report-empty=\"true\""));
    check!(!document.contains("data-action=\"true\""));
    Ok(())
}

#[test]
fn markup_significant_characters_are_escaped_and_cannot_inject_script() -> Result<(), Box<dyn Error>>
{
    let accepted_fixture = fixture()?;
    let accepted_presentation = compose(&accepted_fixture)?;
    let accepted_actions = actions_for(&accepted_fixture)?;
    let accepted_controls = controls_for(&accepted_fixture)?;
    let accepted_document = render_standalone_html(
        &accepted_fixture.view,
        &accepted_presentation,
        &accepted_actions,
        &accepted_controls,
        &Branding::default(),
    )?;
    check!(accepted_document.contains("</html>"));

    let hostile: &'static ResourceKey = &HOSTILE_RESOURCE;
    let injected_finding: &'static Finding = &HOSTILE_FINDING;
    let coverage = [ResourceCoverageEvidence::new(
        hostile,
        Eligibility::Eligible,
        true,
        INJECTED.as_bytes(),
    )];
    let links = [(hostile, INJECTED.as_bytes())];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[injected_finding],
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
        },
        &[FindingResourceBinding::new(injected_finding, hostile)],
    )?;
    let view = builder.finish();
    let metadata = [ResourceMetadata::new(hostile, None, None)];
    let template = Template::parse(&["inventory"])?;
    let presentation = compose_report(
        &view,
        &template,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(
            std::slice::from_ref(&hostile.account),
            std::slice::from_ref(&hostile.id),
            &[INJECTED],
        ),
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let fixture = Fixture {
        view,
        resource: hostile.clone(),
        finding: injected_finding,
        resource_ref: hostile,
    };
    let controls = controls_for(&fixture)?;
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some(INJECTED), None, None),
    )?;

    check!(!document.contains("123456789012"));
    check!(!document.contains("private-bucket-name"));
    check!(document.contains("&lt;script&gt;alert(&quot;xss &amp; more&quot;)&lt;/script&gt;"));
    check!(!document.contains("<script>alert"));
    check!(inventory_assessment::report::html::external_assets_absent_in(&document));
    let recovered_document = render_standalone_html(
        &accepted_fixture.view,
        &accepted_presentation,
        &accepted_actions,
        &accepted_controls,
        &Branding::default(),
    )?;
    check!(recovered_document.contains("</html>"));
    check!(recovered_document.contains("<td>AWS::S3::Bucket</td><td>[redacted]</td>"));
    check!(!recovered_document.contains("private-bucket-name"));
    Ok(())
}

#[test]
fn empty_template_renders_a_valid_standalone_document_with_empty_state()
-> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let metadata = [ResourceMetadata::new(&fixture.resource, None, None)];
    let empty_presentation = compose_report(
        &fixture.view,
        &Template::empty(),
        ReportFilter::default(),
        &metadata,
        &policy(&fixture.resource),
    )?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let document = render_standalone_html(
        &fixture.view,
        &empty_presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;

    check!(document.starts_with("<!doctype html>"));
    check!(document.contains("data-report-empty=\"true\""));
    check!(document.contains("No report sections were selected"));
    check!(document.contains("<style>"));
    check!(document.contains("</html>"));
    check!(inventory_assessment::report::html::external_assets_absent_in(&document));
    Ok(())
}

#[test]
fn filter_selection_narrows_rendered_rows_through_the_consuming_boundary()
-> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let metadata = [ResourceMetadata::new(&fixture.resource, None, None)];
    let matching_filter = ReportFilter::new(None, Some("us-east-1"), None, None)?;
    let empty_filter = ReportFilter::new(None, Some("eu-west-3"), None, None)?;
    let matching = compose_report(
        &fixture.view,
        &Template::parse(&["inventory"])?,
        matching_filter,
        &metadata,
        &policy(&fixture.resource),
    )?;
    let empty = compose_report(
        &fixture.view,
        &Template::parse(&["inventory"])?,
        empty_filter,
        &metadata,
        &policy(&fixture.resource),
    )?;
    let actions = actions_for(&fixture)?;
    let matching_controls = project_with_controls(&fixture.view, matching_filter, &metadata)?
        .into_parts()
        .0;
    let empty_controls = project_with_controls(&fixture.view, empty_filter, &metadata)?
        .into_parts()
        .0;
    let matching_document = render_standalone_html(
        &fixture.view,
        &matching,
        &actions,
        &matching_controls,
        &Branding::default(),
    )?;
    let empty_document = render_standalone_html(
        &fixture.view,
        &empty,
        &actions,
        &empty_controls,
        &Branding::default(),
    )?;
    check!(matching_document.contains("<td>AWS::S3::Bucket</td><td>[redacted]</td>"));
    check!(matching_document.contains("<option value=\"us-east-1\" selected>us-east-1</option>"));
    check!(!matching_document.contains("private-bucket-name"));
    check!(matching_document.contains("data-action=\"true\""));
    check!(!empty_document.contains("private-bucket-name"));
    check!(!empty_document.contains("data-resource=\"true\""));
    check!(!empty_document.contains("<option value=\"us-east-1\""));
    check!(!empty_document.contains("data-action=\"true\""));
    check!(!empty_document.contains("data-action-window=\""));
    check!(empty_document.contains("data-report=\"true\""));
    Ok(())
}

#[test]
fn selected_service_and_lifecycle_filters_match_rendered_rows() -> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let service = inventory_core::inventory::ServiceId::parse("ec2")?;
    let lifecycle_value = "active\"confirmed";
    let lifecycle = LifecycleState::new(lifecycle_value)?;
    let metadata = [ResourceMetadata::new(
        &fixture.resource,
        Some(&service),
        Some(lifecycle),
    )];
    let filter = ReportFilter::new(None, None, Some("ec2"), Some(lifecycle))?;
    let presentation = compose_report(
        &fixture.view,
        &Template::parse(&["inventory"])?,
        filter,
        &metadata,
        &policy(&fixture.resource),
    )?;
    let controls = project_with_controls(&fixture.view, filter, &metadata)?
        .into_parts()
        .0;
    let actions = actions_for(&fixture)?;
    let empty_filter = ReportFilter::new(None, None, Some("rds"), Some(lifecycle))?;
    let empty_presentation = compose_report(
        &fixture.view,
        &Template::parse(&["inventory"])?,
        empty_filter,
        &metadata,
        &policy(&fixture.resource),
    )?;
    let empty_controls = project_with_controls(&fixture.view, empty_filter, &metadata)?
        .into_parts()
        .0;
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;

    check!(document.contains("data-service=\"ec2\" data-lifecycle=\"active&quot;confirmed\""));
    check!(document.contains("<option value=\"ec2\" selected>ec2</option>"));
    check!(document.contains(
        "<option value=\"active&quot;confirmed\" selected>active&quot;confirmed</option>"
    ));
    let empty_document = render_standalone_html(
        &fixture.view,
        &empty_presentation,
        &actions,
        &empty_controls,
        &Branding::default(),
    )?;
    check!(!empty_document.contains("data-resource=\"true\""));
    check!(!empty_document.contains("<option value=\"ec2\""));
    check!(!empty_document.contains("<option value=\"active&quot;confirmed\""));
    check!(!document.contains("data-lifecycle=\"active\"confirmed\""));
    check!(document.contains(
        "data-resource=\"true\" data-filter-row=\"true\" data-account=\"[redacted]\" data-region=\"us-east-1\" data-kind=\"AWS::S3::Bucket\" data-id=\"[redacted]\" data-service=\"ec2\" data-lifecycle=\"active&quot;confirmed\""
    ));
    check!(document.contains(
        "data-finding=\"true\" data-filter-row=\"true\" data-account=\"[redacted]\" data-region=\"us-east-1\" data-kind=\"AWS::S3::Bucket\" data-id=\"[redacted]\" data-service=\"ec2\" data-lifecycle=\"active&quot;confirmed\""
    ));
    Ok(())
}

#[test]
fn rule_resource_and_filter_quotes_are_escaped_without_redacting_payload()
-> Result<(), Box<dyn Error>> {
    let resource: &'static ResourceKey = &QUOTED_RESOURCE;
    let finding: &'static Finding = &QUOTED_FINDING;
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        EVIDENCE,
    )];
    let links = [(resource, EVIDENCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[finding],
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
        },
        &[FindingResourceBinding::new(finding, resource)],
    )?;
    let view = builder.finish();
    let fixture = Fixture {
        view,
        resource: resource.clone(),
        finding,
        resource_ref: resource,
    };
    let lifecycle_value = "ready\"quoted";
    let lifecycle = LifecycleState::new(lifecycle_value)?;
    let metadata = [ResourceMetadata::new(
        &fixture.resource,
        None,
        Some(lifecycle),
    )];
    let presentation = compose_report(
        &fixture.view,
        &Template::parse(&["inventory"])?,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let controls = project_with_controls(&fixture.view, ReportFilter::default(), &metadata)?
        .into_parts()
        .0;
    let actions = ActionPlanReport::from_view(&fixture.view, &[])?;
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;

    check!(document.contains("aws.&quot;ec2"));
    check!(document.contains("private-bucket&quot;name"));
    check!(document.contains("data-id=\"private-bucket&quot;name\""));
    check!(document.contains("data-lifecycle=\"ready&quot;quoted\""));
    check!(document.contains("<option value=\"ready&quot;quoted\">ready&quot;quoted</option>"));
    check!(document.contains("aws.&quot;ec2"));
    check!(!document.contains("aws.\\\"ec2"));
    check!(!document.contains("private-bucket\\\"name"));
    Ok(())
}

#[test]
fn external_asset_rejection_from_text_payload_recovers_cleanly() -> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let rejected = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some("url(https://example.invalid/logo)"), None, None),
    );
    assert_eq!(rejected, Err(StandaloneHtmlError::ExternalAssetReference));
    let recovered = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(recovered.contains("</html>"));
    Ok(())
}

#[test]
fn oversized_field_is_rejected_without_stale_partial_output() -> Result<(), Box<dyn Error>> {
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let accepted = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(accepted.contains("</html>"));
    let boundary = "x".repeat(inventory_assessment::report::html::MAX_HTML_FIELD_BYTES);
    let boundary_document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some(&boundary), None, None),
    )?;
    check!(boundary_document.contains(&format!("<p>{boundary}</p>")));
    let escaped_boundary = "\"".repeat(inventory_assessment::report::html::MAX_HTML_FIELD_BYTES);
    let escaped_boundary_document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some(&escaped_boundary), None, None),
    )?;
    check!(escaped_boundary_document.contains(&format!(
        "<p>{}</p>",
        "&quot;".repeat(escaped_boundary.len())
    )));
    let overlong = "x".repeat(inventory_assessment::report::html::MAX_HTML_FIELD_BYTES + 1);
    let document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some(&overlong), None, None),
    );
    assert_eq!(document, Err(StandaloneHtmlError::FieldTooLong));
    let next_document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::new(true, Some("valid"), None, None),
    )?;
    check!(next_document.contains("</html>"));
    let standalone_document = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &branding_opted_in(),
    )?;
    check!(standalone_document.contains("</html>"));
    Ok(())
}

#[test]
fn resource_table_distinguishes_observed_and_unconfirmed_rows() -> Result<(), Box<dyn Error>> {
    let seen = resource("seen")?;
    let unseen = resource("unseen")?;
    let coverage = [
        ResourceCoverageEvidence::new(&seen, Eligibility::Eligible, true, EVIDENCE),
        ResourceCoverageEvidence::new(&unseen, Eligibility::Eligible, false, EVIDENCE),
    ];
    let links = [(&seen, EVIDENCE), (&unseen, EVIDENCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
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
    let view = builder.finish();
    let metadata = [
        ResourceMetadata::new(&seen, None, None),
        ResourceMetadata::new(&unseen, None, None),
    ];
    let presentation = compose_report(
        &view,
        &Template::parse(&["inventory"])?,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let controls = project_with_controls(&view, ReportFilter::default(), &metadata)?
        .into_parts()
        .0;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let document = render_standalone_html(
        &view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(document.contains("<td>seen</td><td>Eligible</td><td>Observed</td>"));
    check!(document.contains(
        "<td>unseen</td><td>Eligible</td><td>Not observed (deployment not confirmed)</td>"
    ));
    Ok(())
}

#[test]
fn html_coverage_summary_preserves_defaults_and_scope_outcomes() -> Result<(), Box<dyn Error>> {
    let seen = resource("default-seen")?;
    let unseen = resource("default-unseen")?;
    let coverage = [
        ResourceCoverageEvidence::new(&seen, Eligibility::DefaultResource, true, EVIDENCE),
        ResourceCoverageEvidence::new(&unseen, Eligibility::DefaultResource, false, EVIDENCE),
    ];
    let links = [(&seen, EVIDENCE), (&unseen, EVIDENCE)];
    let make_scope = |operation| -> Result<ScopeKey, Box<dyn Error>> {
        Ok(ScopeKey::new(
            seen.account.clone(),
            seen.region.clone(),
            ServiceId::parse("ec2")?,
            OperationId::parse(operation)?,
            None,
        )?)
    };
    let complete = make_scope("DescribeInstances")?;
    let partial = make_scope("DescribeVolumes")?;
    let unavailable = make_scope("DescribeImages")?;
    let unknown = make_scope("DescribeSnapshots")?;
    let outcomes = [
        ScopeOutcomeEvidence::new(&complete, ScopeOutcome::Complete, EVIDENCE),
        ScopeOutcomeEvidence::new(&partial, ScopeOutcome::Partial, EVIDENCE),
        ScopeOutcomeEvidence::new(&unavailable, ScopeOutcome::Inaccessible, EVIDENCE),
        ScopeOutcomeEvidence::new(&unknown, ScopeOutcome::Unobserved, EVIDENCE),
    ];
    let explanations = [
        ScopeExplanation::new(ScopeOutcome::Partial, &partial, EVIDENCE, b"partial"),
        ScopeExplanation::new(
            ScopeOutcome::Inaccessible,
            &unavailable,
            EVIDENCE,
            b"unavailable",
        ),
        ScopeExplanation::new(ScopeOutcome::Unobserved, &unknown, EVIDENCE, b"unknown"),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 1,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 4 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 15,
    })?;
    let view = builder.finish();
    let metadata = [
        ResourceMetadata::new(&seen, None, None),
        ResourceMetadata::new(&unseen, None, None),
    ];
    let presentation = compose_report(
        &view,
        &Template::parse(&["inventory"])?,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let controls = project_with_controls(&view, ReportFilter::default(), &metadata)?
        .into_parts()
        .0;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let document = render_standalone_html(
        &view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(document.contains("<dt>Eligible resources</dt><dd>0 observed of 0 eligible</dd>"));
    check!(
        document.contains("<dt>Default resources</dt><dd>1 observed of 2 default resources</dd>")
    );
    check!(document.contains("<dt>Expected scopes</dt><dd>4</dd>"));
    check!(document.contains(
        "<dt>Source scope outcomes</dt><dd>Complete 1; partial 1; unavailable 1; unknown 1</dd>"
    ));
    check!(document.contains("<dt>Resources with unknown eligibility</dt><dd>0</dd>"));
    Ok(())
}

#[test]
fn report_byte_limit_rejects_output_without_stale_partial_result() -> Result<(), Box<dyn Error>> {
    let rows = inventory_assessment::evidence::view::MAX_RESOURCE_COVERAGE;
    let resources = (0..rows)
        .map(|index| {
            let prefix = format!("i-{index:04}-");
            let suffix_length = inventory_assessment::report::html::MAX_HTML_FIELD_BYTES
                .checked_sub(prefix.len())
                .ok_or("resource prefix exceeds the HTML field limit")?;
            resource(&format!("{prefix}{}", "&".repeat(suffix_length)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let resource_coverage = resources
        .iter()
        .map(|resource| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, EVIDENCE)
        })
        .collect::<Vec<_>>();
    let source_links = resources
        .iter()
        .map(|resource| (resource, EVIDENCE))
        .collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(rows)?,
            observed: u32::try_from(rows)?,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let large_view = builder.finish();
    let metadata = resources
        .iter()
        .map(|resource| ResourceMetadata::new(resource, None, None))
        .collect::<Vec<_>>();
    let large_presentation = compose_report(
        &large_view,
        &Template::parse(&["inventory"])?,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&[], &[], &[]),
    )?;
    let large_actions = ActionPlanReport::from_view(&large_view, &[])?;
    let large_controls = project_with_controls(&large_view, ReportFilter::default(), &metadata)?
        .into_parts()
        .0;
    let rejected = render_standalone_html(
        &large_view,
        &large_presentation,
        &large_actions,
        &large_controls,
        &Branding::default(),
    );
    assert_eq!(rejected, Err(StandaloneHtmlError::OutputLimit));
    let fixture = fixture()?;
    let presentation = compose(&fixture)?;
    let actions = actions_for(&fixture)?;
    let controls = controls_for(&fixture)?;
    let recovered = render_standalone_html(
        &fixture.view,
        &presentation,
        &actions,
        &controls,
        &Branding::default(),
    )?;
    check!(recovered.contains("</html>"));
    Ok(())
}

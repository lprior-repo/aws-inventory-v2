use std::error::Error;
use std::io::Read;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::action_plan::ActionPlanReport;
use inventory_assessment::report::branding::Branding;
use inventory_assessment::report::compose::compose_report;
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::pdf::{PdfError, PdfLimits, render_and_publish_pdf, render_pdf};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"synthetic://air16/report";

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(
    subject: &[u8],
    reference: u8,
    rule_id: &[u8],
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(context, coverage, reason, 1_735_689_600_000, 900, basis)?;
    Ok(Finding::new(
        rule_id,
        b"1",
        subject,
        SOURCE,
        EvidenceReference::from_bytes([reference; 32]),
        u64::from(reference),
        envelope,
    )?)
}

fn add_section<'a>(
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
        inventory_assessment::evidence::view::ScopeDenominator::Known { expected: 0 }
    } else {
        inventory_assessment::evidence::view::ScopeDenominator::Unknown
    };
    let input = SectionInput {
        id,
        status,
        findings,
        eligible_resources: inventory_assessment::evidence::view::ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: inventory_assessment::evidence::view::ResourceDenominator::Known {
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

fn findings_report_view<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [Finding],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if findings.len() > keys.len() {
        return Err("finding fixture requires a resource for every finding".into());
    }
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, SOURCE)).collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .zip(keys)
        .map(|(item, key)| FindingResourceBinding::new(item, key))
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    add_section(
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

fn presentation<'view, 'data>(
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

fn extract_text(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    Ok(pdf_extract::extract_text_from_mem(bytes)?)
}

fn assert_stale_actions_are_rejected(
    view: &AssessmentView<'_>,
    report: &inventory_assessment::report::compose::ReportPresentation,
    stale_actions: &ActionPlanReport,
) -> Result<(), Box<dyn Error>> {
    assert!(matches!(
        render_pdf(
            view,
            report,
            stale_actions,
            &Branding::default(),
            PdfLimits::default()
        ),
        Err(PdfError::ActionPlanViewMismatch)
    ));
    let directory = tempfile::tempdir()?;
    let result = render_and_publish_pdf(
        directory.path(),
        "stale-actions.pdf",
        view,
        report,
        stale_actions,
        &Branding::default(),
        PdfLimits::default(),
    );
    assert!(matches!(
        result,
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::ActionPlanViewMismatch
        ))
    ));
    assert!(std::fs::read_dir(directory.path())?.next().is_none());
    Ok(())
}

fn assert_current_action_is_rendered(
    view: &AssessmentView<'_>,
    report: &inventory_assessment::report::compose::ReportPresentation,
    actions: &ActionPlanReport,
) -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let published = render_and_publish_pdf(
        directory.path(),
        "recovered-actions.pdf",
        view,
        report,
        actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut file = published.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = extract_text(&bytes)?;
    assert!(text.contains("next action assess"));
    assert!(text.contains("unscheduled - Finding 0 - unknown urgency - assess"));
    assert!(!text.contains("unscheduled - Finding 0 - unknown urgency - refresh"));
    Ok(())
}

#[test]
fn renderer_rejects_stale_actions_for_same_finding_identity() -> Result<(), Box<dyn Error>> {
    let keys = [resource("i-action-refresh")?];
    let key = keys
        .first()
        .ok_or("stale-action fixture requires a resource")?;
    let previous_finding = finding(
        b"i-action-refresh",
        88,
        b"aws.ec2.health",
        CoverageClass::Stale,
        ReasonCode::StaleWindow,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let current_finding = finding(
        b"i-action-refresh",
        88,
        b"aws.ec2.health",
        CoverageClass::Fresh,
        ReasonCode::None,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let previous_findings = [previous_finding];
    let current_findings = [current_finding];
    let previous_view = findings_report_view(&keys, &previous_findings)?;
    let current_view = findings_report_view(&keys, &current_findings)?;
    let previous_item = previous_view
        .findings()
        .next()
        .ok_or("prior finding omitted")?;
    let current_item = current_view
        .findings()
        .next()
        .ok_or("current finding omitted")?;
    assert_eq!(previous_item.stable_id(), current_item.stable_id());
    assert_eq!(previous_item.next_action(), NextAction::Refresh);
    assert_eq!(current_item.next_action(), NextAction::Assess);
    let accounts = [AccountId::parse("123456789012")?];
    let resources = [ResourceId::parse("i-action-refresh")?];
    let metadata = [ResourceMetadata::new(key, None, None)];
    let current_report = presentation(
        &current_view,
        &["findings"],
        ReportFilter::default(),
        &metadata,
        &accounts,
        &resources,
    )?;
    let stale_actions = ActionPlanReport::from_view(&previous_view, &[])?;
    let fresh_actions = ActionPlanReport::from_view(&current_view, &[])?;
    let equivalent_findings = [current_finding];
    let equivalent_view = findings_report_view(&keys, &equivalent_findings)?;
    let equivalent_actions = ActionPlanReport::from_view(&equivalent_view, &[])?;
    assert_eq!(fresh_actions, equivalent_actions);
    assert_stale_actions_are_rejected(&current_view, &current_report, &stale_actions)?;
    assert_current_action_is_rendered(&current_view, &current_report, &fresh_actions)?;
    Ok(())
}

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
use std::io::Read;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Finding, NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::AssessmentView;
use inventory_assessment::report::action_plan::ActionPlanReport;
use inventory_assessment::report::branding::Branding;
use inventory_assessment::report::filter::{ReportFilter, ResourceMetadata};
use inventory_assessment::report::pdf::{PdfError, PdfLimits, render_and_publish_pdf, render_pdf};
use inventory_core::inventory::{AccountId, ResourceId};

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::{
    add_section16 as add_section, ec2_resource as resource, extract_text16 as extract_text,
    finding16 as finding, findings_report_view16 as findings_report_view,
    presentation16 as presentation,
};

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

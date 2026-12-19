use super::{ReportSections, SectionSelectionError};
use crate::evidence::view::{
    AssessmentView, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::template::{SectionId, Template};
use std::error::Error;

fn add_section(builder: &mut ViewBuilder<'static>, id: &'static str, status: SectionStatus) {
    let result = builder.add_section(SectionInput {
        id,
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
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 0,
    });
    assert!(result.is_ok());
}

fn view_with_sections() -> AssessmentView<'static> {
    let mut builder = ViewBuilder::new();
    add_section(&mut builder, "actions", SectionStatus::Unknown);
    add_section(&mut builder, "inventory", SectionStatus::Partial);
    add_section(&mut builder, "findings", SectionStatus::Unavailable);
    add_section(&mut builder, "executive", SectionStatus::Unknown);
    builder.finish()
}

fn view_without_actions() -> AssessmentView<'static> {
    let mut builder = ViewBuilder::new();
    add_section(&mut builder, "executive", SectionStatus::Unknown);
    add_section(&mut builder, "inventory", SectionStatus::Partial);
    add_section(&mut builder, "findings", SectionStatus::Unavailable);
    builder.finish()
}

#[test]
fn selection_preserves_requested_findings_then_inventory_order_and_replays_exactly()
-> Result<(), Box<dyn Error>> {
    let view = view_with_sections();
    let template = Template::parse(&["findings", "inventory"])?;
    let report = ReportSections::from_template(&template, &view)?;
    let selected = report.sections();
    let coverage = report.coverage();
    assert_eq!(coverage.total_sections(), 2);
    assert_eq!(coverage.complete_sections(), 0);
    assert_eq!(coverage.partial_sections(), 1);
    assert_eq!(coverage.unavailable_sections(), 1);
    assert_eq!(coverage.unknown_sections(), 0);
    assert!(!coverage.is_green());
    assert!(!report.is_green());
    let first = selected
        .first()
        .ok_or("missing selected findings section")?;
    let second = selected
        .get(1)
        .ok_or("missing selected inventory section")?;
    assert_eq!(selected.len(), 2);
    assert_eq!(first.id(), "findings");
    assert_eq!(second.id(), "inventory");
    assert!(std::ptr::eq(
        *first,
        view.section("findings")
            .ok_or("missing findings view section")?
    ));
    assert!(std::ptr::eq(
        *second,
        view.section("inventory")
            .ok_or("missing inventory view section")?
    ));

    let replay = ReportSections::from_template(&template, &view)?;
    let replay_first = replay
        .sections()
        .first()
        .ok_or("missing replay findings section")?;
    let replay_second = replay
        .sections()
        .get(1)
        .ok_or("missing replay inventory section")?;
    assert_eq!(replay.sections(), selected);
    assert!(std::ptr::eq(*replay_first, *first));
    assert!(std::ptr::eq(*replay_second, *second));
    Ok(())
}

#[test]
fn missing_after_success_is_explicit_and_neither_stale_nor_partial_results_escape()
-> Result<(), Box<dyn Error>> {
    let view = view_without_actions();
    let accepted_template = Template::parse(&["findings", "inventory"])?;
    let accepted = ReportSections::from_template(&accepted_template, &view)?;
    let unavailable_template = Template::parse(&["findings", "actions"])?;
    let unavailable = ReportSections::from_template(&unavailable_template, &view);
    assert_eq!(
        unavailable,
        Err(SectionSelectionError::UnavailableSection {
            section: SectionId::Actions
        })
    );
    let recovered = ReportSections::from_template(&accepted_template, &view)?;
    assert_eq!(recovered.sections(), accepted.sections());
    let accepted_sections = accepted.sections();
    let coverage = accepted.coverage();
    assert_eq!(coverage.total_sections(), 2);
    assert_eq!(coverage.unavailable_sections(), 1);
    assert_eq!(coverage.partial_sections(), 1);
    assert!(!coverage.is_green());
    assert!(!accepted.is_green());
    let first = accepted_sections
        .first()
        .ok_or("missing accepted findings section")?;
    let second = accepted_sections
        .get(1)
        .ok_or("missing accepted inventory section")?;
    assert_eq!(accepted_sections.len(), 2);
    assert_eq!(first.id(), "findings");
    assert_eq!(second.id(), "inventory");

    let replay = ReportSections::from_template(&accepted_template, &view)?;
    let replay_first = replay
        .sections()
        .first()
        .ok_or("missing replay findings section")?;
    let replay_second = replay
        .sections()
        .get(1)
        .ok_or("missing replay inventory section")?;
    assert_eq!(replay.sections(), accepted_sections);
    assert!(std::ptr::eq(*replay_first, *first));
    assert!(std::ptr::eq(*replay_second, *second));
    Ok(())
}

#[test]
fn empty_template_selects_nothing_without_fabricating_sections() -> Result<(), Box<dyn Error>> {
    let view = view_with_sections();
    let template = Template::empty();
    let presentation = ReportSections::from_template(&template, &view)?;
    assert!(presentation.sections().is_empty());
    assert_eq!(presentation.coverage().total_sections(), 0);
    assert_eq!(presentation.coverage().complete_sections(), 0);
    assert!(!presentation.coverage().is_green());
    assert!(!presentation.is_green());
    Ok(())
}

#[test]
fn present_unknown_view_status_is_not_treated_as_a_missing_section() -> Result<(), Box<dyn Error>> {
    let view = view_with_sections();
    let template = Template::parse(&["executive"])?;
    let presentation = ReportSections::from_template(&template, &view)?;
    let section = presentation
        .sections()
        .first()
        .ok_or("missing executive section")?;
    assert_eq!(section.status(), SectionStatus::Unknown);
    assert_eq!(presentation.coverage().unknown_sections(), 1);
    assert_eq!(presentation.coverage().unavailable_sections(), 0);
    assert!(!presentation.is_green());
    Ok(())
}

#[test]
fn selected_view_sections_keep_unverified_evidence_statuses() -> Result<(), Box<dyn Error>> {
    let view = view_with_sections();
    let template = Template::parse(&["findings", "inventory"])?;
    let selected = ReportSections::from_template(&template, &view)?;
    let findings = selected
        .sections()
        .first()
        .ok_or("missing findings section")?;
    let inventory = selected
        .sections()
        .get(1)
        .ok_or("missing inventory section")?;
    assert_eq!(findings.status(), SectionStatus::Unavailable);
    assert!(!findings.is_green());
    assert_eq!(inventory.status(), SectionStatus::Partial);
    assert!(!inventory.is_green());
    let coverage = selected.coverage();
    assert_eq!(coverage.unavailable_sections(), 1);
    assert_eq!(coverage.partial_sections(), 1);
    assert!(!coverage.is_green());
    Ok(())
}

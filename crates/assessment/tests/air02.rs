use std::error::Error;

use inventory_assessment::evidence::view::{
    AssessmentView, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::sections::{ReportSections, SectionSelectionError};
use inventory_assessment::report::template::{SectionId, Template};
use proptest::prelude::*;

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
            section: SectionId::Actions,
        })
    );
    assert_eq!(accepted.coverage().total_sections(), 2);
    let recovered = ReportSections::from_template(&accepted_template, &view)?;
    assert_eq!(recovered.sections(), accepted.sections());
    assert!(!accepted.is_green());
    let accepted_sections = accepted.sections();
    let accepted_coverage = accepted.coverage();
    assert_eq!(accepted_coverage.total_sections(), 2);
    assert_eq!(accepted_coverage.unavailable_sections(), 1);
    assert_eq!(accepted_coverage.partial_sections(), 1);
    assert!(!accepted_coverage.is_green());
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
    let presentation = ReportSections::from_template(&template, &view)?;
    let findings = presentation
        .sections()
        .first()
        .ok_or("missing findings section")?;
    let inventory = presentation
        .sections()
        .get(1)
        .ok_or("missing inventory section")?;
    assert_eq!(findings.status(), SectionStatus::Unavailable);
    assert!(!findings.is_green());
    assert_eq!(inventory.status(), SectionStatus::Partial);
    assert!(!inventory.is_green());
    let coverage = presentation.coverage();
    assert_eq!(coverage.unavailable_sections(), 1);
    assert_eq!(coverage.partial_sections(), 1);
    assert!(!coverage.is_green());
    Ok(())
}

#[test]
fn adjacent_invalid_names_are_rejected_at_the_template_boundary() {
    for name in ["executives", "inventor", "actionsx"] {
        let names = ["findings", name, "inventory"];
        assert_eq!(
            Template::parse(&names),
            Err(
                inventory_assessment::report::template::TemplateError::UnknownSection {
                    name: name.to_owned(),
                    index: 1,
                }
            )
        );
    }
}

proptest! {
    #[test]
    fn arbitrary_valid_template_orders_select_the_same_view_rows(choices in prop::collection::vec(0usize..4, 0..=4)) {
        let names = ["executive", "inventory", "findings", "actions"];
        let requested: Vec<&str> = choices.iter().map(|choice| match choice {
            0 => names[0],
            1 => names[1],
            2 => names[2],
            _ => names[3],
        }).collect();
        let template = match Template::parse(&requested) {
            Ok(template) => template,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let view = view_with_sections();
        let selected = match ReportSections::from_template(&template, &view) {
            Ok(selected) => selected,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        prop_assert_eq!(selected.sections().len(), requested.len());
        for (section, expected) in selected.sections().iter().zip(requested.iter()) {
            prop_assert_eq!(section.id(), *expected);
            let actual = view.section(expected).map(|view_section| view_section.id());
            prop_assert_eq!(actual, Some(*expected));
        }
        let coverage = selected.coverage();
        prop_assert_eq!(coverage.total_sections(), requested.len());
        prop_assert_eq!(coverage.unknown_sections(), requested.iter().filter(|name| **name == "executive" || **name == "actions").count());
        prop_assert_eq!(coverage.partial_sections(), requested.iter().filter(|name| **name == "inventory").count());
        prop_assert_eq!(coverage.unavailable_sections(), requested.iter().filter(|name| **name == "findings").count());
        prop_assert!(!coverage.is_green());
    }
}

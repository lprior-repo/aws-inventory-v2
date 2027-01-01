use std::fmt::Write;

use inventory_core::inventory::ScopeOutcome;

use crate::evidence::fact::Eligibility;

use super::super::filter::{FilterDimension, FilteredReport, FilteredSection};
use super::{FilterControls, SelectionState};

const MAX_CONTROL_HTML_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FilterControlsHtmlError {
    #[error("filter controls HTML exceeds the bounded output limit")]
    TooLarge,
    #[error("filter controls HTML allocation failed")]
    Allocation,
}

pub(super) fn render_html_drilldown(
    controls: &FilterControls<'_, '_>,
    report: Option<&FilteredReport<'_, '_>>,
) -> Result<String, FilterControlsHtmlError> {
    let mut html = String::new();
    append(
        &mut html,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Assessment report</title></head><body>",
    )?;
    append(
        &mut html,
        "<form method=\"get\" data-report-filter-controls>",
    )?;
    write_controls(&mut html, controls)?;
    append(
        &mut html,
        "<button type=\"submit\">Apply filters</button></form>",
    )?;
    if let Some(present_report) = report {
        append(&mut html, "<main data-filtered-report=\"true\">")?;
        let has_visible_rows = present_report
            .sections()
            .iter()
            .chain(present_report.historical_sections())
            .any(|section| {
                !section.resource_coverage().is_empty() || !section.scope_outcomes().is_empty()
            });
        if !has_visible_rows {
            append(
                &mut html,
                "<p data-filter-result=\"empty\">No resource or scope rows to display.</p>",
            )?;
        }
        let service_selected = controls.service().value().is_some();
        let lifecycle_selected = controls.lifecycle().value().is_some();
        let uncertain = present_report
            .unknown_resources()
            .iter()
            .map(|row| row.dimensions())
            .chain(
                present_report
                    .unknown_scopes()
                    .iter()
                    .map(|row| row.dimensions()),
            )
            .any(|dimensions| {
                (service_selected && dimensions.contains(FilterDimension::Service))
                    || (lifecycle_selected && dimensions.contains(FilterDimension::Lifecycle))
            });
        if uncertain {
            append(
                &mut html,
                "<p data-filter-uncertain=\"true\">Some retained rows have unknown metadata for selected filters and are not confirmed matches.</p>",
            )?;
        }
        if !present_report.sections().is_empty() {
            append(
                &mut html,
                "<div data-report-current=\"true\"><h1>Current results</h1>",
            )?;
            for section in present_report.sections() {
                write_section(&mut html, section)?;
            }
            append(&mut html, "</div>")?;
        }
        if !present_report.historical_sections().is_empty() {
            append(
                &mut html,
                "<div data-report-history=\"true\"><h1>Historical results (not current)</h1>",
            )?;
            for section in present_report.historical_sections() {
                write_section(&mut html, section)?;
            }
            append(&mut html, "</div>")?;
        }
        append(&mut html, "</main>")?;
    } else {
        append(
            &mut html,
            "<p data-filter-result=\"unavailable\">No results: selected filter value is unavailable.</p>",
        )?;
    }
    append(&mut html, "</body></html>")?;
    Ok(html)
}

fn write_section(
    html: &mut String,
    section: &FilteredSection<'_, '_>,
) -> Result<(), FilterControlsHtmlError> {
    append(html, "<section data-section=\"")?;
    append_escaped(html, section.id())?;
    append(html, "\"><h2>")?;
    append_escaped(html, section.id())?;
    append(html, "</h2><ul data-resources>")?;
    for item in section.resource_coverage() {
        let resource = item.resource();
        append(html, "<li data-resource-account=\"")?;
        append_escaped(html, resource.account.as_str())?;
        append(html, "\" data-resource-region=\"")?;
        append_escaped(html, resource.region.as_str())?;
        append(html, "\" data-resource-kind=\"")?;
        append_escaped(html, resource.kind.as_str())?;
        append(html, "\" data-resource-id=\"")?;
        append_escaped(html, resource.id.as_str())?;
        append(html, "\">")?;
        append_escaped(html, resource.kind.as_str())?;
        append(html, " · ")?;
        append_escaped(html, resource.id.as_str())?;
        append(html, " (")?;
        append_escaped(html, resource.account.as_str())?;
        append(html, " / ")?;
        append_escaped(html, resource.region.as_str())?;
        append(html, ") · ")?;
        append(
            html,
            match item.eligibility() {
                Eligibility::Eligible => "Eligible",
                Eligibility::DefaultResource => "Default resource",
                Eligibility::Unknown => "Unknown",
            },
        )?;
        append(html, " · ")?;
        append(
            html,
            if item.observed() {
                "Observed"
            } else {
                "Not observed (deployment not confirmed)"
            },
        )?;
        append(html, "</li>")?;
    }
    append(html, "</ul><ul data-scopes>")?;
    for item in section.scope_outcomes() {
        let scope = item.scope();
        append(html, "<li data-scope-account=\"")?;
        append_escaped(html, scope.account().as_str())?;
        append(html, "\" data-scope-region=\"")?;
        append_escaped(html, scope.region().as_str())?;
        append(html, "\" data-scope-service=\"")?;
        append_escaped(html, scope.service().as_str())?;
        append(html, "\" data-scope-operation=\"")?;
        append_escaped(html, scope.operation().as_str())?;
        if let Some(parent) = scope.parent() {
            append(html, "\" data-scope-parent-kind=\"")?;
            append_escaped(html, parent.kind.as_str())?;
            append(html, "\" data-scope-parent-id=\"")?;
            append_escaped(html, parent.id.as_str())?;
        }
        append(html, "\">")?;
        append_escaped(html, scope.service().as_str())?;
        append(html, " · ")?;
        append_escaped(html, scope.operation().as_str())?;
        append(html, " (")?;
        append_escaped(html, scope.account().as_str())?;
        append(html, " / ")?;
        append_escaped(html, scope.region().as_str())?;
        append(html, ")")?;
        if let Some(parent) = scope.parent() {
            append(html, " · ")?;
            append_escaped(html, parent.kind.as_str())?;
            append(html, " ")?;
            append_escaped(html, parent.id.as_str())?;
        }
        append(html, " · ")?;
        append(
            html,
            match item.outcome() {
                ScopeOutcome::Complete => "Complete",
                ScopeOutcome::Partial => "Partial",
                ScopeOutcome::Inaccessible => "Inaccessible",
                ScopeOutcome::Unsupported => "Unsupported",
                ScopeOutcome::Failed => "Failed",
                ScopeOutcome::Unobserved => "Unobserved (coverage unknown)",
            },
        )?;
        append(html, "</li>")?;
    }
    append(html, "</ul></section>")
}

fn write_controls(
    html: &mut String,
    controls: &FilterControls<'_, '_>,
) -> Result<(), FilterControlsHtmlError> {
    write_control(html, "account", controls.accounts(), &controls.account())?;
    write_control(html, "region", controls.regions(), &controls.region())?;
    write_control(html, "service", controls.services(), &controls.service())?;
    write_control(
        html,
        "lifecycle",
        controls.lifecycles(),
        &controls.lifecycle(),
    )
}

fn write_control(
    output: &mut String,
    dimension: &str,
    options: &[&str],
    selection: &SelectionState<'_>,
) -> Result<(), FilterControlsHtmlError> {
    let selected = selection.value();
    append(output, "<label data-filter-label=\"")?;
    append_escaped(output, dimension)?;
    append(output, "\">")?;
    append_escaped(output, dimension)?;
    append(output, "<select name=\"")?;
    append_escaped(output, dimension)?;
    append(output, "\" data-filter=\"")?;
    append_escaped(output, dimension)?;
    append(output, "\"")?;
    match selection {
        SelectionState::SelectedUnavailable(value) => {
            append(output, " data-selection-state=\"selected-unavailable\"")?;
            append(output, " data-selected-unavailable=\"")?;
            append_escaped(output, value)?;
            append(output, "\"")?;
        }
        SelectionState::Selected(_) => append(output, " data-selection-state=\"selected\"")?,
        SelectionState::Unfiltered => append(output, " data-selection-state=\"unfiltered\"")?,
    }
    append(output, ">")?;
    append(output, "<option value=\"\"")?;
    if selected.is_none() {
        append(output, " selected")?;
    }
    append(output, ">All</option>")?;
    if let Some(value) = selected.filter(|value| options.binary_search(value).is_err()) {
        write_option(output, value, true)?;
    }
    for option in options {
        write_option(output, option, selected == Some(option))?;
    }
    append(output, "</select></label>")?;
    Ok(())
}

fn write_option(
    output: &mut String,
    value: &str,
    selected: bool,
) -> Result<(), FilterControlsHtmlError> {
    append(output, "<option value=\"")?;
    append_escaped(output, value)?;
    append(output, "\"")?;
    if selected {
        append(output, " selected")?;
    }
    append(output, ">")?;
    append_escaped(output, value)?;
    append(output, "</option>")?;
    Ok(())
}

fn append_escaped(output: &mut String, value: &str) -> Result<(), FilterControlsHtmlError> {
    for character in value.chars() {
        match character {
            '&' => append(output, "&amp;")?,
            '<' => append(output, "&lt;")?,
            '>' => append(output, "&gt;")?,
            '"' => append(output, "&quot;")?,
            '\'' => append(output, "&#39;")?,
            matched_value => {
                let mut buffer = [0; 4];
                append(output, matched_value.encode_utf8(&mut buffer))?;
            }
        }
    }
    Ok(())
}

fn append(output: &mut String, value: &str) -> Result<(), FilterControlsHtmlError> {
    output
        .len()
        .checked_add(value.len())
        .filter(|len| *len <= MAX_CONTROL_HTML_BYTES)
        .ok_or(FilterControlsHtmlError::TooLarge)?;
    output
        .try_reserve(value.len())
        .map_err(|_| FilterControlsHtmlError::Allocation)?;
    output
        .write_str(value)
        .map_err(|_| FilterControlsHtmlError::Allocation)
}

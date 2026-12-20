use std::fmt::Write as _;

use crate::evidence::fact::{NextAction, StableId};
use crate::evidence::view::AssessmentView;
use crate::report::action_plan::ActionPlanReport;
use crate::report::branding::Branding;
use crate::report::compose::{EvidenceRef, EvidenceRefKind, ReportPresentation};
use crate::report::filter_controls::{FilterControls, SelectionState};

#[path = "html/decision.rs"]
mod decision;

use decision::{anchored_findings_are_linked, external_assets_absent, within_render_limit};

pub const MAX_HTML_REPORT_BYTES: usize = 8_388_608;
pub const MAX_HTML_FIELD_BYTES: usize = 1_024;

#[derive(Clone, Copy)]
struct ActionIdentity {
    id: StableId,
    local_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StandaloneHtmlError {
    #[error("standalone HTML report exceeds the bounded output limit")]
    OutputLimit,
    #[error("standalone HTML report field exceeds the bounded field limit")]
    FieldTooLong,
    #[error("standalone HTML report allocation failed")]
    Allocation,
    #[error("standalone HTML report field is malformed: {field}")]
    MalformedField { field: &'static str },
    #[error("standalone HTML report evidence anchors do not cover every finding")]
    AnchorCoverage,
    #[error("report presentation was composed from a different assessment view")]
    ViewPresentationMismatch,
    #[error("action plan was derived from a different assessment view")]
    ActionPlanViewMismatch,
    #[error("action finding identity is ambiguous in the assessment view")]
    AmbiguousAction,
}

const DOCUMENT_START: &str = concat!(
    "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n",
    "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
    "<title>Assessment report</title>\n",
);
const DOCUMENT_HEAD_END: &str = "</head>\n<body>\n";
const DOCUMENT_TAIL: &str = "</main>\n";
const DOCUMENT_END: &str = "</body>\n</html>\n";
const EMBEDDED_STYLES: &str = concat!(
    "<style>",
    "body{font:15px system-ui,sans-serif;margin:2rem;color:#17212b;background:#f7f9fb}",
    "main{max-width:80rem;margin:auto}",
    "h1{font-size:1.5rem}h2{font-size:1.2rem}.empty{color:#536579}",
    "table{border-collapse:collapse;width:100%}",
    "th,td{border:1px solid #cad4df;padding:.35rem .5rem;text-align:left;vertical-align:top;overflow-wrap:anywhere}",
    "section{background:#fff;border:1px solid #cad4df;border-radius:.4rem;padding:1rem;margin:1rem 0}",
    "</style>\n",
);
const FILTER_SCRIPT: &str = concat!(
    "<script>\n",
    "var controls=document.querySelectorAll('[data-report-filter-controls] select[data-filter]');",
    "function applyReportFilters(){var selected={};controls.forEach(function(control){selected[control.dataset.filter]=control.value;});",
    "document.querySelectorAll('[data-filter-row]').forEach(function(row){var visible=true;",
    "Object.keys(selected).forEach(function(key){if(selected[key]&&row.dataset[key]&&row.dataset[key]!==selected[key]){visible=false;}});",
    "row.hidden=!visible;});}",
    "controls.forEach(function(control){control.addEventListener('change',applyReportFilters);});document.querySelector('[data-report-filter-controls]').addEventListener('submit',function(event){event.preventDefault();applyReportFilters();});applyReportFilters();\n",
    "</script>\n",
);
const EMPTY_STATE: &str = concat!(
    "<p class=\"empty\" data-report-empty=\"true\">",
    "No report sections were selected. Choose at least one section to render.",
    "</p>\n"
);

struct BoundedHtmlWriter {
    output: String,
    error: Option<StandaloneHtmlError>,
}

impl BoundedHtmlWriter {
    fn new() -> Self {
        Self {
            output: String::new(),
            error: None,
        }
    }
}

impl std::fmt::Write for BoundedHtmlWriter {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        if self.error.is_some() {
            return Err(std::fmt::Error);
        }
        let Some(next_len) = self.output.len().checked_add(text.len()) else {
            self.error = Some(StandaloneHtmlError::OutputLimit);
            return Err(std::fmt::Error);
        };
        if !within_render_limit(next_len, MAX_HTML_REPORT_BYTES) {
            self.error = Some(StandaloneHtmlError::OutputLimit);
            return Err(std::fmt::Error);
        }
        if self.output.try_reserve(text.len()).is_err() {
            self.error = Some(StandaloneHtmlError::Allocation);
            return Err(std::fmt::Error);
        }
        self.output.push_str(text);
        Ok(())
    }
}

fn append(writer: &mut BoundedHtmlWriter, text: &str) -> Result<(), StandaloneHtmlError> {
    writer.write_str(text).map_err(|_| {
        writer
            .error
            .take()
            .unwrap_or(StandaloneHtmlError::Allocation)
    })
}

fn append_escaped(writer: &mut BoundedHtmlWriter, text: &str) -> Result<(), StandaloneHtmlError> {
    for character in text.chars() {
        match character {
            '&' => append(writer, "&amp;")?,
            '<' => append(writer, "&lt;")?,
            '>' => append(writer, "&gt;")?,
            '"' => append(writer, "&quot;")?,
            '\'' => append(writer, "&#39;")?,
            other => {
                let mut buffer = [0; 4];
                append(writer, other.encode_utf8(&mut buffer))?;
            }
        }
    }
    Ok(())
}

fn append_field(writer: &mut BoundedHtmlWriter, text: &str) -> Result<(), StandaloneHtmlError> {
    if text.len() > MAX_HTML_FIELD_BYTES {
        return Err(StandaloneHtmlError::FieldTooLong);
    }
    append_escaped(writer, text)
}

/// Deterministically renders a standalone report without performing I/O or
/// loading external assets. All projected values are escaped before markup use.
pub fn render_standalone_html(
    view: &AssessmentView<'_>,
    presentation: &ReportPresentation,
    actions: &ActionPlanReport,
    controls: &FilterControls<'_, '_>,
    branding: &Branding<'_>,
) -> Result<String, StandaloneHtmlError> {
    if !presentation.belongs_to_view(view) {
        return Err(StandaloneHtmlError::ViewPresentationMismatch);
    }
    if !actions.belongs_to_view(view) {
        return Err(StandaloneHtmlError::ActionPlanViewMismatch);
    }
    let identities = action_identities(view)?;
    let selected = selected_finding_ids(presentation, &identities)?;
    let mut writer = BoundedHtmlWriter::new();
    write_document(
        &mut writer,
        presentation,
        actions,
        controls,
        &selected,
        &identities,
        branding,
    )?;
    Ok(writer.output)
}

fn write_document(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    actions: &ActionPlanReport,
    controls: &FilterControls<'_, '_>,
    selected_findings: &[u32],
    identities: &[ActionIdentity],
    branding: &Branding<'_>,
) -> Result<(), StandaloneHtmlError> {
    append(writer, DOCUMENT_START)?;
    append(writer, EMBEDDED_STYLES)?;
    append(writer, DOCUMENT_HEAD_END)?;
    if branding.is_opted_in() {
        let input = branding.render_input();
        append(
            writer,
            "<header data-branding=\"true\"><h1>Assessment report</h1>",
        )?;
        if let Some(value) = input.organization() {
            append(writer, "<p>")?;
            append_field(writer, value)?;
            append(writer, "</p>")?;
        }
        if let Some(value) = input.logo_reference() {
            append(writer, "<p>Logo reference: ")?;
            append_field(writer, value)?;
            append(writer, "</p>")?;
        }
        if let Some(contact) = input.contact_block() {
            for value in [
                contact.name(),
                contact.email(),
                contact.phone(),
                contact.website(),
            ]
            .into_iter()
            .flatten()
            {
                append(writer, "<p>")?;
                append_field(writer, value)?;
                append(writer, "</p>")?;
            }
        }
        append(writer, "</header>\n")?;
    }
    append(writer, "<main data-report=\"true\">\n")?;
    write_evidence_targets(writer, presentation)?;
    if presentation.sections().is_empty() {
        append(writer, EMPTY_STATE)?;
    }
    for section in presentation.sections() {
        write_section(writer, presentation, section)?;
    }
    write_action_plan(writer, actions, selected_findings, identities)?;
    write_filter_controls(writer, controls, presentation)?;
    append(writer, DOCUMENT_TAIL)?;
    append(writer, FILTER_SCRIPT)?;
    append(writer, DOCUMENT_END)?;
    Ok(())
}

fn write_evidence_targets(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
) -> Result<(), StandaloneHtmlError> {
    let mut emitted = Vec::<u32>::new();
    for section in presentation.sections() {
        for finding in section.findings() {
            let safe = section
                .safe_finding(finding)
                .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
            let finding_id = finding.reference().local_id();
            let mut provenance_index = 0usize;
            for evidence in finding.evidence() {
                if presentation.evidence_kind(evidence) != Some(EvidenceRefKind::Provenance) {
                    continue;
                }
                let available =
                    provenance_reference(presentation, evidence, safe, provenance_index)?;
                provenance_index = provenance_index.saturating_add(1);
                if available {
                    let local_id = finding_id;
                    if emitted.contains(&local_id) {
                        continue;
                    }
                    emitted
                        .try_reserve(1)
                        .map_err(|_| StandaloneHtmlError::Allocation)?;
                    emitted.push(local_id);
                    append(writer, "<div id=\"evidence-local-")?;
                    write_day(writer, u64::from(local_id))?;
                    append(writer, "\" data-evidence-target=\"true\">")?;
                    append(writer, "Evidence available")?;
                    append(writer, "</div>\n")?;
                }
            }
        }
    }
    Ok(())
}

fn write_section(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
) -> Result<(), StandaloneHtmlError> {
    append(writer, "<section data-section-id=\"")?;
    append_field(writer, section.id().name())?;
    append(writer, "\"><h2>")?;
    append_escaped(writer, section.id().name())?;
    append(writer, "</h2><p data-section-evidence=\"true\">")?;
    append(
        writer,
        match section.coverage().status() {
            crate::evidence::status::SectionStatus::Complete => "Evidence coverage complete",
            crate::evidence::status::SectionStatus::Partial => "Evidence coverage partial",
            crate::evidence::status::SectionStatus::Unavailable => "Evidence unavailable",
            crate::evidence::status::SectionStatus::Unknown => "Evidence coverage unknown",
        },
    )?;
    append(writer, "</p>")?;
    write_coverage(writer, section)?;
    append(writer, "<table data-section-resources=\"")?;
    append_field(writer, section.id().name())?;
    append(
        writer,
        "\"><thead><tr><th>Account</th><th>Region</th><th>Kind</th><th>Resource</th></tr></thead><tbody>",
    )?;
    for row in section.resources() {
        let value = section
            .safe_resource(row)
            .and_then(|row| row.get("resource"))
            .ok_or(StandaloneHtmlError::MalformedField { field: "resource" })?;
        append(
            writer,
            "<tr data-resource=\"true\" data-filter-row=\"true\"",
        )?;
        write_filter_dimensions(writer, value)?;
        append(writer, "><td>")?;
        append_field(writer, json_str(value, "account", "resource.account")?)?;
        append(writer, "</td><td>")?;
        append_field(writer, json_str(value, "region", "resource.region")?)?;
        append(writer, "</td><td>")?;
        append_field(writer, json_str(value, "kind", "resource.kind")?)?;
        append(writer, "</td><td>")?;
        append_field(writer, json_str(value, "id", "resource.id")?)?;
        append(writer, "</td></tr>")?;
    }
    append(writer, "</tbody></table>")?;
    for row in section.unknown_resources() {
        append(
            writer,
            "<p data-unknown-resource=\"true\">Resource dimensions not fully known: ",
        )?;
        for (index, dimension) in row.dimensions().iter().enumerate() {
            if index > 0 {
                append(writer, ", ")?;
            }
            append(
                writer,
                match dimension {
                    crate::report::filter::FilterDimension::Account => "account",
                    crate::report::filter::FilterDimension::Region => "region",
                    crate::report::filter::FilterDimension::Service => "service",
                    crate::report::filter::FilterDimension::Lifecycle => "lifecycle",
                },
            )?;
        }
        append(writer, "</p>")?;
    }
    for row in section.unknown_scopes() {
        append(
            writer,
            "<p data-unknown-scope=\"true\">Scope dimensions not fully known: ",
        )?;
        for (index, dimension) in row.dimensions().iter().enumerate() {
            if index > 0 {
                append(writer, ", ")?;
            }
            append(
                writer,
                match dimension {
                    crate::report::filter::FilterDimension::Account => "account",
                    crate::report::filter::FilterDimension::Region => "region",
                    crate::report::filter::FilterDimension::Service => "service",
                    crate::report::filter::FilterDimension::Lifecycle => "lifecycle",
                },
            )?;
        }
        append(writer, "</p>")?;
    }
    append(writer, "<table data-section-findings=\"")?;
    append_field(writer, section.id().name())?;
    append(
        writer,
        "\"><thead><tr><th>Rule</th><th>Resource</th><th>Subject</th><th>Evidence</th></tr></thead><tbody>",
    )?;
    let mut covered = 0usize;
    let mut linked = 0usize;
    for row in section.findings() {
        let finding = section
            .safe_finding(row)
            .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
        if finding_has_renderable_anchor(presentation, row, finding)? {
            linked = linked.saturating_add(1);
        }
    }
    for row in section.findings() {
        let finding = section
            .safe_finding(row)
            .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
        append(writer, "<tr data-finding=\"true\" data-filter-row=\"true\"")?;
        if let Some(resource) = finding.get("resource") {
            if let Some(projected) = section.resources().iter().find_map(|row| {
                section
                    .safe_resource(row)
                    .and_then(|value| value.get("resource"))
                    .filter(|value| *value == resource)
            }) {
                write_filter_dimensions(writer, projected)?;
            }
        }
        append(writer, "><td>")?;
        let rule = safe_bytes_text(finding.get("rule_id"), "finding.rule_id")?;
        append_field(writer, &rule)?;
        append(writer, "</td><td>")?;
        let resource = finding
            .get("resource")
            .and_then(|value| value.get("id"))
            .and_then(serde_json::Value::as_str)
            .ok_or(StandaloneHtmlError::MalformedField {
                field: "finding.resource.id",
            })?;
        append_field(writer, resource)?;
        append(writer, "</td><td>")?;
        let subject = safe_bytes_text(finding.get("subject_key"), "finding.subject_key")?;
        append_field(writer, &subject)?;
        append(writer, "</td><td>")?;
        let mut has_anchor = false;
        let mut provenance_index = 0usize;
        for evidence in row.evidence() {
            if presentation.evidence_kind(evidence) != Some(EvidenceRefKind::Provenance) {
                continue;
            }
            let available =
                provenance_reference(presentation, evidence, finding, provenance_index)?;
            provenance_index = provenance_index.saturating_add(1);
            if available {
                append(
                    writer,
                    "<a data-evidence-anchor=\"true\" href=\"#evidence-local-",
                )?;
                write_day(writer, u64::from(row.reference().local_id()))?;
                append(writer, "\">Evidence</a>")?;
                has_anchor = true;
                covered = covered.saturating_add(1);
                break;
            }
        }
        if !has_anchor {
            append(
                writer,
                "<span data-evidence-unavailable=\"true\">Evidence reference withheld or unknown</span>",
            )?;
        }
        append(writer, "</td></tr>")?;
    }
    append(writer, "</tbody></table>")?;
    if !anchored_findings_are_linked(linked, covered) {
        return Err(StandaloneHtmlError::AnchorCoverage);
    }
    append(writer, "</section>\n")
}

fn finding_has_renderable_anchor(
    presentation: &ReportPresentation,
    row: &crate::report::compose::FindingRow,
    finding: &serde_json::Value,
) -> Result<bool, StandaloneHtmlError> {
    let mut provenance_index = 0usize;
    for evidence in row.evidence() {
        if presentation.evidence_kind(evidence) != Some(EvidenceRefKind::Provenance) {
            continue;
        }
        if provenance_reference(presentation, evidence, finding, provenance_index)? {
            return Ok(true);
        }
        provenance_index = provenance_index.saturating_add(1);
    }
    Ok(false)
}

fn write_coverage(
    writer: &mut BoundedHtmlWriter,
    section: &crate::report::compose::PresentationSection,
) -> Result<(), StandaloneHtmlError> {
    let coverage = section.coverage();
    append(writer, "<dl data-coverage=\"true\"><dt>Status</dt><dd>")?;
    append(
        writer,
        match coverage.status() {
            crate::evidence::status::SectionStatus::Unknown => "Unknown",
            crate::evidence::status::SectionStatus::Complete => "Complete",
            crate::evidence::status::SectionStatus::Partial => "Partial",
            crate::evidence::status::SectionStatus::Unavailable => "Unavailable",
        },
    )?;
    append(writer, "</dd><dt>Coverage completeness</dt><dd>")?;
    append(
        writer,
        if coverage.coverage_complete() {
            "Complete"
        } else {
            "Incomplete or unknown"
        },
    )?;
    append(writer, "</dd><dt>Eligible resources</dt><dd>")?;
    match coverage.eligible_resources() {
        crate::evidence::view::ResourceDenominator::Known { eligible, observed } => {
            write_day(writer, u64::from(observed))?;
            append(writer, " observed of ")?;
            write_day(writer, u64::from(eligible))?;
            append(writer, " eligible")?;
        }
        crate::evidence::view::ResourceDenominator::Unknown => append(writer, "Unknown")?,
    }
    append(writer, "</dd><dt>Expected scopes</dt><dd>")?;
    match coverage.expected_scopes() {
        crate::evidence::view::ScopeDenominator::Known { expected } => {
            write_day(writer, u64::from(expected))?
        }
        crate::evidence::view::ScopeDenominator::Unknown => append(writer, "Unknown")?,
    }
    append(writer, "</dd></dl>")?;
    if coverage.unknown_resources() > 0 {
        append(
            writer,
            "<p data-unknown-resources=\"true\">Unknown resource dimensions are omitted from totals.</p>",
        )?;
    }
    Ok(())
}
fn write_action_plan(
    writer: &mut BoundedHtmlWriter,
    actions: &ActionPlanReport,
    selected: &[u32],
    identities: &[ActionIdentity],
) -> Result<(), StandaloneHtmlError> {
    append(
        writer,
        "<section data-action-plan=\"true\"><h2>90-day action plan</h2>",
    )?;
    for window in actions.windows() {
        let has_selected_action = window.actions().iter().try_fold(false, |found, entry| {
            Ok::<bool, StandaloneHtmlError>(
                found || selected_action_id(entry.finding_id(), identities, selected)?.is_some(),
            )
        })?;
        if !has_selected_action {
            continue;
        }
        append(writer, "<div data-action-window=\"")?;
        write_day(writer, u64::from(window.start_day()))?;
        append(writer, "-")?;
        write_day(writer, u64::from(window.end_day()))?;
        append(writer, "\"><h3>Days ")?;
        write_day(writer, u64::from(window.start_day()))?;
        append(writer, "-")?;
        write_day(writer, u64::from(window.end_day()))?;
        append(writer, "</h3><ul>")?;
        for entry in window.actions() {
            let Some(local_id) = selected_action_id(entry.finding_id(), identities, selected)?
            else {
                continue;
            };
            append(writer, "<li data-action=\"true\" data-finding-local-id=\"")?;
            write_day(writer, u64::from(local_id))?;
            append(writer, "\">Day ")?;
            write_day(writer, u64::from(entry.day()))?;
            append(writer, " - Finding ")?;
            write_day(writer, u64::from(local_id))?;
            append(writer, " - ")?;
            append(writer, urgency_label(entry.urgency()))?;
            append(writer, " urgency - ")?;
            append(writer, action_label(entry.next_action()))?;
            append(writer, "</li>")?;
        }
        append(writer, "</ul></div>")?;
    }
    let has_selected_unprioritized =
        actions
            .unprioritized()
            .iter()
            .try_fold(false, |found, action| {
                Ok::<bool, StandaloneHtmlError>(
                    found
                        || selected_action_id(action.finding_id(), identities, selected)?.is_some(),
                )
            })?;
    if has_selected_unprioritized {
        append(
            writer,
            "<p data-unprioritized=\"true\">Unprioritized actions requiring scheduling.</p>",
        )?;
        for action in actions.unprioritized() {
            let Some(local_id) = selected_action_id(action.finding_id(), identities, selected)?
            else {
                continue;
            };
            append(
                writer,
                "<p data-unprioritized-action=\"true\" data-finding-local-id=\"",
            )?;
            write_day(writer, u64::from(local_id))?;
            append(writer, "\">")?;
            append(writer, action_label(action.next_action()))?;
            append(writer, "</p>")?;
        }
    }
    append(writer, "</section>\n")
}

fn write_filter_controls(
    writer: &mut BoundedHtmlWriter,
    controls: &FilterControls<'_, '_>,
    presentation: &ReportPresentation,
) -> Result<(), StandaloneHtmlError> {
    append(writer, "<form data-report-filter-controls=\"true\">")?;
    // Controls come from the raw view. Only serialize values also present
    // on visible, redacted rows, never an unavailable selection or hidden ID.
    let mut visible = Vec::new();
    for (dimension, options, selection) in [
        ("account", controls.accounts(), controls.account()),
        ("region", controls.regions(), controls.region()),
        ("service", controls.services(), controls.service()),
        ("lifecycle", controls.lifecycles(), controls.lifecycle()),
    ] {
        visible.clear();
        visible
            .try_reserve(options.len())
            .map_err(|_| StandaloneHtmlError::Allocation)?;
        visible.resize(options.len(), false);
        if !options.is_empty() {
            for section in presentation.sections() {
                for row in section.resources() {
                    if let Some(value) = section
                        .safe_resource(row)
                        .and_then(|row| row.get("resource"))
                        .and_then(|resource| resource.get(dimension))
                        .and_then(serde_json::Value::as_str)
                        && let Ok(index) = options.binary_search(&value)
                        && let Some(flag) = visible.get_mut(index)
                    {
                        *flag = true;
                    }
                }
            }
        }
        write_control(writer, dimension, options, selection, &visible)?;
    }
    append(
        writer,
        "<button type=\"submit\">Apply filters</button></form>\n",
    )
}

fn write_control(
    writer: &mut BoundedHtmlWriter,
    dimension: &str,
    options: &[&str],
    selection: SelectionState<'_>,
    visible: &[bool],
) -> Result<(), StandaloneHtmlError> {
    let selected = selection.value().filter(|value| {
        options
            .binary_search(value)
            .ok()
            .and_then(|index| visible.get(index))
            == Some(&true)
    });
    append(writer, "<label data-filter-label=\"")?;
    append(writer, dimension)?;
    append(writer, "\">")?;
    append(writer, dimension)?;
    append(writer, " <select name=\"")?;
    append(writer, dimension)?;
    append(writer, "\" data-filter=\"")?;
    append(writer, dimension)?;
    append(writer, "\">")?;
    append(writer, "<option value=\"\"")?;
    if selected.is_none() {
        append(writer, " selected")?;
    }
    append(writer, ">All</option>")?;
    for (option, shown) in options.iter().zip(visible) {
        if *shown {
            write_option(writer, option, selected == Some(option))?;
        }
    }
    append(writer, "</select></label>")
}

fn write_option(
    writer: &mut BoundedHtmlWriter,
    value: &str,
    selected: bool,
) -> Result<(), StandaloneHtmlError> {
    append(writer, "<option value=\"")?;
    append_field(writer, value)?;
    append(writer, "\"")?;
    if selected {
        append(writer, " selected")?;
    }
    append(writer, ">")?;
    append_field(writer, value)?;
    append(writer, "</option>")
}

fn write_filter_dimensions(
    writer: &mut BoundedHtmlWriter,
    resource: &serde_json::Value,
) -> Result<(), StandaloneHtmlError> {
    for (attribute, field) in [
        ("account", "account"),
        ("region", "region"),
        ("service", "service"),
        ("lifecycle", "lifecycle"),
    ] {
        append(writer, " data-")?;
        append(writer, attribute)?;
        append(writer, "=\"")?;
        if let Some(value) = resource.get(field).and_then(serde_json::Value::as_str) {
            append_field(writer, value)?;
        }
        append(writer, "\"")?;
    }
    Ok(())
}

fn json_str<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
    error_field: &'static str,
) -> Result<&'a str, StandaloneHtmlError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .ok_or(StandaloneHtmlError::MalformedField { field: error_field })
}

fn safe_bytes_text(
    value: Option<&serde_json::Value>,
    field: &'static str,
) -> Result<String, StandaloneHtmlError> {
    let values = value
        .and_then(serde_json::Value::as_array)
        .ok_or(StandaloneHtmlError::MalformedField { field })?;
    if values.len() > MAX_HTML_FIELD_BYTES {
        return Err(StandaloneHtmlError::FieldTooLong);
    }
    let mut text = String::new();
    text.try_reserve(values.len().saturating_mul(4))
        .map_err(|_| StandaloneHtmlError::Allocation)?;
    for value in values {
        let byte = value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(StandaloneHtmlError::MalformedField { field })?;
        if byte.is_ascii_graphic() || byte == b' ' {
            text.push(char::from(byte));
        } else {
            write!(&mut text, "\\x{byte:02X}").map_err(|_| StandaloneHtmlError::Allocation)?;
        }
    }
    Ok(text)
}

fn provenance_reference(
    presentation: &ReportPresentation,
    evidence: &EvidenceRef,
    finding: &serde_json::Value,
    provenance_index: usize,
) -> Result<bool, StandaloneHtmlError> {
    let Some(resolved) = presentation.resolve_evidence(evidence) else {
        return Ok(false);
    };
    let provenance = finding
        .get("provenance")
        .and_then(serde_json::Value::as_array)
        .ok_or(StandaloneHtmlError::MalformedField {
            field: "finding.provenance",
        })?;
    let item = provenance
        .get(provenance_index)
        .ok_or(StandaloneHtmlError::MalformedField {
            field: "finding.provenance",
        })?;
    let resolved_provenance = resolved
        .get("provenance")
        .and_then(serde_json::Value::as_array)
        .ok_or(StandaloneHtmlError::MalformedField {
            field: "resolved_finding.provenance",
        })?;
    if resolved_provenance.get(provenance_index) != Some(item) {
        return Err(StandaloneHtmlError::MalformedField {
            field: "resolved_finding.provenance",
        });
    }
    Ok(true)
}

fn action_identities(
    view: &AssessmentView<'_>,
) -> Result<Vec<ActionIdentity>, StandaloneHtmlError> {
    let mut identities = Vec::new();
    identities
        .try_reserve_exact(view.findings().count())
        .map_err(|_| StandaloneHtmlError::Allocation)?;
    for (index, finding) in view.findings().enumerate() {
        let local_id = u32::try_from(index).map_err(|_| StandaloneHtmlError::MalformedField {
            field: "report_local_id",
        })?;
        identities.push(ActionIdentity {
            id: finding.stable_id(),
            local_id,
        });
    }
    identities.sort_unstable_by_key(|identity| (identity.id, identity.local_id));
    Ok(identities)
}

fn selected_finding_ids(
    presentation: &ReportPresentation,
    identities: &[ActionIdentity],
) -> Result<Vec<u32>, StandaloneHtmlError> {
    let mut selected = Vec::new();
    let count = presentation
        .sections()
        .iter()
        .try_fold(0usize, |total, section| {
            total
                .checked_add(section.findings().len())
                .ok_or(StandaloneHtmlError::Allocation)
        })?;
    selected
        .try_reserve_exact(count)
        .map_err(|_| StandaloneHtmlError::Allocation)?;
    for section in presentation.sections() {
        for row in section.findings() {
            let finding = section
                .safe_finding(row)
                .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
            if let Some(local_id) = report_local_id(finding, identities)? {
                selected.push(local_id);
            }
        }
    }
    selected.sort_unstable();
    selected.dedup();
    Ok(selected)
}

fn report_local_id(
    value: &serde_json::Value,
    identities: &[ActionIdentity],
) -> Result<Option<u32>, StandaloneHtmlError> {
    if value.get("report_local_id").is_some() {
        return value
            .get("report_local_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .map(Some)
            .ok_or(StandaloneHtmlError::MalformedField {
                field: "report_local_id",
            });
    }
    let stable = value
        .get("stable_id")
        .and_then(serde_json::Value::as_array)
        .filter(|bytes| bytes.len() == crate::evidence::fact::STABLE_ID_BYTES)
        .ok_or(StandaloneHtmlError::MalformedField { field: "stable_id" })?;
    let mut bytes = [0u8; crate::evidence::fact::STABLE_ID_BYTES];
    for (index, value) in stable.iter().enumerate() {
        bytes[index] = value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(StandaloneHtmlError::MalformedField { field: "stable_id" })?;
    }
    let mut matched = identities
        .iter()
        .filter(|identity| identity.id.as_bytes() == &bytes);
    let local_id = matched.next().map(|identity| identity.local_id).ok_or(
        StandaloneHtmlError::MalformedField {
            field: "report_local_id",
        },
    )?;
    Ok(Some(local_id))
}

fn selected_action_id(
    finding_id: StableId,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<Option<u32>, StandaloneHtmlError> {
    let first = identities.partition_point(|identity| identity.id < finding_id);
    if !identities
        .get(first)
        .is_some_and(|identity| identity.id == finding_id)
    {
        return Err(StandaloneHtmlError::AmbiguousAction);
    }
    let mut position = first;
    let mut selected_id = None;
    let mut count = 0usize;
    while let Some(identity) = identities
        .get(position)
        .filter(|identity| identity.id == finding_id)
    {
        if selected.binary_search(&identity.local_id).is_ok() {
            count = count
                .checked_add(1)
                .ok_or(StandaloneHtmlError::AmbiguousAction)?;
            selected_id = Some(
                selected_id.map_or(identity.local_id, |prior: u32| prior.min(identity.local_id)),
            );
        }
        position = position
            .checked_add(1)
            .ok_or(StandaloneHtmlError::AmbiguousAction)?;
    }
    if count == 0 {
        return Ok(None);
    }
    if count > 1 {
        return Err(StandaloneHtmlError::AmbiguousAction);
    }
    Ok(selected_id)
}

fn write_day(writer: &mut BoundedHtmlWriter, day: u64) -> Result<(), StandaloneHtmlError> {
    let mut buffer = [0u8; 20];
    let mut cursor = buffer.len();
    let mut value = day;
    loop {
        cursor -= 1;
        buffer[cursor] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let digits =
        std::str::from_utf8(&buffer[cursor..]).map_err(|_| StandaloneHtmlError::Allocation)?;
    append(writer, digits)
}

fn urgency_label(urgency: crate::report::action_plan::ActionUrgency) -> &'static str {
    match urgency {
        crate::report::action_plan::ActionUrgency::Critical => "critical",
        crate::report::action_plan::ActionUrgency::High => "high",
        crate::report::action_plan::ActionUrgency::Medium => "medium",
        crate::report::action_plan::ActionUrgency::Low => "low",
    }
}

fn action_label(action: NextAction) -> &'static str {
    match action {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect missing evidence",
        NextAction::RestoreAccess => "restore access",
        NextAction::ReviewRule => "review rule",
        NextAction::ReviewSuppression => "review suppression",
        NextAction::ReviewEligibility => "review eligibility",
        NextAction::ResolveScope => "resolve scope",
    }
}

/// Checks generated or supplied markup for external asset references.
pub fn external_assets_absent_in(document: &str) -> bool {
    let bytes = document.as_bytes();
    let mut cursor = 0usize;
    let mut no_src = true;
    let mut no_href_network = true;
    let mut in_tag = false;
    while cursor < bytes.len() {
        let remaining = &bytes[cursor..];
        if bytes[cursor] == b'<' {
            in_tag = true;
        }
        if bytes[cursor] == b'>' {
            in_tag = false;
        }
        let is_src = in_tag
            && remaining.len() >= 3
            && remaining[..3].eq_ignore_ascii_case(b"src")
            && cursor > 0
            && (bytes[cursor - 1].is_ascii_whitespace() || bytes[cursor - 1] == b'<');
        if is_src {
            let mut value = cursor + 3;
            while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                value += 1;
            }
            if value < bytes.len() && bytes[value] == b'=' {
                no_src = false;
            }
        }
        let is_href = in_tag
            && remaining.len() >= 4
            && remaining[..4].eq_ignore_ascii_case(b"href")
            && cursor > 0
            && (bytes[cursor - 1].is_ascii_whitespace() || bytes[cursor - 1] == b'<');
        if is_href {
            let mut value = cursor + 4;
            while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                value += 1;
            }
            if bytes.get(value) == Some(&b'=') {
                value += 1;
                while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                    value += 1;
                }
                let Some(&quote) = bytes.get(value) else {
                    return false;
                };
                let start = if quote == b'\'' || quote == b'"' {
                    value + 1
                } else {
                    value
                };
                let end = if quote == b'\'' || quote == b'"' {
                    bytes[start..]
                        .iter()
                        .position(|byte| *byte == quote)
                        .map_or(bytes.len(), |offset| start + offset)
                } else {
                    bytes[start..]
                        .iter()
                        .position(|byte| byte.is_ascii_whitespace() || *byte == b'>')
                        .map_or(bytes.len(), |offset| start + offset)
                };
                let target = &bytes[start..end];
                let local_anchor = target.first() == Some(&b'#')
                    && target.len() > 1
                    && target[1..]
                        .iter()
                        .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_');
                if !local_anchor {
                    no_href_network = false;
                }
            }
        }
        cursor += 1;
    }
    external_assets_absent(!no_src, !no_href_network)
        && !contains_ascii_case_insensitive(bytes, b"url(http")
        && !contains_ascii_case_insensitive(bytes, b"url(https")
        && !contains_ascii_case_insensitive(bytes, b"url(//")
        && !contains_ascii_case_insensitive(bytes, b"@import")
        && !contains_ascii_case_insensitive(bytes, b"<base")
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

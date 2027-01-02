use std::fmt::Write as _;

use crate::evidence::fact::{Eligibility, StableId};
use crate::evidence::view::AssessmentView;
use crate::report::action_plan::ActionPlanReport;
use crate::report::branding::Branding;
use crate::report::compose::{
    EvidenceRef, EvidenceRefKind, FindingRow, PresentationSection, ReportPresentation,
};
use crate::report::filter_controls::{FilterControls, SelectionState};

#[path = "html/assets.rs"]
mod assets;
#[path = "html/decision.rs"]
mod decision;

pub use assets::external_assets_absent_in;
use decision::within_render_limit;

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
    #[error("standalone HTML report action entries do not match selected findings")]
    ActionCoverage,
    #[error("standalone HTML report contains an external asset reference")]
    ExternalAssetReference,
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
    "Object.keys(selected).forEach(function(key){if(selected[key]&&row.dataset[key]!==selected[key]){visible=false;}});",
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
        match decision::escape_code(u32::from(character)) {
            1 => append(writer, "&amp;")?,
            2 => append(writer, "&lt;")?,
            3 => append(writer, "&gt;")?,
            4 => append(writer, "&quot;")?,
            5 => append(writer, "&#39;")?,
            _ => {
                let mut buffer = [0; 4];
                append(writer, character.encode_utf8(&mut buffer))?;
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
        HtmlDocument {
            presentation,
            actions,
            controls,
            selected_findings: &selected,
            identities: &identities,
            branding,
        },
    )?;
    if !external_assets_absent_in(&writer.output) {
        return Err(StandaloneHtmlError::ExternalAssetReference);
    }
    Ok(writer.output)
}

struct HtmlDocument<'a, 'data, 'selection, 'brand> {
    presentation: &'a ReportPresentation,
    actions: &'a ActionPlanReport,
    controls: &'a FilterControls<'data, 'selection>,
    selected_findings: &'a [u32],
    identities: &'a [ActionIdentity],
    branding: &'a Branding<'brand>,
}

fn write_document(
    writer: &mut BoundedHtmlWriter,
    document: HtmlDocument<'_, '_, '_, '_>,
) -> Result<(), StandaloneHtmlError> {
    let HtmlDocument {
        presentation,
        actions,
        controls,
        selected_findings,
        identities,
        branding,
    } = document;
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
    for section in presentation.sections() {
        write_section_evidence_targets(writer, presentation, section)?;
    }
    Ok(())
}

fn write_section_evidence_targets(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
) -> Result<(), StandaloneHtmlError> {
    for finding in section.findings() {
        write_one_finding_evidence_targets(writer, presentation, section, finding)?;
    }
    Ok(())
}

fn write_one_finding_evidence_targets(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
    finding: &crate::report::compose::FindingRow,
) -> Result<(), StandaloneHtmlError> {
    let safe = section
        .safe_finding(finding)
        .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
    let finding_id = finding.reference().local_id();
    let available = finding
        .evidence()
        .iter()
        .filter(|evidence| {
            presentation.evidence_kind(evidence) == Some(EvidenceRefKind::Provenance)
        })
        .enumerate()
        .map(|(index, evidence)| {
            provenance_reference(
                presentation,
                ProvenanceContext {
                    section,
                    row: finding,
                },
                evidence,
                safe,
                index,
            )
        });
    write_finding_evidence_targets(writer, finding_id, available)
}

fn write_finding_evidence_targets(
    writer: &mut BoundedHtmlWriter,
    finding_id: u32,
    available: impl IntoIterator<Item = Result<bool, StandaloneHtmlError>>,
) -> Result<(), StandaloneHtmlError> {
    let mut emitted = false;
    for result in available {
        if result? && !emitted {
            append(writer, "<div id=\"evidence-local-")?;
            write_day(writer, u64::from(finding_id))?;
            append(writer, "\" data-evidence-target=\"true\">")?;
            append(writer, "Evidence available")?;
            append(writer, "</div>\n")?;
            emitted = true;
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
        "\"><thead><tr><th>Account</th><th>Region</th><th>Kind</th><th>Resource</th><th>Eligibility</th><th>Observation</th></tr></thead><tbody>",
    )?;
    for row in section.resources() {
        write_resource_row(writer, presentation, section, row)?;
    }
    append(writer, "</tbody></table>")?;
    for row in section.unknown_resources() {
        append(
            writer,
            "<p data-unknown-resource=\"true\">Resource dimensions not fully known: ",
        )?;
        write_unknown_dimensions(writer, row.dimensions())?;
        append(writer, "</p>")?;
    }
    for row in section.unknown_scopes() {
        append(
            writer,
            "<p data-unknown-scope=\"true\">Scope dimensions not fully known: ",
        )?;
        write_unknown_dimensions(writer, row.dimensions())?;
        append(writer, "</p>")?;
    }
    append(writer, "<table data-section-findings=\"")?;
    append_field(writer, section.id().name())?;
    append(
        writer,
        "\"><thead><tr><th>Rule</th><th>Resource</th><th>Subject</th><th>Evidence</th></tr></thead><tbody>",
    )?;
    for row in section.findings() {
        write_finding_row(writer, presentation, section, row)?;
    }
    append(writer, "</tbody></table>")?;
    append(writer, "</section>\n")
}

fn write_resource_row(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
    row: &crate::report::compose::ResourceRow,
) -> Result<(), StandaloneHtmlError> {
    let value = section
        .safe_resource(row)
        .and_then(|item_row| item_row.get("resource"))
        .ok_or(StandaloneHtmlError::MalformedField { field: "resource" })?;
    append(
        writer,
        "<tr data-resource=\"true\" data-filter-row=\"true\"",
    )?;
    write_filter_dimensions(writer, value, presentation, row.reference())?;
    append(writer, "><td>")?;
    append_field(writer, json_str(value, "account", "resource.account")?)?;
    append(writer, "</td><td>")?;
    append_field(writer, json_str(value, "region", "resource.region")?)?;
    append(writer, "</td><td>")?;
    append_field(writer, json_str(value, "kind", "resource.kind")?)?;
    append(writer, "</td><td>")?;
    append_field(writer, json_str(value, "id", "resource.id")?)?;
    append(writer, "</td><td>")?;
    append(
        writer,
        match row.eligibility() {
            Eligibility::Eligible => "Eligible",
            Eligibility::DefaultResource => "Default resource",
            Eligibility::Unknown => "Unknown",
        },
    )?;
    append(writer, "</td><td>")?;
    append(
        writer,
        if row.observed() {
            "Observed"
        } else {
            "Not observed (deployment not confirmed)"
        },
    )?;
    append(writer, "</td></tr>")
}

fn write_finding_row(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
    row: &crate::report::compose::FindingRow,
) -> Result<(), StandaloneHtmlError> {
    let finding = section
        .safe_finding(row)
        .ok_or(StandaloneHtmlError::MalformedField { field: "finding" })?;
    append(writer, "<tr data-finding=\"true\" data-filter-row=\"true\"")?;
    if let Some(resource) = presentation
        .resolve_resource(row.resource())
        .and_then(|value| value.get("resource"))
    {
        write_filter_dimensions(writer, resource, presentation, row.resource())?;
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
    if write_evidence_anchor(writer, presentation, section, row, finding)? {
        append(writer, "</td></tr>")
    } else {
        append(
            writer,
            "<span data-evidence-unavailable=\"true\">Evidence reference withheld or unknown</span>",
        )?;
        append(writer, "</td></tr>")
    }
}

fn write_evidence_anchor(
    writer: &mut BoundedHtmlWriter,
    presentation: &ReportPresentation,
    section: &crate::report::compose::PresentationSection,
    row: &crate::report::compose::FindingRow,
    finding: &serde_json::Value,
) -> Result<bool, StandaloneHtmlError> {
    let mut provenance_index = 0usize;
    for evidence in row.evidence() {
        if presentation.evidence_kind(evidence) != Some(EvidenceRefKind::Provenance) {
            continue;
        }
        let available = provenance_reference(
            presentation,
            ProvenanceContext { section, row },
            evidence,
            finding,
            provenance_index,
        )?;
        provenance_index = provenance_index.saturating_add(1);
        if available {
            append(
                writer,
                "<a data-evidence-anchor=\"true\" href=\"#evidence-local-",
            )?;
            write_day(writer, u64::from(row.reference().local_id()))?;
            append(writer, "\">Evidence</a>")?;
            return Ok(true);
        }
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
    write_resource_denominator(writer, coverage.eligible_resources(), " eligible")?;
    append(writer, "</dd><dt>Default resources</dt><dd>")?;
    write_resource_denominator(writer, coverage.default_resources(), " default resources")?;
    append(writer, "</dd><dt>Expected scopes</dt><dd>")?;
    write_scope_denominator(writer, coverage.expected_scopes())?;
    write_scope_counts(writer, coverage.scope_counts())?;
    append(
        writer,
        "</dd><dt>Resources with unknown eligibility</dt><dd>",
    )?;
    write_day(writer, u64::from(coverage.unknown_resources()))?;
    append(writer, "</dd></dl>")?;
    if coverage.unknown_resources() > 0 {
        append(
            writer,
            "<p data-unknown-resources=\"true\">Unknown resource eligibility is not counted in known totals.</p>",
        )?;
    }
    Ok(())
}

fn write_resource_denominator(
    writer: &mut BoundedHtmlWriter,
    denominator: crate::evidence::view::ResourceDenominator,
    suffix: &str,
) -> Result<(), StandaloneHtmlError> {
    match denominator {
        crate::evidence::view::ResourceDenominator::Known { eligible, observed } => {
            write_day(writer, u64::from(observed))?;
            append(writer, " observed of ")?;
            write_day(writer, u64::from(eligible))?;
            append(writer, suffix)?;
        }
        crate::evidence::view::ResourceDenominator::Unknown => append(writer, "Unknown")?,
    }
    Ok(())
}

fn write_scope_denominator(
    writer: &mut BoundedHtmlWriter,
    denominator: crate::evidence::view::ScopeDenominator,
) -> Result<(), StandaloneHtmlError> {
    match denominator {
        crate::evidence::view::ScopeDenominator::Known { expected } => {
            write_day(writer, u64::from(expected))?
        }
        crate::evidence::view::ScopeDenominator::Unknown => append(writer, "Unknown")?,
    }
    Ok(())
}

fn write_scope_counts(
    writer: &mut BoundedHtmlWriter,
    counts: (u32, u32, u32, u32),
) -> Result<(), StandaloneHtmlError> {
    let (complete, partial, unavailable, unknown) = counts;
    append(writer, "</dd><dt>Source scope outcomes</dt><dd>Complete ")?;
    write_day(writer, u64::from(complete))?;
    append(writer, "; partial ")?;
    write_day(writer, u64::from(partial))?;
    append(writer, "; unavailable ")?;
    write_day(writer, u64::from(unavailable))?;
    append(writer, "; unknown ")?;
    write_day(writer, u64::from(unknown))
}

fn write_action_plan(
    writer: &mut BoundedHtmlWriter,
    actions: &ActionPlanReport,
    selected: &[u32],
    identities: &[ActionIdentity],
) -> Result<(), StandaloneHtmlError> {
    let mut expected_entries = 0usize;
    let mut rendered_entries = 0usize;
    append(
        writer,
        "<section data-action-plan=\"true\"><h2>90-day action plan</h2>",
    )?;
    for window in actions.windows() {
        let selected_count = window.actions().iter().try_fold(0usize, |count, entry| {
            let resolved_selected =
                selected_action_id(&entry.finding_id(), identities, selected)?.is_some();
            count
                .checked_add(usize::from(resolved_selected))
                .ok_or(StandaloneHtmlError::ActionCoverage)
        })?;
        expected_entries = expected_entries
            .checked_add(selected_count)
            .ok_or(StandaloneHtmlError::ActionCoverage)?;
        if selected_count == 0 {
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
            rendered_entries =
                write_window_action(writer, entry, identities, selected, rendered_entries)?;
        }
        append(writer, "</ul></div>")?;
    }
    let unprioritized_count =
        actions
            .unprioritized()
            .iter()
            .try_fold(0usize, |count, action| {
                let inner_selected =
                    selected_action_id(&action.finding_id(), identities, selected)?.is_some();
                count
                    .checked_add(usize::from(inner_selected))
                    .ok_or(StandaloneHtmlError::ActionCoverage)
            })?;
    expected_entries = expected_entries
        .checked_add(unprioritized_count)
        .ok_or(StandaloneHtmlError::ActionCoverage)?;
    let has_selected_unprioritized = unprioritized_count != 0;
    if has_selected_unprioritized {
        append(
            writer,
            "<p data-unprioritized=\"true\">Unprioritized actions requiring scheduling.</p>",
        )?;
        for action in actions.unprioritized() {
            rendered_entries =
                write_unprioritized_action(writer, action, identities, selected, rendered_entries)?;
        }
    }
    if !decision::window_entries_rendered(expected_entries, rendered_entries) {
        return Err(StandaloneHtmlError::ActionCoverage);
    }
    append(writer, "</section>\n")
}

fn write_window_action(
    writer: &mut BoundedHtmlWriter,
    entry: &crate::report::action_plan::ActionWindowEntry,
    identities: &[ActionIdentity],
    selected: &[u32],
    rendered_entries: usize,
) -> Result<usize, StandaloneHtmlError> {
    let Some(local_id) = selected_action_id(&entry.finding_id(), identities, selected)? else {
        return Ok(rendered_entries);
    };
    append(writer, "<li data-action=\"true\" data-finding-local-id=\"")?;
    write_day(writer, u64::from(local_id))?;
    append(writer, "\">Day ")?;
    write_day(writer, u64::from(entry.day()))?;
    append(writer, " - Finding ")?;
    write_day(writer, u64::from(local_id))?;
    append(writer, " - ")?;
    append(writer, crate::report::urgency_label(entry.urgency()))?;
    append(writer, " urgency - ")?;
    append(writer, crate::report::action_label(entry.next_action()))?;
    append(writer, "</li>")?;
    rendered_entries
        .checked_add(1)
        .ok_or(StandaloneHtmlError::ActionCoverage)
}

fn write_unprioritized_action(
    writer: &mut BoundedHtmlWriter,
    action: &crate::report::action_plan::UnprioritizedActionReport,
    identities: &[ActionIdentity],
    selected: &[u32],
    rendered_entries: usize,
) -> Result<usize, StandaloneHtmlError> {
    let Some(local_id) = selected_action_id(&action.finding_id(), identities, selected)? else {
        return Ok(rendered_entries);
    };
    append(
        writer,
        "<p data-unprioritized-action=\"true\" data-finding-local-id=\"",
    )?;
    write_day(writer, u64::from(local_id))?;
    append(writer, "\">")?;
    if let Some(day) = action.day() {
        append(writer, "Day ")?;
        write_day(writer, u64::from(day))?;
    } else {
        append(writer, "Unscheduled")?;
    }
    append(writer, " - Finding ")?;
    write_day(writer, u64::from(local_id))?;
    append(writer, " - ")?;
    append(
        writer,
        action
            .urgency()
            .map_or("unknown", crate::report::urgency_label),
    )?;
    append(writer, " urgency - ")?;
    append(writer, crate::report::action_label(action.next_action()))?;
    append(writer, "</p>")?;
    rendered_entries
        .checked_add(1)
        .ok_or(StandaloneHtmlError::ActionCoverage)
}

fn write_filter_controls(
    writer: &mut BoundedHtmlWriter,
    controls: &FilterControls<'_, '_>,
    presentation: &ReportPresentation,
) -> Result<(), StandaloneHtmlError> {
    append(writer, "<form data-report-filter-controls=\"true\">")?;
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
                    let value = match dimension {
                        "service" | "lifecycle" => {
                            presentation.filter_value(row.reference(), dimension)
                        }
                        _ => section
                            .safe_resource(row)
                            .and_then(|item_row| item_row.get("resource"))
                            .and_then(|resource| resource.get(dimension))
                            .and_then(serde_json::Value::as_str),
                    };
                    if let Some(present_value) = value
                        && let Ok(index) = options.binary_search(&present_value)
                        && let Some(flag) = visible.get_mut(index)
                    {
                        *flag = true;
                    }
                }
                for row in section.findings() {
                    let value = match dimension {
                        "service" | "lifecycle" => {
                            presentation.filter_value(row.resource(), dimension)
                        }
                        _ => presentation
                            .resolve_resource(row.resource())
                            .and_then(|resource| resource.get("resource"))
                            .and_then(|resource| resource.get(dimension))
                            .and_then(serde_json::Value::as_str),
                    };
                    if let Some(present_value) = value
                        && let Ok(index) = options.binary_search(&present_value)
                        && let Some(flag) = visible.get_mut(index)
                    {
                        *flag = true;
                    }
                }
            }
        }
        write_control(writer, dimension, options, &selection, &visible)?;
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
    selection: &SelectionState<'_>,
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

fn write_unknown_dimensions(
    writer: &mut BoundedHtmlWriter,
    dimensions: &[crate::report::filter::FilterDimension],
) -> Result<(), StandaloneHtmlError> {
    for (index, dimension) in dimensions.iter().enumerate() {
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
    Ok(())
}

fn write_filter_dimensions(
    writer: &mut BoundedHtmlWriter,
    resource: &serde_json::Value,
    presentation: &ReportPresentation,
    reference: &crate::report::compose::ResourceRef,
) -> Result<(), StandaloneHtmlError> {
    for (attribute, field) in [
        ("account", "account"),
        ("region", "region"),
        ("kind", "kind"),
        ("id", "id"),
        ("service", "service"),
        ("lifecycle", "lifecycle"),
    ] {
        append(writer, " data-")?;
        append(writer, attribute)?;
        append(writer, "=\"")?;
        let value = match field {
            "service" | "lifecycle" => presentation.filter_value(reference, field),
            _ => resource.get(field).and_then(serde_json::Value::as_str),
        };
        if let Some(present_value) = value {
            append_field(writer, present_value)?;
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
    for current_value in values {
        let byte = current_value
            .as_u64()
            .and_then(|item_value| u8::try_from(item_value).ok())
            .ok_or(StandaloneHtmlError::MalformedField { field })?;
        if (byte.is_ascii_graphic() && byte != b'\\') || byte == b' ' {
            text.push(char::from(byte));
        } else {
            write!(&mut text, "\\x{byte:02X}").map_err(|_| StandaloneHtmlError::Allocation)?;
        }
    }
    Ok(text)
}

struct ProvenanceContext<'a> {
    section: &'a PresentationSection,
    row: &'a FindingRow,
}

fn provenance_reference(
    presentation: &ReportPresentation,
    context: ProvenanceContext<'_>,
    evidence: &EvidenceRef,
    finding: &serde_json::Value,
    provenance_index: usize,
) -> Result<bool, StandaloneHtmlError> {
    let Some(resolved) = presentation.resolve_evidence_for(context.section, context.row, evidence)
    else {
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
    let mut identities =
        crate::try_vec_exact(view.findings().count(), StandaloneHtmlError::Allocation)?;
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
    let count = presentation
        .sections()
        .iter()
        .try_fold(0usize, |total, section| {
            total
                .checked_add(section.findings().len())
                .ok_or(StandaloneHtmlError::Allocation)
        })?;
    let mut selected = crate::try_vec_exact(count, StandaloneHtmlError::Allocation)?;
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
            .and_then(|item_value| u32::try_from(item_value).ok())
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
    for (index, current_value) in stable.iter().enumerate() {
        let byte = current_value
            .as_u64()
            .and_then(|item_value| u8::try_from(item_value).ok())
            .ok_or(StandaloneHtmlError::MalformedField { field: "stable_id" })?;
        *bytes
            .get_mut(index)
            .ok_or(StandaloneHtmlError::MalformedField { field: "stable_id" })? = byte;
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
    finding_id: &StableId,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<Option<u32>, StandaloneHtmlError> {
    let first = identities.partition_point(|identity| identity.id < *finding_id);
    if !identities
        .get(first)
        .is_some_and(|identity| identity.id == *finding_id)
    {
        return Err(StandaloneHtmlError::AmbiguousAction);
    }
    let mut position = first;
    let mut selected_id = None;
    let mut count = 0usize;
    while let Some(identity) = identities
        .get(position)
        .filter(|identity| identity.id == *finding_id)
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
        cursor = cursor
            .checked_sub(1)
            .ok_or(StandaloneHtmlError::Allocation)?;
        let digit = u8::try_from(value % 10).map_err(|_| StandaloneHtmlError::Allocation)?;
        let encoded_digit = b'0'
            .checked_add(digit)
            .ok_or(StandaloneHtmlError::Allocation)?;
        *buffer
            .get_mut(cursor)
            .ok_or(StandaloneHtmlError::Allocation)? = encoded_digit;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let digit_bytes = buffer
        .get(cursor..)
        .ok_or(StandaloneHtmlError::Allocation)?;
    let digits = std::str::from_utf8(digit_bytes).map_err(|_| StandaloneHtmlError::Allocation)?;
    append(writer, digits)
}

#[cfg(test)]
mod tests {
    use super::{
        BoundedHtmlWriter, MAX_HTML_FIELD_BYTES, StandaloneHtmlError, safe_bytes_text,
        write_finding_evidence_targets,
    };

    #[test]
    fn evidence_targets_emit_once_and_preserve_order() -> Result<(), StandaloneHtmlError> {
        let mut writer = BoundedHtmlWriter::new();
        write_finding_evidence_targets(&mut writer, 0, [Ok(false)])?;
        write_finding_evidence_targets(&mut writer, 1, [Ok(false), Ok(true), Ok(true)])?;
        write_finding_evidence_targets(&mut writer, 2, [Ok(true), Ok(false)])?;
        assert_eq!(
            writer.output,
            concat!(
                "<div id=\"evidence-local-1\" data-evidence-target=\"true\">Evidence available</div>\n",
                "<div id=\"evidence-local-2\" data-evidence-target=\"true\">Evidence available</div>\n",
            )
        );
        Ok(())
    }

    #[test]
    fn evidence_targets_scale_across_distinct_findings() -> Result<(), StandaloneHtmlError> {
        let mut writer = BoundedHtmlWriter::new();
        for finding_id in 0..4096 {
            write_finding_evidence_targets(&mut writer, finding_id, [Ok(true), Ok(true)])?;
        }
        let lines = writer.output.lines();
        assert_eq!(lines.clone().count(), 4096);
        for (index, line) in lines.enumerate() {
            assert_eq!(
                line,
                format!(
                    "<div id=\"evidence-local-{index}\" data-evidence-target=\"true\">Evidence available</div>"
                )
            );
        }
        Ok(())
    }

    #[test]
    fn evidence_target_does_not_hide_later_provenance_errors() {
        let mut writer = BoundedHtmlWriter::new();
        let error = StandaloneHtmlError::MalformedField {
            field: "resolved_finding.provenance",
        };
        let result = write_finding_evidence_targets(&mut writer, 3, [Ok(true), Err(error)]);
        assert_eq!(result, Err(error));
        assert_eq!(
            writer.output,
            "<div id=\"evidence-local-3\" data-evidence-target=\"true\">Evidence available</div>\n"
        );
    }

    #[test]
    fn binary_identifiers_do_not_alias_literal_escape_sequences() -> Result<(), StandaloneHtmlError>
    {
        let binary = serde_json::json!([0]);
        let literal = serde_json::json!([92, 120, 48, 48]);
        let plain = serde_json::json!([97, 32, 98]);
        let escaped = safe_bytes_text(Some(&binary), "test.identifier")?;
        let literal_text = safe_bytes_text(Some(&literal), "test.identifier")?;
        assert_eq!(escaped, r"\x00");
        assert_eq!(literal_text, r"\x5Cx00");
        assert_ne!(escaped, literal_text);
        assert_eq!(safe_bytes_text(Some(&plain), "test.identifier")?, "a b");

        let backslashes = serde_json::json!(vec![92u8; 256]);
        let maximum = safe_bytes_text(Some(&backslashes), "test.identifier")?;
        assert_eq!(maximum.len(), MAX_HTML_FIELD_BYTES);
        assert_eq!(maximum, r"\x5C".repeat(256));
        Ok(())
    }
}

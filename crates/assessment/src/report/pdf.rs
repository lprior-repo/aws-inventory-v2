mod content;
mod decision;
pub(crate) mod encode;
mod structure;

use content::{pdf_text, push_line, push_wrapped, push_wrapped_prefixed};
use encode::{encode_document, paginate};
use std::fmt::Write as FmtWrite;
use std::path::Path;
use structure::is_rendered_pdf;

use inventory_core::inventory::ScopeOutcome;

use crate::evidence::fact::StableId;
use crate::evidence::view::{AssessmentView, ResourceDenominator, ScopeDenominator, SectionStatus};

use self::decision::DocumentStatusCode;
use super::action_plan::{
    ActionPlanReport, ActionUrgency, ActionWindowEntry, UnprioritizedActionReport,
};
use super::branding::{Branding, ContactDetails};
use super::compose::{PresentationSection, ReportPresentation};
use super::delivery::bounds::{BoundedReport, BoundsError, OutputLimits, PreparedReport};
use super::delivery::path::{DeliveryError, PublishedReport, publish_report, publish_report_new};
use super::filter::FilterDimension;

#[cfg(test)]
mod tests;

pub const MAX_PDF_PAGES: usize = 64;
pub const MAX_PDF_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PDF_FIELD_BYTES: usize = 1024;
pub const MAX_PDF_KEY_FINDINGS: usize = 128;
const PAGE_LINES: usize = 48;
const PDF_HEADER: &[u8] = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
const CONTENT_HEADER: &[u8] = b"BT\n/F1 10 Tf\n50 738 Td\n12 TL\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfLimits {
    max_bytes: usize,
    max_pages: usize,
    max_key_findings: usize,
}

impl Default for PdfLimits {
    fn default() -> Self {
        Self {
            max_bytes: 512 * 1024,
            max_pages: MAX_PDF_PAGES,
            max_key_findings: MAX_PDF_KEY_FINDINGS,
        }
    }
}

impl PdfLimits {
    pub fn new(
        max_bytes: usize,
        max_pages: usize,
        max_key_findings: usize,
    ) -> Result<Self, PdfError> {
        if !decision::limits_valid(max_bytes, max_pages, max_key_findings) {
            return Err(PdfError::InvalidLimits);
        }
        Ok(Self {
            max_bytes,
            max_pages,
            max_key_findings,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PdfPublicationError {
    #[error(transparent)]
    Pdf(#[from] PdfError),
    #[error(transparent)]
    Bounds(#[from] BoundsError),
    #[error(transparent)]
    Delivery(#[from] DeliveryError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PdfError {
    #[error("PDF limits are outside supported bounds")]
    InvalidLimits,
    #[error("publication input is not a rendered PDF document")]
    InvalidDocument,
    #[error("report PDF exceeds its page limit")]
    TooManyPages,
    #[error("report PDF exceeds its byte limit")]
    TooManyBytes,
    #[error("report field {field} is missing or malformed")]
    MalformedField { field: &'static str },
    #[error("report field {field} exceeds the PDF field byte limit")]
    FieldTooLong { field: &'static str },
    #[error("action finding identity is ambiguous in the assessment view")]
    AmbiguousAction,
    #[error("report presentation was composed from a different assessment view")]
    ViewPresentationMismatch,
    #[error("action plan was derived from a different assessment view")]
    ActionPlanViewMismatch,
    #[error("report PDF allocation failed")]
    Allocation,
    #[error("report PDF xref offset is invalid")]
    InvalidOffset,
}

#[derive(Clone, Copy)]
struct FindingLine<'a> {
    rank: u32,
    resource_id: &'a str,
    local_id: u32,
    rule_id: &'a [serde_json::Value],
    safe_value: &'a serde_json::Value,
    coverage: &'a str,
    reason: &'a str,
    next_action: &'a str,
}

#[derive(Clone, Copy)]
struct ActionIdentity {
    id: StableId,
    local_id: u32,
}

/// Publish a rendered PDF through the bounded, handle-relative atomic report path.
pub fn publish_pdf(
    destination: impl AsRef<Path>,
    requested: &str,
    bytes: &[u8],
) -> Result<PublishedReport, PdfPublicationError> {
    let (prepared, limits) = prepare_pdf(bytes)?;
    Ok(publish_report(destination, requested, prepared, limits)?)
}

/// `publish_pdf` that never replaces an existing entry (`TargetExists`).
pub fn publish_pdf_new(
    destination: impl AsRef<Path>,
    requested: &str,
    bytes: &[u8],
) -> Result<PublishedReport, PdfPublicationError> {
    let (prepared, limits) = prepare_pdf(bytes)?;
    Ok(publish_report_new(
        destination,
        requested,
        prepared,
        limits,
    )?)
}

fn prepare_pdf(bytes: &[u8]) -> Result<(PreparedReport, OutputLimits), PdfPublicationError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(PdfError::TooManyBytes.into());
    }
    if !is_rendered_pdf(bytes) {
        return Err(PdfError::InvalidDocument.into());
    }
    let max_bytes = u128::try_from(MAX_PDF_BYTES).map_err(|_| BoundsError::SizeOverflow)?;
    let limits = OutputLimits::new(max_bytes, 1);
    let mut output = BoundedReport::new(limits);
    output.reserve_file()?;
    output.write_chunk(bytes)?;
    output.finish_file()?;
    Ok((output.finish()?, limits))
}

/// Render and atomically publish a share-safe executive PDF report in one caller-facing operation.
pub fn render_and_publish_pdf(
    destination: impl AsRef<Path>,
    requested: &str,
    view: &AssessmentView<'_>,
    presentation: &ReportPresentation,
    actions: &ActionPlanReport,
    branding: &Branding<'_>,
    limits: PdfLimits,
) -> Result<PublishedReport, PdfPublicationError> {
    let bytes = render_pdf(view, presentation, actions, branding, limits)?;
    publish_pdf(destination, requested, &bytes)
}
pub fn render_pdf(
    view: &AssessmentView<'_>,
    presentation: &ReportPresentation,
    actions: &ActionPlanReport,
    branding: &Branding<'_>,
    limits: PdfLimits,
) -> Result<Vec<u8>, PdfError> {
    render_pdf_with_appendix(
        view,
        presentation,
        actions,
        branding,
        limits,
        &ReportAppendix::default(),
    )
}

/// Headed plain-text pages after the report body (source, estate counts,
/// cost totals, query answers). Each line is wrapped and sanitised like the
/// body (at most 12 KiB per line) and counts against the same line, page and
/// byte limits; nothing is cut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportAppendix {
    sections: Vec<(String, Vec<String>)>,
}

impl ReportAppendix {
    pub fn push_section(&mut self, heading: impl Into<String>, lines: Vec<String>) {
        self.sections.push((heading.into(), lines));
    }

    pub fn sections(&self) -> &[(String, Vec<String>)] {
        &self.sections
    }
}

pub fn render_pdf_with_appendix(
    view: &AssessmentView<'_>,
    presentation: &ReportPresentation,
    actions: &ActionPlanReport,
    branding: &Branding<'_>,
    limits: PdfLimits,
    appendix: &ReportAppendix,
) -> Result<Vec<u8>, PdfError> {
    match decision::report_input_decision(
        presentation.belongs_to_view(view),
        actions.belongs_to_view(view),
    ) {
        decision::ReportInputDecision::Ready => {}
        decision::ReportInputDecision::PresentationMismatch => {
            return Err(PdfError::ViewPresentationMismatch);
        }
        decision::ReportInputDecision::ActionPlanMismatch => {
            return Err(PdfError::ActionPlanViewMismatch);
        }
    }
    let action_ids = action_identities(view)?;
    let selected = selected_finding_ids(presentation, &action_ids)?;
    let mut lines = Vec::new();
    push_line(&mut lines, "Executive summary")?;
    let has_assessment_data = !view.sections().is_empty()
        || !view.historical_sections().is_empty()
        || view.has_rejected_sections();
    push_line(
        &mut lines,
        &format!(
            "Coverage status: {}",
            document_status(presentation, has_assessment_data)?.label()
        ),
    )?;
    push_line(&mut lines, "")?;
    append_branding(&mut lines, branding)?;
    append_coverage(&mut lines, presentation, has_assessment_data)?;
    append_findings(
        &mut lines,
        presentation,
        &selected,
        limits.max_key_findings,
        &action_ids,
    )?;
    append_actions(&mut lines, actions, &action_ids, &selected)?;
    append_appendix(&mut lines, appendix)?;
    let pages = paginate(&lines)?;
    if !decision::page_count_fits(pages.len(), limits.max_pages) {
        return Err(PdfError::TooManyPages);
    }
    encode_document(&pages, limits.max_bytes)
}

fn append_appendix(lines: &mut Vec<String>, appendix: &ReportAppendix) -> Result<(), PdfError> {
    for (heading, body) in appendix.sections() {
        push_line(lines, "")?;
        push_line(lines, heading)?;
        for line in body {
            if line.trim().is_empty() {
                push_line(lines, "")?;
            } else {
                push_wrapped(lines, line)?;
            }
        }
    }
    Ok(())
}

fn document_status_facts(
    presentation: &ReportPresentation,
) -> Result<(bool, bool, bool, bool, usize), PdfError> {
    let rejected = presentation
        .safe_json()
        .get("has_rejected_sections")
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    let has_sections = !presentation.sections().is_empty();
    let has_unavailable_section = presentation
        .sections()
        .iter()
        .any(|section| decision::section_is_unavailable(section.coverage().status()));
    let all_sections_complete = has_sections
        && presentation.sections().iter().all(|section| {
            let has_unknowns =
                !section.unknown_resources().is_empty() || !section.unknown_scopes().is_empty();
            decision::section_is_complete(
                section.coverage().status(),
                section.coverage().coverage_complete(),
                has_unknowns,
            )
        });
    let rows = if all_sections_complete && !rejected {
        presentation
            .sections()
            .iter()
            .try_fold(0usize, |total, section| {
                total
                    .checked_add(section_row_count(section)?)
                    .ok_or(PdfError::TooManyPages)
            })?
    } else {
        0
    };
    Ok((
        rejected,
        has_sections,
        has_unavailable_section,
        all_sections_complete,
        rows,
    ))
}

fn document_status(
    presentation: &ReportPresentation,
    has_assessment_data: bool,
) -> Result<DocumentStatusCode, PdfError> {
    let (rejected, has_sections, has_unavailable_section, all_sections_complete, rows) =
        document_status_facts(presentation)?;
    Ok(decision::document_status_from_facts(
        rejected,
        has_assessment_data,
        has_sections,
        has_unavailable_section,
        all_sections_complete,
        rows,
    ))
}

fn section_row_count(section: &PresentationSection) -> Result<usize, PdfError> {
    [
        section.findings().len(),
        section.resources().len(),
        section.evidence_links().len(),
        section.scopes().len(),
        section.explanations().len(),
        section.unknown_resources().len(),
        section.unknown_scopes().len(),
    ]
    .into_iter()
    .try_fold(0usize, |total, count| {
        total.checked_add(count).ok_or(PdfError::TooManyPages)
    })
}

impl DocumentStatusCode {
    fn label(self) -> &'static str {
        match self {
            Self::NoData => "NO DATA - no assessment data available",
            Self::EmptySelection => "EMPTY - no selected report sections",
            Self::EmptyResult => "EMPTY - filtered report contains zero rows",
            Self::Complete => "COMPLETE - all selected sections complete",
            Self::Partial => "PARTIAL - incomplete or unknown coverage",
            Self::Failed => "FAILED - unavailable or rejected section evidence",
        }
    }
}

fn selected_finding_ids(
    presentation: &ReportPresentation,
    identities: &[ActionIdentity],
) -> Result<Vec<u32>, PdfError> {
    let mut selected = Vec::new();
    let count = presentation
        .sections()
        .iter()
        .try_fold(0usize, |total, section| {
            total
                .checked_add(section.findings().len())
                .ok_or(PdfError::TooManyPages)
        })?;
    selected
        .try_reserve_exact(count)
        .map_err(|_| PdfError::Allocation)?;
    for section in presentation.sections() {
        for row in section.findings() {
            let finding = section
                .safe_finding(row)
                .ok_or(PdfError::MalformedField { field: "finding" })?;
            if let Some(local_id) = report_local_id(finding, identities)? {
                selected.push(local_id);
            }
        }
    }
    selected.sort_unstable();
    selected.dedup();
    Ok(selected)
}

fn action_identities(view: &AssessmentView<'_>) -> Result<Vec<ActionIdentity>, PdfError> {
    let mut identities = Vec::new();
    identities
        .try_reserve_exact(view.findings().count())
        .map_err(|_| PdfError::Allocation)?;
    for (index, finding) in view.findings().enumerate() {
        let local_id = u32::try_from(index).map_err(|_| PdfError::MalformedField {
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

fn selected_action_id(
    finding_id: StableId,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<Option<u32>, PdfError> {
    let first = identities.partition_point(|identity| identity.id < finding_id);
    if !identities
        .get(first)
        .is_some_and(|identity| identity.id == finding_id)
    {
        return Ok(None);
    }
    let mut position = first;
    let mut selected_id = None;
    let mut count = 0usize;
    while let Some(identity) = identities
        .get(position)
        .filter(|identity| identity.id == finding_id)
    {
        if selected.binary_search(&identity.local_id).is_ok() {
            count = count.checked_add(1).ok_or(PdfError::AmbiguousAction)?;
            selected_id = Some(
                selected_id.map_or(identity.local_id, |prior: u32| prior.min(identity.local_id)),
            );
        }
        position = position.checked_add(1).ok_or(PdfError::AmbiguousAction)?;
    }
    if count == 0 {
        return Ok(None);
    }
    match selected_id {
        Some(id) => Ok(Some(id)),
        None => Err(PdfError::AmbiguousAction),
    }
}

fn append_branding(lines: &mut Vec<String>, branding: &Branding<'_>) -> Result<(), PdfError> {
    if !branding.is_opted_in() {
        return Ok(());
    }
    let input = branding.render_input();
    if let Some(organization) = input.organization() {
        push_field(
            lines,
            "Organization: ",
            organization,
            "branding.organization",
        )?;
    }
    if let Some(logo_reference) = input.logo_reference() {
        push_field(lines, "Logo reference: ", logo_reference, "branding.logo")?;
    }
    if let Some(contact) = input.contact_block() {
        append_contact(lines, contact)?;
    }
    push_line(lines, "")
}

fn append_contact(lines: &mut Vec<String>, contact: ContactDetails<'_>) -> Result<(), PdfError> {
    push_optional_field(lines, "Contact: ", contact.name(), "branding.contact.name")?;
    push_optional_field(lines, "Email: ", contact.email(), "branding.contact.email")?;
    push_optional_field(lines, "Phone: ", contact.phone(), "branding.contact.phone")?;
    push_optional_field(
        lines,
        "Website: ",
        contact.website(),
        "branding.contact.website",
    )
}

fn push_optional_field(
    lines: &mut Vec<String>,
    label: &str,
    value: Option<&str>,
    field: &'static str,
) -> Result<(), PdfError> {
    if let Some(value) = value {
        push_field(lines, label, value, field)?;
    }
    Ok(())
}

fn push_field(
    lines: &mut Vec<String>,
    label: &str,
    value: &str,
    field: &'static str,
) -> Result<(), PdfError> {
    let value = pdf_text(value, field)?;
    push_wrapped_prefixed(lines, label, &value)
}

fn append_coverage(
    lines: &mut Vec<String>,
    presentation: &ReportPresentation,
    has_assessment_data: bool,
) -> Result<(), PdfError> {
    push_line(lines, "Coverage by selected section")?;
    if !has_assessment_data {
        push_line(lines, "No assessment data available.")?;
    }
    for section in presentation.sections() {
        append_section_coverage(lines, section)?;
    }
    push_line(lines, "")
}

fn append_section_coverage(
    lines: &mut Vec<String>,
    section: &PresentationSection,
) -> Result<(), PdfError> {
    let coverage = section.coverage();
    push_line(
        lines,
        &format!(
            "{} - {}",
            section.id().name(),
            section_status(coverage.status())
        ),
    )?;
    push_resource_denominator(lines, "  Eligible resources", coverage.eligible_resources())?;
    push_resource_denominator(lines, "  Default resources", coverage.default_resources())?;
    push_scope_denominator(lines, coverage.expected_scopes())?;
    let (complete, partial, unavailable, unknown) = coverage.scope_counts();
    push_line(
        lines,
        &format!(
            "  Scopes: complete {complete}; partial {partial}; unavailable {unavailable}; unknown {unknown}"
        ),
    )?;
    push_line(
        lines,
        &format!(
            "  Unknown resources: {}; coverage complete: {}",
            coverage.unknown_resources(),
            yes_no(coverage.coverage_complete())
        ),
    )?;
    append_unknown_rows(lines, section)?;
    append_resource_rows(lines, section)?;
    let rows = section_row_count(section)?;
    if rows == 0 {
        push_line(lines, "  Filtered result: empty (zero rows)")
    } else {
        push_line(lines, &format!("  Filtered report rows: {rows}"))
    }
}

fn append_unknown_rows(
    lines: &mut Vec<String>,
    section: &PresentationSection,
) -> Result<(), PdfError> {
    for (index, row) in section.unknown_resources().iter().enumerate() {
        let number = index.checked_add(1).ok_or(PdfError::TooManyPages)?;
        let dimensions = row
            .dimensions()
            .iter()
            .copied()
            .map(filter_dimension_label)
            .collect::<Vec<_>>()
            .join(", ");
        push_wrapped(
            lines,
            &format!("  Unknown resource row {number}: dimensions {dimensions}"),
        )?;
    }
    for (index, row) in section.unknown_scopes().iter().enumerate() {
        let number = index.checked_add(1).ok_or(PdfError::TooManyPages)?;
        let dimensions = row
            .dimensions()
            .iter()
            .copied()
            .map(filter_dimension_label)
            .collect::<Vec<_>>()
            .join(", ");
        push_wrapped(
            lines,
            &format!("  Unknown scope row {number}: dimensions {dimensions}"),
        )?;
    }
    Ok(())
}

fn filter_dimension_label(dimension: FilterDimension) -> &'static str {
    match dimension {
        FilterDimension::Account => "account",
        FilterDimension::Region => "region",
        FilterDimension::Service => "service",
        FilterDimension::Lifecycle => "lifecycle",
    }
}

fn append_resource_rows(
    lines: &mut Vec<String>,
    section: &PresentationSection,
) -> Result<(), PdfError> {
    for row in section.resources() {
        let value = section
            .safe_resource(row)
            .ok_or(PdfError::MalformedField { field: "resource" })?;
        let resource = value
            .get("resource")
            .ok_or(PdfError::MalformedField { field: "resource" })?;
        let id = resource
            .get("id")
            .and_then(serde_json::Value::as_str)
            .ok_or(PdfError::MalformedField {
                field: "resource.id",
            })?;
        bounded_input(id, "resource.id")?;
        let evidence = evidence_availability(value)?;
        push_wrapped(
            lines,
            &format!(
                "  Resource {}: eligible {:?}; observed {}; evidence {evidence}",
                pdf_text(id, "resource.id")?,
                row.eligibility(),
                yes_no(row.observed())
            ),
        )?;
    }
    for row in section.evidence_links() {
        let value = section.safe_link(row).ok_or(PdfError::MalformedField {
            field: "source_link",
        })?;
        let resource = value
            .get("resource")
            .ok_or(PdfError::MalformedField { field: "resource" })?;
        let id = resource
            .get("id")
            .and_then(serde_json::Value::as_str)
            .ok_or(PdfError::MalformedField {
                field: "resource.id",
            })?;
        bounded_input(id, "resource.id")?;
        let evidence = evidence_availability(value)?;
        push_wrapped(
            lines,
            &format!(
                "  Evidence link for resource {}: evidence {evidence}",
                pdf_text(id, "resource.id")?
            ),
        )?;
    }
    for row in section.scopes() {
        let value = section
            .safe_scope(row)
            .ok_or(PdfError::MalformedField { field: "scope" })?;
        let scope = value
            .get("scope")
            .ok_or(PdfError::MalformedField { field: "scope" })?;
        let service = scope
            .get("service")
            .and_then(serde_json::Value::as_str)
            .ok_or(PdfError::MalformedField {
                field: "scope.service",
            })?;
        let operation = scope
            .get("operation")
            .and_then(serde_json::Value::as_str)
            .ok_or(PdfError::MalformedField {
                field: "scope.operation",
            })?;
        let evidence = evidence_availability(value)?;
        push_wrapped(
            lines,
            &format!(
                "  Scope {service}/{operation}: {}; evidence {evidence}",
                scope_outcome_label(row.outcome())
            ),
        )?;
    }
    for row in section.explanations() {
        let value = section
            .safe_explanation(row)
            .ok_or(PdfError::MalformedField {
                field: "scope_explanation",
            })?;
        append_scope_explanation(lines, value)?;
    }
    Ok(())
}

fn scope_outcome_label(outcome: ScopeOutcome) -> &'static str {
    match outcome {
        ScopeOutcome::Complete => "Complete",
        ScopeOutcome::Partial => "Partial",
        ScopeOutcome::Inaccessible => "Inaccessible",
        ScopeOutcome::Unsupported => "Unsupported",
        ScopeOutcome::Failed => "Failed",
        ScopeOutcome::Unobserved => "Unobserved",
    }
}

fn evidence_availability(value: &serde_json::Value) -> Result<&'static str, PdfError> {
    let source = value
        .get("evidence_source")
        .ok_or(PdfError::MalformedField {
            field: "evidence_source",
        })?;
    if source.as_array().is_some_and(|bytes| !bytes.is_empty())
        || source.get("state").and_then(serde_json::Value::as_str) == Some("available")
    {
        Ok("available")
    } else if source.as_array().is_some_and(Vec::is_empty)
        || source.get("state").and_then(serde_json::Value::as_str) == Some("unavailable")
    {
        Ok("unknown")
    } else {
        Err(PdfError::MalformedField {
            field: "evidence_source",
        })
    }
}

fn append_scope_explanation(
    lines: &mut Vec<String>,
    value: &serde_json::Value,
) -> Result<(), PdfError> {
    let outcome = value
        .get("outcome")
        .and_then(serde_json::Value::as_str)
        .ok_or(PdfError::MalformedField {
            field: "scope_explanation.outcome",
        })?;
    let explanation = value
        .get("explanation")
        .and_then(serde_json::Value::as_array)
        .ok_or(PdfError::MalformedField {
            field: "scope_explanation.explanation",
        })?;
    let text = safe_byte_text(explanation, "scope_explanation.explanation")?;
    push_wrapped(lines, &format!("  Scope explanation ({outcome}): {text}"))
}

fn safe_byte_text(values: &[serde_json::Value], field: &'static str) -> Result<String, PdfError> {
    if values.len() > MAX_PDF_FIELD_BYTES {
        return Err(PdfError::FieldTooLong { field });
    }
    let capacity = values.len().checked_mul(4).ok_or(PdfError::TooManyBytes)?;
    let mut output = String::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| PdfError::Allocation)?;
    for value in values {
        let byte = value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(PdfError::MalformedField { field })?;
        if byte.is_ascii_graphic() || byte == b' ' {
            output.push(char::from(byte));
        } else {
            write!(&mut output, "\\x{byte:02X}").map_err(|_| PdfError::Allocation)?;
        }
    }
    Ok(output)
}

fn push_resource_denominator(
    lines: &mut Vec<String>,
    label: &str,
    denominator: ResourceDenominator,
) -> Result<(), PdfError> {
    match denominator {
        ResourceDenominator::Known { eligible, observed } => push_line(
            lines,
            &format!("{label}: {observed} observed of {eligible} eligible"),
        ),
        ResourceDenominator::Unknown => push_line(lines, &format!("{label}: unknown")),
    }
}

fn push_scope_denominator(
    lines: &mut Vec<String>,
    denominator: ScopeDenominator,
) -> Result<(), PdfError> {
    match denominator {
        ScopeDenominator::Known { expected } => {
            push_line(lines, &format!("  Expected scopes: {expected}"))
        }
        ScopeDenominator::Unknown => push_line(lines, "  Expected scopes: unknown"),
    }
}

fn append_findings(
    lines: &mut Vec<String>,
    presentation: &ReportPresentation,
    selected: &[u32],
    limit: usize,
    identities: &[ActionIdentity],
) -> Result<(), PdfError> {
    let findings = collect_findings(presentation, selected, limit, identities)?;
    push_line(lines, "Key findings")?;
    let shown = findings.len();
    let omitted = selected
        .len()
        .checked_sub(shown)
        .ok_or(PdfError::TooManyPages)?;
    push_line(
        lines,
        &format!(
            "Showing {shown} of {} findings; {omitted} omitted; ordered by stable rank (rank 1 first), then resource identifier.",
            selected.len()
        ),
    )?;
    for finding in &findings {
        append_finding(lines, finding)?;
    }
    push_line(lines, "")
}

fn collect_findings<'a>(
    presentation: &'a ReportPresentation,
    selected: &[u32],
    limit: usize,
    identities: &[ActionIdentity],
) -> Result<Vec<FindingLine<'a>>, PdfError> {
    let mut findings: Vec<FindingLine<'a>> = Vec::new();
    findings
        .try_reserve_exact(limit.min(selected.len()))
        .map_err(|_| PdfError::Allocation)?;
    for section in presentation.sections() {
        for row in section.findings() {
            let value = section
                .safe_finding(row)
                .ok_or(PdfError::MalformedField { field: "finding" })?;
            let Some(candidate) = finding_line(value, identities)? else {
                continue;
            };
            if selected.binary_search(&candidate.local_id).is_err()
                || findings
                    .iter()
                    .any(|existing| existing.local_id == candidate.local_id)
            {
                continue;
            }
            retain_key_finding(&mut findings, candidate, limit)?;
        }
    }
    Ok(findings)
}

fn retain_key_finding<'a>(
    findings: &mut Vec<FindingLine<'a>>,
    candidate: FindingLine<'a>,
    limit: usize,
) -> Result<(), PdfError> {
    if limit == 0 {
        return Ok(());
    }
    let position = findings.partition_point(|finding| finding_precedes(finding, &candidate));
    if position >= limit {
        return Ok(());
    }
    if findings.len() == limit {
        findings
            .pop()
            .ok_or(PdfError::MalformedField { field: "finding" })?;
    } else {
        findings.try_reserve(1).map_err(|_| PdfError::Allocation)?;
    }
    findings.insert(position, candidate);
    Ok(())
}

fn finding_precedes(left: &FindingLine<'_>, right: &FindingLine<'_>) -> bool {
    left.rank
        .cmp(&right.rank)
        .then_with(|| left.local_id.cmp(&right.local_id))
        .is_lt()
}

fn finding_line<'a>(
    value: &'a serde_json::Value,
    identities: &[ActionIdentity],
) -> Result<Option<FindingLine<'a>>, PdfError> {
    let resource = value
        .get("resource")
        .and_then(|resource| resource.get("id"))
        .and_then(serde_json::Value::as_str)
        .ok_or(PdfError::MalformedField {
            field: "resource.id",
        })?;
    let rule_id = value
        .get("rule_id")
        .and_then(serde_json::Value::as_array)
        .ok_or(PdfError::MalformedField { field: "rule_id" })?;
    let envelope = value
        .get("envelope")
        .and_then(serde_json::Value::as_object)
        .ok_or(PdfError::MalformedField { field: "envelope" })?;
    let coverage = envelope
        .get("coverage")
        .and_then(serde_json::Value::as_str)
        .ok_or(PdfError::MalformedField { field: "coverage" })?;
    let reason = envelope
        .get("reason")
        .and_then(serde_json::Value::as_str)
        .ok_or(PdfError::MalformedField { field: "reason" })?;
    let next_action = envelope
        .get("next_action")
        .and_then(serde_json::Value::as_str)
        .ok_or(PdfError::MalformedField {
            field: "next_action",
        })?;
    bounded_input(coverage, "finding.coverage")?;
    bounded_input(reason, "finding.reason")?;
    bounded_input(next_action, "next_action")?;
    if rule_id.len() > crate::evidence::fact::MAX_RULE_ID_BYTES {
        return Err(PdfError::FieldTooLong { field: "rule_id" });
    }
    for byte in rule_id {
        if byte
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .is_none()
        {
            return Err(PdfError::MalformedField { field: "rule_id" });
        }
    }
    let Some(local_id) = report_local_id(value, identities)? else {
        return Ok(None);
    };
    Ok(Some(FindingLine {
        rank: json_u32(value, "rank")?,
        resource_id: bounded_input(resource, "resource.id")?,
        local_id,
        rule_id,
        safe_value: value,
        coverage,
        reason,
        next_action,
    }))
}

fn append_finding(lines: &mut Vec<String>, finding: &FindingLine<'_>) -> Result<(), PdfError> {
    let mut rule = String::new();
    let rule_bytes = finding
        .rule_id
        .len()
        .checked_mul(4)
        .ok_or(PdfError::TooManyBytes)?;
    rule.try_reserve_exact(rule_bytes)
        .map_err(|_| PdfError::Allocation)?;
    for byte in finding.rule_id {
        let value = byte
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(PdfError::MalformedField { field: "rule_id" })?;
        if value.is_ascii_graphic() || value == b' ' {
            rule.push(char::from(value));
        } else {
            write!(&mut rule, "\\x{value:02X}").map_err(|_| PdfError::Allocation)?;
        }
    }
    let coverage = pdf_text(finding.coverage, "finding.coverage")?;
    let reason = pdf_text(finding.reason, "finding.reason")?;
    let next = pdf_text(finding.next_action, "next_action")?;
    let evidence = evidence_availability(finding.safe_value)?;
    push_wrapped(
        lines,
        &format!(
            "Finding {} (rank {}) for resource {}: rule {}; coverage {}; reason {}; next action {}; evidence {}",
            finding.local_id,
            finding.rank,
            finding.resource_id,
            rule,
            coverage,
            reason,
            next,
            evidence
        ),
    )
}

fn append_actions(
    lines: &mut Vec<String>,
    actions: &ActionPlanReport,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<(), PdfError> {
    push_line(lines, "90-day action plan")?;
    for window in actions.windows() {
        push_line(
            lines,
            &format!("Days {}-{}", window.start_day(), window.end_day()),
        )?;
        for action in window.actions() {
            append_window_action(lines, action, identities, selected)?;
        }
    }
    push_line(lines, "Unprioritized actions requiring scheduling")?;
    for action in actions.unprioritized() {
        append_unprioritized_action(lines, action, identities, selected)?;
    }
    push_line(lines, "")
}

fn append_window_action(
    lines: &mut Vec<String>,
    action: &ActionWindowEntry,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<(), PdfError> {
    let Some(local_id) = selected_action_id(action.finding_id(), identities, selected)? else {
        return Ok(());
    };
    push_wrapped(
        lines,
        &format!(
            "Day {} - Finding {} - {} urgency - {}",
            action.day(),
            local_id,
            urgency_label(action.urgency()),
            action_label(action.next_action())
        ),
    )
}

fn append_unprioritized_action(
    lines: &mut Vec<String>,
    action: &UnprioritizedActionReport,
    identities: &[ActionIdentity],
    selected: &[u32],
) -> Result<(), PdfError> {
    let Some(local_id) = selected_action_id(action.finding_id(), identities, selected)? else {
        return Ok(());
    };
    let urgency = action.urgency().map_or("unknown", urgency_label);
    let day = action
        .day()
        .map_or_else(|| "unscheduled".to_owned(), |day| format!("day {day}"));
    push_wrapped(
        lines,
        &format!(
            "{day} - Finding {local_id} - {urgency} urgency - {}",
            action_label(action.next_action())
        ),
    )
}

fn action_label(action: crate::evidence::fact::NextAction) -> &'static str {
    match action {
        crate::evidence::fact::NextAction::Assess => "assess",
        crate::evidence::fact::NextAction::Refresh => "refresh",
        crate::evidence::fact::NextAction::CollectMissing => "collect missing evidence",
        crate::evidence::fact::NextAction::RestoreAccess => "restore access",
        crate::evidence::fact::NextAction::ReviewRule => "review rule",
        crate::evidence::fact::NextAction::ReviewSuppression => "review suppression",
        crate::evidence::fact::NextAction::ReviewEligibility => "review eligibility",
        crate::evidence::fact::NextAction::ResolveScope => "resolve scope",
    }
}

fn urgency_label(urgency: ActionUrgency) -> &'static str {
    match urgency {
        ActionUrgency::Critical => "critical",
        ActionUrgency::High => "high",
        ActionUrgency::Medium => "medium",
        ActionUrgency::Low => "low",
    }
}

fn report_local_id(
    value: &serde_json::Value,
    identities: &[ActionIdentity],
) -> Result<Option<u32>, PdfError> {
    if value.get("report_local_id").is_some() {
        return Ok(Some(json_u32(value, "report_local_id")?));
    }
    let stable = value
        .get("stable_id")
        .and_then(serde_json::Value::as_array)
        .filter(|bytes| bytes.len() == crate::evidence::fact::STABLE_ID_BYTES)
        .ok_or(PdfError::MalformedField { field: "stable_id" })?;
    let mut bytes = [0u8; crate::evidence::fact::STABLE_ID_BYTES];
    for (index, value) in stable.iter().enumerate() {
        let byte = value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(PdfError::MalformedField { field: "stable_id" })?;
        *bytes
            .get_mut(index)
            .ok_or(PdfError::MalformedField { field: "stable_id" })? = byte;
    }
    let mut matched = identities
        .iter()
        .filter(|identity| identity.id.as_bytes() == &bytes);
    let local_id =
        matched
            .next()
            .map(|identity| identity.local_id)
            .ok_or(PdfError::MalformedField {
                field: "report_local_id",
            })?;
    Ok(Some(local_id))
}

fn json_u32(value: &serde_json::Value, field: &'static str) -> Result<u32, PdfError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or(PdfError::MalformedField { field })
}

fn section_status(status: SectionStatus) -> &'static str {
    match status {
        SectionStatus::Unknown => "unknown",
        SectionStatus::Complete => "complete",
        SectionStatus::Partial => "partial",
        SectionStatus::Unavailable => "unavailable",
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn bounded_input<'a>(value: &'a str, field: &'static str) -> Result<&'a str, PdfError> {
    if !decision::field_fits(value.len(), MAX_PDF_FIELD_BYTES) {
        Err(PdfError::FieldTooLong { field })
    } else {
        Ok(value)
    }
}

use super::identity::{finding_identity_id, provenance_identity_id};
use super::labels::{coverage_label, escaped_bytes, next_action_label, reason_label, write_hex};
use super::metrics::{finding_height, finding_text_width, finding_width};
use super::nodes::TextWrap;
use super::{FINDING_LINE_HEIGHT, FINDING_TEXT_X, FINDING_X, RenderError};
use crate::evidence::fact::{AmountBasis, Eligibility, Finding, ResourceScope};
use crate::snapshot::s05::Resolution;
use std::fmt::Write as FmtWrite;

pub(super) fn render_finding(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
    block_y: usize,
) -> Result<usize, RenderError> {
    let block_height = finding_height(finding)?;
    let card_width = finding_width(finding)?;
    let text_y = block_y.checked_add(20).ok_or(RenderError::SizeOverflow)?;
    write!(
        output,
        "<g id=\"finding-{}-{finding_index}\" class=\"finding\" data-period=\"{}\" data-rule=\"",
        finding_identity_id(finding)?,
        finding.period()
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.rule_id())?;
    output
        .write_str("\" data-version=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.rule_version())?;
    output
        .write_str("\" data-subject=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.subject_key())?;
    output
        .write_str("\" data-stable-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    write_hex(output, finding.stable_id().as_bytes())?;
    write!(output, "\"><rect x=\"{FINDING_X}\" y=\"{block_y}\" width=\"{card_width}\" height=\"{block_height}\" rx=\"4\"/><text class=\"field\" x=\"{FINDING_TEXT_X}\" y=\"{text_y}\">").map_err(|_| RenderError::SizeOverflow)?;
    let mut text = TextWrap {
        output,
        x: FINDING_TEXT_X,
        y: text_y,
        column: 0,
        line: 0,
        open: false,
        max_width: finding_text_width(finding)?.max(1),
        line_height: FINDING_LINE_HEIGHT,
    };
    text.push("period ")?;
    text.push_u64(finding.period())?;
    text.push(" · rule ")?;
    text.push_bytes(finding.rule_id())?;
    text.push(" · version ")?;
    text.push_bytes(finding.rule_version())?;
    text.push(" · subject ")?;
    text.push_bytes(finding.subject_key())?;
    text.push(" · stable-id ")?;
    text.push_hex(finding.stable_id().as_bytes())?;
    text.finish()?;
    output
        .write_str("</text>")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_finding_provenance(output, finding, finding_index)?;
    output
        .write_str("</g>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(block_height)
}

fn render_finding_provenance(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
) -> Result<(), RenderError> {
    for (index, provenance) in finding.provenance().iter().enumerate() {
        render_provenance(output, finding, finding_index, index, provenance)?;
    }
    Ok(())
}

fn render_provenance(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
    index: usize,
    provenance: &crate::evidence::fact::EvidenceProvenance,
) -> Result<(), RenderError> {
    write!(
        output,
        "<g id=\"finding-{}-{finding_index}-provenance-{}-{index}\" data-source=\"",
        finding_identity_id(finding)?,
        provenance_identity_id(finding, index, provenance)?
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, provenance.source())?;
    output
        .write_str("\" data-evidence-reference=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    write_hex(output, provenance.evidence_reference().as_bytes())?;
    let observation = provenance.observation();
    let eligibility_label = match provenance.context().eligibility() {
        Eligibility::Eligible => "eligible",
        Eligibility::DefaultResource => "default-resource",
        Eligibility::Unknown => "unknown",
    };
    let context = provenance.context();
    write!(output, "\" data-observed-at-ms=\"{}\" data-coverage=\"{}\" data-reason=\"{}\" data-next-action=\"{}\" data-eligibility=\"{}\" data-scope=\"", observation.observed_at_ms(), coverage_label(observation.coverage_class()), reason_label(observation.reason_code()), next_action_label(observation.next_action()), eligibility_label).map_err(|_| RenderError::SizeOverflow)?;
    if let ResourceScope::Known(scope) = context.scope() {
        escaped_bytes(output, scope.as_bytes())?;
    }
    write!(output, "\" data-confidence-permille=\"{}\" data-amount-basis=\"{}\" data-amount-micros=\"{}\" data-estimate-absent=\"{}\" data-estimate-known-zero=\"{}\"/>", observation.confidence_permille(), observation.amount_basis_code(), amount_micros(observation.amount_basis()), observation.estimate_is_absent(), observation.estimate_is_known_zero()).map_err(|_| RenderError::SizeOverflow)
}

fn amount_micros(basis: AmountBasis) -> u64 {
    match basis {
        AmountBasis::Gross { usd_micros }
        | AmountBasis::Incremental { usd_micros }
        | AmountBasis::Uncertain { usd_micros } => usd_micros,
        AmountBasis::Absent | AmountBasis::KnownZero => 0,
    }
}

pub(super) fn claim_kind(resolution: &Resolution<'_>) -> &'static str {
    match resolution {
        Resolution::Resolved(_) => "resolved",
        Resolution::Ambiguous(_) => "ambiguous",
        Resolution::Unresolved => "unresolved",
    }
}

pub(super) fn render_evidence_header(
    output: &mut impl FmtWrite,
    finding_start: usize,
) -> Result<(), RenderError> {
    let y = finding_start
        .checked_add(20)
        .ok_or(RenderError::SizeOverflow)?;
    write!(
        output,
        "<text class=\"section-title\" x=\"24\" y=\"{y}\">Snapshot evidence</text>"
    )
    .map_err(|_| RenderError::SizeOverflow)
}

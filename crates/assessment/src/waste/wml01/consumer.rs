use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsInputError, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::decision::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, RateQuote, classify,
};
use super::quote::{ELIGIBLE_SERVICE_CODE, pricing_scope_digest};

pub const MAX_SAVINGS_RECOMMENDATIONS_BOUND: usize = MAX_SAVINGS_RECOMMENDATIONS;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("finding resource kind does not match the selected waste check")]
    ResourceKindMismatch,
    #[error("evidence does not bind to the current finding provenance")]
    EvidenceBindingMismatch,
    #[error("classifier did not produce a priced result: {0:?}")]
    NotPriced(Classification),
    #[error("quote is not bound to the exact finding and replica quantities")]
    QuoteBindingMismatch,
    #[error("quote was priced for a different region or service than the finding subject")]
    PricingScopeMismatch,
    #[error("duplicate endpoint subject in batch")]
    DuplicateBinding,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

fn current_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

fn amount_text(amount: i128) -> Result<String, ProjectionError> {
    if amount <= 0 {
        return Err(ProjectionError::AmountNotRepresentable);
    }
    let whole = amount / 1_000_000;
    let fraction =
        u64::try_from(amount % 1_000_000).map_err(|_| ProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(ProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(7)
        .ok_or(ProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:06}").map_err(|_| ProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

fn project_one(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: EndpointEvidence,
    quote: RateQuote,
) -> Result<String, ProjectionError> {
    let ordinal = current_ordinal(view, finding).ok_or(ProjectionError::NotCurrentFinding)?;
    if finding.finding().rule_id() != check.finding_rule_id() {
        return Err(ProjectionError::FindingRuleMismatch);
    }
    if finding.resource().kind.as_str() != ELIGIBLE_KIND {
        return Err(ProjectionError::ResourceKindMismatch);
    }
    let evidence_reference = *finding
        .finding()
        .selected_provenance()
        .evidence_reference()
        .as_bytes();
    if evidence.deployed_digest != Some(*finding.resource().digest().as_bytes())
        || evidence.period != Some(finding.finding().period())
        || evidence.evidence_reference != Some(evidence_reference)
        || evidence.finding_id != Some(*finding.stable_id().as_bytes())
        || evidence.kind != finding.resource().kind.as_str()
    {
        return Err(ProjectionError::EvidenceBindingMismatch);
    }
    let subject_scope =
        pricing_scope_digest(finding.resource().region.as_str(), ELIGIBLE_SERVICE_CODE);
    if quote.pricing_scope != Some(subject_scope) {
        return Err(ProjectionError::PricingScopeMismatch);
    }
    let expected_binding = quote.binding.ok_or(ProjectionError::QuoteBindingMismatch)?;
    let baseline = evidence
        .configured_min_replicas
        .ok_or(ProjectionError::QuoteBindingMismatch)?;
    let alternative = match check {
        CheckId::IdleEndpoint => 0,
        CheckId::OversizedInferenceMinimum => {
            let samples = evidence
                .daily_p95_concurrent_requests
                .ok_or(ProjectionError::QuoteBindingMismatch)?;
            let p95 = super::decision::complete_daily_p95(&samples)
                .ok_or(ProjectionError::QuoteBindingMismatch)?;
            super::decision::required_minimum_replicas(p95)
                .ok_or(ProjectionError::QuoteBindingMismatch)?
        }
    };
    let expected = super::decision::QuoteBinding::new(
        *finding.resource().digest().as_bytes(),
        *finding.stable_id().as_bytes(),
        evidence_reference,
        finding.finding().period(),
        evidence
            .instance_type_digest
            .ok_or(ProjectionError::QuoteBindingMismatch)?,
        baseline,
        alternative,
    )
    .ok_or(ProjectionError::QuoteBindingMismatch)?;
    if expected_binding != expected {
        return Err(ProjectionError::QuoteBindingMismatch);
    }
    let classification = classify(check, &evidence, quote);
    let Classification::Priced {
        monthly_savings_micros,
    } = classification
    else {
        return Err(ProjectionError::NotPriced(classification));
    };
    if !safe_report.finding_matches(
        ordinal,
        finding.finding(),
        finding.resource(),
        finding.rank(),
    ) {
        return Err(ProjectionError::NotCurrentFinding);
    }
    let amount = amount_text(monthly_savings_micros)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(amount.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation]).map_err(ProjectionError::Projection)
}

pub fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: EndpointEvidence,
    quote: RateQuote,
) -> Result<String, ProjectionError> {
    project_one(check, view, safe_report, finding, evidence, quote)
}

pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(CheckId, FindingView<'_>, EndpointEvidence, RateQuote)],
) -> Result<String, ProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ProjectionError::TooManyRows);
    }
    let mut seen: Vec<[u8; 32]> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for (check, finding, evidence, quote) in rows {
        let key = *finding.resource().digest().as_bytes();
        if seen.contains(&key) {
            return Err(ProjectionError::DuplicateBinding);
        }
        let document = project_one(*check, view, safe_report, *finding, *evidence, *quote)?;
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(ProjectionError::NotCurrentFinding)?;
        csv.len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(ProjectionError::OutputTooLarge)?;
        csv.try_reserve(body.len())
            .map_err(|_| ProjectionError::AmountNotRepresentable)?;
        csv.push_str(body);
        seen.try_reserve(1)
            .map_err(|_| ProjectionError::AmountNotRepresentable)?;
        seen.push(key);
    }
    Ok(csv)
}

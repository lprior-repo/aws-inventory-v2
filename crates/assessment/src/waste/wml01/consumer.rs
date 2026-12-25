use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use std::collections::{HashMap, HashSet};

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
    Projection(#[from] SavingsProjectionError),
}

fn same_finding(candidate: FindingView<'_>, requested: FindingView<'_>) -> bool {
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
}

/// Current findings and their ordinals, by stable ID, so a batch does not scan
/// the view once per row.
struct CurrentFindings<'view>(HashMap<[u8; 32], Vec<(usize, FindingView<'view>)>>);

impl<'view> CurrentFindings<'view> {
    fn of(view: &AssessmentView<'view>) -> Result<Self, ProjectionError> {
        let mut by_id: HashMap<[u8; 32], Vec<(usize, FindingView<'view>)>> = HashMap::new();
        for (ordinal, finding) in view.findings().enumerate() {
            by_id
                .try_reserve(1)
                .map_err(|_| ProjectionError::AmountNotRepresentable)?;
            let findings = by_id.entry(*finding.stable_id().as_bytes()).or_default();
            findings
                .try_reserve(1)
                .map_err(|_| ProjectionError::AmountNotRepresentable)?;
            findings.push((ordinal, finding));
        }
        Ok(Self(by_id))
    }

    fn ordinal(&self, requested: FindingView<'_>) -> Option<u32> {
        let (ordinal, _) = self
            .0
            .get(requested.stable_id().as_bytes())?
            .iter()
            .find(|(_, candidate)| same_finding(*candidate, requested))?;
        u32::try_from(*ordinal).ok()
    }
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

/// Validates one row and returns its savings amount.
fn validated_amount(
    check: CheckId,
    current: &CurrentFindings<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: EndpointEvidence,
    quote: RateQuote,
) -> Result<String, ProjectionError> {
    let ordinal = current
        .ordinal(finding)
        .ok_or(ProjectionError::NotCurrentFinding)?;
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
    amount_text(monthly_savings_micros)
}

type SavingsBatchRow<'data> = (CheckId, FindingView<'data>, EndpointEvidence, RateQuote);

/// Appends each valid row's finding and amount to `validated`, stopping at the
/// first rejected row.
fn validate_rows<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[SavingsBatchRow<'data>],
    validated: &mut Vec<(FindingView<'data>, String)>,
) -> Result<(), ProjectionError> {
    validated
        .try_reserve_exact(rows.len())
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    let mut seen = HashSet::new();
    seen.try_reserve(rows.len())
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    let current = CurrentFindings::of(view)?;
    for (check, finding, evidence, quote) in rows {
        if !seen.insert(*finding.resource().digest().as_bytes()) {
            return Err(ProjectionError::DuplicateBinding);
        }
        let amount = validated_amount(*check, &current, safe_report, *finding, *evidence, *quote)?;
        validated.push((*finding, amount));
    }
    Ok(())
}

fn encode_rows<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    validated: &[(FindingView<'data>, String)],
) -> Result<String, ProjectionError> {
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(validated.len())
        .map_err(|_| ProjectionError::AmountNotRepresentable)?;
    for (finding, amount) in validated {
        recommendations.push(SavingsRecommendationInput::new(
            *finding,
            Some(amount.as_str()),
            "USD",
            BillingPeriod::Monthly,
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(|error| match error {
        SavingsProjectionError::OutputTooLarge => ProjectionError::OutputTooLarge,
        other => ProjectionError::Projection(other),
    })
}

pub fn project_savings_row<'data>(
    check: CheckId,
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'data>,
    evidence: EndpointEvidence,
    quote: RateQuote,
) -> Result<String, ProjectionError> {
    project_savings_batch(view, safe_report, &[(check, finding, evidence, quote)])
}

pub fn project_savings_batch<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[SavingsBatchRow<'data>],
) -> Result<String, ProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ProjectionError::TooManyRows);
    }
    let mut validated = Vec::new();
    let outcome = validate_rows(view, safe_report, rows, &mut validated);
    // Encoding the accepted prefix before reporting a rejected row keeps errors
    // in row order: an earlier row's encoding failure is returned first.
    let csv = encode_rows(view, safe_report, &validated)?;
    outcome.map(|()| csv)
}

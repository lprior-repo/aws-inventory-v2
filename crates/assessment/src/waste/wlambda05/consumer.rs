//! Consumer boundary for wlambda05: binds classified Lambda subjects to exact
//! current-view evidence findings and projects savings through the existing
//! `report::csv::savings` consumer.
//!
//! Identity is the full resource key plus source, stable ID and the check's
//! rule ID; observation identity additionally requires the exact evidence
//! reference and period. A result whose binding does not match a current,
//! known-scope (non-historical) finding is never recommended or published. Duplicate
//! evidence collapses to one item per (check, subject, source, stable ID).
//! Expired-test-alias findings are hygiene-only: they carry no priced amount.

use super::{CheckId, Classification, FunctionEvidence, LambdaPolicy, NotAssessedReason};
use crate::evidence::fact::{EvidenceReference, ResourceScope, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;

/// Full resource and exact evidence identity bound to one assessment row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

impl LambdaBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

/// One bound subject/check input row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: FunctionEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: FunctionEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRequest {
    pub inputs: Vec<LambdaInput>,
    pub policy: LambdaPolicy,
}

/// Classification output. It is not publication: a priced classification must
/// be joined to exact current evidence by [`recommendations`] before use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
}

impl LambdaAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }
}

/// Evaluate a batch of inputs, deduplicating by full resource, check, source
/// and stable identity. The first observation for an identity wins, so
/// duplicate evidence yields exactly one item per subject and ID.
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
) -> Vec<LambdaResult> {
    let mut results: Vec<LambdaResult> = Vec::new();
    for input in inputs {
        let input_classification =
            super::classify_without_rates(input.check, input.evidence, policy);
        let mut result = LambdaResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: input_classification,
        };
        let binding_valid = finding_for_result(view, &result).is_some();
        if !binding_valid && input_classification != Classification::NotEligible {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some(existing) = results.iter_mut().find(|existing| {
            existing.check == input.check
                && existing.binding.resource == input.binding.resource
                && existing.binding.source == input.binding.source
                && existing.binding.stable_id == input.binding.stable_id
        }) {
            if binding_valid
                && matches!(
                    existing.classification,
                    Classification::NotAssessed(NotAssessedReason::InvalidBinding)
                )
            {
                *existing = result;
            }
            continue;
        }
        results.push(result);
    }
    results
}

/// Consuming boundary: evaluates publication and publishes only priced items.
pub fn assess_lambda(view: &AssessmentView<'_>, request: &LambdaRequest) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch(view, &request.inputs, request.policy),
    }
}

/// A Lambda projection bound to an evidence finding. Authentic values come from
/// [`recommendations`] and an assessment returned by [`assess_lambda`]; public
/// fields are only a projection claim that [`savings_input`] rederives.
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

/// The projected pricing outcome. Authentic `Priced` values carry a proven,
/// strictly positive monthly savings figure; hygiene and unpriced outcomes
/// carry an explicit reason and never an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

impl<'view> SavingsRecommendation<'view> {
    /// The resource ID from the bound finding, never a separate projection claim.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration key, matching the finding's rule.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// The selected provenance's exact evidence reference.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// The exact period the finding was observed in.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// The exact rule ID bytes the finding carries for this check.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`; authentic pricing requires
    /// a positive proven cost at or above the check's threshold.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible
            | SavingsOutcome::BelowThreshold => None,
        }
    }
}

fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

fn result_identity_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

fn dependency_scope_known(finding: &FindingView<'_>) -> bool {
    matches!(
        finding.finding().selected_context().scope(),
        ResourceScope::Known(_)
    )
}

fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &LambdaResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // Count every current identity conflict before scope or observation
    // filtering, so an unknown-scope duplicate cannot be hidden by a known one.
    if matches.next().is_some()
        || !dependency_scope_known(&finding)
        || !result_evidence_matches(result, &finding)
    {
        return None;
    }
    Some(finding)
}

/// Join each assessed Lambda result to its exact current-view, known-scope
/// finding. Active counterexamples (`NotEligible`) produce no recommendation. Priced results
/// carry their proven component; not-assessed and below-threshold results
/// (including hygiene-only expired test aliases) retain an explicit unpriced
/// outcomes, including `MissingRate` when supported pricing data is unavailable.
/// A subject with no matching current finding is skipped, never priced at a guess.
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_classification(result.classification),
            })
        })
        .collect()
}

/// Current-only recommendations: exact historical findings are excluded
/// individually, so a replaced observation is never priced.
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome.
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0 => Err(SavingsInputError::InvalidAmount),
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => Ok(Some(format_priced_amount(monthly_savings_micros))),
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

/// Build a report::csv::savings recommendation from an authentic Lambda
/// assessment and its current finding. The assessment must come from
/// [`assess_lambda`]; its private results are the sole source of the expected
/// outcome and amount. The public recommendation is only a projection claim:
/// its finding, subject, check and outcome must all match that assessment, and
/// nonpositive priced outcomes are rejected. Priced micro-USD is published only
/// with currency `USD`. A finding in any historical section is rejected.
/// Unpriced outcomes are validated against the assessment and yield no savings input.
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_classification(result.classification);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

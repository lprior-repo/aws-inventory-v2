#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

/// Full resource and exact evidence identity bound to one assessment row.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl DynamoDbBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.kind.as_str() == DYNAMODB_TABLE_KIND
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
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbInput {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbResult {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbRequest {
    pub inputs: Vec<DynamoDbInput>,
    pub rates: DynamoDbRates,
    pub policy: DynamoDbPolicy,
}

/// Published assessment boundary output.
///
/// Its state is private: consumers read it through accessors and must obtain
/// it from [`assess_dynamodb`], so a projection cannot mint a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbAssessment {
    items: Vec<DynamoDbResult>,
    priced_total_monthly_savings: i128,
    /// Only priced results are published; unpriced reasons are never savings.
    publication: Vec<DynamoDbResult>,
}

#[cfg(not(inventory_verus))]
impl DynamoDbAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[DynamoDbResult] {
        &self.items
    }

    /// Sum of the authentic priced components in this assessment.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// Only the priced results eligible for publication.
    pub fn publication(&self) -> &[DynamoDbResult] {
        &self.publication
    }
}

/// Evaluate a batch of inputs against the authoritative current view,
/// validating each binding before deduplicating by full resource, check,
/// source and stable identity. Identical authentic replays collapse to one
/// result; conflicting evidence for the same authentic observation is rejected
/// as invalid evidence regardless of input order. An invalid duplicate cannot
/// suppress a later authentic one. Without an authentic observation, the first
/// invalid result is retained. A priced, below-threshold, or unresolved-evidence
/// result whose identity or observation does not exactly match that view is
/// invalid-binding and never reaches publication totals.
#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[DynamoDbInput],
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Vec<DynamoDbResult> {
    let mut results: Vec<DynamoDbResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let mut result = DynamoDbResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: classify(input.check, input.evidence, policy, rates),
        };
        let binding_valid = finding_for_result(view, &result).is_some();
        if !binding_valid
            && matches!(
                result.classification,
                Classification::Priced { .. }
                    | Classification::BelowThreshold { .. }
                    | Classification::NotAssessed(
                        NotAssessedReason::MissingRate | NotAssessedReason::MissingCosts,
                    )
            )
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check
                    && existing.binding.resource == input.binding.resource
                    && existing.binding.source == input.binding.source
                    && existing.binding.stable_id == input.binding.stable_id
            })
        {
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            } else if binding_valid && *existing_valid && existing.evidence != result.evidence {
                // Contradictory payloads for the current identity are invalid
                // even if the first row was already classified as adverse.
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::InvalidEvidence);
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
#[cfg(not(inventory_verus))]
pub fn assess_dynamodb(view: &AssessmentView<'_>, request: &DynamoDbRequest) -> DynamoDbAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates);
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<DynamoDbResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    DynamoDbAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// A DynamoDB projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned
/// by [`assess_dynamodb`]. [`savings_input`] rederives the finding, outcome
/// and amount from the private assessment instead of trusting them.
/// `NotPriced` carries an explicit unpriced reason and never an amount.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

/// The projected pricing outcome. Authentic `Priced` values carry a proven,
/// strictly positive monthly savings figure; the consumer rejects nonpositive
/// or assessment-mismatched public projections.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DynamoDbSavingsProjectionError {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(SavingsOutcome),
    #[error("DynamoDB savings are monthly; other billing periods are unsupported")]
    UnsupportedBillingPeriod,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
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

    /// The positive priced component, present only for priced outcomes.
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

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        // Rank is section-local and can change when a finding is copied into
        // another current section. The underlying observation is the stable
        // historical identity; comparing the whole view would let that old
        // observation back in solely because its rank changed.
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &DynamoDbResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // One current observation per full identity/source/stable ID is required;
    // its exact evidence reference and period must also match the result.
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join each assessed DynamoDB result to its exact current-view finding.
/// Active counterexamples (`NotEligible`) produce no recommendation. Priced
/// results carry their proven component; not-assessed and below-threshold
/// results retain an explicit unpriced outcome. A subject with no matching
/// current finding is skipped, never priced at a guess.
#[cfg(not(inventory_verus))]
pub fn recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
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

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome.
#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

#[cfg(not(inventory_verus))]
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

/// Build a report::csv::savings recommendation from an authentic DynamoDB
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_dynamodb`]; its private results are
/// the sole source of the expected outcome and amount. The public
/// recommendation is only a projection claim: its finding, subject, check and
/// outcome must all match that assessment, and nonpositive priced outcomes
/// are rejected. A finding in any historical section is rejected even if an
/// identical finding also remains current; historical identity deliberately
/// ignores section-local rank changes. Unpriced outcomes are never projected.
#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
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
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

/// Current-only recommendations for the existing report::csv::savings
/// consumer. Exact historical findings are excluded individually; a new
/// observation with the same stable subject ID remains eligible after
/// replacing an older one.
#[cfg(not(inventory_verus))]
pub fn current_recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
    recommendations(view, assessment)
}

/// Project every current recommendation from an authentic assessment through
/// the existing savings CSV consumer. Any unpriced row fails the whole
/// projection before encoding, so an adverse result cannot publish a partial
/// or stale successful CSV. An assessment with no matching rows emits only
/// the CSV header.
#[cfg(not(inventory_verus))]
pub fn project_savings_csv<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    assessment: &DynamoDbAssessment,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, DynamoDbSavingsProjectionError> {
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency.into());
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(DynamoDbSavingsProjectionError::UnsupportedBillingPeriod);
    }
    let recommendations = current_recommendations(view, assessment);
    if recommendations.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRecommendations {
            actual: recommendations.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        }
        .into());
    }
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for recommendation in &recommendations {
        amounts.push(priced_amount_text(recommendation));
    }

    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for (recommendation, amount) in recommendations.iter().zip(&amounts) {
        let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            amount.as_deref(),
            currency,
            billing_period,
        )?
        else {
            return Err(DynamoDbSavingsProjectionError::NotPriced(
                recommendation.outcome,
            ));
        };
        inputs.push(input);
    }
    Ok(encode_savings_csv(view, safe_report, &inputs)?)
}

/// Assess the current DynamoDB batch and carry the authentic output into the
/// public savings CSV consumer. No caller-supplied classification is accepted.
#[cfg(not(inventory_verus))]
pub fn assess_and_project_savings_csv<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    request: &DynamoDbRequest,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<(DynamoDbAssessment, String), DynamoDbSavingsProjectionError> {
    let assessment = assess_dynamodb(view, request);
    let csv = project_savings_csv(view, safe_report, &assessment, currency, billing_period)?;
    Ok((assessment, csv))
}

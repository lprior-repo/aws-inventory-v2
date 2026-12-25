use super::{
    AccountDurationUsage, Architecture, CheckId, Classification, FunctionEvidence, LambdaPolicy,
    LambdaPriceError, LambdaRates, NotAssessedReason,
};
use crate::evidence::fact::{EvidenceReference, ResourceScope, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::{Region, ResourceKey};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_architecture: Option<Architecture>,
    pub observed_architecture_compatible: Option<bool>,
    pub observed_duration_gb_seconds: Option<i128>,
    pub observed_requests: Option<i128>,
    pub observed_arch_share_scaled: Option<i128>,
    pub observed_alias_name: Option<[u8; 128]>,
    pub observed_alias_invocations_90d: Option<i128>,
    pub observed_alias_references_complete: Option<bool>,
    pub observed_alias_has_production_reference: Option<bool>,
    pub observed_alias_has_event_source_mapping: Option<bool>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: FunctionEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: FunctionEvidence,
    pub classification: Classification,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRequest {
    pub inputs: Vec<LambdaInput>,
    pub policy: LambdaPolicy,
    pub rates: LambdaRates,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
}

impl LambdaAssessment {
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }
}

pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Vec<LambdaResult> {
    classify_batch_with_rates(view, inputs, policy, |_| Ok(rates), None)
}

pub fn classify_batch_with_price_index(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    index: &crate::prices::p02::PriceIndex,
) -> Vec<LambdaResult> {
    let rates = LambdaRates::from_price_index(index);
    classify_batch_with_rates(view, inputs, policy, |_| rates, Some(index.region()))
}

pub fn classify_batch_with_price_index_and_usage(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    index: &crate::prices::p02::PriceIndex,
    usage: AccountDurationUsage,
) -> Vec<LambdaResult> {
    classify_batch_with_rates(
        view,
        inputs,
        policy,
        |input| {
            LambdaRates::from_price_index_for_usage(
                index,
                usage,
                input.evidence.duration_gb_seconds,
                input.evidence.arch_share_scaled,
            )
        },
        Some(index.region()),
    )
}

fn classify_batch_with_rates<F>(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: F,
    price_region: Option<&Region>,
) -> Vec<LambdaResult>
where
    F: Fn(&LambdaInput) -> Result<LambdaRates, LambdaPriceError>,
{
    let mut results: Vec<LambdaResult> = Vec::new();
    for input in inputs {
        let input_classification = super::classify_with_price_result(
            input.check,
            input.evidence,
            policy,
            rates(input),
        );
        let mut result = LambdaResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: input_classification,
        };
        let observation_valid = match input.check {
            CheckId::ArchPriceDelta => {
                input.binding.observed_architecture == Some(input.evidence.architecture)
                    && input.evidence.architecture_compatible
                        == input.binding.observed_architecture_compatible
                    && input.evidence.duration_gb_seconds
                        == input.binding.observed_duration_gb_seconds
                    && input.evidence.requests == input.binding.observed_requests
                    && input.evidence.arch_share_scaled == input.binding.observed_arch_share_scaled
                    && price_region.is_none_or(|region| region == &input.binding.resource.region)
            }
            CheckId::ExpiredTestAlias => {
                input.evidence.alias_name == input.binding.observed_alias_name
                    && input.evidence.alias_invocations_90d
                        == input.binding.observed_alias_invocations_90d
                    && input.evidence.alias_references_complete
                        == input.binding.observed_alias_references_complete
                    && input.evidence.alias_has_production_reference
                        == input.binding.observed_alias_has_production_reference
                    && input.evidence.alias_has_event_source_mapping
                        == input.binding.observed_alias_has_event_source_mapping
            }
        };
        let binding_valid = finding_for_result(view, &result).is_some() && observation_valid;
        if !binding_valid
            && (input_classification != Classification::NotEligible || !observation_valid)
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some(existing) = results.iter_mut().find(|existing| {
            existing.check == input.check
                && existing.binding.resource == input.binding.resource
                && existing.binding.source == input.binding.source
                && existing.binding.stable_id == input.binding.stable_id
        }) {
            merge_duplicate(existing, result);
            continue;
        }
        results.push(result);
    }
    results
}

const INVALID_BINDING: Classification =
    Classification::NotAssessed(NotAssessedReason::InvalidBinding);

/// Folds another row for the same (check, resource, source, stable ID) into the
/// retained one. The outcome does not depend on row order:
///
/// - identical rows are idempotent;
/// - a row that does not bind to the current finding is not evidence about it,
///   so it never displaces, or conflicts with, a row that does;
/// - any other disagreement fails closed. An exclusion wins, as in `wlambda02`,
///   otherwise the evidence conflicts. Disputed observations become unknown.
fn merge_duplicate(existing: &mut LambdaResult, new: LambdaResult) {
    if *existing == new {
        return;
    }
    let classification = match (
        existing.classification == INVALID_BINDING,
        new.classification == INVALID_BINDING,
    ) {
        (true, false) => {
            *existing = new;
            return;
        }
        (false, true) => return,
        (true, true) => INVALID_BINDING,
        (false, false) => merge_conflicting(existing.classification, new.classification),
    };
    existing.classification = classification;
    existing.evidence = merge_evidence(existing.evidence, new.evidence);
    merge_binding(&mut existing.binding, new.binding);
}

fn merge_conflicting(current: Classification, new: Classification) -> Classification {
    if current == Classification::NotEligible || new == Classification::NotEligible {
        Classification::NotEligible
    } else {
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    }
}

/// The agreed observation, or unknown when the rows disagree.
fn agreed<T: PartialEq>(left: Option<T>, right: Option<T>) -> Option<T> {
    if left == right { left } else { None }
}

fn merge_evidence(left: FunctionEvidence, right: FunctionEvidence) -> FunctionEvidence {
    FunctionEvidence {
        // Architecture has no unknown value. Arm64 is the ineligible one.
        architecture: if left.architecture == right.architecture {
            left.architecture
        } else {
            Architecture::Arm64
        },
        architecture_compatible: agreed(
            left.architecture_compatible,
            right.architecture_compatible,
        ),
        duration_gb_seconds: agreed(left.duration_gb_seconds, right.duration_gb_seconds),
        requests: agreed(left.requests, right.requests),
        arch_share_scaled: agreed(left.arch_share_scaled, right.arch_share_scaled),
        alias_name: agreed(left.alias_name, right.alias_name),
        alias_invocations_90d: agreed(left.alias_invocations_90d, right.alias_invocations_90d),
        alias_references_complete: agreed(
            left.alias_references_complete,
            right.alias_references_complete,
        ),
        alias_has_production_reference: agreed(
            left.alias_has_production_reference,
            right.alias_has_production_reference,
        ),
        alias_has_event_source_mapping: agreed(
            left.alias_has_event_source_mapping,
            right.alias_has_event_source_mapping,
        ),
    }
}

/// Resource, source and stable ID already agree. The provenance pair has no
/// unknown value, so the smallest one is kept to stay independent of row order.
fn merge_binding(existing: &mut LambdaBinding, new: LambdaBinding) {
    if (new.period, new.evidence_reference.as_bytes())
        < (existing.period, existing.evidence_reference.as_bytes())
    {
        existing.period = new.period;
        existing.evidence_reference = new.evidence_reference;
    }
    existing.observed_architecture =
        agreed(existing.observed_architecture, new.observed_architecture);
    existing.observed_architecture_compatible = agreed(
        existing.observed_architecture_compatible,
        new.observed_architecture_compatible,
    );
    existing.observed_duration_gb_seconds = agreed(
        existing.observed_duration_gb_seconds,
        new.observed_duration_gb_seconds,
    );
    existing.observed_requests = agreed(existing.observed_requests, new.observed_requests);
    existing.observed_arch_share_scaled = agreed(
        existing.observed_arch_share_scaled,
        new.observed_arch_share_scaled,
    );
    existing.observed_alias_name = agreed(existing.observed_alias_name, new.observed_alias_name);
    existing.observed_alias_invocations_90d = agreed(
        existing.observed_alias_invocations_90d,
        new.observed_alias_invocations_90d,
    );
    existing.observed_alias_references_complete = agreed(
        existing.observed_alias_references_complete,
        new.observed_alias_references_complete,
    );
    existing.observed_alias_has_production_reference = agreed(
        existing.observed_alias_has_production_reference,
        new.observed_alias_has_production_reference,
    );
    existing.observed_alias_has_event_source_mapping = agreed(
        existing.observed_alias_has_event_source_mapping,
        new.observed_alias_has_event_source_mapping,
    );
}

pub fn assess_lambda(view: &AssessmentView<'_>, request: &LambdaRequest) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch(view, &request.inputs, request.policy, request.rates),
    }
}

pub fn assess_lambda_with_price_index(
    view: &AssessmentView<'_>,
    request: &LambdaRequest,
    index: &crate::prices::p02::PriceIndex,
) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch_with_price_index(view, &request.inputs, request.policy, index),
    }
}

pub fn assess_lambda_with_price_index_and_usage(
    view: &AssessmentView<'_>,
    request: &LambdaRequest,
    index: &crate::prices::p02::PriceIndex,
    usage: AccountDurationUsage,
) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch_with_price_index_and_usage(
            view,
            &request.inputs,
            request.policy,
            index,
            usage,
        ),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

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
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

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
    if matches.next().is_some()
        || !dependency_scope_known(&finding)
        || !result_evidence_matches(result, &finding)
    {
        return None;
    }
    Some(finding)
}

pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
        .filter(|result| {
            result.check != CheckId::ExpiredTestAlias
                || !matches!(
                    result.classification,
                    Classification::NotAssessed(
                        NotAssessedReason::MissingAliasEvidence
                            | NotAssessedReason::InvalidQuantity
                            | NotAssessedReason::ConflictingEvidence
                    )
                )
        })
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

pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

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

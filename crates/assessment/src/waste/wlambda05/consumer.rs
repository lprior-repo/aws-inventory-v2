use super::{
    AccountDurationUsage, Architecture, CheckId, Classification, FunctionEvidence, LambdaPolicy,
    LambdaPriceError, LambdaRates, NotAssessedReason,
};
use crate::evidence::fact::{EvidenceReference, ResourceScope, StableId};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use crate::waste::live_consumer::{self, format_priced_amount};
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

live_consumer::impl_binding_matches!(LambdaBinding);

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
    #[must_use]
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }
}

#[must_use]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Vec<LambdaResult> {
    classify_batch_with_rates(view, inputs, policy, |_| Ok(rates), None)
}

#[must_use]
pub fn classify_batch_with_price_index(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    index: &crate::prices::p02::PriceIndex,
) -> Vec<LambdaResult> {
    let rates = LambdaRates::from_price_index(index);
    classify_batch_with_rates(view, inputs, policy, |_| rates, Some(index.region()))
}

#[must_use]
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

fn observation_matches(input: &LambdaInput, price_region: Option<&Region>) -> bool {
    match input.check {
        CheckId::ArchPriceDelta => {
            input.binding.observed_architecture == Some(input.evidence.architecture)
                && input.evidence.architecture_compatible
                    == input.binding.observed_architecture_compatible
                && input.evidence.duration_gb_seconds == input.binding.observed_duration_gb_seconds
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
    }
}

fn distinct_stable_prefixes(inputs: &[LambdaInput]) -> bool {
    const LIMIT: usize = 64;
    if !(17..=LIMIT).contains(&inputs.len()) {
        return false;
    }
    let mut words = [0u64; LIMIT];
    for (index, input) in inputs.iter().enumerate() {
        let Some(bytes) = input.binding.stable_id.as_bytes().first_chunk() else {
            return false;
        };
        let word = u64::from_ne_bytes(*bytes);
        let (prior, remaining) = words.split_at_mut(index);
        if prior.contains(&word) {
            return false;
        }
        if let Some(slot) = remaining.first_mut() {
            *slot = word;
        }
    }
    true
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
    let classify = |input: &LambdaInput| LambdaResult {
        binding: input.binding.clone(),
        check: input.check,
        evidence: input.evidence,
        classification: input_classification(view, input, policy, &rates, price_region),
    };
    if distinct_stable_prefixes(inputs) {
        return inputs.iter().map(classify).collect();
    }
    crate::waste::bindings::fold_bindings(
        inputs,
        |input| {
            (
                &input.binding.stable_id,
                input.check.as_str(),
                &input.binding.resource,
                input.binding.source.as_str(),
            )
        },
        |input| (classify(input), ()),
        |existing, (), input| {
            merge_duplicate(
                existing,
                input,
                &input_classification(view, input, policy, &rates, price_region),
            )
        },
    )
}

const INVALID_BINDING: Classification =
    Classification::NotAssessed(NotAssessedReason::InvalidBinding);

fn binding_matches(check: CheckId, binding: &LambdaBinding, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == check.as_str().as_bytes() && binding.matches_identity(finding)
}

fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    binding_matches(result.check, &result.binding, finding)
        && result.binding.matches_observation(finding)
}

fn bound_finding<'view>(
    view: &AssessmentView<'view>,
    check: CheckId,
    binding: &LambdaBinding,
) -> Option<FindingView<'view>> {
    live_consumer::unique_current_finding(view, binding.source.as_bytes(), |_, finding| {
        binding_matches(check, binding, finding)
    })
    .filter(|finding| dependency_scope_known(finding) && binding.matches_observation(finding))
}

fn input_classification<F>(
    view: &AssessmentView<'_>,
    input: &LambdaInput,
    policy: LambdaPolicy,
    rates: &F,
    price_region: Option<&Region>,
) -> Classification
where
    F: Fn(&LambdaInput) -> Result<LambdaRates, LambdaPriceError>,
{
    let classification =
        super::classify_with_price_result(input.check, &input.evidence, policy, &rates(input));
    if observation_matches(input, price_region)
        && (classification == Classification::NotEligible
            || bound_finding(view, input.check, &input.binding).is_some())
    {
        classification
    } else {
        INVALID_BINDING
    }
}

fn merge_duplicate(
    existing: &mut LambdaResult,
    input: &LambdaInput,
    classification: &Classification,
) {
    if existing.check == input.check
        && existing.binding == input.binding
        && existing.evidence == input.evidence
        && existing.classification == *classification
    {
        return;
    }
    let result = match (
        existing.classification == INVALID_BINDING,
        *classification == INVALID_BINDING,
    ) {
        (true, false) => {
            *existing = LambdaResult {
                binding: input.binding.clone(),
                check: input.check,
                evidence: input.evidence,
                classification: *classification,
            };
            return;
        }
        (false, true) => return,
        (true, true) => INVALID_BINDING,
        (false, false) => merge_conflicting(&existing.classification, classification),
    };
    existing.classification = result;
    existing.evidence = merge_evidence(&existing.evidence, &input.evidence);
    merge_binding(&mut existing.binding, &input.binding);
}

fn merge_conflicting(current: &Classification, new: &Classification) -> Classification {
    if *current == Classification::NotEligible || *new == Classification::NotEligible {
        Classification::NotEligible
    } else {
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    }
}

fn agreed<T: PartialEq>(left: Option<T>, right: Option<T>) -> Option<T> {
    if left == right { left } else { None }
}

fn merge_evidence(left: &FunctionEvidence, right: &FunctionEvidence) -> FunctionEvidence {
    FunctionEvidence {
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

fn merge_binding(existing: &mut LambdaBinding, new: &LambdaBinding) {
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

#[must_use]
pub fn assess_lambda(view: &AssessmentView<'_>, request: &LambdaRequest) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch(view, &request.inputs, request.policy, request.rates),
    }
}

#[must_use]
pub fn assess_lambda_with_price_index(
    view: &AssessmentView<'_>,
    request: &LambdaRequest,
    index: &crate::prices::p02::PriceIndex,
) -> LambdaAssessment {
    LambdaAssessment {
        items: classify_batch_with_price_index(view, &request.inputs, request.policy, index),
    }
}

#[must_use]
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

crate::waste::live_consumer::savings_recommendation!();

pub type SavingsOutcome = live_consumer::SavingsOutcome<NotAssessedReason>;

live_consumer::impl_outcome_from_classification!(Classification, SavingsOutcome);

live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation, priced);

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
    bound_finding(view, result.check, &result.binding)
}

pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    live_consumer::project_recommendations(
        view,
        &assessment.items,
        |result| {
            !matches!(result.classification, Classification::NotEligible)
                && (result.check != CheckId::ExpiredTestAlias
                    || !matches!(
                        result.classification,
                        Classification::NotAssessed(
                            NotAssessedReason::MissingAliasEvidence
                                | NotAssessedReason::InvalidQuantity
                                | NotAssessedReason::ConflictingEvidence
                        )
                    ))
        },
        finding_for_result,
        |result, finding| SavingsRecommendation {
            check: result.check,
            finding,
            outcome: outcome_from_classification(result.classification),
        },
    )
}

#[must_use]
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

live_consumer::impl_savings_input!(LambdaAssessment, currency: "USD");

mod decision;

pub use decision::{
    CheckId, Classification, LambdaEvidence, LambdaPolicy, NotAssessedReason, ResolvedRate,
    ResourceKind,
};

#[cfg(not(inventory_verus))]
pub fn region_binding(region: &Region) -> [u8; 32] {
    *blake3::hash(region.as_str().as_bytes()).as_bytes()
}

#[cfg(not(inventory_verus))]
pub fn resolve_published_rate(
    index: &PriceIndex,
    partition: Partition,
    region: &Region,
    at: PriceInstant,
    memory_mib: Option<i128>,
) -> ResolvedRate {
    use crate::prices::p01::Currency;

    let binding = region_binding(region);
    let unpriced = || ResolvedRate::unpriced(memory_mib, Some(binding));
    if memory_mib.is_none_or(|memory| memory <= 0)
        || index.partition() != partition
        || index.region() != region
        || region == &Region::Global
        || at.date() > index.source_date()
    {
        return unpriced();
    }
    let Some(memory_mib) = memory_mib else {
        return unpriced();
    };
    let mut selected = None;
    for offer in index.products() {
        if offer.product_family() != Some("AWSLambda")
            || !offer.dimensions().iter().any(|(key, value)| {
                key == "group" && value == "AWS-Lambda-Provisioned-Concurrency-GB-Second"
            })
            || !offer.dimensions().iter().any(|(key, value)| {
                key == "memorytype"
                    && value
                        .strip_suffix(" MB")
                        .and_then(|memory| memory.parse::<i128>().ok())
                        == Some(memory_mib)
            })
        {
            continue;
        }
        for (position, rate) in offer.rates().iter().enumerate() {
            if offer
                .dimensions()
                .iter()
                .find(|(key, _)| key == "regionCode")
                .is_none_or(|(_, value)| value != region.as_str())
            {
                continue;
            }
            if rate.term_type() != "OnDemand"
                || rate.unit() != "GB-Second"
                || rate.amount().currency() != Currency::USD
                || !rate.effective_interval().contains_instant(at)
                || !rate.begin_range().bytes().all(|byte| byte == b'0')
                || rate.end_range() != "Inf"
            {
                continue;
            }
            let Some(metadata) = offer.rate_metadata(position) else {
                return unpriced();
            };
            if !metadata.term_attributes().is_empty() || !metadata.applies_to().is_empty() {
                continue;
            }
            if selected.is_some() {
                return unpriced();
            }
            selected = Some(rate.amount().scaled_units());
        }
    }
    let Some(rate_scaled_usd) = selected else {
        return unpriced();
    };
    let Some(rate_micros_per_gb_second) = decision::rate_micros_per_gb_second(rate_scaled_usd)
    else {
        return unpriced();
    };
    ResolvedRate::from_published_quote(
        rate_micros_per_gb_second,
        memory_mib,
        binding,
        *index.source_sha256(),
    )
}
use crate::prices::p02::{PriceIndex, PriceInstant};

use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: LambdaEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: LambdaEvidence,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRequest {
    pub inputs: Vec<LambdaInput>,
    pub policy: LambdaPolicy,
    pub rate: ResolvedRate,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<LambdaResult>,
}

#[cfg(not(inventory_verus))]
impl LambdaAssessment {
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[LambdaResult] {
        &self.publication
    }
}

#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rate: ResolvedRate,
) -> Vec<LambdaResult> {
    let mut results: Vec<LambdaResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let (classification, deployed_identity_matches) = decision::classify_bound_resource(
            input.check,
            input.evidence,
            policy,
            rate,
            *input.binding.resource.digest().as_bytes(),
        );
        let mut result = LambdaResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification,
        };
        let region_matches =
            result.evidence.region_digest == Some(region_binding(&result.binding.resource.region));
        let bound_finding = finding_for_result(view, &result);
        let binding_valid = deployed_identity_matches && region_matches && bound_finding.is_some();
        if !binding_valid && matches!(result.classification, Classification::Priced { .. }) {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check && existing.binding.resource == input.binding.resource
            })
        {
            if matches!(
                existing.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            ) {
                continue;
            }
            if existing.binding.stable_id != input.binding.stable_id
                || existing.binding.source != input.binding.source
                || existing.binding.evidence_reference != input.binding.evidence_reference
                || existing.binding.period != input.binding.period
                || existing.evidence != input.evidence
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                *existing_valid = false;
            } else if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    let mut remaining_results = results.as_mut_slice();
    let mut remaining_validity = binding_validity.as_mut_slice();
    while let (Some((first, rest_results)), Some((first_valid, rest_validity))) = (
        remaining_results.split_first_mut(),
        remaining_validity.split_first_mut(),
    ) {
        for (other, other_valid) in rest_results.iter_mut().zip(rest_validity.iter_mut()) {
            if first.binding.resource == other.binding.resource
                && first.check != other.check
                && (first.evidence.resource_kind != other.evidence.resource_kind
                    || first.evidence.provisioned_concurrency
                        != other.evidence.provisioned_concurrency
                    || first.evidence.lookback_hours != other.evidence.lookback_hours
                    || first.evidence.required_floor_excluded
                        != other.evidence.required_floor_excluded
                    || first.evidence.memory_mib != other.evidence.memory_mib
                    || first.evidence.region_digest != other.evidence.region_digest
                    || first.evidence.deployed_resource_digest
                        != other.evidence.deployed_resource_digest)
            {
                first.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                other.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                *first_valid = false;
                *other_valid = false;
            }
        }
        remaining_results = rest_results;
        remaining_validity = rest_validity;
    }
    let mut remaining_results = results.as_mut_slice();
    let mut remaining_validity = binding_validity.as_mut_slice();
    while let (Some((first, rest_results)), Some((first_valid, rest_validity))) = (
        remaining_results.split_first_mut(),
        remaining_validity.split_first_mut(),
    ) {
        for (other, other_valid) in rest_results.iter_mut().zip(rest_validity.iter_mut()) {
            if *first_valid
                && *other_valid
                && first.binding.resource == other.binding.resource
                && first.check != other.check
                && let (
                    Classification::Priced {
                        monthly_savings: first_savings,
                    },
                    Classification::Priced {
                        monthly_savings: other_savings,
                    },
                ) = (first.classification, other.classification)
            {
                let first_keeps_claim = first_savings >= other_savings;
                if first_keeps_claim {
                    other.classification = Classification::FindingWithoutSavings;
                    *other_valid = false;
                } else {
                    first.classification = Classification::FindingWithoutSavings;
                    *first_valid = false;
                }
            }
        }
        remaining_results = rest_results;
        remaining_validity = rest_validity;
    }
    results
}

#[cfg(not(inventory_verus))]
pub fn assess_lambda(view: &AssessmentView<'_>, request: &LambdaRequest) -> LambdaAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rate);
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<LambdaResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    LambdaAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    FindingWithoutSavings,
    NotPriced { reason: NotAssessedReason },
    NotEligible,
}

#[cfg(not(inventory_verus))]
fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::FindingWithoutSavings => SavingsOutcome::FindingWithoutSavings,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

#[cfg(not(inventory_verus))]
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
            | SavingsOutcome::FindingWithoutSavings
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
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
    result: &LambdaResult,
) -> Option<FindingView<'view>> {
    let mut identity_matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            finding.finding().rule_id() == result.check.as_str().as_bytes()
                && finding.resource() == &result.binding.resource
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let first_identity_match = identity_matches.next()?;
    if identity_matches.any(|other| other.finding() != first_identity_match.finding()) {
        return None;
    }

    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.any(|other| other.finding() != finding.finding())
        || !result_evidence_matches(result, &finding)
    {
        return None;
    }
    Some(finding)
}

#[cfg(not(inventory_verus))]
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
        format!("{whole}.{:06}", fraction)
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
        SavingsOutcome::FindingWithoutSavings
        | SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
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
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(expected_finding, amount, "USD", BillingPeriod::Monthly)
        .map(Some)
}

#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wlambda01/tests.rs");
}

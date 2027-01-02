use super::micros;
mod decision;

pub use decision::{
    CheckId, Classification, LambdaEvidence, LambdaPolicy, NotAssessedReason, ResolvedRate,
    ResourceKind,
};

#[cfg(not(inventory_verus))]
#[must_use]
pub fn region_binding(region: &Region) -> [u8; 32] {
    *blake3::hash(region.as_str().as_bytes()).as_bytes()
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn resolve_published_rate(
    index: &PriceIndex,
    partition: Partition,
    region: &Region,
    at: PriceInstant,
    memory_mib: Option<i128>,
) -> ResolvedRate {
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
    let Some(present_memory_mib) = memory_mib else {
        return unpriced();
    };
    let criteria = RateCriteria {
        region,
        at,
        memory_mib: present_memory_mib,
    };
    let Some(rate_scaled_usd) = select_published_rate(index, &criteria) else {
        return unpriced();
    };
    let Some(rate_scaled_per_gb_second) = decision::rate_scaled_per_gb_second(rate_scaled_usd)
    else {
        return unpriced();
    };
    ResolvedRate::from_published_quote(
        rate_scaled_per_gb_second,
        present_memory_mib,
        &binding,
        index.source_sha256(),
    )
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct RateCriteria<'a> {
    region: &'a Region,
    at: PriceInstant,
    memory_mib: i128,
}

#[cfg(not(inventory_verus))]
fn select_published_rate(index: &PriceIndex, criteria: &RateCriteria<'_>) -> Option<i128> {
    let mut selected = None;
    for offer in index.products() {
        if !offer_matches_memory(offer, criteria.memory_mib) {
            continue;
        }
        for (position, rate) in offer.rates().iter().enumerate() {
            select_rate(offer, position, rate, criteria, &mut selected)?;
        }
    }
    selected
}

#[cfg(not(inventory_verus))]
fn offer_matches_memory(offer: &crate::prices::p02::SkuOffer, memory_mib: i128) -> bool {
    offer.product_family() == Some("AWSLambda")
        && offer.dimensions().iter().any(|(key, value)| {
            key == "group" && value == "AWS-Lambda-Provisioned-Concurrency-GB-Second"
        })
        && offer.dimensions().iter().any(|(key, value)| {
            key == "memorytype"
                && value
                    .strip_suffix(" MB")
                    .and_then(|memory| memory.parse::<i128>().ok())
                    == Some(memory_mib)
        })
}

#[cfg(not(inventory_verus))]
fn select_rate(
    offer: &crate::prices::p02::SkuOffer,
    position: usize,
    rate: &crate::prices::p02::IndexedRate,
    criteria: &RateCriteria<'_>,
    selected: &mut Option<i128>,
) -> Option<()> {
    use crate::prices::p01::Currency;

    if offer
        .dimensions()
        .iter()
        .find(|(key, _)| key == "regionCode")
        .is_none_or(|(_, value)| value != criteria.region.as_str())
    {
        return Some(());
    }
    if rate.term_type() != "OnDemand"
        || rate.unit() != "GB-Second"
        || rate.amount().currency() != Currency::USD
        || !rate.effective_interval().contains_instant(criteria.at)
        || !rate.is_untiered()
    {
        return Some(());
    }
    let metadata = offer.rate_metadata(position)?;
    if !metadata.term_attributes().is_empty() || !metadata.applies_to().is_empty() {
        return Some(());
    }
    if selected.is_some() {
        return None;
    }
    *selected = Some(rate.amount().scaled_units());
    Some(())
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
live_consumer::impl_binding_matches!(LambdaBinding);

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
record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct LambdaAssessment {
        items: Vec<LambdaResult> => borrow &[LambdaResult],
        priced_total_monthly_savings: i128 => value,
        publication: Vec<LambdaResult> => borrow &[LambdaResult],
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rate: &ResolvedRate,
) -> Vec<LambdaResult> {
    let mut results = crate::waste::bindings::fold_bindings(
        inputs,
        |input| (&input.binding.resource, input.check.as_str()),
        |input| {
            let (classification, deployed_identity_matches) = decision::classify_bound_resource(
                input.check,
                &input.evidence,
                policy,
                rate,
                input.binding.resource.digest().as_bytes(),
            );
            let mut result = LambdaResult {
                binding: input.binding.clone(),
                check: input.check,
                evidence: input.evidence,
                classification,
            };
            let region_matches = result.evidence.region_digest
                == Some(region_binding(&result.binding.resource.region));
            let binding_valid = deployed_identity_matches
                && region_matches
                && finding_for_result(view, &result).is_some();
            if !binding_valid && matches!(result.classification, Classification::Priced { .. }) {
                result.classification =
                    Classification::NotAssessed(NotAssessedReason::InvalidBinding);
            }
            (result, ())
        },
        |existing, (), input| {
            if existing.classification
                == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            {
                return;
            }
            if existing.binding != input.binding || existing.evidence != input.evidence {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
            }
        },
    );
    reconcile_checks(&mut results);
    results
}

#[cfg(not(inventory_verus))]
fn reconcile_checks(results: &mut [LambdaResult]) {
    let mut first = std::collections::BTreeMap::new();
    for row in results {
        let key = &row.binding.resource;
        let Some((evidence, classification)) = first.remove(key) else {
            first.insert(key, (&row.evidence, &mut row.classification));
            continue;
        };
        reconcile_pair(
            evidence,
            classification,
            &row.evidence,
            &mut row.classification,
        );
    }
}

#[cfg(not(inventory_verus))]
fn reconcile_pair(
    a: &LambdaEvidence,
    first: &mut Classification,
    b: &LambdaEvidence,
    second: &mut Classification,
) {
    if a.resource_kind != b.resource_kind
        || a.provisioned_concurrency != b.provisioned_concurrency
        || a.lookback_hours != b.lookback_hours
        || a.required_floor_excluded != b.required_floor_excluded
        || a.memory_mib != b.memory_mib
        || a.region_digest != b.region_digest
        || a.deployed_resource_digest != b.deployed_resource_digest
    {
        *first = Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
        *second = *first;
        return;
    }
    let (
        Classification::Priced {
            monthly_savings: left,
        },
        Classification::Priced {
            monthly_savings: right,
        },
    ) = (*first, *second)
    else {
        return;
    };
    let loser = if left >= right { second } else { first };
    *loser = Classification::FindingWithoutSavings;
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess_lambda(view: &AssessmentView<'_>, request: &LambdaRequest) -> LambdaAssessment {
    let mut items = classify_batch(view, &request.inputs, request.policy, &request.rate);
    let (priced_total_monthly_savings, publication) = live_consumer::publish_checked(
        &mut items,
        |item| match item.classification {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            Classification::FindingWithoutSavings
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
        },
        |item| {
            item.classification = Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        },
    );
    LambdaAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[cfg(not(inventory_verus))]
crate::waste::live_consumer::savings_recommendation!();

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    FindingWithoutSavings,
    NotPriced { reason: NotAssessedReason },
    NotEligible,
}

#[cfg(not(inventory_verus))]
fn outcome_from_classification(classification: &Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: *monthly_savings,
        },
        Classification::FindingWithoutSavings => SavingsOutcome::FindingWithoutSavings,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason: *reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation);

impl<'view> SavingsRecommendation<'view> {
    #[must_use]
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
fn result_identity_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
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
live_consumer::impl_recommendations!(LambdaAssessment, borrow_classification);

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: &SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => live_consumer::priced_amount_text(*monthly_savings_micros).map(Some),
        SavingsOutcome::FindingWithoutSavings
        | SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct SavingsInputOptions<'view> {
    pub amount: Option<&'view str>,
    pub currency: &'view str,
    pub billing_period: BillingPeriod,
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &SavingsRecommendation<'data>,
    options: &SavingsInputOptions<'view>,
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
    let Some(validated) = live_consumer::validated_savings(
        live_consumer::verified_result(
            view,
            &recommendation.finding,
            assessment.items(),
            |result| {
                (result.check == recommendation.check
                    && result_evidence_matches(result, &recommendation.finding))
                .then_some(result.binding.source.as_bytes())
            },
            finding_for_result,
        )?,
        |result| outcome_from_classification(&result.classification),
        &recommendation.outcome,
        outcome_amount_text,
        options.amount,
        |_| Ok(()),
    )?
    else {
        return Ok(None);
    };
    if options.currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if options.billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    live_consumer::build_savings_input(validated, options.currency, options.billing_period)
        .map(Some)
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use crate::waste::live_consumer::{self, is_historical, source_link_matches};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wlambda01/tests.rs");
}

//! wlambda01 — Lambda provisioned concurrency waste checks: idle provisioned
//! concurrency and excess provisioned concurrency.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: an authority-resolved published Lambda provisioned-concurrency
//! GB-second quote, configured function memory, and a fixed 730-hour monthly
//! estimate. The observation lookback is required to establish demand evidence,
//! but is not itself a billing period. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero or a savings claim. A hygiene
//! flag alone (provisioned level configured) never produces a billing claim
//! without a proven quantity and a resolved rate; an unresolved rate yields an
//! explicit unpriced reason and emit not-assessed, not a guess.
//!
//! Each check ID is isolated: zero invocations qualify only for idle guidance;
//! excess-capacity guidance requires positive invocations and an observed peak
//! below provisioned capacity. This separates deletion from right-sizing so a
//! subject cannot receive two priced claims for the same zero-demand interval.
//! Conflicting current observations for the same subject are not priced.
//! Retention (configuration age below the configured days) blocks cleanup
//! guidance for both IDs.
//!
//! Production-facing projection: [`recommendations`] joins each assessed
//! result to the real evidence `FindingView` for its full resource key,
//! account, source, stable identity and exact observation. Amounts stay `None`
//! unless the check actually priced the subject with a proven quantity and
//! resolved rate; the existing report::csv::savings consumer gates them behind
//! cost consent.

mod decision;

pub use decision::{
    CheckId, Classification, LambdaEvidence, LambdaPolicy, NotAssessedReason, ResolvedRate,
    ResourceKind, classify, threshold_classification,
};

/// Bind a region to assessment evidence using the same stable representation
/// required by published price resolution.
#[cfg(not(inventory_verus))]
pub fn region_binding(region: &Region) -> [u8; 32] {
    *blake3::hash(region.as_str().as_bytes()).as_bytes()
}

/// Resolve AWS Lambda's published provisioned-concurrency GB-second rate
/// from the parsed regional offer index. A generic Lambda execution GB-second
/// quote is not a provisioned-concurrency price. Missing, ambiguous,
/// stale-scope, wrong-unit, or otherwise invalid offers remain explicitly
/// unpriced; callers cannot provide a USD number or source digest themselves.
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
    // Convert USD/GB-second to USD micros per concurrency-hour. The published
    // decimal and binary-MiB conversion must be exact; rounding would invent
    // a price, so unrepresentable quotes stay not-assessed.
    let Some(numerator) = rate_scaled_usd
        .checked_mul(memory_mib)
        .and_then(|value| value.checked_mul(3_600))
    else {
        return unpriced();
    };
    let denominator = 10_240_000i128; // 1,024 MiB/GB * 10,000 price-scale to micros
    if numerator < 0 || numerator % denominator != 0 {
        return unpriced();
    }
    let Some(rate_micros_per_concurrency_hour) = numerator.checked_div(denominator) else {
        return unpriced();
    };
    ResolvedRate::from_published_quote(
        rate_micros_per_concurrency_hour,
        memory_mib,
        binding,
        *index.source_sha256(),
    )
}
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

/// Full resource and exact evidence identity bound to one assessment row.
/// `ResourceKey` equality includes account, region, kind and resource ID; the
/// assessment view separately validates the finding's account scope and source
/// link for that key.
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

/// One bound subject/check input row.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: LambdaEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub binding: LambdaBinding,
    pub check: CheckId,
    pub evidence: LambdaEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRequest {
    pub inputs: Vec<LambdaInput>,
    pub policy: LambdaPolicy,
    pub rate: ResolvedRate,
}

/// Published assessment boundary output.
///
/// Its state is private: consumers read it through accessors and must obtain
/// it from [`assess_lambda`], so a projection cannot mint a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
    priced_total_monthly_savings: i128,
    /// Only priced results are published; unpriced reasons are never savings.
    publication: Vec<LambdaResult>,
}

#[cfg(not(inventory_verus))]
impl LambdaAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }

    /// Sum of the authentic priced components in this assessment.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// Only the priced results eligible for publication.
    pub fn publication(&self) -> &[LambdaResult] {
        &self.publication
    }
}

/// Evaluate a batch against the authoritative current view, validating each
/// exact binding and deduplicating by full resource and check. Identical
/// repeated rows count once; distinct stable identities, evidence references,
/// periods, sources, or observations for one subject/check become explicitly
/// not-assessed. Contradictory cross-check observations on one subject suppress
/// both claims. A priced or below-threshold result not exactly matching its
/// current finding is not-assessed and never reaches publication totals.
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
        let mut result = LambdaResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: classify(input.check, input.evidence, policy, rate),
        };
        let deployed_identity_matches = result.evidence.deployed_resource_digest
            == Some(*result.binding.resource.digest().as_bytes());
        let region_matches =
            result.evidence.region_digest == Some(region_binding(&result.binding.resource.region));
        let binding_valid = deployed_identity_matches
            && region_matches
            && finding_for_result(view, &result).is_some();
        if !binding_valid
            && matches!(
                result.classification,
                Classification::Priced { .. } | Classification::BelowThreshold { .. }
            )
        {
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
    for left in 0..results.len() {
        for right in left + 1..results.len() {
            let (a, b) = (&results[left], &results[right]);
            if a.binding.resource == b.binding.resource
                && a.check != b.check
                && (a.evidence.resource_kind != b.evidence.resource_kind
                    || a.evidence.provisioned_concurrency != b.evidence.provisioned_concurrency
                    || a.evidence.lookback_hours != b.evidence.lookback_hours
                    || a.evidence.observed_invocations != b.evidence.observed_invocations
                    || a.evidence.memory_mib != b.evidence.memory_mib
                    || a.evidence.region_digest != b.evidence.region_digest
                    || a.evidence.deployed_resource_digest != b.evidence.deployed_resource_digest
                    || a.evidence.age_days != b.evidence.age_days)
            {
                results[left].classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                results[right].classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                binding_validity[left] = false;
                binding_validity[right] = false;
            }
        }
    }
    results
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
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

/// A Lambda projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned
/// by [`assess_lambda`]. These public fields are only a projection claim:
/// [`savings_input`] rederives the finding, outcome and amount from the
/// private assessment instead of trusting them. `NotPriced` carries an
/// explicit unpriced reason and never an amount.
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

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`; authentic pricing
    /// requires a positive proven cost at or above the check's threshold.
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
    // Multiple rows for one byte-for-byte identical current finding represent
    // repeated delivery, not competing evidence. Distinct current findings for
    // the same identity remain ambiguous and cannot authenticate a claim.
    if matches.any(|other| other.finding() != finding.finding())
        || !result_evidence_matches(result, &finding)
    {
        return None;
    }
    Some(finding)
}

/// Join each assessed Lambda result to its exact current-view finding. Active
/// counterexamples (`NotEligible`) produce no recommendation. Priced results
/// carry their proven component; not-assessed and below-threshold results
/// retain an explicit unpriced outcome. A subject with no matching current
/// finding is skipped, never priced at a guess.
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

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome. The savings consumer must
/// still validate the originating assessment through [`savings_input`].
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
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

/// Build a report::csv::savings recommendation from an authentic Lambda
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_lambda`]; its private results are
/// the sole source of the expected outcome and amount. The public
/// recommendation is only a projection claim: its finding, subject, check and
/// outcome must all match that assessment, and nonpositive priced outcomes are
/// rejected. A finding in any historical section is rejected even if an
/// identical finding also remains current; historical identity deliberately
/// ignores section-local rank changes. Unpriced outcomes are never projected.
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
    // Lambda's published quote is USD per concurrency-hour and the classifier
    // publishes a normalized monthly estimate. Do not let a caller relabel
    // that authenticated amount as another currency or billing period.
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(expected_finding, amount, "USD", BillingPeriod::Monthly)
        .map(Some)
}

/// Current-only recommendations for the existing report::csv::savings consumer.
/// Exact historical findings are excluded individually; a new observation with
/// the same stable subject ID remains eligible after replacing an older one.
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

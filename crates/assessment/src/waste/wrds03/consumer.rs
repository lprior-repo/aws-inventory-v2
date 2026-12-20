//! Public, evidence-bound consuming boundary for the RDS waste slice.
//!
//! The pure classifier remains independent of the inventory view. This module
//! joins each input to the exact current `FindingView` before deriving any
//! publication or savings projection. Duplicate rows retain the first authentic
//! observation; an invalid duplicate cannot suppress a later authentic one, so
//! recovery cannot leave a stale rejected result behind.

use super::{
    CheckId, Classification, ComponentCost, NotAssessedReason, RdsEvidence, classify, rds_policy,
};
use crate::evidence::fact::{EvidenceReference, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsRecommendationInput,
};
use inventory_core::inventory::ResourceKey;

/// Deployed identity and exact observation scope for one RDS input row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

/// One bound subject/check input row. `cost` is the resolved monthly component
/// cost: per excess capacity unit for a proxy, and per whole cluster for idle
/// Aurora. `None` means pricing was not assessed, never zero savings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsInput {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub cost: ComponentCost,
}

/// One assessed subject/check result. Its state is private so callers cannot
/// mint a successful result and present it as an authentic assessment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsResult {
    binding: RdsBinding,
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
}

impl RdsResult {
    pub fn binding(&self) -> &RdsBinding {
        &self.binding
    }

    pub fn check(&self) -> CheckId {
        self.check
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn subject_id(&self) -> &str {
        self.binding.resource.id.as_str()
    }

    pub fn evidence(&self) -> RdsEvidence {
        self.evidence
    }

    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn policy(&self) -> &'static super::RdsPolicy {
        rds_policy(self.check)
    }

    /// Positive proven monthly savings only; all other outcomes return `None`.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.classification {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Some(monthly_savings)
            }
            _ => None,
        }
    }

    pub fn unpriced_reason(&self) -> Option<NotAssessedReason> {
        match self.classification {
            Classification::NotAssessed(reason) => Some(reason),
            _ => None,
        }
    }

    /// Cleanup guidance is exposed only for an authentic priced result.
    /// Protection, retention, missing evidence and counterexamples therefore
    /// cannot acquire cleanup guidance through this projection.
    pub fn remediation(&self) -> Option<&'static str> {
        match self.classification {
            Classification::Priced { .. } => Some(self.policy().remediation),
            _ => None,
        }
    }
}

/// Authentic assessment output. Only priced items enter `publication`; all
/// items, including explicit unpriced reasons, remain available for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsAssessment {
    items: Vec<RdsResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<RdsResult>,
}

impl RdsAssessment {
    pub fn items(&self) -> &[RdsResult] {
        &self.items
    }

    pub fn publication(&self) -> &[RdsResult] {
        &self.publication
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }
}

fn eligible_resource_kind(check: CheckId, actual: &str) -> bool {
    let expected = match check {
        CheckId::OverprovisionedProxyCapacity => "AWS::RDS::DBProxy",
        CheckId::IdleAuroraCluster => "AWS::RDS::DBCluster",
    };
    actual.eq_ignore_ascii_case(expected)
}

fn result_identity_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.finding_rule_id()
        && &result.binding.resource == finding.resource()
        && result.binding.resource.id.as_str().as_bytes() == finding.finding().subject_key()
        && result.binding.source.as_bytes() == finding.finding().evidence_source()
        && result.binding.stable_id == finding.stable_id()
        && eligible_resource_kind(result.check, finding.resource().kind.as_str())
}

fn result_evidence_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding)
        && result.binding.evidence_reference
            == finding.finding().selected_provenance().evidence_reference()
        && result.binding.period == finding.finding().period()
}

fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section.source_links().iter().any(|link| {
        link.resource() == finding.resource() && link.evidence_source() == source
    })
}

fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &RdsResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Evaluate each input against the authoritative current view before
/// deduplicating by full resource, check, source and stable identity. The first
/// authentic observation wins, and an invalid duplicate cannot suppress a later
/// authentic one. Without an authentic observation, the first invalid result is
/// retained. Invalid identities are `InvalidBinding`, never priced or published.
pub fn classify_batch(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> Vec<RdsResult> {
    let mut results: Vec<RdsResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let mut result = RdsResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: classify(
                input.check,
                input.evidence,
                input.cost,
                rds_policy(input.check).threshold_usd_micros_per_month,
            ),
        };
        let binding_valid = finding_for_result(view, &result).is_some();
        if !binding_valid {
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
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

/// Consuming boundary: validate deployed identity and observation scope, then
/// publish only authentic, positively priced components.
pub fn assess_rds(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> RdsAssessment {
    let items = classify_batch(view, inputs);
    let mut priced_total_monthly_savings = 0_i128;
    let mut publication = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    RdsAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// A recommendation bound to the exact evidence finding for an assessed result.
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    check: CheckId,
    finding: FindingView<'view>,
    outcome: SavingsOutcome,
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

    pub fn outcome(&self) -> SavingsOutcome {
        self.outcome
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
            _ => None,
        }
    }
}

/// Join assessed results to current findings. Priced and evidence-unavailable
/// outcomes retain their ID/evidence and explicit reason. Below-threshold and
/// active counterexamples are not waste matches and produce no recommendation.
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| {
            matches!(
                result.classification,
                Classification::Priced { .. } | Classification::NotAssessed(_)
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

/// Current-only alias for the existing report savings consumer.
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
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

/// Re-derive the finding, outcome and amount from the private assessment before
/// passing a row to the existing `report::csv::savings` adapter. Unpriced
/// outcomes return `Ok(None)` and can never become a zero savings row.
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &RdsAssessment,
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

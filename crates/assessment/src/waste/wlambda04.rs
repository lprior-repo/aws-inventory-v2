mod decision;

pub use decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaEvidenceBindingError,
    LambdaPolicy, LambdaRates, NotAssessedReason, POLICY_TABLE, PolicyDescriptor, classify,
    threshold_classification,
};

#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub check: CheckId,
    pub resource: ResourceKey,
    pub evidence: LambdaEvidence,
    pub binding: LambdaBinding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    source: Vec<u8>,
    stable_id: [u8; 32],
    evidence_reference: [u8; 32],
    period: u64,
}

impl LambdaBinding {
    #[cfg(not(inventory_verus))]
    pub fn from_finding(finding: FindingView<'_>) -> Self {
        Self {
            source: finding.finding().evidence_source().to_vec(),
            stable_id: *finding.stable_id().as_bytes(),
            evidence_reference: *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            period: finding.finding().period(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub input: LambdaInput,
    pub classification: Classification,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<LambdaResult>,
}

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
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            _ => None,
        }
    }

    pub fn monthly_amount_text(&self) -> Option<String> {
        let micros = self.priced_monthly_savings_micros()?;
        Some(format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000))
    }
}

pub fn assess_lambda(
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> LambdaAssessment {
    let mut items: Vec<LambdaResult> = Vec::new();
    for input in inputs {
        let duplicate = items.iter().any(|existing: &LambdaResult| {
            existing.input.check == input.check && existing.input.resource == input.resource
        });
        if duplicate {
            continue;
        }
        let classification = classify(input.check, input.evidence, policy, rates);
        items.push(LambdaResult {
            input: input.clone(),
            classification,
        });
    }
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
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn source_link_matches(section: &SectionView<'_>, finding: FindingView<'_>, source: &[u8]) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn lambda_candidate_for_result<'data>(
    view: &AssessmentView<'data>,
    result: &LambdaResult,
) -> Option<FindingView<'data>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            finding.finding().rule_id() == result.input.check.as_str().as_bytes()
                && finding.resource() == &result.input.resource
                && finding.finding().subject_key() == result.input.resource.id.as_str().as_bytes()
                && source_link_matches(section, *finding, finding.finding().evidence_source())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    matches.next().is_none().then_some(finding)
}

#[cfg(not(inventory_verus))]
fn lambda_finding_for_result<'data>(
    view: &AssessmentView<'data>,
    result: &LambdaResult,
) -> Option<FindingView<'data>> {
    let finding = lambda_candidate_for_result(view, result)?;
    lambda_binding_matches(result, finding).then_some(finding)
}

#[cfg(not(inventory_verus))]
fn lambda_binding_matches(result: &LambdaResult, finding: FindingView<'_>) -> bool {
    finding.finding().evidence_source() == result.input.binding.source.as_slice()
        && finding.stable_id().as_bytes() == &result.input.binding.stable_id
        && finding
            .finding()
            .selected_provenance()
            .evidence_reference()
            .as_bytes()
            == &result.input.binding.evidence_reference
        && finding.finding().period() == result.input.binding.period
        && decision::deployed_identity_matches(
            result.input.evidence,
            *finding.resource().digest().as_bytes(),
        )
        && result
            .input
            .evidence
            .lookback_days
            .is_none_or(|days| days == i128::from(finding.finding().period()))
}

#[cfg(not(inventory_verus))]
pub fn assess_lambda_bound(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> LambdaAssessment {
    let mut accepted: Vec<LambdaInput> = Vec::new();
    let mut validity: Vec<bool> = Vec::new();
    let mut validity_reasons = Vec::new();
    for input in inputs {
        let provisional = LambdaResult {
            input: input.clone(),
            classification: classify(input.check, input.evidence, policy, rates),
        };
        let valid = lambda_finding_for_result(view, &provisional)
            .is_some_and(|finding| lambda_binding_matches(&provisional, finding));
        if let Some(((existing, existing_valid), existing_reason)) = accepted
            .iter_mut()
            .zip(validity.iter_mut())
            .zip(validity_reasons.iter_mut())
            .find(|((existing, _), _)| {
                existing.check == input.check && existing.resource == input.resource
            })
        {
            let existing_classification =
                classify(existing.check, existing.evidence, policy, rates);
            let replaces_with_priced =
                !matches!(existing_classification, Classification::Priced { .. })
                    && matches!(provisional.classification, Classification::Priced { .. });
            let revokes_stale_price =
                matches!(existing_classification, Classification::Priced { .. })
                    && matches!(
                        provisional.classification,
                        Classification::NotAssessed(_) | Classification::NotEligible
                    );
            if valid && (!*existing_valid || replaces_with_priced || revokes_stale_price) {
                *existing = input.clone();
                *existing_valid = true;
                *existing_reason = None;
            }
            continue;
        }
        accepted.push(input.clone());
        validity.push(valid);
        validity_reasons.push(if valid {
            None
        } else {
            match lambda_candidate_for_result(view, &provisional) {
                None => Some(NotAssessedReason::InvalidBinding),
                Some(finding)
                    if finding.finding().period() != input.binding.period
                        || input
                            .evidence
                            .lookback_days
                            .is_some_and(|days| days != i128::from(finding.finding().period())) =>
                {
                    Some(NotAssessedReason::InvalidPeriod)
                }
                Some(finding)
                    if input.evidence.deployed_identity
                        != Some(*finding.resource().digest().as_bytes()) =>
                {
                    Some(NotAssessedReason::InvalidIdentity)
                }
                Some(finding) if finding.stable_id().as_bytes() != &input.binding.stable_id => {
                    Some(NotAssessedReason::InvalidIdentity)
                }
                Some(_) => Some(NotAssessedReason::InvalidBinding),
            }
        });
    }
    let mut assessment = assess_lambda(&accepted, policy, rates);
    for ((result, valid), reason) in assessment
        .items
        .iter_mut()
        .zip(validity.iter().copied())
        .zip(validity_reasons.iter().copied())
    {
        if !valid && result.input.evidence.function_class == FunctionClass::DeployedFunction {
            result.classification =
                Classification::NotAssessed(reason.unwrap_or(NotAssessedReason::InvalidBinding));
        }
    }
    assessment.publication.clear();
    assessment.priced_total_monthly_savings = 0;
    for result in &assessment.items {
        if let Classification::Priced { monthly_savings } = result.classification {
            assessment.priced_total_monthly_savings = assessment
                .priced_total_monthly_savings
                .saturating_add(monthly_savings);
            assessment.publication.push(result.clone());
        }
    }
    assessment
}

#[cfg(not(inventory_verus))]
fn lambda_outcome(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
    }
}

#[cfg(not(inventory_verus))]
pub fn lambda_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter_map(|result| {
            if matches!(result.classification, Classification::NotEligible) {
                return None;
            }
            let finding = lambda_candidate_for_result(view, result)?;
            let outcome = if lambda_binding_matches(result, finding) {
                lambda_outcome(result.classification)
            } else {
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::InvalidBinding,
                }
            };
            Some(SavingsRecommendation {
                check: result.input.check,
                finding,
                outcome,
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn assess_lambda_savings_csv(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Result<String, SavingsProjectionError> {
    use crate::report::csv::savings::{
        MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    };

    if inputs.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRecommendations {
            actual: inputs.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let assessment = assess_lambda_bound(view, inputs, policy, rates);
    let recommendations = lambda_recommendations(view, &assessment);
    let priced_count = recommendations
        .iter()
        .filter(|recommendation| recommendation.priced_monthly_savings_micros().is_some())
        .count();
    if priced_count != assessment.publication().len() {
        return Err(SavingsProjectionError::UnboundEvidence);
    }

    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for recommendation in &recommendations {
        let Some(amount) = recommendation.monthly_amount_text() else {
            continue;
        };
        let input = lambda_savings_input(
            view,
            &assessment,
            recommendation,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|_| SavingsProjectionError::UnboundEvidence)?
        .ok_or(SavingsProjectionError::UnboundEvidence)?;
        let row = encode_savings_csv(view, safe_report, &[input])?;
        let body = row
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::UnboundEvidence)?;
        csv.len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(body.len())
            .map_err(|_| SavingsProjectionError::Allocation)?;
        csv.push_str(body);
    }
    Ok(csv)
}

pub fn lambda_savings_input<'view, 'data>(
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
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    let mut matched = assessment.items.iter().filter(|result| {
        result.input.check == recommendation.check
            && lambda_binding_matches(result, recommendation.finding)
            && lambda_finding_for_result(view, result) == Some(recommendation.finding)
    });
    let result = matched.next().ok_or(SavingsInputError::InvalidAmount)?;
    if matched.next().is_some() || lambda_outcome(result.classification) != recommendation.outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let Some(expected) = recommendation.monthly_amount_text() else {
        if amount.is_some() {
            return Err(SavingsInputError::InvalidAmount);
        }
        return Ok(None);
    };
    if amount != Some(expected.as_str()) {
        return Err(SavingsInputError::InvalidAmount);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(recommendation.finding, amount, currency, billing_period)
        .map(Some)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod consumer_tests;

#[cfg(test)]
mod boundary_tests {
    use super::LambdaInput;
    use super::assess_lambda;
    use super::decision::{
        CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    fn key(id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("fixture account"),
            region: Region::parse("us-east-1").expect("fixture region"),
            kind: Kind::parse("AWS::Lambda::Function").expect("fixture kind"),
            id: ResourceId::parse(id).expect("fixture id"),
        }
    }

    fn key_in_other_account(id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("210987654321").expect("fixture account"),
            ..key(id)
        }
    }

    fn binding() -> super::LambdaBinding {
        super::LambdaBinding {
            source: b"lambda:telemetry".to_vec(),
            stable_id: [1; 32],
            evidence_reference: [2; 32],
            period: 30,
        }
    }

    fn evidence() -> LambdaEvidence {
        LambdaEvidence {
            function_class: FunctionClass::DeployedFunction,
            retries_observed: Some(true),
            retry_count: 1_000,
            recursion_observed: Some(true),
            recursive_cycles: 1_000,
            retry_gb_seconds: Some(10_000),
            recursive_gb_seconds: Some(10_000),
            lookback_days: Some(30),
            deployed_identity: Some([7; 32]),
        }
    }

    #[test]
    fn repeat_accepted_case_through_boundary_is_stable() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let inputs = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        }];
        let first = assess_lambda(&inputs, policy, rates);
        let second = assess_lambda(&inputs, policy, rates);
        assert_eq!(first, second);
        assert_eq!(first.items().len(), 1);
        assert_eq!(first.publication().len(), 1);
        assert_eq!(first.priced_total_monthly_savings(), 10_000_000);
    }

    #[test]
    fn adverse_after_valid_leaves_no_stale_result() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let valid = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        }];
        let valid_assessment = assess_lambda(&valid, policy, rates);
        assert_eq!(valid_assessment.publication().len(), 1);
        assert_eq!(valid_assessment.priced_total_monthly_savings(), 10_000_000);
        let mut broken_evidence = evidence();
        broken_evidence.retry_gb_seconds = None;
        let adverse = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: broken_evidence,
            binding: binding(),
        }];
        let adverse_assessment = assess_lambda(&adverse, policy, rates);
        assert!(adverse_assessment.publication().is_empty());
        assert_eq!(adverse_assessment.priced_total_monthly_savings(), 0);
        assert_eq!(adverse_assessment.items().len(), 1);
        assert!(matches!(
            adverse_assessment.items()[0].classification,
            Classification::NotAssessed(_)
        ));
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_check() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let input = LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        };
        let assessment = assess_lambda(&[input.clone(), input.clone(), input], policy, rates);
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.priced_total_monthly_savings(),
            10_000 * 1_000,
            "duplicate evidence must not double count"
        );
    }

    #[test]
    fn same_bare_id_in_other_account_is_distinct() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let inputs = [
            LambdaInput {
                check: CheckId::HighRetrySpend,
                resource: key("retry-fn"),
                evidence: evidence(),
                binding: binding(),
            },
            LambdaInput {
                check: CheckId::HighRetrySpend,
                resource: key_in_other_account("retry-fn"),
                evidence: evidence(),
                binding: binding(),
            },
        ];
        let assessment = assess_lambda(&inputs, policy, rates);
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(
            assessment.priced_total_monthly_savings(),
            2 * (10_000 * 1_000)
        );
    }
}

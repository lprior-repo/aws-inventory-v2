use super::{CheckId, Classification, LambdaEvidence, NotAssessedReason, classify, flux_core};
use crate::evidence::fact::{CoverageClass, Eligibility, EvidenceReference, ResourceScope};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub subject: [u8; 32],
    pub check: CheckId,
    pub evidence: LambdaEvidence,
    pub evidence_source: LambdaEvidenceSource,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaEvidenceSource {
    FunctionMetricsAndConfiguration,
    VersionAndAliasInventory,
}

impl LambdaEvidenceSource {
    pub fn for_check(check: CheckId) -> Self {
        match check {
            CheckId::UnusedFunctionHygiene => Self::FunctionMetricsAndConfiguration,
            CheckId::UnreferencedPublishedVersion => Self::VersionAndAliasInventory,
        }
    }

    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::FunctionMetricsAndConfiguration => b"cloudwatch:GetMetricData+lambda:GetFunction",
            Self::VersionAndAliasInventory => {
                b"lambda:ListVersionsByFunction+lambda:ListAliases+lambda:ListEventSourceMappings"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub subject: [u8; 32],
    pub check: CheckId,
    pub classification: Classification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaRecommendation {
    pub subject: [u8; 32],
    pub check: CheckId,
    pub classification: Classification,
}

#[derive(Clone, Copy, Debug)]
pub struct BoundLambdaRecommendation<'view> {
    pub finding: FindingView<'view>,
    pub check: CheckId,
    pub classification: Classification,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    results: Vec<LambdaResult>,
    recommendations: Vec<LambdaRecommendation>,
    publication: Vec<LambdaRecommendation>,
}

#[derive(Clone, Debug)]
pub struct LambdaReportBatch<'view> {
    pub assessment: LambdaAssessment,
    pub bound_recommendations: Vec<BoundLambdaRecommendation<'view>>,
    pub publication: Vec<BoundLambdaRecommendation<'view>>,
    pub savings_csv: String,
}

#[derive(Debug, thiserror::Error)]
pub enum LambdaReportError {
    #[error("Lambda savings input could not be validated: {0}")]
    Input(#[from] SavingsInputError),
    #[error("Lambda savings report projection failed: {0}")]
    Projection(#[from] SavingsProjectionError),
    #[error("Lambda report allocation failed")]
    Allocation,
}

impl LambdaAssessment {
    pub fn results(&self) -> &[LambdaResult] {
        &self.results
    }
    pub fn recommendations(&self) -> &[LambdaRecommendation] {
        &self.recommendations
    }
    pub fn publication(&self) -> &[LambdaRecommendation] {
        &self.publication
    }

    fn classification(&self, subject: [u8; 32], check: CheckId) -> Option<Classification> {
        self.results
            .iter()
            .find(|result| result.subject == subject && result.check == check)
            .map(|result| result.classification)
    }
}

fn classify_input(input: &LambdaInput, min_lookback_days: i128, threshold: i128) -> Classification {
    if input.evidence.deployed_resource_digest != Some(input.subject) {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else {
        classify(input.check, input.evidence, min_lookback_days, threshold)
    }
}

fn merge_conflicting(current: Classification, new: Classification) -> Classification {
    if matches!(current, Classification::NotEligible) || matches!(new, Classification::NotEligible)
    {
        Classification::NotEligible
    } else {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    }
}

pub fn assess(
    inputs: &[LambdaInput],
    min_lookback_days: i128,
    threshold: i128,
) -> LambdaAssessment {
    let mut results = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        if inputs
            .iter()
            .take(index)
            .any(|previous| previous.check == input.check && previous.subject == input.subject)
        {
            continue;
        }
        let mut classification = classify_input(input, min_lookback_days, threshold);
        let mut conflicted = false;
        for other in inputs
            .iter()
            .skip(index)
            .skip(1)
            .filter(|other| other.check == input.check && other.subject == input.subject)
        {
            if !conflicted && other == input {
                continue;
            }
            conflicted = true;
            let new = classify_input(other, min_lookback_days, threshold);
            classification = merge_conflicting(classification, new);
        }
        results.push(LambdaResult {
            subject: input.subject,
            check: input.check,
            classification,
        });
    }
    let recommendations: Vec<_> = results
        .iter()
        .filter(|r| !matches!(r.classification, Classification::NotEligible))
        .map(|r| LambdaRecommendation {
            subject: r.subject,
            check: r.check,
            classification: r.classification,
        })
        .collect();
    let publication = recommendations
        .iter()
        .filter(|r| matches!(r.classification, Classification::Priced { .. }))
        .copied()
        .collect();
    LambdaAssessment {
        results,
        recommendations,
        publication,
    }
}

fn expected_kind(check: CheckId) -> &'static str {
    match check {
        CheckId::UnusedFunctionHygiene => "AWS::Lambda::Function",
        CheckId::UnreferencedPublishedVersion => "AWS::Lambda::Version",
    }
}

fn finding_matches_subject(finding: &FindingView<'_>, subject: [u8; 32], check: CheckId) -> bool {
    let expected_source = LambdaEvidenceSource::for_check(check);
    finding.finding().rule_id() == check.as_str().as_bytes()
        && finding.resource().kind.as_str() == expected_kind(check)
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && *finding.resource().digest().as_bytes() == subject
        && finding.finding().evidence_source() == expected_source.as_bytes()
}

fn recommendation_matches_current(
    finding: &FindingView<'_>,
    recommendation: &BoundLambdaRecommendation<'_>,
) -> bool {
    *finding == recommendation.finding
}

fn finding_matches_input(finding: &FindingView<'_>, input: &LambdaInput) -> bool {
    let admitted = finding.finding().selected_provenance().observation();
    let context = admitted.context();
    admitted.coverage_class() == CoverageClass::Fresh
        && context.eligibility() == Eligibility::Eligible
        && matches!(context.scope(), ResourceScope::Known(_))
        && admitted.reason_code() == crate::evidence::fact::ReasonCode::None
        && match input.check {
            CheckId::UnusedFunctionHygiene => flux_core::hygiene_measurements_present(
                input.evidence.invocations_over_lookback.is_some(),
                input.evidence.lookback_days.is_some(),
            ),
            CheckId::UnreferencedPublishedVersion => {
                flux_core::version_binding_measurements_present(
                    input.evidence.alias_references.is_some(),
                    input.evidence.invocation_targets.is_some(),
                    input.evidence.version_size_kib.is_some(),
                )
            }
        }
        && finding.finding().rule_id() == input.check.as_str().as_bytes()
        && finding.resource().kind.as_str() == expected_kind(input.check)
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && *finding.resource().digest().as_bytes() == input.subject
        && input.evidence_source == LambdaEvidenceSource::for_check(input.check)
        && finding.finding().evidence_source() == input.evidence_source.as_bytes()
        && finding.finding().selected_provenance().evidence_reference() == input.evidence_reference
        && finding.finding().period() == input.period
}

pub fn bound_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    inputs: &[LambdaInput],
    assessment: &LambdaAssessment,
) -> Vec<BoundLambdaRecommendation<'view>> {
    let mut bound = Vec::new();
    for result in &assessment.results {
        if matches!(result.classification, Classification::NotEligible) {
            continue;
        }
        let mut matching = inputs
            .iter()
            .filter(|i| i.subject == result.subject && i.check == result.check);
        let Some(input) = matching.next() else {
            continue;
        };
        if matching.any(|other| other != input) {
            continue;
        }
        if input.evidence.deployed_resource_digest != Some(input.subject) {
            continue;
        }
        let mut findings = view
            .findings()
            .filter(|finding| finding_matches_input(finding, input));
        let Some(finding) = findings.next() else {
            continue;
        };
        if findings.next().is_some() {
            continue;
        }
        bound.push(BoundLambdaRecommendation {
            finding,
            check: result.check,
            classification: result.classification,
        });
    }
    bound
}

pub fn assess_view<'view>(
    view: &'view AssessmentView<'view>,
    inputs: &[LambdaInput],
    min_lookback_days: i128,
    threshold: i128,
) -> (
    LambdaAssessment,
    Vec<BoundLambdaRecommendation<'view>>,
    Vec<BoundLambdaRecommendation<'view>>,
) {
    let assessment = assess(inputs, min_lookback_days, threshold);
    let recommendations = bound_recommendations(view, inputs, &assessment);
    let publication = recommendations
        .iter()
        .filter(|r| matches!(r.classification, Classification::Priced { .. }))
        .copied()
        .collect();
    (assessment, recommendations, publication)
}

fn monthly_amount_text(amount: i128) -> Result<String, LambdaReportError> {
    if amount <= 0 {
        return Err(LambdaReportError::Input(SavingsInputError::InvalidAmount));
    }
    let mut text = String::new();
    text.try_reserve(40)
        .map_err(|_| LambdaReportError::Allocation)?;
    write!(text, "{}.{:06}", amount / 1_000_000, amount % 1_000_000)
        .map_err(|_| LambdaReportError::Allocation)?;
    Ok(text)
}

pub fn assess_view_and_project<'view>(
    view: &'view AssessmentView<'view>,
    safe_report: &ShareSafeReport<'view>,
    inputs: &[LambdaInput],
    min_lookback_days: i128,
    threshold: i128,
) -> Result<LambdaReportBatch<'view>, LambdaReportError> {
    let (assessment, bound_recommendations, publication) =
        assess_view(view, inputs, min_lookback_days, threshold);
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(bound_recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for recommendation in &bound_recommendations {
        amounts.push(match recommendation.classification {
            Classification::Priced { monthly_savings } => {
                Some(monthly_amount_text(monthly_savings)?)
            }
            _ => None,
        });
    }
    let mut savings = Vec::new();
    savings
        .try_reserve_exact(bound_recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for (recommendation, amount) in bound_recommendations.iter().zip(&amounts) {
        if let Some(input) =
            savings_input(view, &assessment, recommendation, amount.as_deref(), "USD")?
        {
            savings.push(input);
        }
    }
    let savings_csv = encode_savings_csv(view, safe_report, &savings)?;
    Ok(LambdaReportBatch {
        assessment,
        bound_recommendations,
        publication,
        savings_csv,
    })
}

pub fn savings_input<'input, 'data>(
    view: &'input AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &BoundLambdaRecommendation<'data>,
    amount: Option<&'input str>,
    currency: &'input str,
) -> Result<Option<SavingsRecommendationInput<'input>>, SavingsInputError>
where
    'data: 'input,
{
    let subject = *recommendation.finding.resource().digest().as_bytes();
    let Some(classification) = assessment.classification(subject, recommendation.check) else {
        return Err(SavingsInputError::InvalidAmount);
    };
    let mut current = view
        .findings()
        .filter(|finding| finding_matches_subject(finding, subject, recommendation.check));
    let Some(current_finding) = current.next() else {
        return Err(SavingsInputError::InvalidAmount);
    };
    let historical = view
        .historical_sections()
        .iter()
        .flat_map(|s| s.findings().iter())
        .any(|f| f.finding() == recommendation.finding.finding());
    if current.next().is_some()
        || !recommendation_matches_current(&current_finding, recommendation)
        || historical
        || classification != recommendation.classification
    {
        return Err(SavingsInputError::InvalidAmount);
    }
    let Classification::Priced { monthly_savings } = classification else {
        return if amount.is_none() {
            Ok(None)
        } else {
            Err(SavingsInputError::InvalidAmount)
        };
    };
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if monthly_savings <= 0 {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected = format!(
        "{}.{:06}",
        monthly_savings / 1_000_000,
        monthly_savings % 1_000_000
    );
    if amount != Some(expected.as_str()) {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(
        recommendation.finding,
        amount,
        currency,
        BillingPeriod::Monthly,
    )
    .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waste::wlambda02::ResourceKind;

    fn input(subject: [u8; 32], check: CheckId, active: bool) -> LambdaInput {
        let evidence = match check {
            CheckId::UnusedFunctionHygiene => LambdaEvidence {
                resource_kind: ResourceKind::Function,
                invocations_over_lookback: Some(if active { 1 } else { 0 }),
                lookback_days: Some(30),
                alias_references: None,
                invocation_targets: None,
                version_size_kib: None,
                storage_rate_per_gib_month: None,
                protected: false,
                deployed_resource_digest: Some(subject),
            },
            CheckId::UnreferencedPublishedVersion => LambdaEvidence {
                resource_kind: ResourceKind::Version,
                invocations_over_lookback: None,
                lookback_days: None,
                alias_references: Some(0),
                invocation_targets: Some(0),
                version_size_kib: Some(262_144),
                storage_rate_per_gib_month: Some(400),
                protected: false,
                deployed_resource_digest: Some(subject),
            },
        };
        LambdaInput {
            subject,
            check,
            evidence,
            evidence_source: LambdaEvidenceSource::for_check(check),
            evidence_reference: EvidenceReference::from_bytes(subject),
            period: 17,
        }
    }

    #[test]
    fn qualified_invocation_target_on_same_subject_is_rejected() {
        let valid = input([5; 32], CheckId::UnreferencedPublishedVersion, false);
        let active = LambdaInput {
            evidence: LambdaEvidence {
                invocation_targets: Some(1),
                ..valid.evidence
            },
            ..valid
        };
        let assessment = assess(&[valid, active], 30, 100);
        assert_eq!(assessment.results().len(), 1);
        assert_eq!(
            assessment
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::NotEligible)
        );
        assert!(assessment.publication().is_empty());
    }

    #[test]
    fn repeat_then_adverse_is_fresh_and_duplicates_are_idempotent() {
        let accepted = input([5; 32], CheckId::UnreferencedPublishedVersion, false);
        let success = assess(&[accepted, accepted], 30, 100);
        assert_eq!(success.results().len(), 1);
        assert!(success.publication().is_empty());
        assert_eq!(
            success
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingBilledStorageEvidence
            ))
        );
        let mut missing = accepted;
        missing.evidence.alias_references = None;
        let failure = assess(&[missing], 30, 100);
        assert!(failure.publication().is_empty());
        assert_eq!(failure.recommendations().len(), 1);
        assert_eq!(
            failure
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingAliasReferences
            ))
        );
        let recovered = assess(&[accepted], 30, 100);
        assert!(recovered.publication().is_empty());
        assert_eq!(
            recovered
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingBilledStorageEvidence
            ))
        );
    }

    #[test]
    fn two_public_check_ids_are_isolated_and_fresh() {
        let function = input([11; 32], CheckId::UnusedFunctionHygiene, false);
        let version = input([12; 32], CheckId::UnreferencedPublishedVersion, false);
        let mixed = assess(&[function, version], 30, 100);
        assert_eq!(mixed.results().len(), 2);
        assert_eq!(
            mixed.results().first().map(|result| result.classification),
            Some(Classification::Flagged)
        );
        assert_eq!(
            mixed.results().get(1).map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingBilledStorageEvidence
            ))
        );
        assert!(mixed.publication().is_empty());

        let missing_function = LambdaInput {
            evidence: LambdaEvidence {
                invocations_over_lookback: None,
                lookback_days: Some(30),
                ..function.evidence
            },
            ..function
        };
        let failure = assess(&[function, missing_function, version], 30, 100);
        assert_eq!(failure.results().len(), 2);
        assert_eq!(
            failure
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::InvalidQuantity
            ))
        );
        assert_eq!(
            failure.results().get(1).map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingBilledStorageEvidence
            ))
        );

        let recovered = assess(&[function, version], 30, 100);
        assert_eq!(recovered.results().len(), 2);
        assert_eq!(
            recovered
                .results()
                .first()
                .map(|result| result.classification),
            Some(Classification::Flagged)
        );
        assert_eq!(
            recovered
                .results()
                .get(1)
                .map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingBilledStorageEvidence
            ))
        );
        assert!(recovered.publication().is_empty());
    }

    #[test]
    fn hygiene_is_unpriced_and_active_counterexamples_do_not_match() {
        let flagged = assess(
            &[input([6; 32], CheckId::UnusedFunctionHygiene, false)],
            30,
            100,
        );
        assert_eq!(
            flagged
                .recommendations()
                .first()
                .map(|recommendation| recommendation.classification),
            Some(Classification::Flagged)
        );
        assert!(flagged.publication().is_empty());
        let active_function = LambdaInput {
            evidence: LambdaEvidence {
                invocations_over_lookback: Some(1),
                lookback_days: Some(30),
                ..input([7; 32], CheckId::UnusedFunctionHygiene, false).evidence
            },
            ..input([7; 32], CheckId::UnusedFunctionHygiene, false)
        };
        let active_version = LambdaInput {
            evidence: LambdaEvidence {
                invocation_targets: Some(1),
                storage_rate_per_gib_month: Some(400),
                ..input([8; 32], CheckId::UnreferencedPublishedVersion, false).evidence
            },
            ..input([8; 32], CheckId::UnreferencedPublishedVersion, false)
        };
        for active in [active_function, active_version] {
            assert_eq!(
                assess(&[active], 30, 100)
                    .results()
                    .first()
                    .map(|result| result.classification),
                Some(Classification::NotEligible)
            );
        }
        let mut unknown = input([9; 32], CheckId::UnreferencedPublishedVersion, false);
        unknown.evidence.deployed_resource_digest = Some([10; 32]);
        let result = assess(&[unknown], 30, 100);
        assert_eq!(
            result.results().first().map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity
            ))
        );
        assert!(result.publication().is_empty());
    }
}

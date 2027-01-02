use super::{CheckId, Classification, LambdaEvidence, NotAssessedReason, ResourceKind, classify};
use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::waste::decimal::{Style, write_micros};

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
    fn for_check(check: CheckId) -> Self {
        match check {
            CheckId::UnusedFunctionHygiene => Self::FunctionMetricsAndConfiguration,
            CheckId::UnreferencedPublishedVersion => Self::VersionAndAliasInventory,
        }
    }

    fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::FunctionMetricsAndConfiguration => b"cloudwatch:GetMetricData+lambda:GetFunction",
            Self::VersionAndAliasInventory => b"lambda:ListVersionsByFunction+lambda:ListAliases",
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
    read_fields! {
        borrow results: &[LambdaResult];
        borrow recommendations: &[LambdaRecommendation];
        borrow publication: &[LambdaRecommendation];
    }

    fn classification(&self, subject: [u8; 32], check: CheckId) -> Option<Classification> {
        self.results
            .iter()
            .find(|result| result.subject == subject && result.check == check)
            .map(|result| result.classification)
    }
}

fn classify_input(input: &LambdaInput, min_lookback_days: i128) -> Classification {
    if input.evidence.deployed_resource_digest != Some(input.subject) {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else {
        classify(input.check, input.evidence, min_lookback_days)
    }
}

fn merge_conflicting(current: Classification, new: Classification) -> Classification {
    if matches!(current, Classification::NotEligible) || matches!(new, Classification::NotEligible)
    {
        Classification::NotEligible
    } else {
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    }
}

#[must_use]
pub fn assess(inputs: &[LambdaInput], min_lookback_days: i128) -> LambdaAssessment {
    let mut results = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        if is_duplicate(inputs, index, input) {
            continue;
        }
        let classification = resolve_classification(inputs, index, input, min_lookback_days);
        results.push(LambdaResult {
            subject: input.subject,
            check: input.check,
            classification,
        });
    }
    let recommendations: Vec<_> = results
        .iter()
        .filter(|r| {
            matches!(
                r.classification,
                Classification::Flagged | Classification::Priced { .. }
            )
        })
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

fn is_duplicate(inputs: &[LambdaInput], index: usize, input: &LambdaInput) -> bool {
    inputs
        .iter()
        .take(index)
        .any(|previous| previous.check == input.check && previous.subject == input.subject)
}

fn resolve_classification(
    inputs: &[LambdaInput],
    index: usize,
    input: &LambdaInput,
    min_lookback_days: i128,
) -> Classification {
    let mut classification = classify_input(input, min_lookback_days);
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
        classification =
            merge_conflicting(classification, classify_input(other, min_lookback_days));
    }
    classification
}

fn expected_kind(check: CheckId) -> &'static str {
    match check {
        CheckId::UnusedFunctionHygiene => "AWS::Lambda::Function",
        CheckId::UnreferencedPublishedVersion => "AWS::Lambda::Version",
    }
}

fn bound_resource_kind(check: CheckId, id: &[u8]) -> ResourceKind {
    match check {
        CheckId::UnusedFunctionHygiene => ResourceKind::Function,
        CheckId::UnreferencedPublishedVersion if id.ends_with(b":$LATEST") => {
            ResourceKind::LatestVersion
        }
        CheckId::UnreferencedPublishedVersion => ResourceKind::Version,
    }
}

fn finding_matches_input(finding: &FindingView<'_>, input: &LambdaInput) -> bool {
    finding.finding().rule_id() == input.check.as_str().as_bytes()
        && finding.resource().kind.as_str() == expected_kind(input.check)
        && bound_resource_kind(input.check, finding.resource().id.as_str().as_bytes())
            == input.evidence.resource_kind
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && *finding.resource().digest().as_bytes() == input.subject
        && input.evidence_source == LambdaEvidenceSource::for_check(input.check)
        && finding.finding().evidence_source() == input.evidence_source.as_bytes()
        && finding.finding().selected_provenance().evidence_reference() == input.evidence_reference
        && finding.finding().period() == input.period
}

#[must_use]
pub fn bound_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    inputs: &[LambdaInput],
    assessment: &LambdaAssessment,
) -> Vec<BoundLambdaRecommendation<'view>> {
    let mut bound = Vec::new();
    for result in &assessment.results {
        if !matches!(
            result.classification,
            Classification::Flagged | Classification::Priced { .. }
        ) {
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

#[must_use]
pub fn assess_view<'view>(
    view: &'view AssessmentView<'view>,
    inputs: &[LambdaInput],
    min_lookback_days: i128,
) -> (
    LambdaAssessment,
    Vec<BoundLambdaRecommendation<'view>>,
    Vec<BoundLambdaRecommendation<'view>>,
) {
    let assessment = assess(inputs, min_lookback_days);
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
    write_micros(&mut text, amount, Style::Fixed).map_err(|_| LambdaReportError::Allocation)?;
    Ok(text)
}

pub fn assess_view_and_project<'view>(
    view: &'view AssessmentView<'view>,
    safe_report: &ShareSafeReport<'view>,
    inputs: &[LambdaInput],
    min_lookback_days: i128,
) -> Result<LambdaReportBatch<'view>, LambdaReportError> {
    let (assessment, bound_recommendations, publication) =
        assess_view(view, inputs, min_lookback_days);
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(bound_recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for recommendation in &bound_recommendations {
        amounts.push(match recommendation.classification {
            Classification::Priced { monthly_savings } => {
                Some(monthly_amount_text(monthly_savings)?)
            }
            Classification::Flagged
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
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
    let mut current = view.findings().filter(|finding| {
        finding.finding().rule_id() == recommendation.check.as_str().as_bytes()
            && finding.resource().kind.as_str() == expected_kind(recommendation.check)
            && finding.resource().digest().as_bytes() == &subject
    });
    let Some(current_finding) = current.next() else {
        return Err(SavingsInputError::InvalidAmount);
    };
    let historical = view
        .historical_sections()
        .iter()
        .flat_map(|s| s.findings().iter())
        .any(|f| f.finding() == recommendation.finding.finding());
    if current.next().is_some()
        || current_finding != recommendation.finding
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
    let expected =
        monthly_amount_text(monthly_savings).map_err(|_| SavingsInputError::InvalidAmount)?;
    if amount != Some(expected.as_str()) {
        return Err(SavingsInputError::InvalidAmount);
    }
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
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
                lookback_days: Some(90),
                lookback_complete: Some(true),
                reference_closure_complete: Some(true),
                alias_references: Some(0),
                invocation_targets: Some(0),
                version_reference_closure_complete: None,
                version_size_kib: None,
                storage_rate_per_gib_month: None,
                protected: false,
                deployed_resource_digest: Some(subject),
            },
            CheckId::UnreferencedPublishedVersion => LambdaEvidence {
                resource_kind: ResourceKind::Version,
                invocations_over_lookback: None,
                lookback_days: None,
                lookback_complete: None,
                reference_closure_complete: Some(true),
                alias_references: Some(if active { 1 } else { 0 }),
                invocation_targets: Some(0),
                version_reference_closure_complete: Some(true),
                version_size_kib: Some(262_144),
                storage_rate_per_gib_month: None,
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
    fn repeat_then_adverse_is_fresh_and_duplicates_are_idempotent() {
        let accepted = input([5; 32], CheckId::UnreferencedPublishedVersion, false);
        let success = assess(&[accepted, accepted], 30);
        assert_eq!(success.results().len(), 1);
        assert!(success.publication().is_empty());
        assert_eq!(success.results()[0].classification, Classification::Flagged);
        let mut missing = accepted;
        missing.evidence.alias_references = None;
        let failure = assess(&[missing], 30);
        assert!(failure.publication().is_empty());
        assert_eq!(
            failure.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
        );
        assert!(failure.recommendations().is_empty());
        let recovered = assess(&[accepted], 30);
        assert!(recovered.publication().is_empty());
        assert_eq!(
            recovered.results()[0].classification,
            Classification::Flagged
        );
    }

    #[test]
    fn two_public_check_ids_are_isolated_and_fresh() {
        let function = input([11; 32], CheckId::UnusedFunctionHygiene, false);
        let version = input([12; 32], CheckId::UnreferencedPublishedVersion, false);
        let mixed = assess(&[function, version], 30);
        assert_eq!(mixed.results().len(), 2);
        assert_eq!(mixed.results()[0].classification, Classification::Flagged);
        assert_eq!(mixed.results()[1].classification, Classification::Flagged);
        assert!(mixed.publication().is_empty());

        let missing_function = LambdaInput {
            evidence: LambdaEvidence {
                invocations_over_lookback: None,
                ..function.evidence
            },
            ..function
        };
        let failure = assess(&[function, missing_function, version], 30);
        assert_eq!(failure.results().len(), 2);
        assert_eq!(
            failure.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert!(matches!(
            failure.recommendations(),
            [only] if only.subject == version.subject
        ));
        assert_eq!(failure.results()[1].classification, Classification::Flagged);

        let recovered = assess(&[function, version], 30);
        assert_eq!(recovered.results().len(), 2);
        assert_eq!(
            recovered.results()[0].classification,
            Classification::Flagged
        );
        assert_eq!(
            recovered.results()[1].classification,
            Classification::Flagged
        );
    }

    #[test]
    fn conflicts_are_reported_the_same_in_every_order_and_never_recommended() {
        let accepted = input([13; 32], CheckId::UnreferencedPublishedVersion, false);
        let mut missing = accepted;
        missing.evidence.alias_references = None;
        let mut sized = accepted;
        sized.evidence.version_size_kib = Some(1);
        for rows in [
            vec![accepted, missing],
            vec![missing, accepted],
            vec![accepted, missing, sized],
            vec![sized, missing, accepted],
            vec![accepted, sized, accepted],
            vec![accepted, accepted, sized],
        ] {
            let assessment = assess(&rows, 30);
            assert!(matches!(
                assessment.results(),
                [only] if only.classification
                    == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            ));
            assert!(assessment.recommendations().is_empty());
            assert!(assessment.publication().is_empty());
        }
    }

    #[test]
    fn savings_input_validates_amount_before_currency_with_monthly_period()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::evidence::fact::{AmountBasis, Eligibility};
        use crate::evidence::view::{
            FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
            ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
        };
        use crate::waste::test_fixtures::{finding_with_reference, resource_key};

        let check = CheckId::UnreferencedPublishedVersion;
        let key = resource_key("AWS::Lambda::Version", "lambda-savings-order")?;
        let accepted = input(*key.digest().as_bytes(), check, false);
        let finding = finding_with_reference(
            check.as_str().as_bytes(),
            b"1",
            key.id.as_str(),
            b"lambda:ListVersionsByFunction+lambda:ListAliases",
            AmountBasis::Absent,
            accepted.evidence_reference,
            accepted.period,
        )?;
        let findings = [&finding];
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            finding.evidence_source(),
        )];
        let finding_resources = [FindingResourceBinding::new(&finding, &key)];
        let source_links = [(&key, finding.evidence_source())];
        let mut builder = ViewBuilder::new();
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "lambda-savings-order",
                status: SectionStatus::Partial,
                findings: &findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &finding_resources,
        )?;
        let view = builder.finish();
        let (assessment, recommendations, _) = assess_view(&view, &[accepted], 30);
        let recommendation = recommendations
            .first()
            .ok_or_else(|| std::io::Error::other("missing bound recommendation"))?;
        let priced_classification = Classification::Priced {
            monthly_savings: 100,
        };
        let priced_assessment = LambdaAssessment {
            results: vec![LambdaResult {
                subject: accepted.subject,
                check,
                classification: priced_classification,
            }],
            recommendations: Vec::new(),
            publication: Vec::new(),
        };
        let priced_recommendation = BoundLambdaRecommendation {
            finding: recommendation.finding,
            check,
            classification: priced_classification,
        };

        assert!(matches!(
            savings_input(
                &view,
                &priced_assessment,
                &priced_recommendation,
                Some("0.000100"),
                "USD"
            ),
            Ok(Some(_))
        ));
        assert!(matches!(
            savings_input(
                &view,
                &priced_assessment,
                &priced_recommendation,
                Some("0.000100"),
                "EUR"
            ),
            Err(SavingsInputError::InvalidCurrency)
        ));
        assert!(matches!(
            savings_input(
                &view,
                &priced_assessment,
                &priced_recommendation,
                Some("0.000200"),
                "EUR"
            ),
            Err(SavingsInputError::InvalidAmount)
        ));
        assert!(matches!(
            savings_input(&view, &assessment, recommendation, None, "EUR"),
            Ok(None)
        ));
        Ok(())
    }

    #[test]
    fn hygiene_is_unpriced_and_active_counterexamples_do_not_match() {
        let flagged = assess(&[input([6; 32], CheckId::UnusedFunctionHygiene, false)], 30);
        assert_eq!(
            flagged.recommendations()[0].classification,
            Classification::Flagged
        );
        assert!(flagged.publication().is_empty());
        for (id, subject) in [
            (CheckId::UnusedFunctionHygiene, [7; 32]),
            (CheckId::UnreferencedPublishedVersion, [8; 32]),
        ] {
            assert!(
                assess(&[input(subject, id, true)], 30)
                    .recommendations()
                    .is_empty()
            );
        }
        let mut unknown = input([9; 32], CheckId::UnreferencedPublishedVersion, false);
        unknown.evidence.deployed_resource_digest = Some([10; 32]);
        let result = assess(&[unknown], 30);
        assert_eq!(
            result.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
        assert!(result.publication().is_empty());
    }
}

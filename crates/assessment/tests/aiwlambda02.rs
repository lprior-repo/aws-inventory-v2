use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsInputError, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wlambda02::consumer::{
    BoundLambdaRecommendation, LambdaAssessment, LambdaInput, assess_view, assess_view_and_project,
    savings_input,
};
use inventory_assessment::waste::wlambda02::{
    CheckId, Classification, LambdaEvidence, NotAssessedReason, ResourceKind,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn resource(check: CheckId, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    let kind = match check {
        CheckId::UnusedFunctionHygiene => "AWS::Lambda::Function",
        CheckId::UnreferencedPublishedVersion => "AWS::Lambda::Version",
    };
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn input(check: CheckId, key: &ResourceKey, active: bool) -> LambdaInput {
    let subject = *key.digest().as_bytes();
    let evidence = match check {
        CheckId::UnusedFunctionHygiene => LambdaEvidence {
            resource_kind: ResourceKind::Function,
            invocations_over_lookback: Some(if active { 1 } else { 0 }),
            lookback_days: Some(30),
            alias_references: None,
            version_size_kib: None,
            storage_rate_per_gib_month: None,
            protected: false,
            deployed_resource_digest: Some(subject),
        },
        CheckId::UnreferencedPublishedVersion => LambdaEvidence {
            resource_kind: ResourceKind::Version,
            invocations_over_lookback: None,
            lookback_days: None,
            alias_references: Some(if active { 1 } else { 0 }),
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
    }
}

fn finding(
    input: &LambdaInput,
    key: &ResourceKey,
    evidence_byte: u8,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let source: &[u8] = match input.check {
        CheckId::UnusedFunctionHygiene => b"cloudwatch:GetMetricData+lambda:GetFunction",
        CheckId::UnreferencedPublishedVersion => {
            b"lambda:ListVersionsByFunction+lambda:ListAliases"
        }
    };
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        if basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        if basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        1_735_689_600_000,
        1000,
        basis,
    )?;
    Ok(Finding::new(
        input.check.as_str().as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        source,
        EvidenceReference::from_bytes([evidence_byte; 32]),
        17,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_many(&[finding], key)
}

fn view_for_many<'a>(
    findings: &[&'a Finding],
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let first = findings.first().expect("at least one finding is required");
    let source = first.evidence_source();
    let status = if findings
        .iter()
        .any(|finding| finding.envelope().amount_basis() == AmountBasis::Absent)
    {
        SectionStatus::Partial
    } else {
        SectionStatus::Complete
    };
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let finding_resources: Vec<_> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(*finding, key))
        .collect();
    let source_links = [(key, source)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
            status,
            findings,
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
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

/// Exercise the real public consumer path, including the existing CSV encoder.
/// Unpriced classifications become no input row; they never invent an amount.
fn project_savings<'view, 'data>(
    view: &'view AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendations: &[BoundLambdaRecommendation<'data>],
    amount: Option<&'data str>,
) -> Result<String, Box<dyn Error>> {
    let inputs = recommendations
        .iter()
        .map(|recommendation| savings_input(view, assessment, recommendation, amount, "USD"))
        .collect::<Result<Vec<_>, _>>()?;
    let inputs: Vec<_> = inputs.into_iter().flatten().collect();
    let safe = safe_report(view)?;
    Ok(encode_savings_csv(view, &safe, &inputs)?)
}

fn assert_projection(
    recommendation: &BoundLambdaRecommendation<'_>,
    input: &LambdaInput,
    key: &ResourceKey,
    evidence_byte: u8,
) {
    assert_eq!(recommendation.check, input.check);
    assert_eq!(
        recommendation.finding.finding().rule_id(),
        input.check.as_str().as_bytes()
    );
    assert_eq!(recommendation.finding.resource().kind, key.kind);
    assert_eq!(
        recommendation.finding.resource().digest().as_bytes(),
        key.digest().as_bytes()
    );
    assert_eq!(
        recommendation
            .finding
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([evidence_byte; 32])
    );
    assert_eq!(recommendation.finding.finding().period(), 17);
}

#[test]
fn version_public_boundary_projects_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-1")?;
    let accepted = input(check, &key, false);
    let finding = finding(&accepted, &key, 41, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30, 100);
    assert_eq!(success.results().len(), 1);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    assert_eq!(success.results()[0].subject, accepted.subject);
    assert_eq!(success.results()[0].check, check);
    assert_eq!(
        bound[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert_projection(&bound[0], &accepted, &key, 41);
    let expected = SAVINGS_CSV_HEADER.to_owned();
    assert_eq!(project_savings(&view, &success, &bound, None)?, expected);

    let mut missing = accepted;
    missing.evidence.alias_references = None;
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30, 100);
    assert_eq!(
        adverse.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
    );
    assert!(adverse_publication.is_empty());
    assert_eq!(
        project_savings(&view, &adverse, &adverse_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let active = input(check, &key, true);
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30, 100);
    assert_eq!(
        counterexample.results()[0].classification,
        Classification::NotEligible
    );
    assert!(active_bound.is_empty());
    assert!(active_publication.is_empty());
    assert_eq!(
        project_savings(&view, &counterexample, &active_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    assert!(recovered_publication.is_empty());
    assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        expected
    );
    Ok(())
}

#[test]
fn hygiene_public_boundary_is_unpriced_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnusedFunctionHygiene;
    let key = resource(check, "lambda-unused-1")?;
    let accepted = input(check, &key, false);
    let finding = finding(&accepted, &key, 42, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30, 100);
    assert_eq!(success.results().len(), 1);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    assert_eq!(bound[0].classification, Classification::Flagged);
    assert_projection(&bound[0], &accepted, &key, 42);
    assert_eq!(
        project_savings(&view, &success, &bound, None)?,
        SAVINGS_CSV_HEADER
    );
    assert_eq!(
        savings_input(&view, &success, &bound[0], Some("0.000100"), "USD"),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(&view, &success, &bound[0], Some("0.000100"), "US"),
        Err(SavingsInputError::InvalidAmount)
    );

    let mut missing = accepted;
    missing.evidence.lookback_days = None;
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30, 100);
    assert_eq!(
        adverse.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    assert!(adverse_publication.is_empty());
    assert_eq!(
        project_savings(&view, &adverse, &adverse_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let active = input(check, &key, true);
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30, 100);
    assert_eq!(
        counterexample.results()[0].classification,
        Classification::NotEligible
    );
    assert!(active_bound.is_empty());
    assert!(active_publication.is_empty());

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    assert_eq!(recovered_bound.len(), 1);
    assert_eq!(recovered_bound[0].classification, Classification::Flagged);
    assert!(recovered_publication.is_empty());
    assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn production_batch_consumer_projects_current_report_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-report")?;
    let accepted = input(check, &key, false);
    let finding = finding(&accepted, &key, 51, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;
    let safe = safe_report(&view)?;

    let success = assess_view_and_project(&view, &safe, &[accepted, accepted], 30, 100)?;
    assert_eq!(success.assessment.results().len(), 1);
    assert_eq!(success.bound_recommendations.len(), 1);
    assert!(success.publication.is_empty());
    assert_eq!(success.savings_csv, SAVINGS_CSV_HEADER);

    let mut adverse = accepted;
    adverse.evidence.alias_references = None;
    let rejected = assess_view_and_project(&view, &safe, &[adverse], 30, 100)?;
    assert_eq!(
        rejected.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
    );
    assert!(rejected.publication.is_empty());
    assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let mut mismatched_identity = accepted;
    mismatched_identity.evidence.deployed_resource_digest = Some([99; 32]);
    let identity_rejected = assess_view_and_project(&view, &safe, &[mismatched_identity], 30, 100)?;
    assert_eq!(
        identity_rejected.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
    );
    assert!(identity_rejected.bound_recommendations.is_empty());
    assert!(identity_rejected.publication.is_empty());
    assert_eq!(identity_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_view_and_project(&view, &safe, &[accepted], 30, 100)?;
    assert_eq!(recovered.assessment.results().len(), 1);
    assert_eq!(recovered.bound_recommendations.len(), 1);
    assert_eq!(
        recovered.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    );
    assert!(recovered.publication.is_empty());
    assert_eq!(recovered.savings_csv, success.savings_csv);

    let hygiene_check = CheckId::UnusedFunctionHygiene;
    let function_key = resource(hygiene_check, "lambda-function-report")?;
    let unused_function = input(hygiene_check, &function_key, false);
    let function_finding = finding(&unused_function, &function_key, 52, AmountBasis::Absent)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let function_safe = safe_report(&function_view)?;
    let hygiene_success = assess_view_and_project(
        &function_view,
        &function_safe,
        &[unused_function, unused_function],
        30,
        100,
    )?;
    assert_eq!(hygiene_success.assessment.results().len(), 1);
    assert_eq!(
        hygiene_success.assessment.results()[0].classification,
        Classification::Flagged
    );
    assert!(hygiene_success.publication.is_empty());
    assert_eq!(hygiene_success.savings_csv, SAVINGS_CSV_HEADER);

    let mut active_function = unused_function;
    active_function.evidence.invocations_over_lookback = Some(1);
    let hygiene_rejected =
        assess_view_and_project(&function_view, &function_safe, &[active_function], 30, 100)?;
    assert_eq!(
        hygiene_rejected.assessment.results()[0].classification,
        Classification::NotEligible,
    );
    assert!(hygiene_rejected.publication.is_empty());
    assert_eq!(hygiene_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let hygiene_recovered =
        assess_view_and_project(&function_view, &function_safe, &[unused_function], 30, 100)?;
    assert_eq!(hygiene_recovered.publication.len(), 0);
    assert_eq!(hygiene_recovered.savings_csv, hygiene_success.savings_csv);
    Ok(())
}

#[test]
fn public_boundary_thresholds_scope_and_protection_fail_closed() -> Result<(), Box<dyn Error>> {
    let version_check = CheckId::UnreferencedPublishedVersion;
    let version_key = resource(version_check, "lambda-version-2")?;
    let accepted_version = input(version_check, &version_key, false);
    let version_finding = finding(&accepted_version, &version_key, 43, AmountBasis::Absent)?;
    let version_view = view_for(&version_finding, &version_key)?;

    let mut below = accepted_version;
    below.evidence.storage_rate_per_gib_month = Some(399);
    let (below_assessment, below_bound, below_publication) =
        assess_view(&version_view, &[below], 30, 100);
    assert_eq!(
        below_assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert!(below_publication.is_empty());
    assert_eq!(
        project_savings(&version_view, &below_assessment, &below_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut protected = accepted_version;
    protected.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&version_view, &[protected], 30, 100);
    assert_eq!(
        protected_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(protected_bound.is_empty());
    assert!(protected_publication.is_empty());

    let mut missing_scope = accepted_version;
    missing_scope.evidence.deployed_resource_digest = None;
    let (scope_assessment, scope_bound, scope_publication) =
        assess_view(&version_view, &[missing_scope], 30, 100);
    assert_eq!(
        scope_assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    assert!(scope_bound.is_empty());
    assert!(scope_publication.is_empty());
    assert_eq!(
        project_savings(&version_view, &scope_assessment, &scope_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut wrong_digest = accepted_version;
    wrong_digest.evidence.deployed_resource_digest = Some([99; 32]);
    let digest_rejected = assess_view_and_project(
        &version_view,
        &safe_report(&version_view)?,
        &[wrong_digest],
        30,
        100,
    )?;
    assert_eq!(
        digest_rejected.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
    );
    assert!(digest_rejected.bound_recommendations.is_empty());
    assert!(digest_rejected.publication.is_empty());
    assert_eq!(digest_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let function_check = CheckId::UnusedFunctionHygiene;
    let function_key = resource(function_check, "lambda-unused-2")?;
    let accepted_function = input(function_check, &function_key, false);
    let function_finding = finding(&accepted_function, &function_key, 44, AmountBasis::Absent)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let mut short_lookback = accepted_function;
    short_lookback.evidence.lookback_days = Some(29);
    let (short_assessment, short_bound, short_publication) =
        assess_view(&function_view, &[short_lookback], 30, 100);
    assert_eq!(
        short_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(short_bound.is_empty());
    assert!(short_publication.is_empty());

    let mut protected_function = accepted_function;
    protected_function.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&function_view, &[protected_function], 30, 100);
    assert_eq!(
        protected_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(protected_bound.is_empty());
    assert!(protected_publication.is_empty());
    Ok(())
}

#[test]
fn conflicting_counterexamples_win_in_either_order_at_public_boundary() -> Result<(), Box<dyn Error>>
{
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-conflict")?;
    let accepted = input(check, &key, false);
    let active = input(check, &key, true);
    let finding = finding(&accepted, &key, 45, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;
    let unrelated_key = resource(check, "lambda-version-unrelated")?;
    let unrelated = input(check, &unrelated_key, false);

    for inputs in [[accepted, active, unrelated], [active, accepted, unrelated]] {
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30, 100);
        assert_eq!(assessment.results().len(), 2);
        let conflict = assessment
            .results()
            .iter()
            .find(|result| result.subject == accepted.subject)
            .expect("conflicted subject must retain one result");
        assert_eq!(conflict.classification, Classification::NotEligible);
        let unrelated_result = assessment
            .results()
            .iter()
            .find(|result| result.subject == unrelated.subject)
            .expect("unrelated subject must be preserved");
        assert_eq!(
            unrelated_result.classification,
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
        assert!(assessment.publication().is_empty());
        assert!(bound.is_empty());
        assert!(publication.is_empty());
        assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut missing = accepted;
    missing.evidence.alias_references = None;
    for inputs in [[accepted, missing], [missing, accepted]] {
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30, 100);
        assert_eq!(assessment.results().len(), 1);
        assert_eq!(
            assessment.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(assessment.publication().is_empty());
        assert!(bound.is_empty());
        assert!(publication.is_empty());
    }

    let (deduplicated, deduplicated_bound, deduplicated_publication) =
        assess_view(&view, &[accepted, accepted], 30, 100);
    assert_eq!(deduplicated.results().len(), 1);
    assert_eq!(deduplicated_bound.len(), 1);
    assert!(deduplicated_publication.is_empty());

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    assert!(recovered_publication.is_empty());
    assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}
#[test]
fn savings_input_rejects_wrong_and_ambiguous_recommendations_then_recovers()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-ambiguous-version")?;
    let accepted = input(check, &key, false);
    let first = finding(&accepted, &key, 51, AmountBasis::Absent)?;
    let second = finding(&accepted, &key, 52, AmountBasis::Absent)?;

    let single_view = view_for(&first, &key)?;
    let (assessment, bound, publication) = assess_view(&single_view, &[accepted], 30, 100);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    let valid = bound[0];
    assert_eq!(
        valid.classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert!(savings_input(&single_view, &assessment, &valid, None, "USD")?.is_none());
    assert!(savings_input(&single_view, &assessment, &valid, Some("0.000100"), "USD").is_err());

    let wrong_classification = BoundLambdaRecommendation {
        finding: valid.finding,
        check,
        classification: Classification::Flagged,
    };
    assert!(
        savings_input(
            &single_view,
            &assessment,
            &wrong_classification,
            None,
            "USD"
        )
        .is_err()
    );

    let findings = [&first, &second];
    let ambiguous_view = view_for_many(&findings, &key)?;
    let (ambiguous_assessment, ambiguous_bound, ambiguous_publication) =
        assess_view(&ambiguous_view, &[accepted], 30, 100);
    assert!(ambiguous_bound.is_empty());
    assert!(ambiguous_publication.is_empty());
    assert_eq!(ambiguous_view.findings().count(), 2);
    for finding in ambiguous_view.findings() {
        let forged = BoundLambdaRecommendation {
            finding,
            check,
            classification: Classification::Priced {
                monthly_savings: 100,
            },
        };
        assert!(
            savings_input(
                &ambiguous_view,
                &ambiguous_assessment,
                &forged,
                Some("0.000100"),
                "USD",
            )
            .is_err()
        );
    }
    assert_eq!(
        project_savings(&single_view, &assessment, &[valid], None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

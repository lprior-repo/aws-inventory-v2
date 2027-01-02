#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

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
    BoundLambdaRecommendation, LambdaAssessment, LambdaEvidenceSource, LambdaInput, assess_view,
    assess_view_and_project, savings_input,
};
use inventory_assessment::waste::wlambda02::{
    CheckId, Classification, LambdaEvidence, NotAssessedReason, ResourceKind,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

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
        evidence_source: match check {
            CheckId::UnusedFunctionHygiene => LambdaEvidenceSource::FunctionMetricsAndConfiguration,
            CheckId::UnreferencedPublishedVersion => LambdaEvidenceSource::VersionAndAliasInventory,
        },
        evidence_reference: EvidenceReference::from_bytes([41; 32]),
        period: 17,
    }
}

fn finding(
    input: &LambdaInput,
    key: &ResourceKey,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    finding_with_source_period_reference(
        input,
        key,
        basis,
        input.evidence_source,
        input.period,
        input.evidence_reference,
    )
}

fn finding_with_source_period_reference(
    input: &LambdaInput,
    key: &ResourceKey,
    basis: AmountBasis,
    evidence_source: LambdaEvidenceSource,
    period: u64,
    evidence_reference: EvidenceReference,
) -> Result<Finding, Box<dyn Error>> {
    let source = match evidence_source {
        LambdaEvidenceSource::FunctionMetricsAndConfiguration => {
            b"cloudwatch:GetMetricData+lambda:GetFunction".as_slice()
        }
        LambdaEvidenceSource::VersionAndAliasInventory => {
            b"lambda:ListVersionsByFunction+lambda:ListAliases".as_slice()
        }
    };
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: if basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        reason_code: if basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: input.check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: source,
            evidence_reference,
            period,
            envelope,
        },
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
    let first = findings
        .first()
        .ok_or_else(|| std::io::Error::other("at least one finding is required"))?;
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
        input.evidence_reference
    );
    let expected_source = match input.check {
        CheckId::UnusedFunctionHygiene => b"cloudwatch:GetMetricData+lambda:GetFunction".as_slice(),
        CheckId::UnreferencedPublishedVersion => {
            b"lambda:ListVersionsByFunction+lambda:ListAliases".as_slice()
        }
    };
    assert_eq!(
        recommendation.finding.finding().evidence_source(),
        expected_source
    );
    assert_eq!(recommendation.finding.finding().period(), input.period);
}

#[test]
fn version_public_boundary_projects_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-1")?;
    let accepted = input(check, &key, false);
    let finding = finding(&accepted, &key, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30);
    assert_eq!(success.results().len(), 1);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    assert_eq!(success.results()[0].subject, accepted.subject);
    assert_eq!(success.results()[0].check, check);
    assert_eq!(bound[0].classification, Classification::Flagged);
    assert_projection(&bound[0], &accepted, &key);
    let expected = SAVINGS_CSV_HEADER.to_owned();
    assert_eq!(project_savings(&view, &success, &bound, None)?, expected);

    let mut missing = accepted;
    missing.evidence.alias_references = None;
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30);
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
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30);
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

    let mut negative_references = accepted;
    negative_references.evidence.alias_references = Some(-1);
    let mut negative_size = accepted;
    negative_size.evidence.version_size_kib = Some(-1);
    for adverse in [negative_references, negative_size] {
        let (assessment, bound, publication) = assess_view(&view, &[adverse], 30);
        assert_eq!(
            assessment.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(publication.is_empty());
        assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut wrong_digest = accepted;
    wrong_digest.evidence.deployed_resource_digest = Some([99; 32]);
    let (digest_rejected, digest_bound, digest_publication) =
        assess_view(&view, &[wrong_digest], 30);
    assert_eq!(
        digest_rejected.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    assert!(digest_bound.is_empty());
    assert!(digest_publication.is_empty());
    assert_eq!(
        project_savings(&view, &digest_rejected, &digest_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_bound, recovered_publication) = assess_view(&view, &[accepted], 30);
    assert_eq!(
        recovered.results()[0].classification,
        Classification::Flagged
    );
    assert_eq!(recovered_bound.len(), 1);
    assert_projection(&recovered_bound[0], &accepted, &key);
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
    let finding = finding(&accepted, &key, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30);
    assert_eq!(success.results().len(), 1);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    assert_eq!(bound[0].classification, Classification::Flagged);
    assert_projection(&bound[0], &accepted, &key);
    assert_eq!(
        project_savings(&view, &success, &bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let unrelated_source_finding = finding_with_source_period_reference(
        &accepted,
        &key,
        AmountBasis::Absent,
        LambdaEvidenceSource::VersionAndAliasInventory,
        accepted.period,
        accepted.evidence_reference,
    )?;
    let unrelated_source_view = view_for(&unrelated_source_finding, &key)?;
    let (source_assessment, source_bound, source_publication) =
        assess_view(&unrelated_source_view, &[accepted], 30);
    assert_eq!(
        source_assessment.results()[0].classification,
        Classification::Flagged
    );
    assert!(source_bound.is_empty());
    assert!(source_publication.is_empty());

    let mut different_period = accepted;
    different_period.period = 18;
    let different_period_finding = finding_with_source_period_reference(
        &different_period,
        &key,
        AmountBasis::Absent,
        different_period.evidence_source,
        different_period.period,
        different_period.evidence_reference,
    )?;
    let different_period_view = view_for(&different_period_finding, &key)?;
    let (period_assessment, period_bound, period_publication) =
        assess_view(&different_period_view, &[accepted], 30);
    assert_eq!(
        period_assessment.results()[0].classification,
        Classification::Flagged
    );
    assert!(period_bound.is_empty());
    assert!(period_publication.is_empty());

    let mut different_reference = accepted;
    different_reference.evidence_reference = EvidenceReference::from_bytes([56; 32]);
    let different_reference_finding = finding_with_source_period_reference(
        &different_reference,
        &key,
        AmountBasis::Absent,
        different_reference.evidence_source,
        different_reference.period,
        different_reference.evidence_reference,
    )?;
    let different_reference_view = view_for(&different_reference_finding, &key)?;
    let (reference_assessment, reference_bound, reference_publication) =
        assess_view(&different_reference_view, &[accepted], 30);
    assert_eq!(
        reference_assessment.results()[0].classification,
        Classification::Flagged
    );
    assert!(reference_bound.is_empty());
    assert!(reference_publication.is_empty());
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
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30);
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
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30);
    assert_eq!(
        counterexample.results()[0].classification,
        Classification::NotEligible
    );
    assert!(active_bound.is_empty());
    assert!(active_publication.is_empty());

    let mut negative_invocations = accepted;
    negative_invocations.evidence.invocations_over_lookback = Some(-1);
    let mut negative_lookback = accepted;
    negative_lookback.evidence.lookback_days = Some(-1);
    for adverse in [negative_invocations, negative_lookback] {
        let (assessment, bound, publication) = assess_view(&view, &[adverse], 30);
        assert_eq!(
            assessment.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(publication.is_empty());
        assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut wrong_digest = accepted;
    wrong_digest.evidence.deployed_resource_digest = Some([99; 32]);
    let (digest_rejected, digest_bound, digest_publication) =
        assess_view(&view, &[wrong_digest], 30);
    assert_eq!(
        digest_rejected.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    assert!(digest_bound.is_empty());
    assert!(digest_publication.is_empty());
    assert_eq!(
        project_savings(&view, &digest_rejected, &digest_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_bound, recovered_publication) = assess_view(&view, &[accepted], 30);
    assert_eq!(
        recovered.results()[0].classification,
        Classification::Flagged
    );
    assert_eq!(recovered_bound.len(), 1);
    assert_eq!(recovered_bound[0].classification, Classification::Flagged);
    assert_projection(&recovered_bound[0], &accepted, &key);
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
    let accepted_finding = finding(&accepted, &key, AmountBasis::Absent)?;
    let view = view_for(&accepted_finding, &key)?;
    let safe = safe_report(&view)?;

    let success = assess_view_and_project(&view, &safe, &[accepted, accepted], 30)?;
    assert_eq!(success.assessment.results().len(), 1);
    assert_eq!(success.bound_recommendations.len(), 1);
    assert!(success.publication.is_empty());
    assert_eq!(success.savings_csv, SAVINGS_CSV_HEADER);

    let unrelated_source_finding = finding_with_source_period_reference(
        &accepted,
        &key,
        AmountBasis::Absent,
        LambdaEvidenceSource::FunctionMetricsAndConfiguration,
        accepted.period,
        accepted.evidence_reference,
    )?;
    let unrelated_period_finding = finding_with_source_period_reference(
        &accepted,
        &key,
        AmountBasis::Absent,
        accepted.evidence_source,
        18,
        accepted.evidence_reference,
    )?;
    let unrelated_reference_finding = finding_with_source_period_reference(
        &accepted,
        &key,
        AmountBasis::Absent,
        accepted.evidence_source,
        accepted.period,
        EvidenceReference::from_bytes([99; 32]),
    )?;
    for mismatch_finding in [
        &unrelated_source_finding,
        &unrelated_period_finding,
        &unrelated_reference_finding,
    ] {
        let mismatch_view = view_for(mismatch_finding, &key)?;
        let mismatch_safe = safe_report(&mismatch_view)?;
        let rejected_binding =
            assess_view_and_project(&mismatch_view, &mismatch_safe, &[accepted], 30)?;
        assert_eq!(
            rejected_binding.assessment.results()[0].classification,
            Classification::Flagged,
        );
        assert!(rejected_binding.bound_recommendations.is_empty());
        assert!(rejected_binding.publication.is_empty());
        assert_eq!(rejected_binding.savings_csv, SAVINGS_CSV_HEADER);
    }

    let mut adverse = accepted;
    adverse.evidence.alias_references = None;
    let rejected = assess_view_and_project(&view, &safe, &[adverse], 30)?;
    assert_eq!(
        rejected.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
    );
    assert!(rejected.publication.is_empty());
    assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let mut mismatched_identity = accepted;
    mismatched_identity.evidence.deployed_resource_digest = Some([99; 32]);
    let identity_rejected = assess_view_and_project(&view, &safe, &[mismatched_identity], 30)?;
    assert_eq!(
        identity_rejected.assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
    );
    assert!(identity_rejected.bound_recommendations.is_empty());
    assert!(identity_rejected.publication.is_empty());
    assert_eq!(identity_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_view_and_project(&view, &safe, &[accepted], 30)?;
    assert_eq!(recovered.assessment.results().len(), 1);
    assert_eq!(recovered.bound_recommendations.len(), 1);
    assert_eq!(
        recovered.assessment.results()[0].classification,
        Classification::Flagged,
    );
    assert!(recovered.publication.is_empty());
    assert_eq!(recovered.savings_csv, success.savings_csv);

    let hygiene_check = CheckId::UnusedFunctionHygiene;
    let function_key = resource(hygiene_check, "lambda-function-report")?;
    let unused_function = input(hygiene_check, &function_key, false);
    let function_finding = finding(&unused_function, &function_key, AmountBasis::Absent)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let function_safe = safe_report(&function_view)?;
    let hygiene_success = assess_view_and_project(
        &function_view,
        &function_safe,
        &[unused_function, unused_function],
        30,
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
        assess_view_and_project(&function_view, &function_safe, &[active_function], 30)?;
    assert_eq!(
        hygiene_rejected.assessment.results()[0].classification,
        Classification::NotEligible,
    );
    assert!(hygiene_rejected.publication.is_empty());
    assert_eq!(hygiene_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let hygiene_recovered =
        assess_view_and_project(&function_view, &function_safe, &[unused_function], 30)?;
    assert_eq!(hygiene_recovered.publication.len(), 0);
    assert_eq!(hygiene_recovered.savings_csv, hygiene_success.savings_csv);
    Ok(())
}

#[test]
fn public_boundary_scope_protection_and_invalid_size_fail_closed() -> Result<(), Box<dyn Error>> {
    let version_check = CheckId::UnreferencedPublishedVersion;
    let version_key = resource(version_check, "lambda-version-2")?;
    let accepted_version = input(version_check, &version_key, false);
    let version_finding = finding(&accepted_version, &version_key, AmountBasis::Absent)?;
    let version_view = view_for(&version_finding, &version_key)?;

    let mut invalid = accepted_version;
    invalid.evidence.version_size_kib = Some(-1);
    let (invalid_assessment, invalid_bound, invalid_publication) =
        assess_view(&version_view, &[invalid], 30);
    assert_eq!(
        invalid_assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert!(invalid_publication.is_empty());
    assert!(invalid_bound.is_empty());
    assert_eq!(
        project_savings(&version_view, &invalid_assessment, &invalid_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut latest = accepted_version;
    latest.evidence.resource_kind = ResourceKind::LatestVersion;
    let (latest_assessment, latest_bound, latest_publication) =
        assess_view(&version_view, &[latest], 30);
    assert_eq!(
        latest_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(latest_publication.is_empty());
    assert!(latest_bound.is_empty());

    let mut protected = accepted_version;
    protected.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&version_view, &[protected], 30);
    assert_eq!(
        protected_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(protected_bound.is_empty());
    assert!(protected_publication.is_empty());

    let mut missing_scope = accepted_version;
    missing_scope.evidence.deployed_resource_digest = None;
    let (scope_assessment, scope_bound, scope_publication) =
        assess_view(&version_view, &[missing_scope], 30);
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
    let function_finding = finding(&accepted_function, &function_key, AmountBasis::Absent)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let mut short_lookback = accepted_function;
    short_lookback.evidence.lookback_days = Some(29);
    let (short_assessment, short_bound, short_publication) =
        assess_view(&function_view, &[short_lookback], 30);
    assert_eq!(
        short_assessment.results()[0].classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteLookback)
    );
    assert!(short_bound.is_empty());
    assert!(short_publication.is_empty());

    let mut protected_function = accepted_function;
    protected_function.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&function_view, &[protected_function], 30);
    assert_eq!(
        protected_assessment.results()[0].classification,
        Classification::NotEligible
    );
    assert!(protected_bound.is_empty());
    assert!(protected_publication.is_empty());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_02_17),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_public_consumer_deduplicates_conflicts_and_recovers(
        (case, duplicate_count) in (0_u8..8, 1_usize..=3),
    ) {
        for check in [
            CheckId::UnusedFunctionHygiene,
            CheckId::UnreferencedPublishedVersion,
        ] {
            let id = format!("lambda-prop-{case}-{}", check.as_str());
            let key = resource(check, &id)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let mut accepted = input(check, &key, false);
            accepted.period = u64::from(case) + 1;
            accepted.evidence_reference = EvidenceReference::from_bytes([case; 32]);
            let finding = finding(&accepted, &key, AmountBasis::Absent)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let view = view_for(&finding, &key)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let expected = Classification::Flagged;

            let duplicates = vec![accepted; duplicate_count];
            let (deduplicated, bound, publication) = assess_view(&view, &duplicates, 30);
            prop_assert_eq!(deduplicated.results().len(), 1);
            let deduplicated_result = deduplicated
                .results()
                .first()
                .ok_or_else(|| TestCaseError::fail("deduplicated result missing"))?;
            prop_assert_eq!(deduplicated_result.check, check);
            prop_assert_eq!(deduplicated_result.subject, accepted.subject);
            prop_assert_eq!(deduplicated_result.classification, expected);
            prop_assert_eq!(bound.len(), 1);
            let bound_recommendation = bound
                .first()
                .ok_or_else(|| TestCaseError::fail("bound recommendation missing"))?;
            prop_assert_eq!(bound_recommendation.classification, expected);
            assert_projection(bound_recommendation, &accepted, &key);
            prop_assert!(publication.is_empty());

            let adverse = input(check, &key, true);
            for conflicted in [[accepted, adverse], [adverse, accepted]] {
                let (assessment, conflict_bound, conflict_publication) =
                    assess_view(&view, &conflicted, 30);
                prop_assert_eq!(assessment.results().len(), 1);
                let conflict_result = assessment
                    .results()
                    .first()
                    .ok_or_else(|| TestCaseError::fail("conflict result missing"))?;
                prop_assert_eq!(conflict_result.classification, Classification::NotEligible);
                prop_assert!(conflict_bound.is_empty());
                prop_assert!(conflict_publication.is_empty());
            }

            let (recovered, recovered_bound, recovered_publication) =
                assess_view(&view, &[accepted], 30);
            prop_assert_eq!(recovered.results().len(), 1);
            let recovered_result = recovered
                .results()
                .first()
                .ok_or_else(|| TestCaseError::fail("recovered result missing"))?;
            prop_assert_eq!(recovered_result.classification, expected);
            prop_assert_eq!(recovered_bound.len(), 1);
            let recovered_recommendation = recovered_bound
                .first()
                .ok_or_else(|| TestCaseError::fail("recovered recommendation missing"))?;
            assert_projection(recovered_recommendation, &accepted, &key);
            prop_assert!(recovered_publication.is_empty());
        }
    }
}

#[test]
fn conflicting_counterexamples_win_in_either_order_at_public_boundary() -> Result<(), Box<dyn Error>>
{
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-conflict")?;
    let accepted = input(check, &key, false);
    let active = input(check, &key, true);
    let finding = finding(&accepted, &key, AmountBasis::Absent)?;
    let view = view_for(&finding, &key)?;
    let unrelated_key = resource(check, "lambda-version-unrelated")?;
    let unrelated = input(check, &unrelated_key, false);

    for inputs in [[accepted, active, unrelated], [active, accepted, unrelated]] {
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30);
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
        assert_eq!(unrelated_result.classification, Classification::Flagged);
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
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30);
        assert_eq!(assessment.results().len(), 1);
        assert_eq!(
            assessment.results()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert!(assessment.recommendations().is_empty());
        assert!(assessment.publication().is_empty());
        assert!(bound.is_empty());
        assert!(publication.is_empty());
    }

    let (deduplicated, deduplicated_bound, deduplicated_publication) =
        assess_view(&view, &[accepted, accepted], 30);
    assert_eq!(deduplicated.results().len(), 1);
    assert_eq!(deduplicated_bound.len(), 1);
    assert!(deduplicated_publication.is_empty());

    let (recovered, recovered_bound, recovered_publication) = assess_view(&view, &[accepted], 30);
    assert!(recovered_publication.is_empty());
    assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn latest_version_identity_binds_only_to_latest_evidence() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;

    let latest_key = resource(check, "lambda-version-3:$LATEST")?;
    let claimed_version = input(check, &latest_key, false);
    let latest_finding = finding(&claimed_version, &latest_key, AmountBasis::Absent)?;
    let latest_view = view_for(&latest_finding, &latest_key)?;
    let (_, bound, publication) = assess_view(&latest_view, &[claimed_version], 30);
    assert!(bound.is_empty());
    assert!(publication.is_empty());

    let published_key = resource(check, "lambda-version-3")?;
    let mut latest_evidence = input(check, &published_key, false);
    latest_evidence.evidence.resource_kind = ResourceKind::LatestVersion;
    let published_finding = finding(&latest_evidence, &published_key, AmountBasis::Absent)?;
    let published_view = view_for(&published_finding, &published_key)?;
    let (_, bound, publication) = assess_view(&published_view, &[latest_evidence], 30);
    assert!(bound.is_empty());
    assert!(publication.is_empty());
    Ok(())
}

#[test]
fn savings_input_rejects_wrong_and_ambiguous_recommendations_then_recovers()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-ambiguous-version")?;
    let accepted = input(check, &key, false);
    let first = finding(&accepted, &key, AmountBasis::Absent)?;
    let second = finding(&accepted, &key, AmountBasis::Absent)?;

    let single_view = view_for(&first, &key)?;
    let (assessment, bound, publication) = assess_view(&single_view, &[accepted], 30);
    assert_eq!(bound.len(), 1);
    assert!(publication.is_empty());
    let valid = bound[0].clone();
    assert_eq!(valid.classification, Classification::Flagged);
    assert!(savings_input(&single_view, &assessment, &valid, None, "USD")?.is_none());
    assert!(savings_input(&single_view, &assessment, &valid, Some("0.000100"), "USD").is_err());

    let wrong_classification = BoundLambdaRecommendation {
        finding: valid.finding,
        check,
        classification: Classification::NotEligible,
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
        assess_view(&ambiguous_view, &[accepted], 30);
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

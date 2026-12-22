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

macro_rules! checked_assert {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(concat!(file!(), ":", line!())).into());
        }
    };
}

macro_rules! checked_assert_eq {
    ($left:expr, $right:expr $(,)?) => {
        if $left != $right {
            return Err(std::io::Error::other(concat!(file!(), ":", line!())).into());
        }
    };
}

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
            alias_references: Some(if active { 1 } else { 0 }),
            invocation_targets: Some(0),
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
            b"lambda:ListVersionsByFunction+lambda:ListAliases+lambda:ListEventSourceMappings"
                .as_slice()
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
        evidence_reference,
        period,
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
    let first = findings
        .first()
        .ok_or_else(|| std::io::Error::other("at least one finding is required"))?;
    let source = first.evidence_source();
    let status = SectionStatus::Partial;
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let finding_resources: Vec<_> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, key))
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
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn project_savings<'data>(
    view: &AssessmentView<'data>,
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
) -> Result<(), Box<dyn Error>> {
    checked_assert_eq!(recommendation.check, input.check);
    checked_assert_eq!(
        recommendation.finding.finding().rule_id(),
        input.check.as_str().as_bytes()
    );
    checked_assert_eq!(recommendation.finding.resource().kind, key.kind);
    checked_assert_eq!(
        recommendation.finding.resource().digest().as_bytes(),
        key.digest().as_bytes()
    );
    checked_assert_eq!(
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
            b"lambda:ListVersionsByFunction+lambda:ListAliases+lambda:ListEventSourceMappings"
                .as_slice()
        }
    };
    checked_assert_eq!(
        recommendation.finding.finding().evidence_source(),
        expected_source
    );
    checked_assert_eq!(
        recommendation
            .finding
            .finding()
            .selected_provenance()
            .observation()
            .observed_at_ms(),
        1_735_689_600_000
    );
    checked_assert_eq!(recommendation.finding.finding().period(), input.period);
    Ok(())
}

#[test]
fn version_public_boundary_projects_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-1")?;
    let mut accepted = input(check, &key, false);
    accepted.evidence.alias_references = Some(0);
    accepted.evidence.version_size_kib = Some(262_144);
    accepted.evidence.invocation_targets = Some(0);
    accepted.evidence.storage_rate_per_gib_month = Some(400);
    let finding = finding(&accepted, &key, AmountBasis::KnownZero)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30, 100);
    checked_assert_eq!(success.results().len(), 1);
    checked_assert_eq!(bound.len(), 1);
    checked_assert!(publication.is_empty());
    checked_assert_eq!(
        success
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .subject,
        accepted.subject
    );
    checked_assert_eq!(
        success
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .check,
        check
    );
    checked_assert_eq!(
        success
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert_eq!(
        bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    assert_projection(
        bound
            .first()
            .ok_or_else(|| std::io::Error::other("bound recommendation missing"))?,
        &accepted,
        &key,
    )?;
    checked_assert!(publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &success, &bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing_rate = accepted;
    missing_rate.evidence.storage_rate_per_gib_month = None;
    let (unpriced, unpriced_bound, unpriced_publication) =
        assess_view(&view, &[missing_rate], 30, 100);
    checked_assert_eq!(
        unpriced
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    checked_assert_eq!(unpriced_bound.len(), 1);
    checked_assert_eq!(
        unpriced_bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    checked_assert!(unpriced_publication.is_empty());
    assert_projection(
        unpriced_bound
            .first()
            .ok_or_else(|| std::io::Error::other("unpriced recommendation missing"))?,
        &missing_rate,
        &key,
    )?;

    let absent_inventory = finding_with_source_period_reference(
        &accepted,
        &key,
        AmountBasis::Absent,
        accepted.evidence_source,
        accepted.period,
        accepted.evidence_reference,
    )?;
    let absent_inventory_view = view_for(&absent_inventory, &key)?;
    let (unattested, unattested_bound, unattested_publication) =
        assess_view(&absent_inventory_view, &[accepted], 30, 100);
    checked_assert_eq!(
        unattested
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert!(unattested_bound.is_empty());
    checked_assert!(unattested_publication.is_empty());
    checked_assert_eq!(
        project_savings(&absent_inventory_view, &unattested, &unattested_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing = accepted;
    missing.evidence.alias_references = None;
    missing.evidence.invocation_targets = Some(0);
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30, 100);
    checked_assert_eq!(
        adverse
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
    );
    checked_assert!(adverse_bound.is_empty());
    checked_assert!(adverse_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &adverse, &adverse_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let active = input(check, &key, true);
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30, 100);
    checked_assert_eq!(
        counterexample
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(active_bound.is_empty());
    checked_assert!(active_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &counterexample, &active_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut negative_references = accepted;
    negative_references.evidence.alias_references = Some(-1);
    let mut negative_size = accepted;
    negative_size.evidence.version_size_kib = Some(-1);
    for adverse in [negative_references, negative_size] {
        let (assessment, bound, publication) = assess_view(&view, &[adverse], 30, 100);
        checked_assert_eq!(
            assessment
                .results()
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?
                .classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        checked_assert!(publication.is_empty());
        checked_assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut wrong_digest = accepted;
    wrong_digest.evidence.deployed_resource_digest = Some([99; 32]);
    let (digest_rejected, digest_bound, digest_publication) =
        assess_view(&view, &[wrong_digest], 30, 100);
    checked_assert_eq!(
        digest_rejected
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    checked_assert!(digest_bound.is_empty());
    checked_assert!(digest_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &digest_rejected, &digest_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing_size = accepted;
    missing_size.evidence.version_size_kib = None;
    let (size_missing, size_missing_bound, size_missing_publication) =
        assess_view(&view, &[missing_size], 30, 100);
    checked_assert_eq!(
        size_missing
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingVersionSize)
    );
    checked_assert!(size_missing_bound.is_empty());
    checked_assert!(size_missing_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &size_missing, &size_missing_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    checked_assert_eq!(
        recovered
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert_eq!(recovered_bound.len(), 1);
    assert_projection(
        recovered_bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?,
        &accepted,
        &key,
    )?;
    checked_assert!(recovered_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn hygiene_public_boundary_is_unpriced_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnusedFunctionHygiene;
    let key = resource(check, "lambda-unused-1")?;
    let accepted = input(check, &key, false);
    let finding = finding(&accepted, &key, AmountBasis::KnownZero)?;
    let view = view_for(&finding, &key)?;

    let (success, bound, publication) = assess_view(&view, &[accepted, accepted], 30, 100);
    checked_assert_eq!(success.results().len(), 1);
    checked_assert_eq!(bound.len(), 1);
    checked_assert!(publication.is_empty());
    checked_assert_eq!(
        bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    assert_projection(
        bound
            .first()
            .ok_or_else(|| std::io::Error::other("bound recommendation missing"))?,
        &accepted,
        &key,
    )?;
    let mut no_admitted_measurement = accepted;
    no_admitted_measurement.evidence.invocations_over_lookback = None;
    let absent_finding = finding_with_source_period_reference(
        &no_admitted_measurement,
        &key,
        AmountBasis::Absent,
        accepted.evidence_source,
        accepted.period,
        accepted.evidence_reference,
    )?;
    let absent_view = view_for(&absent_finding, &key)?;
    let (no_coverage, no_coverage_bound, no_coverage_publication) =
        assess_view(&absent_view, &[no_admitted_measurement], 30, 100);
    checked_assert_eq!(
        no_coverage
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    );
    checked_assert!(no_coverage_bound.is_empty());
    checked_assert!(no_coverage_publication.is_empty());

    checked_assert_eq!(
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
        assess_view(&unrelated_source_view, &[accepted], 30, 100);
    checked_assert_eq!(
        source_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    checked_assert!(source_bound.is_empty());
    checked_assert!(source_publication.is_empty());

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
        assess_view(&different_period_view, &[accepted], 30, 100);
    checked_assert_eq!(
        period_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    checked_assert!(period_bound.is_empty());
    checked_assert!(period_publication.is_empty());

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
        assess_view(&different_reference_view, &[accepted], 30, 100);
    checked_assert_eq!(
        reference_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    checked_assert!(reference_bound.is_empty());
    checked_assert!(reference_publication.is_empty());
    checked_assert_eq!(
        savings_input(
            &view,
            &success,
            bound
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?,
            Some("0.000100"),
            "USD"
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    checked_assert_eq!(
        savings_input(
            &view,
            &success,
            bound
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?,
            Some("0.000100"),
            "US"
        ),
        Err(SavingsInputError::InvalidAmount)
    );

    let mut missing = accepted;
    missing.evidence.lookback_days = None;
    let (adverse, adverse_bound, adverse_publication) = assess_view(&view, &[missing], 30, 100);
    checked_assert_eq!(
        adverse
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    checked_assert!(adverse_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &adverse, &adverse_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let active = input(check, &key, true);
    let (counterexample, active_bound, active_publication) = assess_view(&view, &[active], 30, 100);
    checked_assert_eq!(
        counterexample
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(active_bound.is_empty());
    checked_assert!(active_publication.is_empty());

    let mut negative_invocations = accepted;
    negative_invocations.evidence.invocations_over_lookback = Some(-1);
    let mut negative_lookback = accepted;
    negative_lookback.evidence.lookback_days = Some(-1);
    for adverse in [negative_invocations, negative_lookback] {
        let (assessment, bound, publication) = assess_view(&view, &[adverse], 30, 100);
        checked_assert_eq!(
            assessment
                .results()
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?
                .classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        checked_assert!(publication.is_empty());
        checked_assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut wrong_digest = accepted;
    wrong_digest.evidence.deployed_resource_digest = Some([99; 32]);
    let (digest_rejected, digest_bound, digest_publication) =
        assess_view(&view, &[wrong_digest], 30, 100);
    checked_assert_eq!(
        digest_rejected
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    checked_assert!(digest_bound.is_empty());
    checked_assert!(digest_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &digest_rejected, &digest_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    checked_assert_eq!(
        recovered
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    checked_assert_eq!(recovered_bound.len(), 1);
    checked_assert_eq!(
        recovered_bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    assert_projection(
        recovered_bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?,
        &accepted,
        &key,
    )?;
    checked_assert!(recovered_publication.is_empty());
    checked_assert_eq!(
        project_savings(&view, &recovered, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn production_batch_consumer_projects_current_report_and_recovers() -> Result<(), Box<dyn Error>> {
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-report")?;
    let accepted = LambdaInput {
        evidence: LambdaEvidence {
            alias_references: Some(0),
            invocation_targets: Some(0),
            version_size_kib: Some(262_144),
            storage_rate_per_gib_month: Some(400),
            ..input(check, &key, false).evidence
        },
        ..input(check, &key, false)
    };
    let accepted_finding = finding(&accepted, &key, AmountBasis::KnownZero)?;
    let view = view_for(&accepted_finding, &key)?;
    let safe = safe_report(&view)?;

    let success = assess_view_and_project(&view, &safe, &[accepted, accepted], 30, 100)?;
    checked_assert_eq!(success.assessment.results().len(), 1);
    checked_assert_eq!(success.bound_recommendations.len(), 1);
    checked_assert_eq!(
        success
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence),
    );
    checked_assert_eq!(
        success
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .subject,
        accepted.subject
    );
    checked_assert_eq!(
        success
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .check,
        check
    );
    checked_assert_eq!(success.bound_recommendations.len(), 1);
    checked_assert!(success.publication.is_empty());
    checked_assert_eq!(success.savings_csv, SAVINGS_CSV_HEADER);
    checked_assert_eq!(
        success
            .bound_recommendations
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .finding
            .resource()
            .id
            .as_str(),
        key.id.as_str()
    );

    let mut missing_aliases = accepted;
    missing_aliases.evidence.alias_references = None;
    missing_aliases.evidence.storage_rate_per_gib_month = Some(400);
    let rejected = assess_view_and_project(&view, &safe, &[missing_aliases], 30, 100)?;
    checked_assert_eq!(
        rejected
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
    );
    checked_assert!(rejected.publication.is_empty());
    checked_assert!(rejected.bound_recommendations.is_empty());
    checked_assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_view_and_project(&view, &safe, &[accepted], 30, 100)?;
    checked_assert_eq!(
        recovered
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence),
    );
    checked_assert!(recovered.publication.is_empty());
    checked_assert_eq!(recovered.savings_csv, SAVINGS_CSV_HEADER);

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
            assess_view_and_project(&mismatch_view, &mismatch_safe, &[accepted], 30, 100)?;
        checked_assert_eq!(
            rejected_binding
                .assessment
                .results()
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?
                .classification,
            Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence),
        );
        checked_assert!(rejected_binding.bound_recommendations.is_empty());
        checked_assert!(rejected_binding.publication.is_empty());
        checked_assert_eq!(rejected_binding.savings_csv, SAVINGS_CSV_HEADER);
    }

    let mut adverse = accepted;
    adverse.evidence.alias_references = None;
    adverse.evidence.storage_rate_per_gib_month = Some(400);
    let rejected = assess_view_and_project(&view, &safe, &[adverse], 30, 100)?;
    checked_assert_eq!(
        rejected
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences),
    );
    checked_assert!(rejected.publication.is_empty());
    checked_assert!(rejected.bound_recommendations.is_empty());
    checked_assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let missing_rate = LambdaInput {
        evidence: LambdaEvidence {
            storage_rate_per_gib_month: None,
            ..accepted.evidence
        },
        ..accepted
    };
    let unpriced = assess_view_and_project(&view, &safe, &[missing_rate], 30, 100)?;
    checked_assert_eq!(
        unpriced
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    );
    checked_assert!(unpriced.publication.is_empty());
    checked_assert_eq!(unpriced.bound_recommendations.len(), 1);
    checked_assert_eq!(
        unpriced
            .bound_recommendations
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    );
    checked_assert_eq!(unpriced.savings_csv, SAVINGS_CSV_HEADER);

    let mut mismatched_identity = accepted;
    mismatched_identity.evidence.deployed_resource_digest = Some([99; 32]);
    let identity_rejected = assess_view_and_project(&view, &safe, &[mismatched_identity], 30, 100)?;
    checked_assert_eq!(
        identity_rejected
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
    );
    checked_assert!(identity_rejected.bound_recommendations.is_empty());
    checked_assert!(identity_rejected.publication.is_empty());
    checked_assert_eq!(identity_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_view_and_project(&view, &safe, &[accepted], 30, 100)?;
    checked_assert_eq!(recovered.assessment.results().len(), 1);
    checked_assert_eq!(recovered.bound_recommendations.len(), 1);
    checked_assert_eq!(
        recovered
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence),
    );
    checked_assert!(recovered.publication.is_empty());
    checked_assert_eq!(recovered.savings_csv, SAVINGS_CSV_HEADER);

    let hygiene_check = CheckId::UnusedFunctionHygiene;
    let function_key = resource(hygiene_check, "lambda-function-report")?;
    let unused_function = input(hygiene_check, &function_key, false);
    let function_finding = finding(&unused_function, &function_key, AmountBasis::KnownZero)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let function_safe = safe_report(&function_view)?;
    let hygiene_success = assess_view_and_project(
        &function_view,
        &function_safe,
        &[unused_function, unused_function],
        30,
        100,
    )?;
    checked_assert_eq!(hygiene_success.assessment.results().len(), 1);
    checked_assert_eq!(
        hygiene_success
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::Flagged
    );
    checked_assert!(hygiene_success.publication.is_empty());
    checked_assert_eq!(hygiene_success.savings_csv, SAVINGS_CSV_HEADER);

    let mut active_function = unused_function;
    active_function.evidence.invocations_over_lookback = Some(1);
    let hygiene_rejected =
        assess_view_and_project(&function_view, &function_safe, &[active_function], 30, 100)?;
    checked_assert_eq!(
        hygiene_rejected
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible,
    );
    checked_assert!(hygiene_rejected.publication.is_empty());
    checked_assert_eq!(hygiene_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let hygiene_recovered =
        assess_view_and_project(&function_view, &function_safe, &[unused_function], 30, 100)?;
    checked_assert_eq!(hygiene_recovered.publication.len(), 0);
    checked_assert_eq!(hygiene_recovered.savings_csv, hygiene_success.savings_csv);
    Ok(())
}

#[test]
fn public_boundary_unpriced_versions_scope_and_protection_fail_closed() -> Result<(), Box<dyn Error>>
{
    let version_check = CheckId::UnreferencedPublishedVersion;
    let version_key = resource(version_check, "lambda-version-2")?;
    let mut accepted_version = input(version_check, &version_key, false);
    accepted_version.evidence.alias_references = Some(0);
    accepted_version.evidence.invocation_targets = Some(0);
    accepted_version.evidence.version_size_kib = Some(262_144);
    let version_finding = finding(&accepted_version, &version_key, AmountBasis::KnownZero)?;
    let version_view = view_for(&version_finding, &version_key)?;

    let mut below = accepted_version;
    below.evidence.storage_rate_per_gib_month = Some(399);
    let (below_assessment, below_bound, below_publication) =
        assess_view(&version_view, &[below], 30, 100);
    checked_assert_eq!(
        below_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert_eq!(below_bound.len(), 1);
    checked_assert_eq!(
        below_bound
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert!(below_publication.is_empty());
    checked_assert_eq!(
        project_savings(&version_view, &below_assessment, &below_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing_invocation_targets = accepted_version;
    missing_invocation_targets.evidence.invocation_targets = None;
    missing_invocation_targets
        .evidence
        .storage_rate_per_gib_month = Some(400);
    let (missing_target_assessment, missing_target_bound, missing_target_publication) =
        assess_view(&version_view, &[missing_invocation_targets], 30, 100);
    checked_assert_eq!(
        missing_target_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets)
    );
    checked_assert!(missing_target_bound.is_empty());
    checked_assert!(missing_target_publication.is_empty());
    checked_assert_eq!(
        project_savings(
            &version_view,
            &missing_target_assessment,
            &missing_target_bound,
            None
        )?,
        SAVINGS_CSV_HEADER
    );

    let recovered_version = assess_view(&version_view, &[accepted_version], 30, 100);
    checked_assert_eq!(
        recovered_version
            .0
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    checked_assert_eq!(recovered_version.1.len(), 1);
    checked_assert_eq!(
        recovered_version
            .1
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    checked_assert!(recovered_version.2.is_empty());

    let unverified_target_count = LambdaInput {
        evidence: LambdaEvidence {
            invocation_targets: Some(1),
            ..accepted_version.evidence
        },
        ..accepted_version
    };
    let (unverified_target_assessment, unverified_target_bound, unverified_target_publication) =
        assess_view(&version_view, &[unverified_target_count], 30, 100);
    checked_assert_eq!(
        unverified_target_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(unverified_target_bound.is_empty());
    checked_assert!(unverified_target_publication.is_empty());
    checked_assert_eq!(
        project_savings(
            &version_view,
            &unverified_target_assessment,
            &unverified_target_bound,
            None
        )?,
        SAVINGS_CSV_HEADER
    );
    let active_version = input(version_check, &version_key, true);
    let (conflict_assessment, conflict_bound, conflict_publication) =
        assess_view(&version_view, &[accepted_version, active_version], 30, 100);
    checked_assert_eq!(
        conflict_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(conflict_bound.is_empty());
    checked_assert!(conflict_publication.is_empty());
    checked_assert_eq!(
        project_savings(&version_view, &conflict_assessment, &conflict_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered_assessment, recovered_bound, recovered_publication) =
        assess_view(&version_view, &[accepted_version], 30, 100);
    checked_assert_eq!(
        recovered_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    checked_assert!(recovered_publication.is_empty());
    checked_assert_eq!(
        project_savings(&version_view, &recovered_assessment, &recovered_bound, None)?,
        SAVINGS_CSV_HEADER
    );

    let mut protected = accepted_version;
    protected.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&version_view, &[protected], 30, 100);
    checked_assert_eq!(
        protected_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(protected_bound.is_empty());
    checked_assert!(protected_publication.is_empty());

    let mut missing_scope = accepted_version;
    missing_scope.evidence.deployed_resource_digest = None;
    let (scope_assessment, scope_bound, scope_publication) =
        assess_view(&version_view, &[missing_scope], 30, 100);
    checked_assert_eq!(
        scope_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    checked_assert!(scope_bound.is_empty());
    checked_assert!(scope_publication.is_empty());
    checked_assert_eq!(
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
    checked_assert_eq!(
        digest_rejected
            .assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
    );
    checked_assert!(digest_rejected.bound_recommendations.is_empty());
    checked_assert!(digest_rejected.publication.is_empty());
    checked_assert_eq!(digest_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let function_check = CheckId::UnusedFunctionHygiene;
    let function_key = resource(function_check, "lambda-unused-2")?;
    let accepted_function = input(function_check, &function_key, false);
    let function_finding = finding(&accepted_function, &function_key, AmountBasis::Absent)?;
    let function_view = view_for(&function_finding, &function_key)?;
    let mut short_lookback = accepted_function;
    short_lookback.evidence.lookback_days = Some(29);
    let (short_assessment, short_bound, short_publication) =
        assess_view(&function_view, &[short_lookback], 30, 100);
    checked_assert_eq!(
        short_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(short_bound.is_empty());
    checked_assert!(short_publication.is_empty());

    let mut protected_function = accepted_function;
    protected_function.evidence.protected = true;
    let (protected_assessment, protected_bound, protected_publication) =
        assess_view(&function_view, &[protected_function], 30, 100);
    checked_assert_eq!(
        protected_assessment
            .results()
            .first()
            .ok_or_else(|| std::io::Error::other("expected first item"))?
            .classification,
        Classification::NotEligible
    );
    checked_assert!(protected_bound.is_empty());
    checked_assert!(protected_publication.is_empty());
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
            if check == CheckId::UnreferencedPublishedVersion {
                accepted.evidence.alias_references = Some(0);
                accepted.evidence.invocation_targets = Some(0);
                accepted.evidence.version_size_kib = Some(262_144);
                accepted.evidence.storage_rate_per_gib_month = Some(400);
            }
            accepted.period = u64::from(case) + 1;
            accepted.evidence_reference = EvidenceReference::from_bytes([case; 32]);
            let finding = finding(&accepted, &key, AmountBasis::KnownZero)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let view = view_for(&finding, &key)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let expected = match check {
                CheckId::UnusedFunctionHygiene => Classification::Flagged,
                CheckId::UnreferencedPublishedVersion => {
                    Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
                }
            };

            let duplicates = vec![accepted; duplicate_count];
            let (deduplicated, bound, publication) = assess_view(&view, &duplicates, 30, 100);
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
            assert_projection(bound_recommendation, &accepted, &key)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert!(publication.is_empty());

            let adverse = input(check, &key, true);
            for conflicted in [[accepted, adverse], [adverse, accepted]] {
                let (assessment, conflict_bound, conflict_publication) =
                    assess_view(&view, &conflicted, 30, 100);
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
                assess_view(&view, &[accepted], 30, 100);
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
            assert_projection(recovered_recommendation, &accepted, &key)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert!(recovered_publication.is_empty());
        }
    }
}

#[test]
fn conflicting_counterexamples_win_in_either_order_at_public_boundary() -> Result<(), Box<dyn Error>>
{
    let check = CheckId::UnreferencedPublishedVersion;
    let key = resource(check, "lambda-version-conflict")?;
    let accepted = LambdaInput {
        evidence: LambdaEvidence {
            storage_rate_per_gib_month: Some(400),
            ..input(check, &key, false).evidence
        },
        ..input(check, &key, false)
    };
    let active = LambdaInput {
        evidence: LambdaEvidence {
            storage_rate_per_gib_month: Some(400),
            ..input(check, &key, true).evidence
        },
        ..input(check, &key, true)
    };
    let finding = finding(&accepted, &key, AmountBasis::KnownZero)?;
    let view = view_for(&finding, &key)?;
    let unrelated_key = resource(check, "lambda-version-unrelated")?;
    let unrelated = LambdaInput {
        evidence: LambdaEvidence {
            invocation_targets: None,
            storage_rate_per_gib_month: None,
            ..input(check, &unrelated_key, false).evidence
        },
        ..input(check, &unrelated_key, false)
    };

    for inputs in [[accepted, active, unrelated], [active, accepted, unrelated]] {
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30, 100);
        checked_assert_eq!(assessment.results().len(), 2);
        let conflict = assessment
            .results()
            .iter()
            .find(|result| result.subject == accepted.subject)
            .ok_or_else(|| std::io::Error::other("conflicted subject missing"))?;
        checked_assert_eq!(conflict.classification, Classification::NotEligible);
        let unrelated_result = assessment
            .results()
            .iter()
            .find(|result| result.subject == unrelated.subject)
            .ok_or_else(|| std::io::Error::other("unrelated subject missing"))?;
        checked_assert_eq!(
            unrelated_result.classification,
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
        checked_assert!(assessment.publication().is_empty());
        checked_assert!(bound.is_empty());
        checked_assert!(publication.is_empty());
        checked_assert_eq!(
            project_savings(&view, &assessment, &bound, None)?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut missing = accepted;
    missing.evidence.alias_references = None;
    missing.evidence.invocation_targets = Some(0);
    missing.evidence.storage_rate_per_gib_month = Some(400);
    for inputs in [[accepted, missing], [missing, accepted]] {
        let (assessment, bound, publication) = assess_view(&view, &inputs, 30, 100);
        checked_assert_eq!(assessment.results().len(), 1);
        checked_assert_eq!(
            assessment
                .results()
                .first()
                .ok_or_else(|| std::io::Error::other("expected first item"))?
                .classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        checked_assert!(assessment.publication().is_empty());
        checked_assert!(bound.is_empty());
        checked_assert!(publication.is_empty());
    }

    let (deduplicated, deduplicated_bound, deduplicated_publication) =
        assess_view(&view, &[accepted, accepted], 30, 100);
    checked_assert_eq!(deduplicated.results().len(), 1);
    checked_assert_eq!(deduplicated_bound.len(), 1);
    checked_assert!(deduplicated_publication.is_empty());

    let (recovered, recovered_bound, recovered_publication) =
        assess_view(&view, &[accepted], 30, 100);
    checked_assert!(recovered_publication.is_empty());
    checked_assert_eq!(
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
    let mut accepted = input(check, &key, false);
    accepted.evidence.alias_references = Some(0);
    accepted.evidence.invocation_targets = Some(0);
    accepted.evidence.version_size_kib = Some(262_144);
    accepted.evidence.storage_rate_per_gib_month = Some(400);
    let first = finding(&accepted, &key, AmountBasis::KnownZero)?;
    let second = finding(&accepted, &key, AmountBasis::KnownZero)?;

    let single_view = view_for(&first, &key)?;
    let (assessment, bound, publication) = assess_view(&single_view, &[accepted], 30, 100);
    checked_assert_eq!(bound.len(), 1);
    checked_assert!(publication.is_empty());
    let valid = *bound
        .first()
        .ok_or_else(|| std::io::Error::other("expected first item"))?;
    checked_assert_eq!(
        valid.classification,
        Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence)
    );
    checked_assert!(savings_input(&single_view, &assessment, &valid, None, "USD")?.is_none());
    checked_assert!(
        savings_input(&single_view, &assessment, &valid, Some("0.000100"), "USD").is_err()
    );

    let wrong_classification = BoundLambdaRecommendation {
        finding: valid.finding,
        check,
        classification: Classification::Flagged,
    };
    checked_assert!(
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
    checked_assert!(ambiguous_bound.is_empty());
    checked_assert!(ambiguous_publication.is_empty());
    checked_assert_eq!(ambiguous_view.findings().count(), 2);
    for finding in ambiguous_view.findings() {
        let forged = BoundLambdaRecommendation {
            finding,
            check,
            classification: Classification::Priced {
                monthly_savings: 100,
            },
        };
        checked_assert!(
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
    checked_assert_eq!(
        project_savings(&single_view, &assessment, &[valid], None)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

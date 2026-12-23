use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcontainers06::{
    CheckId, Classification, ContainersAssessment, ContainersEvidence, ContainersInput,
    ContainersPolicy, ContainersRates, ContainersRequest, ContainersSavingsReport,
    NotAssessedReason, ResourceKind, assess_containers, classify, containers_savings_report,
    threshold_classification,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const SUBJECT: &str = "svc-1";
const PERIOD: u64 = 17;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn deployed_input(check: CheckId) -> ContainersInput {
    let (provisioned_memory_mib, observed_memory_mib, desired_count, observed_peak_tasks, age_days) =
        match check {
            CheckId::UnderutilizedEcsMemory => (100, 90, 1, 1, 45),
            CheckId::ExcessDesiredMinimum => (100, 100, 3, 1, 30),
        };
    ContainersInput {
        subject_id: SUBJECT.to_string(),
        account_id: ACCOUNT.to_string(),
        region: REGION.to_string(),
        check,
        evidence: ContainersEvidence {
            assessment_observed_at_ms: OBSERVED_AT_MS as i64,
            resource_kind: ResourceKind::EcsService,
            memory_observed: true,
            provisioned_memory_mib,
            observed_memory_mib,
            tasks_observed: true,
            desired_count,
            observed_peak_tasks,
            period: PERIOD,
            observation_started_at_ms: (OBSERVED_AT_MS - (30 * 86_400_000)) as i64,
            observation_ended_at_ms: OBSERVED_AT_MS as i64,
            evidence_reference: EvidenceReference::from_bytes([29; 32]),
            age_days,
            protected: false,
        },
    }
}

fn assess(inputs: Vec<ContainersInput>) -> ContainersAssessment {
    assess_containers(&ContainersRequest {
        inputs,
        rates: ContainersRates::unresolved(),
        policy: ContainersPolicy::default_policy(),
    })
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse("AWS::ECS::Service")?,
        id: ResourceId::parse(SUBJECT)?,
    })
}

fn finding_for(input: &ContainersInput, unknown_scope: bool) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/{ACCOUNT}/{REGION}/AWS::ECS::Service/{SUBJECT}");
    let context = if unknown_scope {
        EvidenceContext::unknown_scope(Eligibility::Eligible)
    } else {
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?
    };
    let envelope = Envelope::new(
        context,
        CoverageClass::NoCoverage,
        ReasonCode::FieldAbsent,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Absent,
    )?;
    Ok(Finding::new(
        input.check.as_str().as_bytes(),
        b"1",
        input.subject_id.as_bytes(),
        input.check.finding_source(),
        input.evidence.evidence_reference,
        input.evidence.period,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    check: CheckId,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = check.finding_source();
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let source_links = [(key, source)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers",
        status: SectionStatus::Complete,
        findings: &[finding],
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
        observed_at_ms: OBSERVED_AT_MS,
    })?;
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

fn public_batch_report(
    assessment: &ContainersAssessment,
    view: &AssessmentView<'_>,
) -> Result<ContainersSavingsReport, Box<dyn Error>> {
    let safe = safe_report(view)?;
    Ok(containers_savings_report(assessment, view, &safe)?)
}

fn assert_item(
    assessment: &ContainersAssessment,
    input: &ContainersInput,
    classification: Classification,
) {
    assert!(!assessment.overflowed());
    assert_eq!(assessment.items().len(), 1);
    let item = assessment.items().first().expect("one assessed item");
    assert_eq!(item.check, input.check);
    assert_eq!(item.subject_id, input.subject_id);
    assert_eq!(item.account_id, input.account_id);
    assert_eq!(item.region, input.region);
    assert_eq!(item.period, input.evidence.period);
    assert_eq!(item.evidence, input.evidence);
    assert_eq!(item.classification, classification);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), Some(0));
}

fn assert_unpriced_report(report: &ContainersSavingsReport, check: CheckId) {
    assert_eq!(report.unpriced().len(), 1);
    let item = report.unpriced().first().expect("one unpriced item");
    assert_eq!(item.check(), check);
    assert_eq!(item.subject_id(), SUBJECT);
    assert_eq!(item.reason(), NotAssessedReason::MissingRate);
    assert!(report.unknown_scope().is_empty());
    assert_eq!(
        report.csv(),
        format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,unknown\r\n")
    );
}

fn assert_no_report_rows(report: &ContainersSavingsReport) {
    assert!(report.unpriced().is_empty());
    assert!(report.unknown_scope().is_empty());
    assert_eq!(report.csv(), SAVINGS_CSV_HEADER);
}

#[test]
fn deployed_public_intake_is_unpriced_repeatable_and_recovers_per_id() -> Result<(), Box<dyn Error>>
{
    for check in [
        CheckId::UnderutilizedEcsMemory,
        CheckId::ExcessDesiredMinimum,
    ] {
        let input = deployed_input(check);
        let accepted = assess(vec![input.clone()]);
        assert_item(
            &accepted,
            &input,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );

        let key = resource_key()?;
        let finding = finding_for(&input, false)?;
        let view = view_for(&finding, &key, check)?;
        let accepted_report = public_batch_report(&accepted, &view)?;
        assert_unpriced_report(&accepted_report, check);

        let repeated = assess(vec![input.clone(), input.clone()]);
        assert_item(
            &repeated,
            &input,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );
        let repeated_report = public_batch_report(&repeated, &view)?;
        assert_eq!(repeated_report, accepted_report);
        assert_unpriced_report(&repeated_report, check);

        let mut adverse_input = input.clone();
        match check {
            CheckId::UnderutilizedEcsMemory => adverse_input.evidence.memory_observed = false,
            CheckId::ExcessDesiredMinimum => adverse_input.evidence.tasks_observed = false,
        }
        let adverse = assess(vec![adverse_input.clone()]);
        assert_item(
            &adverse,
            &adverse_input,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
        );
        let adverse_report = public_batch_report(&adverse, &view)?;
        assert_no_report_rows(&adverse_report);

        let recovered = assess(vec![input.clone()]);
        assert_item(
            &recovered,
            &input,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );
        let recovered_report = public_batch_report(&recovered, &view)?;
        assert_eq!(recovered_report, accepted_report);
        assert_unpriced_report(&recovered_report, check);

        let unknown_finding = finding_for(&input, true)?;
        let unknown_view = view_for(&unknown_finding, &key, check)?;
        let unknown_report = public_batch_report(&accepted, &unknown_view)?;
        assert!(unknown_report.unpriced().is_empty());
        assert_eq!(unknown_report.unknown_scope().len(), 1);
        assert_eq!(unknown_report.unknown_scope()[0].check(), check);
        assert_eq!(unknown_report.unknown_scope()[0].subject_id(), SUBJECT);
        assert_eq!(unknown_report.csv(), SAVINGS_CSV_HEADER);
    }
    Ok(())
}

#[test]
fn public_cleanup_guards_withhold_protected_and_retained_inputs_then_recover()
-> Result<(), Box<dyn Error>> {
    for check in [
        CheckId::UnderutilizedEcsMemory,
        CheckId::ExcessDesiredMinimum,
    ] {
        let eligible_input = deployed_input(check);
        let accepted = assess(vec![eligible_input.clone()]);
        assert_item(
            &accepted,
            &eligible_input,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );

        let key = resource_key()?;
        let finding = finding_for(&eligible_input, false)?;
        let view = view_for(&finding, &key, check)?;
        let accepted_report = public_batch_report(&accepted, &view)?;
        assert_unpriced_report(&accepted_report, check);

        let mut protected_input = eligible_input.clone();
        protected_input.evidence.protected = true;
        let protected = assess(vec![protected_input.clone()]);
        assert_item(&protected, &protected_input, Classification::NotEligible);
        let protected_report = public_batch_report(&protected, &view)?;
        assert_no_report_rows(&protected_report);
        let protected_unknown_finding = finding_for(&protected_input, true)?;
        let protected_unknown_view = view_for(&protected_unknown_finding, &key, check)?;
        let protected_unknown_report = public_batch_report(&protected, &protected_unknown_view)?;
        assert_no_report_rows(&protected_unknown_report);

        let mut retained_input = eligible_input.clone();
        retained_input.evidence.age_days = ContainersPolicy::default_policy().retention_days - 1;
        let retained = assess(vec![retained_input.clone()]);
        assert_item(&retained, &retained_input, Classification::NotEligible);
        let retained_report = public_batch_report(&retained, &view)?;
        assert_no_report_rows(&retained_report);

        let recovered = assess(vec![eligible_input.clone()]);
        assert_item(
            &recovered,
            &eligible_input,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );
        let recovered_report = public_batch_report(&recovered, &view)?;
        assert_eq!(recovered_report, accepted_report);
        assert_unpriced_report(&recovered_report, check);
    }
    Ok(())
}

#[test]
fn public_threshold_duplicates_and_cleanup_guards() -> Result<(), Box<dyn Error>> {
    let threshold_cases = [
        (9, 10, Classification::BelowThreshold { monthly_cost: 9 }),
        (
            10,
            10,
            Classification::Priced {
                monthly_savings: 10,
            },
        ),
        (
            11,
            10,
            Classification::Priced {
                monthly_savings: 11,
            },
        ),
        (19, 20, Classification::BelowThreshold { monthly_cost: 19 }),
        (
            20,
            20,
            Classification::Priced {
                monthly_savings: 20,
            },
        ),
        (
            21,
            20,
            Classification::Priced {
                monthly_savings: 21,
            },
        ),
        (0, 0, Classification::BelowThreshold { monthly_cost: 0 }),
        (-1, 10, Classification::BelowThreshold { monthly_cost: -1 }),
    ];
    for (cost, threshold, expected) in threshold_cases {
        assert_eq!(threshold_classification(cost, threshold), expected);
    }

    for check in [
        CheckId::UnderutilizedEcsMemory,
        CheckId::ExcessDesiredMinimum,
    ] {
        let input = deployed_input(check);
        let mut conflicting_input = input.clone();
        conflicting_input.evidence.period += 1;
        let conflicting = assess(vec![input.clone(), conflicting_input.clone()]);
        assert_item(
            &conflicting,
            &input,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
        );
        let key = resource_key()?;
        let finding = finding_for(&input, false)?;
        let view = view_for(&finding, &key, check)?;
        assert_no_report_rows(&public_batch_report(&conflicting, &view)?);

        let mut protected = input.evidence;
        protected.protected = true;
        assert_eq!(
            classify(
                check,
                protected,
                ContainersPolicy::default_policy(),
                ContainersRates::unresolved(),
            ),
            Classification::NotEligible
        );

        let mut too_young = input.evidence;
        too_young.age_days = ContainersPolicy::default_policy().retention_days - 1;
        assert_eq!(
            classify(
                check,
                too_young,
                ContainersPolicy::default_policy(),
                ContainersRates::unresolved(),
            ),
            Classification::NotEligible
        );
        let mut at_retention_boundary = input.evidence;
        at_retention_boundary.age_days = ContainersPolicy::default_policy().retention_days;
        assert_eq!(
            classify(
                check,
                at_retention_boundary,
                ContainersPolicy::default_policy(),
                ContainersRates::unresolved(),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );

        let mut cluster = input.clone();
        cluster.evidence.resource_kind = ResourceKind::EcsCluster;
        let counterexample = assess(vec![cluster.clone()]);
        assert_item(&counterexample, &cluster, Classification::NotEligible);
        let cluster_finding = finding_for(&cluster, false)?;
        let cluster_view = view_for(&cluster_finding, &key, check)?;
        assert_no_report_rows(&public_batch_report(&counterexample, &cluster_view)?);
    }
    Ok(())
}

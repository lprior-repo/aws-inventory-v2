macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        if $left != $right {
            return Err(format!(
                "assertion failed: {} == {}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    };
}

macro_rules! check_ne {
    ($left:expr, $right:expr $(,)?) => {
        if $left == $right {
            return Err(format!(
                "assertion failed: {} != {}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    };
}
#[path = "aiwcontainers07/inventory.rs"]
mod inventory;

use std::error::Error;

const LOOKBACK_MS: i128 = 2_592_000_000;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcontainers07::savings_projection::{
    SavingsAssessment, SavingsBatchProjectionError, SavingsProjectionError, carries_savings_claim,
    csv_recommendations, project_unique_assessments,
};
use inventory_assessment::waste::wcontainers07::{
    CheckId, ClassRates, Classification, SubjectEvidence, SubjectKind, ThresholdConfig, classify,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const RULE_ECR: &[u8] = b"aws.containers.ecr.unreferenced_layers";
const RULE_PROVIDER: &[u8] = b"aws.containers.ecs.empty_capacity_provider";
const PERIOD: u64 = 17;

fn ecr_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::ECR::Repository")?,
        id: ResourceId::parse("backend-images")?,
    })
}

fn provider_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::ECS::CapacityProvider")?,
        id: ResourceId::parse("arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE")?,
    })
}

fn finding(
    rule_id: &[u8],
    subject_key: &[u8],
    amount_basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add("123456789012".len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(b"123456789012");
    finding_with_context(
        rule_id,
        subject_key,
        amount_basis,
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
    )
}

fn finding_with_context(
    rule_id: &[u8],
    subject_key: &[u8],
    amount_basis: AmountBasis,
    context: EvidenceContext,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        context,
        if amount_basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        if amount_basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        1_735_689_600_000,
        1000,
        amount_basis,
    )?;
    Ok(Finding::new(
        rule_id,
        b"2",
        subject_key,
        b"aws.containers.scan",
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope,
    )?)
}

fn stale_finding(rule_id: &[u8], subject_key: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Stale,
        ReasonCode::StaleWindow,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        rule_id,
        b"2",
        subject_key,
        b"aws.containers.scan",
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers-waste",
        status,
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
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &policy)?)
}

fn rates() -> ClassRates {
    ClassRates {
        ecr_per_gib_month: Some(3),
    }
}

fn config() -> ThresholdConfig {
    ThresholdConfig {
        ecr_min_monthly_savings: 30,
        lookback_ms: 2_592_000_000,
    }
}

fn ecr_evidence(bytes: i128, meets_lookback: bool) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: Some(true),
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: Some(bytes),
        unreferenced_age_ms: Some(if meets_lookback {
            LOOKBACK_MS
        } else {
            LOOKBACK_MS - 1
        }),
        retention_governed: Some(false),
        protected: Some(false),
    }
}

fn provider_evidence() -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: Some(1),
        running_tasks: Some(0),
        provider_referenced: Some(false),
        unreferenced_bytes: None,
        unreferenced_age_ms: None,
        retention_governed: None,
        protected: None,
    }
}

fn provider_active_counterexample() -> SubjectEvidence {
    SubjectEvidence {
        provider_referenced: Some(true),
        ..provider_evidence()
    }
}

fn recommendation<'a>(
    view: &AssessmentView<'a>,
    check: CheckId,
    classification: &Classification,
    amount: Option<&'a str>,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let finding = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let assessments = [SavingsAssessment {
        check,
        finding,
        classification: *classification,
        amount,
    }];
    project_unique_assessments(&assessments, "USD", BillingPeriod::Monthly)
        .map_err(|error| std::io::Error::other(format!("savings projection: {error:?}")))?
        .into_iter()
        .next()
        .map(|assessment| assessment.recommendation())
        .ok_or_else(|| "batch projection dropped its unique assessment".into())
}

fn assert_projection_rejected<'a>(
    view: &AssessmentView<'a>,
    classification: Classification,
    amount: &'a str,
    currency: &'a str,
    billing_period: BillingPeriod,
    expected: SavingsProjectionError,
) -> Result<(), Box<dyn Error>> {
    let finding = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let assessment = SavingsAssessment {
        check: CheckId::UnreferencedEcrLayerBytes,
        finding,
        classification,
        amount: Some(amount),
    };
    match project_unique_assessments(&[assessment], currency, billing_period) {
        Err(SavingsBatchProjectionError::Projection(actual)) if actual == expected => {}
        Err(error) => return Err(format!("unexpected projection error: {error:?}").into()),
        Ok(recommendations) => {
            let safe = safe_report(view, true)?;
            let csv_inputs = csv_recommendations(&recommendations)
                .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
            let csv = encode_savings_csv(view, &safe, &csv_inputs)?;
            return Err(format!("relabelled priced CSV was published: {csv}").into());
        }
    }
    Ok(())
}

#[test]
fn ecr_without_quote_projects_no_savings_and_rejects_external_priced_claim()
-> Result<(), Box<dyn Error>> {
    run_ecr_without_quote_projects_no_savings_and_rejects_external_priced_claim()
}

fn run_ecr_without_quote_projects_no_savings_and_rejects_external_priced_claim()
-> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate
        )
    );
    let key = ecr_key()?;
    let finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let external_claim = Classification::Priced {
        monthly_savings: 48,
    };
    check!(
        recommendation(
            &view,
            CheckId::UnreferencedEcrLayerBytes,
            &external_claim,
            Some("48")
        )
        .is_err()
    );
    let safe = safe_report(&view, true)?;
    let recommendation = recommendation(
        &view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn stale_priced_classification_is_rejected_for_unknown_scope_csv() -> Result<(), Box<dyn Error>> {
    run_stale_priced_classification_is_rejected_for_unknown_scope_csv()
}

fn run_stale_priced_classification_is_rejected_for_unknown_scope_csv() -> Result<(), Box<dyn Error>>
{
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate
        )
    );

    let key = ecr_key()?;
    let current_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let current_view = view_for(
        &current_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let current = recommendation(
        &current_view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let current_safe = safe_report(&current_view, true)?;
    let current_csv = encode_savings_csv(&current_view, &current_safe, &[current])?;
    check_eq!(
        current_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let stale_finding = stale_finding(RULE_ECR, b"backend-images")?;
    let stale_view = view_for(
        &stale_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let stale_view_finding = stale_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    if stale_view_finding.coverage_class() != CoverageClass::Stale {
        return Err("stale evidence did not remain stale in the consumer view".into());
    }
    if stale_view_finding.next_action() != NextAction::Refresh {
        return Err("stale evidence did not request refresh".into());
    }

    let stale = SavingsAssessment {
        check: CheckId::UnreferencedEcrLayerBytes,
        finding: stale_view_finding,
        classification: Classification::Priced {
            monthly_savings: 48,
        },
        amount: Some("48"),
    };
    match project_unique_assessments(&[stale], "USD", BillingPeriod::Monthly) {
        Err(SavingsBatchProjectionError::Projection(
            SavingsProjectionError::ClassificationDoesNotMatchCheck,
        )) => {}
        Err(error) => return Err(format!("unexpected stale projection error: {error:?}").into()),
        Ok(recommendations) => {
            let stale_safe = safe_report(&stale_view, true)?;
            let csv_inputs = csv_recommendations(&recommendations)
                .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
            let csv = encode_savings_csv(&stale_view, &stale_safe, &csv_inputs)?;
            return Err(format!("stale priced CSV was published: {csv}").into());
        }
    }
    Ok(())
}

#[test]
fn priced_projection_rejects_currency_period_and_amount_relabeling() -> Result<(), Box<dyn Error>> {
    run_priced_projection_rejects_currency_period_and_amount_relabeling()
}

fn run_priced_projection_rejects_currency_period_and_amount_relabeling()
-> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate
        )
    );

    let key = ecr_key()?;
    let valid_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &valid_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let valid = recommendation(
        &view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let valid_safe = safe_report(&view, true)?;
    let valid_csv = encode_savings_csv(&view, &valid_safe, &[valid])?;
    check_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let external_claim = Classification::Priced {
        monthly_savings: 48,
    };
    assert_projection_rejected(
        &view,
        external_claim,
        "48",
        "EUR",
        BillingPeriod::Monthly,
        SavingsProjectionError::ClassificationDoesNotMatchCheck,
    )?;
    assert_projection_rejected(
        &view,
        external_claim,
        "48",
        "USD",
        BillingPeriod::Annual,
        SavingsProjectionError::ClassificationDoesNotMatchCheck,
    )?;
    assert_projection_rejected(
        &view,
        external_claim,
        "48.0",
        "USD",
        BillingPeriod::Monthly,
        SavingsProjectionError::ClassificationDoesNotMatchCheck,
    )?;
    Ok(())
}

#[test]
fn stale_priced_classification_rejects_known_zero_and_mismatched_gross_csv()
-> Result<(), Box<dyn Error>> {
    run_stale_priced_classification_rejects_known_zero_and_mismatched_gross_csv()
}

fn run_stale_priced_classification_rejects_known_zero_and_mismatched_gross_csv()
-> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate
        )
    );

    let key = ecr_key()?;
    let valid_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let valid_view = view_for(
        &valid_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let valid = recommendation(
        &valid_view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let valid_safe = safe_report(&valid_view, true)?;
    let valid_csv = encode_savings_csv(&valid_view, &valid_safe, &[valid])?;
    check_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let assert_rejected = |amount_basis: AmountBasis| -> Result<(), Box<dyn Error>> {
        let stale_finding = finding(RULE_ECR, b"backend-images", amount_basis)?;
        let stale_view = view_for(
            &stale_finding,
            &key,
            b"aws.containers.scan",
            SectionStatus::Partial,
        )?;
        let stale_view_finding = stale_view
            .sections()
            .first()
            .ok_or("view has no section")?
            .findings()
            .first()
            .copied()
            .ok_or("view has no finding")?;
        check_eq!(stale_view_finding.next_action(), NextAction::Assess);

        let stale = SavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            finding: stale_view_finding,
            classification: Classification::Priced {
                monthly_savings: 48,
            },
            amount: Some("48"),
        };
        match project_unique_assessments(&[stale], "USD", BillingPeriod::Monthly) {
            Err(SavingsBatchProjectionError::Projection(
                SavingsProjectionError::ClassificationDoesNotMatchCheck,
            )) => {}
            Err(error) => {
                return Err(format!("unexpected stale projection error: {error:?}").into());
            }
            Ok(recommendations) => {
                let stale_safe = safe_report(&stale_view, true)?;
                let csv_inputs = csv_recommendations(&recommendations)
                    .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
                let csv = encode_savings_csv(&stale_view, &stale_safe, &csv_inputs)?;
                return Err(
                    format!("stale priced CSV was published for {amount_basis:?}: {csv}").into(),
                );
            }
        }
        Ok(())
    };

    assert_rejected(AmountBasis::KnownZero)?;
    assert_rejected(AmountBasis::Gross {
        usd_micros: 47_000_000,
    })?;
    Ok(())
}

#[test]
fn duplicate_subject_assessment_is_published_once_and_conflict_rejected()
-> Result<(), Box<dyn Error>> {
    run_duplicate_subject_assessment_is_published_once_and_conflict_rejected()
}

fn run_duplicate_subject_assessment_is_published_once_and_conflict_rejected()
-> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    let key = ecr_key()?;
    let initial_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &initial_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let view_finding = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let first = SavingsAssessment {
        check: CheckId::UnreferencedEcrLayerBytes,
        finding: view_finding,
        classification,
        amount: None,
    };
    let unique = project_unique_assessments(&[first, first], "USD", BillingPeriod::Monthly)
        .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(unique.len(), 1);
    check_eq!(
        unique
            .first()
            .ok_or("missing unique assessment")?
            .classification(),
        first.classification
    );
    let safe = safe_report(&view, true)?;
    let csv_inputs = csv_recommendations(&unique)
        .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
    let csv = encode_savings_csv(&view, &safe, &csv_inputs)?;
    check_eq!(csv.matches("\r\n").count(), 2);
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let conflicting_finding = finding(
        RULE_ECR,
        b"backend-images",
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let conflicting_view = view_for(
        &conflicting_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let conflicting_view_finding = conflicting_view
        .sections()
        .first()
        .ok_or("conflicting view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("conflicting view has no finding")?;
    let conflicting = SavingsAssessment {
        finding: conflicting_view_finding,
        ..first
    };
    if !matches!(
        project_unique_assessments(&[first, conflicting], "USD", BillingPeriod::Monthly,),
        Err(SavingsBatchProjectionError::ConflictingEvidence)
    ) {
        return Err("conflicting duplicate findings were not rejected".into());
    }
    Ok(())
}

#[test]
fn unknown_scope_duplicates_are_idempotent_and_withhold_savings() -> Result<(), Box<dyn Error>> {
    run_unknown_scope_duplicates_are_idempotent_and_withhold_savings()
}

fn run_unknown_scope_duplicates_are_idempotent_and_withhold_savings() -> Result<(), Box<dyn Error>>
{
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        SubjectEvidence {
            scope_observed: None,
            ..ecr_evidence(16 * 1_073_741_824, true)
        },
        rates(),
        config(),
    );
    let key = ecr_key()?;
    let finding = finding_with_context(
        RULE_ECR,
        b"backend-images",
        AmountBasis::Absent,
        EvidenceContext::unknown_scope(Eligibility::Eligible),
    )?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let view_finding = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    check!(matches!(
        view_finding.finding().selected_context().scope(),
        inventory_assessment::evidence::fact::ResourceScope::Unknown
    ));
    let first = SavingsAssessment {
        check: CheckId::UnreferencedEcrLayerBytes,
        finding: view_finding,
        classification,
        amount: None,
    };
    let unique = project_unique_assessments(&[first, first], "USD", BillingPeriod::Monthly)
        .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(unique.len(), 1);
    check!(
        unique
            .first()
            .ok_or("missing recommendation")?
            .recommendation()
            .amount()
            .is_none()
    );
    check_eq!(
        unique
            .first()
            .ok_or("missing unique assessment")?
            .classification(),
        classification
    );
    let safe = safe_report(&view, true)?;
    let csv_inputs = csv_recommendations(&unique)
        .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
    let csv = encode_savings_csv(&view, &safe, &csv_inputs)?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!csv.contains(",0,"));

    let conflicting_first = SavingsAssessment {
        classification: Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate,
        ),
        amount: None,
        ..first
    };
    let conflicting_second = SavingsAssessment {
        classification: Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingScope,
        ),
        amount: None,
        ..first
    };
    check!(matches!(
        project_unique_assessments(
            &[conflicting_first, conflicting_second],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsBatchProjectionError::ConflictingEvidence)
    ));
    Ok(())
}

#[test]
fn active_provider_counterexample_is_rejected_before_projection() -> Result<(), Box<dyn Error>> {
    run_active_provider_counterexample_is_rejected_before_projection()
}

fn run_active_provider_counterexample_is_rejected_before_projection() -> Result<(), Box<dyn Error>>
{
    let accepted = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider_evidence(),
        rates(),
        config(),
    );
    check!(matches!(accepted, Classification::Unpriced(_)));

    let classification = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider_active_counterexample(),
        rates(),
        config(),
    );
    check_eq!(classification, Classification::NotEligible);
    check!(!carries_savings_claim(&classification));

    let key = provider_key()?;
    let finding = inventory::provider_finding(
        b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE",
    )?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    check!(
        recommendation(
            &view,
            CheckId::EmptyEcsCapacityProvider,
            &classification,
            None
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn unpriced_capacity_provider_requires_inventory_evidence() -> Result<(), Box<dyn Error>> {
    run_unpriced_capacity_provider_requires_inventory_evidence()
}

fn run_unpriced_capacity_provider_requires_inventory_evidence() -> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider_evidence(),
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::Unpriced(
            inventory_assessment::waste::wcontainers07::UnpricedReason::NoDirectCharge
        )
    );
    check!(!carries_savings_claim(&classification));

    let key = provider_key()?;
    let finding = inventory::provider_finding(
        b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE",
    )?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    check!(
        recommendation(
            &view,
            CheckId::EmptyEcsCapacityProvider,
            &classification,
            None,
        )
        .is_err()
    );
    let finding_view = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    check!(matches!(
        inventory_assessment::waste::wcontainers07::savings_projection::project_savings_recommendation(
            CheckId::EmptyEcsCapacityProvider,
            finding_view,
            &classification,
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(inventory_assessment::waste::wcontainers07::savings_projection::SavingsProjectionError::InventoryEvidenceRequired)
    ));
    Ok(())
}

#[test]
fn not_assessed_then_recovered_classification_projects_correctly() -> Result<(), Box<dyn Error>> {
    run_not_assessed_then_recovered_classification_projects_correctly()
}

fn run_not_assessed_then_recovered_classification_projects_correctly() -> Result<(), Box<dyn Error>>
{
    let adverse = classify(
        CheckId::UnreferencedEcrLayerBytes,
        SubjectEvidence {
            unreferenced_age_ms: None,
            ..ecr_evidence(20 * 1_073_741_824, true)
        },
        rates(),
        config(),
    );
    check_eq!(
        adverse,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingLookback
        )
    );
    check!(!carries_savings_claim(&adverse));

    let recovered = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(20 * 1_073_741_824, true),
        rates(),
        config(),
    );
    check_eq!(
        recovered,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingStorageRate
        )
    );
    check_ne!(recovered, adverse);

    let key = ecr_key()?;
    let adverse_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let adverse_view = view_for(
        &adverse_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let adverse_recommendation = recommendation(
        &adverse_view,
        CheckId::UnreferencedEcrLayerBytes,
        &adverse,
        None,
    )?;
    let adverse_safe = safe_report(&adverse_view, true)?;
    let adverse_csv = encode_savings_csv(&adverse_view, &adverse_safe, &[adverse_recommendation])?;
    check_eq!(
        adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!adverse_csv.contains(",0,"));

    let recovered_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let recovered_view = view_for(
        &recovered_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let recovered_recommendation = recommendation(
        &recovered_view,
        CheckId::UnreferencedEcrLayerBytes,
        &recovered,
        None,
    )?;
    let recovered_safe = safe_report(&recovered_view, true)?;
    let recovered_csv = encode_savings_csv(
        &recovered_view,
        &recovered_safe,
        &[recovered_recommendation],
    )?;
    check_eq!(
        recovered_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn missing_dependency_scope_projects_as_unknown_without_savings() -> Result<(), Box<dyn Error>> {
    run_missing_dependency_scope_projects_as_unknown_without_savings()
}

fn run_missing_dependency_scope_projects_as_unknown_without_savings() -> Result<(), Box<dyn Error>>
{
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        SubjectEvidence {
            scope_observed: None,
            ..ecr_evidence(16 * 1_073_741_824, true)
        },
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(
            inventory_assessment::waste::wcontainers07::NotAssessedReason::MissingScope
        )
    );
    check!(!carries_savings_claim(&classification));

    let key = ecr_key()?;
    let finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let recommendation = recommendation(
        &view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn unpriced_classification_without_cost_consent_stays_amountless() -> Result<(), Box<dyn Error>> {
    run_unpriced_classification_without_cost_consent_stays_amountless()
}

fn run_unpriced_classification_without_cost_consent_stays_amountless() -> Result<(), Box<dyn Error>>
{
    let key = ecr_key()?;
    let finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_evidence(16 * 1_073_741_824, true),
        rates(),
        config(),
    );
    let recommendation = recommendation(
        &view,
        CheckId::UnreferencedEcrLayerBytes,
        &classification,
        None,
    )?;
    let safe = safe_report(&view, false)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

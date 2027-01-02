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

fn assert_condition(condition: bool) {
    std::assert!(condition);
}

macro_rules! check_eq {
    ($actual:expr, $expected:expr $(,)?) => {
        std::assert_eq!($actual, $expected);
    };
}

macro_rules! check_assert {
    ($condition:expr $(,)?) => {
        assert_condition($condition);
    };
}

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wec206::{
    Wec206Check, Wec206Classification, Wec206Evidence, Wec206NotAssessedReason, Wec206Rates,
    Wec206ScopedEvidence, classify, classify_intake, priced_amount_decimal,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const LT_SOURCE: &[u8] = b"cur://wec206-lt";
const IS_SOURCE: &[u8] = b"cur://wec206-is";

fn resource_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn launch_template_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::LaunchTemplate")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding_for(
    rule_id: &[u8],
    source: &'static [u8],
    subject: &str,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(16)?;
    scope.extend_from_slice(b"aws/123456789012");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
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
            rule_id,
            rule_version: b"2",
            subject_key: subject.as_bytes(),
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([19; 32]),
            period: 17,
            envelope,
        },
    )?)
}

fn lt_finding(basis: AmountBasis) -> Result<Finding, Box<dyn Error>> {
    finding_for(
        b"ec2.stale_launch_template_resources",
        LT_SOURCE,
        "lt-0wec206",
        basis,
    )
}

fn is_finding(basis: AmountBasis) -> Result<Finding, Box<dyn Error>> {
    finding_for(
        b"ec2.underused_instance_storage",
        IS_SOURCE,
        "i-0wec206is",
        basis,
    )
}

fn scoped_inputs<'a>(
    finding: &'a Finding,
    check: Wec206Check,
    evidence: Wec206Evidence,
) -> (
    inventory_assessment::waste::wec206::Wec206ScopedEvidence<'a>,
    inventory_assessment::waste::wec206::Wec206ScopedPriceContext<'a>,
) {
    let subject_key = finding.subject_key();
    (
        inventory_assessment::waste::wec206::Wec206ScopedEvidence {
            check,
            subject_key,
            binding: evidence_binding(check, subject_key, &evidence),
            evidence,
        },
        inventory_assessment::waste::wec206::Wec206ScopedPriceContext {
            check,
            subject_key,
            currency: "USD",
        },
    )
}

fn evidence_binding(
    check: Wec206Check,
    subject_key: &[u8],
    evidence: &Wec206Evidence,
) -> inventory_assessment::waste::wec206::Wec206EvidenceBinding {
    use inventory_assessment::waste::wec206::{Wec206EvidenceBinding, Wec206TimedSample};
    const OBSERVED_AT: i64 = 1_735_689_600_000;
    let deployed_version_id = match check {
        Wec206Check::StaleLaunchTemplate => "17".to_owned(),
        Wec206Check::UnderusedInstanceStorage => "i-0wec206is".to_owned(),
    };
    let (version_in_use_id, version_created_at_ms, metric_name, samples) = match evidence {
        Wec206Evidence::LaunchTemplate {
            version_in_use_age_days,
            ..
        } => {
            let created_at = match version_in_use_age_days {
                Some(age) => i64::try_from(*age)
                    .ok()
                    .and_then(|item_age| item_age.checked_mul(86_400_000))
                    .and_then(|age_ms| OBSERVED_AT.checked_sub(age_ms)),
                None => Some(OBSERVED_AT),
            };
            (Some("17".to_owned()), created_at, None, Vec::new())
        }
        Wec206Evidence::InstanceStorage { proven_windows, .. } => {
            let metric = "custom/instance-store-utilization";
            let count = proven_windows
                .and_then(|value| usize::try_from(value).ok())
                .filter(|count| *count <= 30)
                .unwrap_or(0);
            let mut samples = Vec::new();
            for index in 0..count {
                let window = count
                    .checked_sub(index + 1)
                    .and_then(|days| i64::try_from(days).ok())
                    .and_then(|days| days.checked_mul(86_400_000))
                    .and_then(|offset| OBSERVED_AT.checked_sub(offset))
                    .and_then(|end| end.checked_sub(86_400_000).map(|start| (start, end)));
                if let Some((window_start_ms, window_end_ms)) = window {
                    samples.push(Wec206TimedSample {
                        account_id: "123456789012".to_owned(),
                        region: "us-east-1".to_owned(),
                        resource_id: String::from_utf8_lossy(subject_key).into_owned(),
                        deployed_version_id: deployed_version_id.clone(),
                        metric_namespace: "Custom/EC2".to_owned(),
                        metric_name: metric.to_owned(),
                        metric_dimensions: vec![(
                            "InstanceId".to_owned(),
                            String::from_utf8_lossy(subject_key).into_owned(),
                        )],
                        utilization_milli: match evidence {
                            Wec206Evidence::InstanceStorage {
                                peak_utilization_milli,
                                ..
                            } => *peak_utilization_milli,
                            Wec206Evidence::LaunchTemplate { .. } => 0,
                        },
                        window_start_ms,
                        window_end_ms,
                        cadence_ms: 60_000,
                        query_complete: true,
                        observed_at_ms: window_end_ms,
                    });
                }
            }
            (None, None, Some(metric.to_owned()), samples)
        }
    };
    Wec206EvidenceBinding {
        account_id: "123456789012".to_owned(),
        region: "us-east-1".to_owned(),
        source_operation: match check {
            Wec206Check::StaleLaunchTemplate => "DescribeLaunchTemplateVersions",
            Wec206Check::UnderusedInstanceStorage => "GetMetricData",
        }
        .to_owned(),
        scope_complete: true,
        deployed_version_id,
        is_default_version: (check == Wec206Check::StaleLaunchTemplate).then_some(false),
        referenced_asg_ids: Vec::new(),
        referenced_instance_ids: Vec::new(),
        reference_scope_complete: check == Wec206Check::StaleLaunchTemplate,
        reference_evidence_id: (check == Wec206Check::StaleLaunchTemplate)
            .then(|| "reference-graph-17".to_owned()),
        scratch_or_performance_required: (check == Wec206Check::UnderusedInstanceStorage)
            .then_some(false),
        scratch_performance_evidence_id: (check == Wec206Check::UnderusedInstanceStorage)
            .then(|| "scratch-requirement-17".to_owned()),
        deployment_evidence_id: "deployment-observation-17".to_owned(),
        measurement_evidence_id: "measurement-window-17".to_owned(),
        version_in_use_id,
        version_created_at_ms,
        observed_at_ms: Some(OBSERVED_AT),
        metric_name,
        samples,
    }
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'static [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wec206-savings",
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
        },
        &finding_resources,
    )?;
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
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &inner_policy)?)
}

fn unknown_recommendation<'a>(
    view: &AssessmentView<'a>,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    Ok(SavingsRecommendationInput::new(
        finding,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?)
}

fn public_intake_amount(
    finding: &Finding,
    view: &AssessmentView<'_>,
    check: Wec206Check,
    evidence: Wec206Evidence,
    _injected_monthly_micros: Option<i128>,
) -> Result<Option<String>, Box<dyn Error>> {
    use inventory_assessment::waste::wec206::recommendation_for_finding;

    let view_finding = view.findings().next().ok_or("view has no finding")?;
    let (observation, price_context) = scoped_inputs(finding, check, evidence);
    let mut amount_buffer = None;
    let recommendation = recommendation_for_finding(
        finding,
        view_finding,
        observation,
        price_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    )?;
    Ok(recommendation.and_then(|rec| rec.amount().map(|amount| amount.as_str().to_owned())))
}

fn public_intake_csv(
    finding: &Finding,
    view: &AssessmentView<'_>,
    check: Wec206Check,
    evidence: Wec206Evidence,
    _injected_monthly_micros: Option<i128>,
) -> Result<String, Box<dyn Error>> {
    use inventory_assessment::waste::wec206::recommendation_for_finding;

    let view_finding = view.findings().next().ok_or("view has no finding")?;
    let (observation, price_context) = scoped_inputs(finding, check, evidence);
    let mut amount_buffer = None;
    let recommendation = recommendation_for_finding(
        finding,
        view_finding,
        observation,
        price_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    )?;
    let safe = safe_report(view, true)?;
    match recommendation {
        Some(present_recommendation) => {
            Ok(encode_savings_csv(view, &safe, &[present_recommendation])?)
        }
        None => {
            let unknown = unknown_recommendation(view)?;
            Ok(encode_savings_csv(view, &safe, &[unknown])?)
        }
    }
}

#[test]
fn wec206_arithmetic_rates_are_not_public_savings_quotes() -> Result<(), Box<dyn Error>> {
    let rates = Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    };
    let lt_evidence = Wec206Evidence::LaunchTemplate {
        total_versions: 2,
        version_in_use_age_days: Some(200),
        protected: false,
    };
    let lt_class = classify(Wec206Check::StaleLaunchTemplate, lt_evidence.clone(), rates);
    let _storage_class = classify(
        Wec206Check::UnderusedInstanceStorage,
        lt_evidence.clone(),
        rates,
    );
    check_eq!(
        classify_intake(Wec206Check::StaleLaunchTemplate, lt_evidence.clone()),
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        },
    );
    check_eq!(
        lt_class,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        }
    );
    check_eq!(priced_amount_decimal(lt_class), None);

    let is_evidence = Wec206Evidence::InstanceStorage {
        peak_utilization_milli: 50,
        proven_windows: Some(30),
        protected: false,
    };
    let is_class = classify(
        Wec206Check::UnderusedInstanceStorage,
        is_evidence.clone(),
        rates,
    );
    check_eq!(
        classify_intake(Wec206Check::UnderusedInstanceStorage, is_evidence.clone()),
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        },
    );
    check_eq!(
        is_class,
        Wec206Classification::Priced {
            monthly_micros: 1200
        }
    );
    check_eq!(priced_amount_decimal(is_class).as_deref(), Some("0.001200"));
    check_eq!(
        priced_amount_decimal(Wec206Classification::Priced { monthly_micros: 0 }),
        None
    );
    check_eq!(
        priced_amount_decimal(Wec206Classification::Priced { monthly_micros: -1 }),
        None
    );

    let lt_key = launch_template_key("lt-0wec206")?;
    let lt_f = lt_finding(AmountBasis::KnownZero)?;
    let lt_view = view_for(&lt_f, &lt_key, LT_SOURCE, SectionStatus::Complete)?;
    let lt_csv = public_intake_csv(
        &lt_f,
        &lt_view,
        Wec206Check::StaleLaunchTemplate,
        lt_evidence,
        Some(500),
    )?;
    check_eq!(
        lt_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );

    let is_key = resource_key("i-0wec206is")?;
    let is_f = is_finding(AmountBasis::KnownZero)?;
    let is_view = view_for(&is_f, &is_key, IS_SOURCE, SectionStatus::Complete)?;
    let is_csv = public_intake_csv(
        &is_f,
        &is_view,
        Wec206Check::UnderusedInstanceStorage,
        is_evidence,
        Some(1200),
    )?;
    check_eq!(
        is_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

#[test]
fn wec206_policy_metadata_names_distinct_aws_resources_and_evidence() {
    use inventory_assessment::waste::wec206::{WEC206_POLICIES, Wec206Check};

    check_eq!(WEC206_POLICIES.len(), 2);
    check_eq!(
        Wec206Check::StaleLaunchTemplate.policy().resource_kind,
        "AWS::EC2::LaunchTemplate"
    );
    check_eq!(
        Wec206Check::UnderusedInstanceStorage.policy().resource_kind,
        "AWS::EC2::Instance"
    );
    check_assert!(
        Wec206Check::StaleLaunchTemplate
            .policy()
            .aws_source
            .contains("DescribeLaunchTemplateVersions")
    );
    check_assert!(
        Wec206Check::UnderusedInstanceStorage
            .policy()
            .aws_source
            .contains("guest telemetry")
    );
}

#[test]
fn wec206_batch_joins_current_findings_and_rejects_duplicate_or_foreign_evidence()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::{Wec206BatchError, build_report};

    let key = launch_template_key("lt-0wec206")?;
    let finding = lt_finding(AmountBasis::KnownZero)?;
    let instance_key = resource_key("i-0wec206is")?;
    let instance_finding = is_finding(AmountBasis::KnownZero)?;
    let findings = [&finding, &instance_finding];
    let coverage = [
        ResourceCoverageEvidence::new(&key, Eligibility::Eligible, true, LT_SOURCE),
        ResourceCoverageEvidence::new(&instance_key, Eligibility::Eligible, true, IS_SOURCE),
    ];
    let links = [(&key, LT_SOURCE), (&instance_key, IS_SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wec206-savings",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let report = safe_report(&view, true)?;
    let (observation, _) = scoped_inputs(
        &finding,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: false,
        },
    );
    let (instance_observation, _) = scoped_inputs(
        &instance_finding,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    let wrong_instance_evidence = inventory_assessment::waste::wec206::Wec206ScopedEvidence {
        evidence: Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: false,
        },
        ..instance_observation.clone()
    };
    check_eq!(
        build_report(
            &view,
            &report,
            std::slice::from_ref(&wrong_instance_evidence),
            "USD",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::InvalidIntake(
            inventory_assessment::waste::wec206::Wec206IntakeError::IneligibleEvidence
        )),
    );
    let wrong_evidence = inventory_assessment::waste::wec206::Wec206ScopedEvidence {
        evidence: Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        ..observation.clone()
    };
    check_eq!(
        build_report(
            &view,
            &report,
            std::slice::from_ref(&wrong_evidence),
            "USD",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::InvalidIntake(
            inventory_assessment::waste::wec206::Wec206IntakeError::IneligibleEvidence
        )),
    );
    let swapped_instance_observation = inventory_assessment::waste::wec206::Wec206ScopedEvidence {
        evidence: Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: false,
        },
        ..instance_observation.clone()
    };
    check_eq!(
        build_report(
            &view,
            &report,
            std::slice::from_ref(&swapped_instance_observation),
            "USD",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::InvalidIntake(
            inventory_assessment::waste::wec206::Wec206IntakeError::IneligibleEvidence
        )),
    );
    let observations = [observation.clone(), instance_observation.clone()];
    let outcome = build_report(&view, &report, &observations, "USD", BillingPeriod::Monthly)?;
    check_eq!(outcome.findings.len(), 2);
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::StaleLaunchTemplate
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.stale_launch_template_resources"
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        observations
            .first()
            .ok_or("missing WEC206 observation")?
            .evidence
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_type,
        "AWS::EC2::LaunchTemplate"
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "lt-0wec206"
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        },
    );
    check_eq!(
        outcome
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .check,
        Wec206Check::UnderusedInstanceStorage
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .rule_id,
        "ec2.underused_instance_storage"
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .evidence,
        observations
            .get(1)
            .ok_or("missing second WEC206 observation")?
            .evidence
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .resource_type,
        "AWS::EC2::Instance"
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .resource_id,
        "i-0wec206is"
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        },
    );
    check_eq!(
        outcome
            .findings
            .get(1)
            .ok_or("missing second WEC206 finding")?
            .monthly_savings,
        None
    );
    let mut csv_rows = outcome.csv.lines();
    check_eq!(
        csv_rows.next(),
        Some(
            "rule_id,resource_type,resource_id,evidence_kind,total_versions,version_in_use_age_days,peak_utilization_milli,proven_windows,protected,classification,reason,monthly_savings,currency,period"
        ),
    );
    check_eq!(
        csv_rows.next(),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,3,181,,,false,unpriced,missing_rate,,USD,monthly"
        ),
    );
    check_eq!(
        csv_rows.next(),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,50,30,false,unpriced,missing_rate,,USD,monthly"
        ),
    );
    check_eq!(csv_rows.next(), None);

    let (mut missing_age, _) = scoped_inputs(
        &finding,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: None,
            protected: false,
        },
    );
    missing_age.binding.version_created_at_ms = missing_age.binding.observed_at_ms;
    let missing_age_report = build_report(
        &view,
        &report,
        std::slice::from_ref(&missing_age),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        missing_age_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal),
    );
    check_eq!(
        missing_age_report.csv.lines().nth(1),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,3,missing,,,false,not_assessed,missing_signal,,USD,monthly"
        ),
    );

    let missing_interval = scoped_inputs(
        &instance_finding,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: None,
            protected: false,
        },
    )
    .0;
    let missing_interval_report = build_report(
        &view,
        &report,
        std::slice::from_ref(&missing_interval),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        missing_interval_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal),
    );
    check_eq!(
        missing_interval_report.csv.lines().nth(1),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,50,missing,false,not_assessed,missing_signal,,USD,monthly"
        ),
    );

    check_eq!(
        build_report(
            &view,
            &report,
            std::slice::from_ref(&observation),
            "usd",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::InvalidCurrency),
    );

    let recovered = build_report(
        &view,
        &report,
        std::slice::from_ref(&observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(recovered.findings.len(), 1);
    check_eq!(
        recovered
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.stale_launch_template_resources"
    );
    check_assert!(
        recovered
            .csv
            .starts_with("rule_id,resource_type,resource_id,evidence_kind,")
    );
    check_eq!(
        recovered
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        }
    );
    let duplicates = [observation.clone(), observation.clone()];
    check_eq!(
        build_report(&view, &report, &duplicates, "USD", BillingPeriod::Monthly,).err(),
        Some(Wec206BatchError::DuplicateObservation),
    );
    let duplicate_storage = [instance_observation.clone(), instance_observation.clone()];
    check_eq!(
        build_report(
            &view,
            &report,
            &duplicate_storage,
            "USD",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::DuplicateObservation),
    );
    let protected_storage = scoped_inputs(
        &instance_finding,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: true,
        },
    )
    .0;
    let protected_report = build_report(
        &view,
        &report,
        std::slice::from_ref(&protected_storage),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(protected_report.findings.len(), 1);
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::UnderusedInstanceStorage
    );
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.underused_instance_storage"
    );
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "i-0wec206is"
    );
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        protected_storage.evidence
    );
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
    );
    check_eq!(
        protected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        protected_report.csv.lines().nth(1),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,50,30,true,not_assessed,protected,,USD,monthly"
        ),
    );
    let protected_template = scoped_inputs(
        &finding,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: true,
        },
    )
    .0;
    let protected_template_report = build_report(
        &view,
        &report,
        std::slice::from_ref(&protected_template),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let recovered_template = recovered
        .findings
        .first()
        .ok_or("missing recovered launch-template finding")?;
    let protected_template_finding = protected_template_report
        .findings
        .first()
        .ok_or("missing protected launch-template finding")?;
    check_eq!(
        recovered_template.classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        }
    );
    check_eq!(
        protected_template_finding.check,
        Wec206Check::StaleLaunchTemplate
    );
    check_eq!(
        protected_template_finding.resource_id,
        recovered_template.resource_id
    );
    check_eq!(
        protected_template_finding.evidence,
        protected_template.evidence
    );
    check_eq!(
        protected_template_finding.classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
    );
    check_eq!(protected_template_finding.monthly_savings, None);
    check_eq!(
        protected_template_report.csv.lines().nth(1),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,3,181,,,true,not_assessed,protected,,USD,monthly"
        ),
    );
    let foreign = inventory_assessment::waste::wec206::Wec206ScopedEvidence {
        subject_key: b"lt-other",
        ..observation
    };
    check_eq!(
        build_report(
            &view,
            &report,
            std::slice::from_ref(&foreign),
            "USD",
            BillingPeriod::Monthly,
        )
        .err(),
        Some(Wec206BatchError::MissingFinding),
    );
    Ok(())
}

#[test]
fn wec206_no_quote_required_because_hygiene_never_claims_avoided_spend()
-> Result<(), Box<dyn Error>> {
    let lt_key = launch_template_key("lt-0wec206")?;
    let lt_f = lt_finding(AmountBasis::KnownZero)?;
    let lt_view = view_for(&lt_f, &lt_key, LT_SOURCE, SectionStatus::Complete)?;
    let lt_evidence = Wec206Evidence::LaunchTemplate {
        total_versions: 4,
        version_in_use_age_days: Some(181),
        protected: false,
    };
    for manual_rate in [None, Some(1), Some(i128::MAX)] {
        let csv = public_intake_csv(
            &lt_f,
            &lt_view,
            Wec206Check::StaleLaunchTemplate,
            lt_evidence.clone(),
            manual_rate,
        )?;
        check_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        check_assert!(!csv.contains("0.000001"));
    }

    let is_key = resource_key("i-0wec206is")?;
    let is_f = is_finding(AmountBasis::KnownZero)?;
    let is_view = view_for(&is_f, &is_key, IS_SOURCE, SectionStatus::Complete)?;
    for manual_rate in [None, Some(1), Some(i128::MAX)] {
        let csv = public_intake_csv(
            &is_f,
            &is_view,
            Wec206Check::UnderusedInstanceStorage,
            Wec206Evidence::InstanceStorage {
                peak_utilization_milli: 50,
                proven_windows: Some(30),
                protected: false,
            },
            manual_rate,
        )?;
        check_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

#[test]
fn wec206_missing_evidence_and_rates_remain_unknown_through_public_intake()
-> Result<(), Box<dyn Error>> {
    let rates = Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    };
    let missing_age = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: None,
            protected: false,
        },
        rates,
    );
    check_eq!(
        missing_age,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    check_eq!(priced_amount_decimal(missing_age), None);

    let unpriced = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: None,
        },
    );
    check_eq!(
        unpriced,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        }
    );
    check_eq!(
        classify_intake(
            Wec206Check::UnderusedInstanceStorage,
            Wec206Evidence::InstanceStorage {
                peak_utilization_milli: 50,
                proven_windows: Some(30),
                protected: false,
            },
        ),
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        },
    );

    check_eq!(priced_amount_decimal(unpriced), None);

    let is_key = resource_key("i-0wec206is")?;
    let is_f = is_finding(AmountBasis::KnownZero)?;
    let is_view = view_for(&is_f, &is_key, IS_SOURCE, SectionStatus::Complete)?;
    let csv = public_intake_csv(
        &is_f,
        &is_view,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        Some(1200),
    )?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    check_assert!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn wec206_wrong_evidence_for_a_check_is_not_eligible_and_not_projected()
-> Result<(), Box<dyn Error>> {
    let rates = Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    };
    let wrong_kind = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: false,
        },
        rates,
    );
    check_eq!(wrong_kind, Wec206Classification::NotEligible);
    check_eq!(priced_amount_decimal(wrong_kind), None);

    let wrong_kind_other = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        rates,
    );
    check_eq!(wrong_kind_other, Wec206Classification::NotEligible);
    check_eq!(priced_amount_decimal(wrong_kind_other), None);
    Ok(())
}

#[test]
fn wec206_threshold_boundaries_hold_on_both_sides() -> Result<(), Box<dyn Error>> {
    let rates = Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    };
    let at_boundary = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(90),
            protected: false,
        },
        rates,
    );
    check_eq!(
        at_boundary,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    let past_boundary = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(91),
            protected: false,
        },
        rates,
    );
    check_eq!(
        past_boundary,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        }
    );

    let single_version = classify_intake(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 1,
            version_in_use_age_days: Some(91),
            protected: false,
        },
    );
    check_eq!(
        single_version,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );

    let peak_over_boundary = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 201,
            proven_windows: Some(30),
            protected: false,
        },
        rates,
    );
    check_eq!(
        peak_over_boundary,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    let peak_at_boundary = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 200,
            proven_windows: Some(30),
            protected: false,
        },
        rates,
    );
    check_eq!(
        peak_at_boundary,
        Wec206Classification::Priced {
            monthly_micros: 1200
        }
    );
    let peak_below = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 199,
            proven_windows: Some(30),
            protected: false,
        },
        rates,
    );
    check_eq!(
        peak_below,
        Wec206Classification::Priced {
            monthly_micros: 1200
        }
    );

    let windows_at_min = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        rates,
    );
    check_eq!(
        windows_at_min,
        Wec206Classification::Priced {
            monthly_micros: 1200
        }
    );
    let windows_short = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(29),
            protected: false,
        },
        rates,
    );
    check_eq!(
        windows_short,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    Ok(())
}

#[test]
fn wec206_negative_quantities_never_price() -> Result<(), Box<dyn Error>> {
    let rates = Wec206Rates {
        stale_version_monthly_micros: Some(500),
        underused_storage_monthly_micros: Some(1200),
    };
    let negative_versions = classify(
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: -2,
            version_in_use_age_days: Some(200),
            protected: false,
        },
        rates,
    );
    check_eq!(
        negative_versions,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
    );
    let negative_windows = classify(
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(-1),
            protected: false,
        },
        rates,
    );
    check_eq!(
        negative_windows,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn wec206_valid_then_rejected_then_recovered_projection_tracks_unknown_csv()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::build_report;

    let key = launch_template_key("lt-0wec206")?;
    let evidence = |age| Wec206Evidence::LaunchTemplate {
        total_versions: 2,
        version_in_use_age_days: age,
        protected: false,
    };

    let valid_f = lt_finding(AmountBasis::KnownZero)?;
    let valid_view = view_for(&valid_f, &key, LT_SOURCE, SectionStatus::Complete)?;
    let valid_csv = public_intake_csv(
        &valid_f,
        &valid_view,
        Wec206Check::StaleLaunchTemplate,
        evidence(Some(181)),
        Some(500),
    )?;
    check_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let repeated_csv = public_intake_csv(
        &valid_f,
        &valid_view,
        Wec206Check::StaleLaunchTemplate,
        evidence(Some(181)),
        Some(500),
    )?;
    check_eq!(repeated_csv, valid_csv);
    let valid_observation = scoped_inputs(
        &valid_f,
        Wec206Check::StaleLaunchTemplate,
        evidence(Some(181)),
    )
    .0;
    let valid_safe = safe_report(&valid_view, true)?;
    let valid_report = build_report(
        &valid_view,
        &valid_safe,
        std::slice::from_ref(&valid_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(valid_report.findings.len(), 1);
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::StaleLaunchTemplate
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.stale_launch_template_resources"
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "lt-0wec206"
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        valid_observation.evidence
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        valid_report.csv.lines().nth(1),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,2,181,,,false,unpriced,missing_rate,,USD,monthly"
        ),
    );

    let rejected_f = lt_finding(AmountBasis::KnownZero)?;
    let rejected_view = view_for(&rejected_f, &key, LT_SOURCE, SectionStatus::Partial)?;
    let rejected_csv = public_intake_csv(
        &rejected_f,
        &rejected_view,
        Wec206Check::StaleLaunchTemplate,
        evidence(None),
        Some(500),
    )?;
    check_eq!(
        rejected_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    check_assert!(!rejected_csv.contains("0.000500"));
    let rejected_observation = scoped_inputs(
        &rejected_f,
        Wec206Check::StaleLaunchTemplate,
        evidence(None),
    )
    .0;
    let rejected_safe = safe_report(&rejected_view, true)?;
    let rejected_report = build_report(
        &rejected_view,
        &rejected_safe,
        std::slice::from_ref(&rejected_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(rejected_report.findings.len(), 1);
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::StaleLaunchTemplate
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.stale_launch_template_resources"
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "lt-0wec206"
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        rejected_observation.evidence
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        rejected_report.csv.lines().nth(1),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,2,missing,,,false,not_assessed,missing_signal,,USD,monthly"
        ),
    );

    let recovered_f = lt_finding(AmountBasis::KnownZero)?;
    let recovered_view = view_for(&recovered_f, &key, LT_SOURCE, SectionStatus::Complete)?;
    let recovered_csv = public_intake_csv(
        &recovered_f,
        &recovered_view,
        Wec206Check::StaleLaunchTemplate,
        evidence(Some(181)),
        Some(500),
    )?;
    check_eq!(
        recovered_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let recovered_observation = scoped_inputs(
        &recovered_f,
        Wec206Check::StaleLaunchTemplate,
        evidence(Some(181)),
    )
    .0;
    let recovered_safe = safe_report(&recovered_view, true)?;
    let recovered_report = build_report(
        &recovered_view,
        &recovered_safe,
        std::slice::from_ref(&recovered_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(recovered_report.findings.len(), 1);
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::StaleLaunchTemplate
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.stale_launch_template_resources"
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "lt-0wec206"
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        recovered_observation.evidence
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        }
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        recovered_report.csv.lines().nth(1),
        Some(
            "ec2.stale_launch_template_resources,AWS::EC2::LaunchTemplate,lt-0wec206,launch-template,2,181,,,false,unpriced,missing_rate,,USD,monthly"
        ),
    );
    Ok(())
}

#[test]
fn wec206_check_ids_are_stable() {
    check_eq!(
        Wec206Check::StaleLaunchTemplate.as_str(),
        "ec2.stale_launch_template_resources"
    );
    check_eq!(
        Wec206Check::UnderusedInstanceStorage.as_str(),
        "ec2.underused_instance_storage"
    );
}

#[test]
fn wec206_missing_observation_window_and_foreign_scope_never_produce_savings()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::{Wec206IntakeError, recommendation_for_finding};

    let key = resource_key("i-0wec206is")?;
    let finding = is_finding(AmountBasis::KnownZero)?;
    let complete = view_for(&finding, &key, IS_SOURCE, SectionStatus::Complete)?;
    let partial_key = resource_key("i-0wec206is")?;
    let partial_finding = is_finding(AmountBasis::Absent)?;
    let partial = view_for(
        &partial_finding,
        &partial_key,
        IS_SOURCE,
        SectionStatus::Partial,
    )?;
    let evidence = Wec206Evidence::InstanceStorage {
        peak_utilization_milli: 50,
        proven_windows: Some(30),
        protected: false,
    };
    check_eq!(
        public_intake_amount(
            &finding,
            &complete,
            Wec206Check::UnderusedInstanceStorage,
            evidence.clone(),
            Some(1200),
        )?,
        None,
    );
    let missing_window = Wec206Evidence::InstanceStorage {
        peak_utilization_milli: 50,
        proven_windows: None,
        protected: false,
    };
    let (missing_window_observation, missing_window_context) = scoped_inputs(
        &partial_finding,
        Wec206Check::UnderusedInstanceStorage,
        missing_window,
    );
    let mut amount_buffer = None;
    let partial_result = recommendation_for_finding(
        partial
            .findings()
            .next()
            .ok_or("no partial finding")?
            .finding(),
        partial.findings().next().ok_or("no partial finding")?,
        missing_window_observation.clone(),
        missing_window_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    );
    if partial_result.err() != Some(Wec206IntakeError::UnfittedEvidence) {
        return Err("partial finding unexpectedly admitted intake".into());
    }
    let complete_result = recommendation_for_finding(
        complete
            .findings()
            .next()
            .ok_or("no complete finding")?
            .finding(),
        complete.findings().next().ok_or("no complete finding")?,
        missing_window_observation,
        missing_window_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    )?;
    check_eq!(complete_result, None);
    check_eq!(amount_buffer, None);
    let wrong_kind_key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::LaunchTemplate")?,
        id: ResourceId::parse("i-0wec206is")?,
    };
    let storage_finding = is_finding(AmountBasis::KnownZero)?;
    let wrong_kind_view = view_for(
        &storage_finding,
        &wrong_kind_key,
        IS_SOURCE,
        SectionStatus::Complete,
    )?;
    let wrong_kind = wrong_kind_view.findings().next().ok_or("no finding")?;
    let (observation, price_context) = scoped_inputs(
        &storage_finding,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    let mut next_amount_buffer = None;
    check_eq!(
        recommendation_for_finding(
            &storage_finding,
            wrong_kind,
            observation,
            price_context,
            "USD",
            BillingPeriod::Monthly,
            &mut next_amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::WrongResourceKind),
    );
    let foreign_key = resource_key("i-foreign")?;
    let foreign_finding = finding_for(
        b"ec2.underused_instance_storage",
        IS_SOURCE,
        "i-foreign",
        AmountBasis::KnownZero,
    )?;
    let foreign_view = view_for(
        &foreign_finding,
        &foreign_key,
        IS_SOURCE,
        SectionStatus::Complete,
    )?;
    let foreign_view_finding = foreign_view.findings().next().ok_or("no foreign finding")?;
    let (mut next_observation, next_price_context) = scoped_inputs(
        &foreign_finding,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    next_observation.subject_key = b"i-other";
    let mut observation_buffer = None;
    let foreign_result = recommendation_for_finding(
        &foreign_finding,
        foreign_view_finding,
        next_observation,
        next_price_context,
        "USD",
        BillingPeriod::Monthly,
        &mut observation_buffer,
    );
    if foreign_result.err() != Some(Wec206IntakeError::ForeignSubject) {
        return Err("foreign subject was accepted".into());
    }
    Ok(())
}

#[test]
fn wec206_intake_rejects_injected_prices_and_preserves_observation_scope()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::{Wec206IntakeError, recommendation_for_finding};

    let mut amount_buffer = None;
    let lt_key = launch_template_key("lt-0wec206")?;
    let priced_f = lt_finding(AmountBasis::KnownZero)?;
    let priced_view = view_for(&priced_f, &lt_key, LT_SOURCE, SectionStatus::Complete)?;
    let view_finding = priced_view.findings().next().ok_or("no finding")?;
    let (observation, price_context) = scoped_inputs(
        &priced_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: false,
        },
    );
    check_eq!(
        priced_f.rule_id(),
        Wec206Check::StaleLaunchTemplate.as_str().as_bytes()
    );
    check_eq!(priced_f.subject_key(), observation.subject_key);
    check_eq!(priced_f.subject_key(), price_context.subject_key);
    check_eq!(
        classify_intake(observation.check, observation.evidence.clone()),
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        },
    );
    let recommendation = recommendation_for_finding(
        &priced_f,
        view_finding,
        observation.clone(),
        price_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    )?;
    check_assert!(recommendation.is_none());
    check_eq!(amount_buffer, None);
    check_eq!(
        public_intake_csv(
            &priced_f,
            &priced_view,
            Wec206Check::StaleLaunchTemplate,
            Wec206Evidence::LaunchTemplate {
                total_versions: 2,
                version_in_use_age_days: Some(200),
                protected: false,
            },
            Some(500),
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );

    let other_f = finding_for(
        b"ec2.stale_launch_template_resources",
        LT_SOURCE,
        "lt-foreign-subject",
        AmountBasis::KnownZero,
    )?;
    let mut foreign_context = price_context;
    foreign_context.subject_key = other_f.subject_key();
    check_eq!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            observation.clone(),
            foreign_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::ForeignSubject),
    );
    let mut foreign_rule_context = price_context;
    foreign_rule_context.check = Wec206Check::UnderusedInstanceStorage;
    check_eq!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            observation.clone(),
            foreign_rule_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::ForeignRule),
    );
    let mut foreign_currency_context = price_context;
    foreign_currency_context.currency = "EUR";
    check_eq!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            observation.clone(),
            foreign_currency_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::ForeignSubject),
    );

    let (mut missing_observation, scoped_context) = scoped_inputs(
        &priced_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: None,
            protected: false,
        },
    );
    missing_observation.binding.version_created_at_ms = None;
    check_eq!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            missing_observation.clone(),
            scoped_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    check_eq!(amount_buffer, None);
    missing_observation.binding.version_created_at_ms = missing_observation.binding.observed_at_ms;
    check_assert!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            missing_observation,
            scoped_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )?
        .is_none()
    );
    let (next_observation, missing_price_context) = scoped_inputs(
        &priced_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: false,
        },
    );
    check_eq!(
        classify_intake(next_observation.check, next_observation.evidence.clone()),
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        },
    );
    check_assert!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            next_observation,
            missing_price_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )?
        .is_none()
    );

    let (protected_observation, protected_context) = scoped_inputs(
        &priced_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: true,
        },
    );
    check_assert!(
        recommendation_for_finding(
            &priced_f,
            view_finding,
            protected_observation,
            protected_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )?
        .is_none()
    );

    let is_key = resource_key("i-0wec206is")?;
    let storage_f = is_finding(AmountBasis::KnownZero)?;
    let storage_view = view_for(&storage_f, &is_key, IS_SOURCE, SectionStatus::Complete)?;
    let storage_view_finding = storage_view.findings().next().ok_or("no storage finding")?;
    let (storage_observation, storage_context) = scoped_inputs(
        &storage_f,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    check_assert!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            storage_observation,
            storage_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )?
        .is_none()
    );
    let storage_csv = public_intake_csv(
        &storage_f,
        &storage_view,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
        Some(1200),
    )?;
    check_assert!(storage_csv.contains(&format!(",,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}")));
    let (valid_observation, valid_context) = scoped_inputs(
        &storage_f,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    let mut fabricated_peak = valid_observation.clone();
    if let Some(sample) = fabricated_peak.binding.samples.first_mut() {
        sample.utilization_milli = 51;
    }
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            fabricated_peak,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut duplicate_window = valid_observation.clone();
    let first_window = duplicate_window
        .binding
        .samples
        .first()
        .map(|sample| (sample.window_start_ms, sample.window_end_ms));
    if let (Some(sample), Some((window_start_ms, window_end_ms))) =
        (duplicate_window.binding.samples.get_mut(1), first_window)
    {
        sample.window_start_ms = window_start_ms;
        sample.window_end_ms = window_end_ms;
    }
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            duplicate_window,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut wrong_timing = valid_observation.clone();
    if let Some(sample) = wrong_timing.binding.samples.first_mut() {
        sample.observed_at_ms = sample
            .observed_at_ms
            .checked_add(2_678_400_000)
            .ok_or("fixture timestamp overflow")?;
    }
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            wrong_timing,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut wrong_account = valid_observation.clone();
    wrong_account.binding.account_id = "999999999999".to_owned();
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            wrong_account,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut incomplete_scope = valid_observation.clone();
    incomplete_scope.binding.scope_complete = false;
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            incomplete_scope,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut wrong_dimension = valid_observation.clone();
    if let Some(sample) = wrong_dimension.binding.samples.get_mut(0)
        && let Some((_, value)) = sample.metric_dimensions.first_mut()
    {
        *value = "i-other".to_owned();
    }
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            wrong_dimension,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut incomplete_query = valid_observation.clone();
    if let Some(sample) = incomplete_query.binding.samples.get_mut(0) {
        sample.query_complete = false;
    }
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            incomplete_query,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    let mut wrong_deployment = valid_observation.clone();
    wrong_deployment.binding.deployed_version_id = "i-old-deployment".to_owned();
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            wrong_deployment,
            valid_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );

    macro_rules! rejects_binding_and_recovers {
        ($finding:expr, $view_finding:expr, $valid:expr, $context:expr, $invalid:ident, $mutate:block) => {{
            let mut $invalid = $valid.clone();
            $mutate
            amount_buffer = Some("stale-result".to_owned());
            check_eq!(
                recommendation_for_finding(
                    $finding,
                    $view_finding,
                    $invalid,
                    $context,
                    "USD",
                    BillingPeriod::Monthly,
                    &mut amount_buffer,
                )
                .err(),
                Some(Wec206IntakeError::InvalidEvidenceBinding),
            );
            check_eq!(amount_buffer, None);
            check_assert!(
                recommendation_for_finding(
                    $finding,
                    $view_finding,
                    $valid.clone(),
                    $context,
                    "USD",
                    BillingPeriod::Monthly,
                    &mut amount_buffer,
                )?
                .is_none()
            );
            check_eq!(amount_buffer, None);
        }};
    }

    let (valid_lt_binding, valid_lt_context) = scoped_inputs(
        &priced_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(200),
            protected: false,
        },
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.region = "us-west-2".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.scope_complete = false;
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.deployed_version_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.source_operation = "DescribeInstances".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.deployment_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.measurement_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.version_in_use_id = Some("18".to_owned());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.version_in_use_id = Some(String::new());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.version_in_use_id = None;
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.is_default_version = Some(true);
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.is_default_version = None;
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.referenced_asg_ids.push("asg-17".to_owned());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid
                .binding
                .referenced_instance_ids
                .push("i-17".to_owned());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.reference_evidence_id = None;
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.reference_evidence_id = Some(String::new());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.reference_scope_complete = false;
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.scratch_performance_evidence_id = Some(String::new());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.scratch_performance_evidence_id = Some("scratch-evidence".to_owned());
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.scratch_or_performance_required = Some(true);
        }
    );
    rejects_binding_and_recovers!(
        &priced_f,
        view_finding,
        valid_lt_binding,
        valid_lt_context,
        invalid,
        {
            invalid.binding.scratch_or_performance_required = Some(false);
        }
    );

    let (valid_storage_binding, valid_storage_context) = scoped_inputs(
        &storage_f,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: false,
        },
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.source_operation = "DescribeInstances".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.deployment_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.measurement_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.account_id = "999999999999".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.region = "us-west-2".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.resource_id = "i-other".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.deployed_version_id = "i-old-deployment".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.cadence_ms = 0;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.window_end_ms = sample.window_start_ms + sample.cadence_ms - 1;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let previous_end = invalid
                .binding
                .samples
                .first()
                .ok_or("missing sample")?
                .window_end_ms;
            invalid
                .binding
                .samples
                .get_mut(1)
                .ok_or("missing second sample")?
                .window_start_ms = previous_end - 1;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.region = "us-west-2".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.scope_complete = false;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.deployed_version_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.source_operation = "GetMetricStatistics".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.account_id = "999999999999".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.deployed_version_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.deployment_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.measurement_evidence_id.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.version_in_use_id = Some("i-other".to_owned());
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.version_created_at_ms = Some(1);
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.scratch_or_performance_required = Some(true);
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.reference_scope_complete = true;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.scratch_or_performance_required = None;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.scratch_performance_evidence_id = None;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.scratch_performance_evidence_id = Some(String::new());
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.is_default_version = Some(false);
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            invalid.binding.reference_scope_complete = true;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.region = "us-west-2".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.resource_id = "i-other".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.deployed_version_id = "i-old-deployment".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.metric_namespace.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.metric_name = "wrong-metric".to_owned();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.metric_dimensions.clear();
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.metric_dimensions = vec![("Name".to_owned(), "i-0wec206is".to_owned())];
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.cadence_ms = 0;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.cadence_ms = 86_400_001;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.observed_at_ms = sample.window_end_ms - 1;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.observed_at_ms = sample.window_end_ms - 1;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.window_start_ms -= 86_400_000;
            sample.window_end_ms -= 86_400_000;
            sample.observed_at_ms -= 86_400_000;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let incoming_observation = invalid
                .binding
                .observed_at_ms
                .ok_or("missing observation time")?;
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.window_end_ms = incoming_observation - 30 * 24 * 60 * 60 * 1_000 - 1;
            sample.window_start_ms = sample.window_end_ms - sample.cadence_ms;
            sample.observed_at_ms = sample.window_end_ms;
            let window_end_ms = sample.window_end_ms;
            let next = invalid
                .binding
                .samples
                .get_mut(1)
                .ok_or("missing second sample")?;
            next.window_start_ms = window_end_ms;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.window_start_ms = -1;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .get_mut(1)
                .ok_or("missing second sample")?;
            sample.observed_at_ms -= 60_000;
        }
    );
    rejects_binding_and_recovers!(
        &storage_f,
        storage_view_finding,
        valid_storage_binding,
        valid_storage_context,
        invalid,
        {
            let sample = invalid
                .binding
                .samples
                .first_mut()
                .ok_or("missing sample")?;
            sample.utilization_milli = 1001;
        }
    );

    amount_buffer = Some("stale-result".to_owned());
    check_eq!(
        recommendation_for_finding(
            &storage_f,
            storage_view_finding,
            Wec206ScopedEvidence {
                evidence: Wec206Evidence::InstanceStorage {
                    peak_utilization_milli: 1001,
                    proven_windows: Some(30),
                    protected: false,
                },
                ..valid_storage_binding.clone()
            },
            valid_storage_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    check_eq!(amount_buffer, None);

    let recovered_f = lt_finding(AmountBasis::KnownZero)?;
    let recovered_view = view_for(&recovered_f, &lt_key, LT_SOURCE, SectionStatus::Complete)?;
    let recovered_view_finding = recovered_view.findings().next().ok_or("no finding")?;
    let (recovered_observation, recovered_context) = scoped_inputs(
        &recovered_f,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: false,
        },
    );
    let recovered = recommendation_for_finding(
        &recovered_f,
        recovered_view_finding,
        recovered_observation,
        recovered_context,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_buffer,
    )?;
    check_assert!(recovered.is_none());
    check_eq!(amount_buffer, None);
    let recovered_csv = public_intake_csv(
        &recovered_f,
        &recovered_view,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 3,
            version_in_use_age_days: Some(181),
            protected: false,
        },
        Some(500),
    )?;
    check_assert!(recovered_csv.contains(&format!(",,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}")));
    Ok(())
}

#[test]
fn wec206_public_intake_never_claims_launch_template_hygiene_savings() -> Result<(), Box<dyn Error>>
{
    let key = launch_template_key("lt-0wec206")?;
    for usd_micros in [0_u64, 1, 500, 9_999_999] {
        let finding = lt_finding(AmountBasis::Gross { usd_micros })?;
        let view = view_for(&finding, &key, LT_SOURCE, SectionStatus::Complete)?;
        let amount = public_intake_amount(
            &finding,
            &view,
            Wec206Check::StaleLaunchTemplate,
            Wec206Evidence::LaunchTemplate {
                total_versions: 2,
                version_in_use_age_days: Some(200),
                protected: false,
            },
            Some(500),
        )?;
        check_eq!(amount, None);
    }

    let finding = lt_finding(AmountBasis::Gross {
        usd_micros: 9_999_999,
    })?;
    let view = view_for(&finding, &key, LT_SOURCE, SectionStatus::Complete)?;
    let fresh = public_intake_amount(
        &finding,
        &view,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: 2,
            version_in_use_age_days: Some(180),
            protected: false,
        },
        Some(i128::MAX),
    )?;
    check_eq!(fresh, None);
    let protected = public_intake_amount(
        &finding,
        &view,
        Wec206Check::StaleLaunchTemplate,
        Wec206Evidence::LaunchTemplate {
            total_versions: i128::MAX,
            version_in_use_age_days: Some(200),
            protected: true,
        },
        Some(i128::MAX),
    )?;
    check_eq!(protected, None);
    Ok(())
}

#[test]
fn wec206_duplicate_evidence_is_idempotent_per_subject_and_check() -> Result<(), Box<dyn Error>> {
    let lt_key = launch_template_key("lt-0wec206")?;
    let lt_f = lt_finding(AmountBasis::KnownZero)?;
    let lt_view = view_for(&lt_f, &lt_key, LT_SOURCE, SectionStatus::Complete)?;
    let lt_evidence = Wec206Evidence::LaunchTemplate {
        total_versions: 2,
        version_in_use_age_days: Some(200),
        protected: false,
    };
    let first = public_intake_csv(
        &lt_f,
        &lt_view,
        Wec206Check::StaleLaunchTemplate,
        lt_evidence.clone(),
        Some(500),
    )?;
    let duplicate = public_intake_csv(
        &lt_f,
        &lt_view,
        Wec206Check::StaleLaunchTemplate,
        lt_evidence,
        Some(500),
    )?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");
    check_eq!(first, expected);
    check_eq!(duplicate, expected);
    check_eq!(duplicate.lines().count(), 2);

    let is_key = resource_key("i-0wec206is")?;
    let is_f = is_finding(AmountBasis::KnownZero)?;
    let is_view = view_for(&is_f, &is_key, IS_SOURCE, SectionStatus::Complete)?;
    let is_evidence = Wec206Evidence::InstanceStorage {
        peak_utilization_milli: 50,
        proven_windows: Some(30),
        protected: false,
    };
    let next_first = public_intake_csv(
        &is_f,
        &is_view,
        Wec206Check::UnderusedInstanceStorage,
        is_evidence.clone(),
        Some(1200),
    )?;
    let next_duplicate = public_intake_csv(
        &is_f,
        &is_view,
        Wec206Check::UnderusedInstanceStorage,
        is_evidence,
        Some(1200),
    )?;
    let next_expected =
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");
    check_eq!(next_first, next_expected);
    check_eq!(next_duplicate, next_expected);
    check_eq!(next_duplicate.lines().count(), 2);
    Ok(())
}

#[test]
fn wec206_storage_valid_then_rejected_then_recovered_projects_unknown_csv()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::build_report;

    let key = resource_key("i-0wec206is")?;
    let evidence = |peak, windows| Wec206Evidence::InstanceStorage {
        peak_utilization_milli: peak,
        proven_windows: windows,
        protected: false,
    };

    let valid_f = is_finding(AmountBasis::KnownZero)?;
    let valid_view = view_for(&valid_f, &key, IS_SOURCE, SectionStatus::Complete)?;
    let valid_csv = public_intake_csv(
        &valid_f,
        &valid_view,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, Some(30)),
        Some(1200),
    )?;
    check_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let repeated_csv = public_intake_csv(
        &valid_f,
        &valid_view,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, Some(30)),
        Some(1200),
    )?;
    check_eq!(repeated_csv, valid_csv);
    let valid_observation = scoped_inputs(
        &valid_f,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, Some(30)),
    )
    .0;
    let valid_safe = safe_report(&valid_view, true)?;
    let valid_report = build_report(
        &valid_view,
        &valid_safe,
        std::slice::from_ref(&valid_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(valid_report.findings.len(), 1);
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::UnderusedInstanceStorage
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.underused_instance_storage"
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "i-0wec206is"
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        valid_observation.evidence
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        }
    );
    check_eq!(
        valid_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        valid_report.csv.lines().nth(1),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,199,30,false,unpriced,missing_rate,,USD,monthly"
        ),
    );

    let rejected_f = is_finding(AmountBasis::KnownZero)?;
    let rejected_view = view_for(&rejected_f, &key, IS_SOURCE, SectionStatus::Partial)?;
    let rejected_csv = public_intake_csv(
        &rejected_f,
        &rejected_view,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, None),
        Some(1200),
    )?;
    check_eq!(
        rejected_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    check_assert!(!rejected_csv.contains("0.001200"));
    let rejected_observation = scoped_inputs(
        &rejected_f,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, None),
    )
    .0;
    let rejected_safe = safe_report(&rejected_view, true)?;
    let rejected_report = build_report(
        &rejected_view,
        &rejected_safe,
        std::slice::from_ref(&rejected_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(rejected_report.findings.len(), 1);
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::UnderusedInstanceStorage
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.underused_instance_storage"
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "i-0wec206is"
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        rejected_observation.evidence
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
    );
    check_eq!(
        rejected_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        rejected_report.csv.lines().nth(1),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,199,missing,false,not_assessed,missing_signal,,USD,monthly"
        ),
    );

    let recovered_f = is_finding(AmountBasis::KnownZero)?;
    let recovered_view = view_for(&recovered_f, &key, IS_SOURCE, SectionStatus::Complete)?;
    let recovered_csv = public_intake_csv(
        &recovered_f,
        &recovered_view,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, Some(30)),
        Some(1200),
    )?;
    check_eq!(
        recovered_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let recovered_observation = scoped_inputs(
        &recovered_f,
        Wec206Check::UnderusedInstanceStorage,
        evidence(199, Some(30)),
    )
    .0;
    let recovered_safe = safe_report(&recovered_view, true)?;
    let recovered_report = build_report(
        &recovered_view,
        &recovered_safe,
        std::slice::from_ref(&recovered_observation),
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(recovered_report.findings.len(), 1);
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .check,
        Wec206Check::UnderusedInstanceStorage
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .rule_id,
        "ec2.underused_instance_storage"
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .resource_id,
        "i-0wec206is"
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .evidence,
        recovered_observation.evidence
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .classification,
        Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate
        }
    );
    check_eq!(
        recovered_report
            .findings
            .first()
            .ok_or("missing WEC206 finding")?
            .monthly_savings,
        None
    );
    check_eq!(
        recovered_report.csv.lines().nth(1),
        Some(
            "ec2.underused_instance_storage,AWS::EC2::Instance,i-0wec206is,instance-storage,,,199,30,false,unpriced,missing_rate,,USD,monthly"
        ),
    );
    Ok(())
}

fn wec206_public_binding_property_case(
    policy: u8,
    age_days: i64,
    peak_milli: i16,
    windows: u8,
) -> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::{Wec206IntakeError, recommendation_for_finding};

    let (finding, key, source, check, evidence, expected) = if policy == 0 {
        let age = i128::from(age_days);
        (
            lt_finding(AmountBasis::KnownZero)?,
            launch_template_key("lt-0wec206")?,
            LT_SOURCE,
            Wec206Check::StaleLaunchTemplate,
            Wec206Evidence::LaunchTemplate {
                total_versions: 2,
                version_in_use_age_days: Some(age),
                protected: false,
            },
            if age > 90 {
                Wec206Classification::Unpriced {
                    reason: Wec206NotAssessedReason::MissingRate,
                }
            } else {
                Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
            },
        )
    } else {
        let peak = i128::from(peak_milli);
        (
            is_finding(AmountBasis::KnownZero)?,
            resource_key("i-0wec206is")?,
            IS_SOURCE,
            Wec206Check::UnderusedInstanceStorage,
            Wec206Evidence::InstanceStorage {
                peak_utilization_milli: peak,
                proven_windows: Some(i128::from(windows)),
                protected: false,
            },
            if peak <= 200 && windows >= 30 {
                Wec206Classification::Unpriced {
                    reason: Wec206NotAssessedReason::MissingRate,
                }
            } else {
                Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
            },
        )
    };
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let view_finding = view.findings().next().ok_or("missing view finding")?;
    let (observation, price_context) = scoped_inputs(&finding, check, evidence);
    let id = if policy == 0 {
        "ec2.stale_launch_template_resources"
    } else {
        "ec2.underused_instance_storage"
    };
    check_eq!(check.as_str(), id);
    check_eq!(finding.rule_id(), id.as_bytes());
    check_eq!(
        classify_intake(check, observation.evidence.clone()),
        expected
    );
    let mut amount_buffer = None;
    if policy == 1 && windows < 30
        || policy == 1 && peak_milli < 0
        || policy == 1 && peak_milli > 1000
    {
        check_eq!(
            recommendation_for_finding(
                &finding,
                view_finding,
                observation,
                price_context,
                "USD",
                BillingPeriod::Monthly,
                &mut amount_buffer,
            )
            .err(),
            Some(Wec206IntakeError::InvalidEvidenceBinding),
        );
        check_eq!(amount_buffer, None);
        return Ok(());
    }
    check_assert!(
        recommendation_for_finding(
            &finding,
            view_finding,
            observation.clone(),
            price_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )?
        .is_none()
    );
    check_eq!(amount_buffer, None);

    let mut invalid_binding = observation;
    if policy == 0 {
        invalid_binding.binding.version_created_at_ms = invalid_binding
            .binding
            .version_created_at_ms
            .and_then(|created_at| created_at.checked_add(86_400_000));
    } else if let Some(sample) = invalid_binding.binding.samples.last_mut() {
        sample.window_start_ms = sample.window_end_ms;
    }
    amount_buffer = Some("stale-result".to_owned());
    check_eq!(
        recommendation_for_finding(
            &finding,
            view_finding,
            invalid_binding,
            price_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        )
        .err(),
        Some(Wec206IntakeError::InvalidEvidenceBinding),
    );
    check_eq!(amount_buffer, None);
    Ok(())
}

#[test]
fn wec206_public_storage_binding_rejects_twenty_nine_days() -> Result<(), Box<dyn Error>> {
    wec206_public_binding_property_case(1, 91, 50, 29)
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 1024,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x206_2026),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn wec206_bounded_public_binding_property(
        policy in 0u8..2,
        age_days in 0i64..=4_000,
        peak_milli in -1i16..=2000,
        windows in 29u8..=30,
    ) {
        proptest::prop_assert!(
            wec206_public_binding_property_case(policy, age_days, peak_milli, windows)
                .is_ok(),
        );
    }
}

#[test]
fn wec206_public_intake_never_claims_storage_hygiene_savings() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::waste::wec206::recommendation_for_finding;
    let key = resource_key("i-0wec206is")?;
    for usd_micros in [0_u64, 1, 1_200, 9_999_999] {
        let finding = is_finding(AmountBasis::Gross { usd_micros })?;
        let view = view_for(&finding, &key, IS_SOURCE, SectionStatus::Complete)?;
        let (observation, price_context) = scoped_inputs(
            &finding,
            Wec206Check::UnderusedInstanceStorage,
            Wec206Evidence::InstanceStorage {
                peak_utilization_milli: 50,
                proven_windows: Some(30),
                protected: false,
            },
        );
        let mut amount_buffer = None;
        let result = recommendation_for_finding(
            &finding,
            view.findings().next().ok_or("view has no finding")?,
            observation,
            price_context,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_buffer,
        );
        if result.is_err() || result.ok().flatten().is_some() {
            return Err("storage hygiene projected savings".into());
        }
        check_eq!(amount_buffer, None);
    }

    let finding = is_finding(AmountBasis::Gross {
        usd_micros: 9_999_999,
    })?;
    let view = view_for(&finding, &key, IS_SOURCE, SectionStatus::Complete)?;
    let utilized = public_intake_amount(
        &finding,
        &view,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 200,
            proven_windows: Some(30),
            protected: false,
        },
        Some(1200),
    )?;
    check_eq!(utilized, None);
    let protected = public_intake_amount(
        &finding,
        &view,
        Wec206Check::UnderusedInstanceStorage,
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: 50,
            proven_windows: Some(30),
            protected: true,
        },
        Some(i128::MAX),
    )?;
    check_eq!(protected, None);
    Ok(())
}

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
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wdynamodb03::{
    CheckId, Classification, DynamoDbAssessment, DynamoDbBinding, DynamoDbEvidence, DynamoDbInput,
    DynamoDbPolicy, DynamoDbRates, DynamoDbRequest, DynamoDbSavingsProjectionError,
    NotAssessedReason, SavingsOutcome, assess_and_project_savings_csv, assess_dynamodb, classify,
    current_recommendations, decide, priced_amount_text, project_savings_csv, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SUBJECT: &str = "tbl-integration";
const SOURCE: &str = "dynamodb://integration";
const PERIOD: u64 = 19;
const OBSERVED_AT_MS: u64 = 1_700_000_000_000;

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_for("123456789012", "us-east-1", SUBJECT)
}

fn resource_key_for(
    account: &str,
    region: &str,
    name: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        id: ResourceId::parse(name)?,
        kind: Kind::parse("AWS::DynamoDB::Table")?,
    })
}

fn finding(check: CheckId) -> Result<Finding, Box<dyn Error>> {
    finding_for(
        check,
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([41; 32]),
        PERIOD,
        "123456789012",
    )
}

fn finding_for(
    check: CheckId,
    subject: &str,
    source: &str,
    evidence_reference: EvidenceReference,
    period: u64,
    account: &str,
) -> Result<Finding, Box<dyn Error>> {
    let scope_id = format!("aws/{account}");
    finding_with_scope(
        check,
        subject,
        source,
        evidence_reference,
        period,
        &scope_id,
    )
}

fn finding_with_scope(
    check: CheckId,
    subject: &str,
    source: &str,
    evidence_reference: EvidenceReference,
    period: u64,
    scope_id: &str,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1_000,
        AmountBasis::Gross { usd_micros: 1 },
    );
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        source.as_bytes(),
        evidence_reference,
        period,
        envelope,
    )?)
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_keys(findings, std::slice::from_ref(key))
}

fn view_for_keys<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, SOURCE.as_bytes())).collect();
    let resource_count = u32::try_from(keys.len())?;
    let section = SectionInput {
        id: "dynamodb-waste",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: resource_count,
            observed: resource_count,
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
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(section, &bindings)?;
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

fn base_evidence() -> DynamoDbEvidence {
    DynamoDbEvidence {
        deployed_table: true,
        billing_mode: inventory_assessment::waste::wdynamodb03::BillingMode::Provisioned,
        scaling_policy_observed: true,
        interval_observed: true,
        scope_observed: true,
        min_capacity_observed: true,
        demand_observed: true,
        interval_hours: 24,
        dependency_scope: 1,
        read_min_capacity: 4,
        write_min_capacity: 4,
        read_demand_floor: 2,
        write_demand_floor: 2,
        billing_quantity_observed: true,
        provisioned_request_units: 1,
        on_demand_request_units: 1,
        costs_observed: true,
        provisioned_rate_micros_per_request: 5,
        on_demand_rate_micros_per_request: 2,
        age_days: 30,
        protected: false,
        retained: false,
    }
}

fn input_for(
    check: CheckId,
    evidence: DynamoDbEvidence,
    key: &ResourceKey,
) -> Result<DynamoDbInput, Box<dyn Error>> {
    let authoritative = finding_for(
        check,
        key.id.as_str(),
        SOURCE,
        EvidenceReference::from_bytes([41; 32]),
        PERIOD,
        key.account.as_str(),
    )?;
    Ok(DynamoDbInput {
        binding: DynamoDbBinding {
            resource: key.clone(),
            source: SOURCE.to_owned(),
            stable_id: authoritative.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([41; 32]),
            period: PERIOD,
        },
        check,
        evidence,
    })
}

fn request_for(input: DynamoDbInput) -> DynamoDbRequest {
    DynamoDbRequest {
        inputs: vec![input],
        rates: DynamoDbRates::unresolved(),
        policy: DynamoDbPolicy::default_policy(),
    }
}

fn project<'data>(
    view: &AssessmentView<'data>,
    safe: &ShareSafeReport<'data>,
    request: &DynamoDbRequest,
) -> Result<(DynamoDbAssessment, String), Box<dyn Error>> {
    Ok(assess_and_project_savings_csv(
        view,
        safe,
        request,
        "USD",
        BillingPeriod::Monthly,
    )?)
}

#[test]
fn billing_public_consumer_valid_repeat_adverse_active_recovery() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(CheckId::ProvisionedVsOnDemand)?;
    let findings = [&finding];
    let view = view_for(&findings, &key)?;
    let safe = safe_report(&view)?;
    let input = input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &key)?;
    let request = request_for(input);

    let (first, first_csv) = project(&view, &safe, &request)?;
    assert_eq!(first.items().len(), 1);
    assert_eq!(first.items()[0].check, CheckId::ProvisionedVsOnDemand);
    assert!(matches!(
        first.items()[0].classification,
        Classification::Priced {
            monthly_savings: 90
        }
    ));
    assert_eq!(first.publication().len(), 1);
    assert_eq!(first.priced_total_monthly_savings(), 90);
    assert_eq!(
        first_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000090,USD,monthly,known\r\n")
    );
    let recommendations = current_recommendations(&view, &first);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(
        recommendations[0].check_id(),
        CheckId::ProvisionedVsOnDemand.as_str()
    );
    assert_eq!(
        recommendations[0].evidence_reference(),
        EvidenceReference::from_bytes([41; 32])
    );
    assert_eq!(recommendations[0].evidence_period(), PERIOD);
    assert!(matches!(
        recommendations[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 90
        }
    ));

    let (repeat, repeat_csv) = project(&view, &safe, &request)?;
    assert_eq!(first, repeat);
    assert_eq!(first_csv, repeat_csv);

    let mut adverse_evidence = base_evidence();
    adverse_evidence.interval_observed = false;
    let adverse_input = input_for(CheckId::ProvisionedVsOnDemand, adverse_evidence, &key)?;
    let adverse = assess_dynamodb(&view, &request_for(adverse_input));
    assert_eq!(adverse.items().len(), 1);
    assert!(matches!(
        adverse.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    ));
    assert!(adverse.publication().is_empty());
    assert_eq!(adverse.priced_total_monthly_savings(), 0);
    let adverse_recommendations = current_recommendations(&view, &adverse);
    assert_eq!(adverse_recommendations.len(), 1);
    assert!(matches!(
        adverse_recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingObservationInterval
        }
    ));
    let error =
        project_savings_csv(&view, &safe, &adverse, "USD", BillingPeriod::Monthly).unwrap_err();
    assert!(matches!(
        error,
        DynamoDbSavingsProjectionError::NotPriced(SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingObservationInterval
        })
    ));

    let mut active_evidence = base_evidence();
    active_evidence.billing_mode = inventory_assessment::waste::wdynamodb03::BillingMode::OnDemand;
    let active_input = input_for(CheckId::ProvisionedVsOnDemand, active_evidence, &key)?;
    let active = assess_dynamodb(&view, &request_for(active_input));
    assert!(matches!(
        active.items()[0].classification,
        Classification::NotEligible
    ));
    assert!(active.publication().is_empty());
    assert_eq!(active.priced_total_monthly_savings(), 0);
    assert!(current_recommendations(&view, &active).is_empty());
    assert_eq!(
        project_savings_csv(&view, &safe, &active, "USD", BillingPeriod::Monthly)?,
        SAVINGS_CSV_HEADER
    );

    let (recovered, recovered_csv) = project(&view, &safe, &request)?;
    assert_eq!(recovered, first);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 90);
    assert_eq!(recovered_csv, first_csv);
    assert_eq!(
        recovered.items()[0].classification,
        Classification::Priced {
            monthly_savings: 90
        }
    );

    let mut negative_delta_evidence = base_evidence();
    negative_delta_evidence.provisioned_rate_micros_per_request = 2;
    negative_delta_evidence.on_demand_rate_micros_per_request = 5;
    negative_delta_evidence.provisioned_request_units = 1_000_000;
    negative_delta_evidence.on_demand_request_units = 1_000_000;
    let negative_delta = assess_dynamodb(
        &view,
        &request_for(input_for(
            CheckId::ProvisionedVsOnDemand,
            negative_delta_evidence,
            &key,
        )?),
    );
    assert!(matches!(
        negative_delta.items()[0].classification,
        Classification::NotEligible
    ));
    assert!(negative_delta.publication().is_empty());
    assert_eq!(negative_delta.priced_total_monthly_savings(), 0);
    assert!(current_recommendations(&view, &negative_delta).is_empty());
    assert_eq!(
        project_savings_csv(&view, &safe, &negative_delta, "USD", BillingPeriod::Monthly)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn premium_public_consumer_missing_rate_adverse_active_and_recovery() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let finding = finding(CheckId::AutoscalingMinimumPremium)?;
    let findings = [&finding];
    let view = view_for(&findings, &key)?;
    let safe = safe_report(&view)?;
    let input = input_for(CheckId::AutoscalingMinimumPremium, base_evidence(), &key)?;
    let request = request_for(input);

    let first = assess_dynamodb(&view, &request);
    assert_eq!(first.items().len(), 1);
    assert_eq!(first.items()[0].check, CheckId::AutoscalingMinimumPremium);
    assert!(matches!(
        first.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ));
    assert!(first.publication().is_empty());
    assert_eq!(first.priced_total_monthly_savings(), 0);
    let recommendations = current_recommendations(&view, &first);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(
        recommendations[0].check_id(),
        CheckId::AutoscalingMinimumPremium.as_str()
    );
    assert_eq!(
        recommendations[0].evidence_reference(),
        EvidenceReference::from_bytes([41; 32])
    );
    assert_eq!(recommendations[0].evidence_period(), PERIOD);
    assert!(matches!(
        recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate
        }
    ));
    let error =
        project_savings_csv(&view, &safe, &first, "USD", BillingPeriod::Monthly).unwrap_err();
    assert!(matches!(
        error,
        DynamoDbSavingsProjectionError::NotPriced(SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate
        })
    ));
    assert_eq!(assess_dynamodb(&view, &request), first);

    let mut adverse_evidence = base_evidence();
    adverse_evidence.interval_observed = false;
    let adverse_input = input_for(CheckId::AutoscalingMinimumPremium, adverse_evidence, &key)?;
    let adverse = assess_dynamodb(&view, &request_for(adverse_input));
    assert!(matches!(
        adverse.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    ));
    assert!(adverse.publication().is_empty());
    assert_eq!(adverse.priced_total_monthly_savings(), 0);
    assert!(matches!(
        project_savings_csv(&view, &safe, &adverse, "USD", BillingPeriod::Monthly),
        Err(DynamoDbSavingsProjectionError::NotPriced(
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservationInterval
            }
        ))
    ));

    let mut active_evidence = base_evidence();
    active_evidence.billing_mode = inventory_assessment::waste::wdynamodb03::BillingMode::OnDemand;
    let active_input = input_for(CheckId::AutoscalingMinimumPremium, active_evidence, &key)?;
    let active = assess_dynamodb(&view, &request_for(active_input));
    assert!(matches!(
        active.items()[0].classification,
        Classification::NotEligible
    ));
    assert!(active.publication().is_empty());
    assert!(current_recommendations(&view, &active).is_empty());
    assert_eq!(
        project_savings_csv(&view, &safe, &active, "USD", BillingPeriod::Monthly)?,
        SAVINGS_CSV_HEADER
    );

    let recovered = assess_dynamodb(&view, &request);
    assert_eq!(recovered, first);
    assert!(recovered.publication().is_empty());
    assert_eq!(recovered.priced_total_monthly_savings(), 0);
    assert!(matches!(
        recovered.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ));
    let recovered_recommendations = current_recommendations(&view, &recovered);
    assert_eq!(recovered_recommendations.len(), 1);
    assert!(matches!(
        recovered_recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate
        }
    ));
    Ok(())
}

#[test]
fn deployed_same_table_dual_ids_project_independently() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let premium_finding = finding(CheckId::AutoscalingMinimumPremium)?;
    let billing_finding = finding(CheckId::ProvisionedVsOnDemand)?;
    let findings = [&premium_finding, &billing_finding];
    let view = view_for(&findings, &key)?;
    let safe = safe_report(&view)?;
    let premium_input = input_for(CheckId::AutoscalingMinimumPremium, base_evidence(), &key)?;
    let billing_input = input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &key)?;
    let request = DynamoDbRequest {
        inputs: vec![premium_input, billing_input],
        rates: DynamoDbRates::unresolved(),
        policy: DynamoDbPolicy::default_policy(),
    };
    let assessment = assess_dynamodb(&view, &request);
    assert_eq!(assessment.items().len(), 2);
    let premium = assessment
        .items()
        .iter()
        .find(|item| item.check == CheckId::AutoscalingMinimumPremium)
        .expect("premium result");
    let billing = assessment
        .items()
        .iter()
        .find(|item| item.check == CheckId::ProvisionedVsOnDemand)
        .expect("billing result");
    assert!(matches!(
        premium.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ));
    assert_eq!(
        billing.classification,
        Classification::Priced {
            monthly_savings: 90
        }
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.publication()[0].check,
        CheckId::ProvisionedVsOnDemand
    );
    assert_eq!(assessment.priced_total_monthly_savings(), 90);

    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    let premium_recommendation = recommendations
        .iter()
        .find(|row| row.check == CheckId::AutoscalingMinimumPremium)
        .expect("premium recommendation");
    let billing_recommendation = recommendations
        .iter()
        .find(|row| row.check == CheckId::ProvisionedVsOnDemand)
        .expect("billing recommendation");
    assert!(matches!(
        premium_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate
        }
    ));
    assert_eq!(premium_recommendation.subject_id(), SUBJECT);
    assert_eq!(billing_recommendation.subject_id(), SUBJECT);
    assert_eq!(
        billing_recommendation.priced_monthly_savings_micros(),
        Some(90)
    );
    assert!(matches!(
        project_savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly),
        Err(DynamoDbSavingsProjectionError::NotPriced(
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate
            }
        ))
    ));

    let amount = priced_amount_text(billing_recommendation).expect("priced billing amount");
    let billing_projection = savings_input(
        &view,
        &assessment,
        billing_recommendation,
        amount.as_deref(),
        "USD",
        BillingPeriod::Monthly,
    )?
    .expect("priced billing projection input");
    assert_eq!(
        encode_savings_csv(&view, &safe, &[billing_projection])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000090,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn billing_threshold_and_cleanup_vetoes_use_public_policy() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::unresolved();
    let mut at_threshold = base_evidence();
    at_threshold.interval_hours = 720;
    at_threshold.provisioned_rate_micros_per_request = 10;
    at_threshold.on_demand_rate_micros_per_request = 0;
    assert_eq!(
        classify(CheckId::ProvisionedVsOnDemand, at_threshold, policy, rates,),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    let mut below_threshold = at_threshold;
    below_threshold.provisioned_rate_micros_per_request = 9;
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            below_threshold,
            policy,
            rates,
        ),
        Classification::BelowThreshold { monthly_delta: 9 }
    );

    let priced = Classification::Priced {
        monthly_savings: 90,
    };
    assert!(decide(CheckId::ProvisionedVsOnDemand, base_evidence(), priced).cleanup_guidance);
    let mut protected = base_evidence();
    protected.protected = true;
    assert!(!decide(CheckId::ProvisionedVsOnDemand, protected, priced).cleanup_guidance);
    let mut retained = base_evidence();
    retained.retained = true;
    assert!(!decide(CheckId::ProvisionedVsOnDemand, retained, priced).cleanup_guidance);
}

#[test]
fn identical_replay_dedupes_and_conflicting_duplicate_order_is_rejected()
-> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(CheckId::ProvisionedVsOnDemand)?;
    let findings = [&finding];
    let view = view_for(&findings, &key)?;
    let valid = input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &key)?;
    let mut adverse_evidence = base_evidence();
    adverse_evidence.interval_observed = false;
    let adverse = input_for(CheckId::ProvisionedVsOnDemand, adverse_evidence, &key)?;
    let request = |inputs| DynamoDbRequest {
        inputs,
        rates: DynamoDbRates::unresolved(),
        policy: DynamoDbPolicy::default_policy(),
    };

    let replay = assess_dynamodb(&view, &request(vec![valid.clone(), valid.clone()]));
    assert_eq!(replay.items().len(), 1);
    assert_eq!(replay.items()[0].binding.resource, key);
    assert_eq!(
        replay.items()[0].classification,
        Classification::Priced {
            monthly_savings: 90
        }
    );
    assert_eq!(replay.publication().len(), 1);
    assert_eq!(replay.priced_total_monthly_savings(), 90);

    for inputs in [vec![valid.clone(), adverse.clone()], vec![adverse, valid]] {
        let conflict = assess_dynamodb(&view, &request(inputs));
        assert_eq!(conflict.items().len(), 1);
        assert_eq!(conflict.items()[0].binding.resource, key);
        assert_eq!(
            conflict.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
        );
        assert!(conflict.publication().is_empty());
        assert_eq!(conflict.priced_total_monthly_savings(), 0);
    }

    // A later independent call carrying the recovered authentic payload is
    // assessed normally; rejection is scoped to contradictory duplicates in
    // this batch, not the current subject's persistent identity.
    let recovered = assess_dynamodb(&view, &request(vec![valid]));
    assert_eq!(recovered.items().len(), 1);
    assert_eq!(recovered.items()[0].binding.resource, key);
    assert_eq!(
        recovered.items()[0].classification,
        Classification::Priced {
            monthly_savings: 90
        }
    );
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 90);
    Ok(())
}

#[test]
fn same_local_table_name_in_distinct_accounts_keeps_full_resource_bindings()
-> Result<(), Box<dyn Error>> {
    let first_key = resource_key_for("123456789012", "us-east-1", SUBJECT)?;
    let second_key = resource_key_for("210987654321", "us-east-1", SUBJECT)?;
    let first_finding = finding_for(
        CheckId::ProvisionedVsOnDemand,
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([41; 32]),
        PERIOD,
        first_key.account.as_str(),
    )?;
    let second_finding = finding_for(
        CheckId::ProvisionedVsOnDemand,
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([41; 32]),
        PERIOD,
        second_key.account.as_str(),
    )?;
    assert_eq!(first_finding.stable_id(), second_finding.stable_id());
    assert_ne!(first_finding, second_finding);
    let findings = [&first_finding, &second_finding];
    let keys = [first_key.clone(), second_key.clone()];
    let view = view_for_keys(&findings, &keys)?;
    let first = input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &first_key)?;
    let second = input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &second_key)?;
    let request = DynamoDbRequest {
        inputs: vec![first.clone(), second.clone(), first, second],
        rates: DynamoDbRates::unresolved(),
        policy: DynamoDbPolicy::default_policy(),
    };
    let assessment = assess_dynamodb(&view, &request);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 180);
    assert!(
        assessment
            .items()
            .iter()
            .any(|item| item.binding.resource == first_key)
    );
    assert!(
        assessment
            .items()
            .iter()
            .any(|item| item.binding.resource == second_key)
    );
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    assert_eq!(
        recommendations
            .iter()
            .map(|row| row.finding.resource().account.as_str())
            .collect::<Vec<_>>(),
        vec!["123456789012", "210987654321"]
    );
    assert!(
        recommendations
            .iter()
            .all(|row| row.subject_id() == SUBJECT)
    );
    assert_eq!(
        recommendations
            .iter()
            .map(|row| row.priced_monthly_savings_micros())
            .collect::<Vec<_>>(),
        vec![Some(90), Some(90)]
    );
    let safe = safe_report(&view)?;
    let csv = project_savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)?;
    assert!(csv.contains("123456789012,0.000090,USD,monthly,known\r\n"));
    assert!(csv.contains("210987654321,0.000090,USD,monthly,known\r\n"));
    assert_eq!(csv.lines().count(), 3);

    // A second check for this resource is a separate scoped subject, not a
    // duplicate conflict with the billing check.
    let premium = finding_for(
        CheckId::AutoscalingMinimumPremium,
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([41; 32]),
        PERIOD,
        first_key.account.as_str(),
    )?;
    let two_check_findings = [&first_finding, &premium];
    let two_check_view = view_for(&two_check_findings, &first_key)?;
    let two_check_request = DynamoDbRequest {
        inputs: vec![
            input_for(CheckId::ProvisionedVsOnDemand, base_evidence(), &first_key)?,
            input_for(
                CheckId::AutoscalingMinimumPremium,
                base_evidence(),
                &first_key,
            )?,
        ],
        rates: DynamoDbRates::unresolved(),
        policy: DynamoDbPolicy::default_policy(),
    };
    let two_checks = assess_dynamodb(&two_check_view, &two_check_request);
    assert_eq!(two_checks.items().len(), 2);
    assert!(two_checks.items().iter().any(|item| {
        item.check == CheckId::ProvisionedVsOnDemand
            && matches!(
                item.classification,
                Classification::Priced {
                    monthly_savings: 90
                }
            )
    }));
    assert!(two_checks.items().iter().any(|item| {
        item.check == CheckId::AutoscalingMinimumPremium
            && item.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
    }));
    Ok(())
}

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

use super::*;
use inventory_assessment::waste::wcontainers07::inventory::{
    InventoryEvidenceError, InventoryFields, evidence_from_inventory,
};
use inventory_assessment::waste::wcontainers07::savings_projection::{
    InventorySavingsAssessment, InventorySavingsProjectionError, project_inventory_savings,
};
use inventory_assessment::waste::wcontainers07::{NotAssessedReason, SubjectKind, UnpricedReason};
use inventory_core::record::{FieldId, Key, Record, RecordError, Value, ValueKind};
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use std::collections::BTreeMap;

const LOOKBACK_MS: i128 = 2_592_000_000;

pub(super) fn provider_finding(subject_key: &[u8]) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        RULE_PROVIDER,
        subject_key,
        AmountBasis::KnownZero,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
    )
}

fn fields() -> Result<InventoryFields, Box<dyn Error>> {
    Ok(InventoryFields {
        scope_observed: FieldId::new(1)?,
        associated_clusters: FieldId::new(2)?,
        running_tasks: FieldId::new(3)?,
        provider_referenced: FieldId::new(4)?,
        unreferenced_bytes: FieldId::new(5)?,
        unreferenced_age_ms: FieldId::new(6)?,
        retention_governed: FieldId::new(7)?,
        protected: FieldId::new(8)?,
    })
}

fn record(entries: Vec<(u32, Value)>) -> Result<Record, Box<dyn Error>> {
    let mut values = BTreeMap::new();
    for (id, value) in entries {
        values.insert(Key::Field(FieldId::new(id)?), value);
    }
    Ok(Record::encode(&Value::Map(values))?)
}

fn provider_record(running_tasks: Option<i64>, referenced: bool) -> Result<Record, Box<dyn Error>> {
    let mut entries = vec![
        (1, Value::Bool(true)),
        (2, Value::Int(1)),
        (4, Value::Bool(referenced)),
    ];
    if let Some(tasks) = running_tasks {
        entries.push((3, Value::Int(tasks)));
    }
    record(entries)
}

fn ecr_record(
    bytes: i64,
    meets_lookback: Option<bool>,
    retention_governed: bool,
    protected: bool,
) -> Result<Record, Box<dyn Error>> {
    let mut entries = vec![
        (1, Value::Bool(true)),
        (5, Value::Int(bytes)),
        (7, Value::Bool(retention_governed)),
        (8, Value::Bool(protected)),
    ];
    if let Some(meets) = meets_lookback {
        let age = if meets { LOOKBACK_MS } else { LOOKBACK_MS - 1 };
        entries.push((6, Value::Int(i64::try_from(age)?)));
    }
    record(entries)
}

#[test]
fn inventory_explicit_null_is_unknown_without_savings_then_recovers() -> Result<(), Box<dyn Error>>
{
    run_inventory_explicit_null_is_unknown_without_savings_then_recovers()
}

fn run_inventory_explicit_null_is_unknown_without_savings_then_recovers()
-> Result<(), Box<dyn Error>> {
    let provider_key = provider_key()?;
    let provider_null = record(vec![
        (1, Value::Bool(true)),
        (2, Value::Int(1)),
        (3, Value::Null),
        (4, Value::Bool(false)),
    ])?;
    let provider_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &provider_key,
        &provider_null,
        fields()?,
    )?;
    check_eq!(provider_evidence.running_tasks, None);
    let provider_classification = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider_evidence,
        rates(),
        config(),
    );
    check_eq!(
        provider_classification,
        Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
    );
    check!(!carries_savings_claim(&provider_classification));
    let provider_finding = finding(
        RULE_PROVIDER,
        b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE",
        AmountBasis::Absent,
    )?;
    let provider_view = view_for(
        &provider_finding,
        &provider_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let provider_recommendation = recommendation(
        &provider_view,
        CheckId::EmptyEcsCapacityProvider,
        &provider_classification,
        None,
    )?;
    let provider_safe = safe_report(&provider_view, true)?;
    let provider_csv =
        encode_savings_csv(&provider_view, &provider_safe, &[provider_recommendation])?;
    check_eq!(
        provider_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!provider_csv.contains(",0,"));

    let provider_recovered_record = provider_record(Some(0), false)?;
    let provider_recovered_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &provider_key,
        &provider_recovered_record,
        fields()?,
    )?;
    let provider_recovered = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider_recovered_evidence,
        rates(),
        config(),
    );
    check_eq!(
        provider_recovered,
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );

    let ecr_key = ecr_key()?;
    let bytes = 20 * 1_073_741_824_i64;
    let ecr_null = record(vec![
        (1, Value::Bool(true)),
        (5, Value::Int(bytes)),
        (6, Value::Null),
        (7, Value::Bool(false)),
        (8, Value::Bool(false)),
    ])?;
    let ecr_null_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let ecr_null_view = view_for(
        &ecr_null_finding,
        &ecr_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let ecr_null_finding_view = ecr_null_view
        .sections()
        .first()
        .ok_or("view has no ECR finding")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no ECR finding")?;
    let (ecr_classification, ecr_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            resource: &ecr_key,
            record: &ecr_null,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: ecr_null_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        ecr_classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    check!(ecr_recommendation.amount().is_none());
    let ecr_null_safe = safe_report(&ecr_null_view, true)?;
    let ecr_null_csv = encode_savings_csv(&ecr_null_view, &ecr_null_safe, &[ecr_recommendation])?;
    check_eq!(
        ecr_null_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    let ecr_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &ecr_key,
        &ecr_null,
        fields()?,
    )?;
    check_eq!(ecr_evidence.unreferenced_age_ms, None);
    let ecr_recovered_record = ecr_record(bytes, Some(true), false, false)?;
    let ecr_recovered_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &ecr_key,
        &ecr_recovered_record,
        fields()?,
    )?;
    let ecr_recovered = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_recovered_evidence,
        rates(),
        config(),
    );
    check_eq!(
        ecr_recovered,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    check!(!carries_savings_claim(&ecr_classification));
    let ecr_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let ecr_view = view_for(
        &ecr_finding,
        &ecr_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let ecr_recommendation = recommendation(
        &ecr_view,
        CheckId::UnreferencedEcrLayerBytes,
        &ecr_classification,
        None,
    )?;
    let ecr_safe = safe_report(&ecr_view, true)?;
    let ecr_csv = encode_savings_csv(&ecr_view, &ecr_safe, &[ecr_recommendation])?;
    check_eq!(
        ecr_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    let provider_batch_finding = provider_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no provider finding")?;
    let ecr_batch_finding = ecr_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no ECR finding")?;
    let policy_reasons =
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_assessments(
            &[SavingsAssessment {
                check: CheckId::UnreferencedEcrLayerBytes,
                finding: ecr_batch_finding,
                classification: ecr_recovered,
                amount: None,
            }],
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(policy_reasons.len(), 1);
    check_eq!(
        policy_reasons
            .first()
            .ok_or("missing policy reason")?
            .classification(),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    check!(
        policy_reasons
            .iter()
            .all(|assessment| assessment.recommendation().amount().is_none())
    );
    let projected =
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_assessments(
            &[SavingsAssessment {
                check: CheckId::UnreferencedEcrLayerBytes,
                finding: ecr_batch_finding,
                classification: ecr_classification,
                amount: None,
            }],
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(projected.len(), 1);
    check_eq!(
        projected
            .first()
            .ok_or("missing projected assessment")?
            .classification(),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    check!(
        projected
            .first()
            .ok_or("missing projected assessment")?
            .recommendation()
            .amount()
            .is_none()
    );
    check!(matches!(
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_assessments(
            &[SavingsAssessment {
                check: CheckId::EmptyEcsCapacityProvider,
                finding: provider_batch_finding,
                classification: provider_recovered,
                amount: None,
            }],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsBatchProjectionError::InventoryEvidenceRequired)
    ));
    check!(!ecr_csv.contains(",0,"));

    let ecr_finding = ecr_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no ECR finding")?;
    let reasons =
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_assessments(
            &[SavingsAssessment {
                check: CheckId::UnreferencedEcrLayerBytes,
                finding: ecr_finding,
                classification: ecr_recovered,
                amount: None,
            }],
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(reasons.len(), 1);
    check_eq!(
        reasons.first().ok_or("missing reason")?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    check!(
        reasons
            .first()
            .ok_or("missing reason")?
            .recommendation()
            .amount()
            .is_none()
    );
    Ok(())
}

#[test]
fn inventory_wrong_kind_is_rejected_then_valid_evidence_recovers() -> Result<(), Box<dyn Error>> {
    run_inventory_wrong_kind_is_rejected_then_valid_evidence_recovers()
}

fn run_inventory_wrong_kind_is_rejected_then_valid_evidence_recovers() -> Result<(), Box<dyn Error>>
{
    let provider_key = provider_key()?;
    let provider_wrong_kind = record(vec![
        (1, Value::Bool(true)),
        (3, Value::Bool(true)),
        (7, Value::Bool(false)),
        (8, Value::Bool(false)),
    ])?;
    check_eq!(
        evidence_from_inventory(
            CheckId::EmptyEcsCapacityProvider,
            &provider_key,
            &provider_wrong_kind,
            fields()?
        ),
        Err(InventoryEvidenceError::Record(RecordError::KindMismatch {
            field: fields()?.running_tasks,
            expected: ValueKind::Int,
            found: ValueKind::Bool,
        }))
    );
    let provider_recovered_record = provider_record(Some(0), false)?;
    let provider_recovered_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &provider_key,
        &provider_recovered_record,
        fields()?,
    )?;
    check_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            provider_recovered_evidence,
            rates(),
            config()
        ),
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );

    let ecr_key = ecr_key()?;
    let ecr_wrong_kind = record(vec![
        (1, Value::Bool(true)),
        (5, Value::Int(20 * 1_073_741_824_i64)),
        (6, Value::Bool(true)),
        (7, Value::Bool(false)),
        (8, Value::Bool(false)),
    ])?;
    check_eq!(
        evidence_from_inventory(
            CheckId::UnreferencedEcrLayerBytes,
            &ecr_key,
            &ecr_wrong_kind,
            fields()?
        ),
        Err(InventoryEvidenceError::Record(RecordError::KindMismatch {
            field: fields()?.unreferenced_age_ms,
            expected: ValueKind::Int,
            found: ValueKind::Bool,
        }))
    );
    let ecr_recovered_record = ecr_record(20 * 1_073_741_824_i64, Some(true), false, false)?;
    let ecr_recovered_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &ecr_key,
        &ecr_recovered_record,
        fields()?,
    )?;
    check_eq!(
        classify(
            CheckId::UnreferencedEcrLayerBytes,
            ecr_recovered_evidence,
            rates(),
            config()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    Ok(())
}

#[test]
fn inventory_ecr_record_projects_only_its_unpriced_id() -> Result<(), Box<dyn Error>> {
    run_inventory_ecr_record_projects_only_its_unpriced_id()
}

fn run_inventory_ecr_record_projects_only_its_unpriced_id() -> Result<(), Box<dyn Error>> {
    let bytes = 16 * 1_073_741_824_i64;
    let record = ecr_record(bytes, Some(true), false, false)?;
    let key = ecr_key()?;
    let evidence =
        evidence_from_inventory(CheckId::UnreferencedEcrLayerBytes, &key, &record, fields()?)?;
    check_eq!(evidence.kind, SubjectKind::EcrRepository);
    check_eq!(evidence.unreferenced_bytes, Some(i128::from(bytes)));
    let classification = classify(
        CheckId::UnreferencedEcrLayerBytes,
        evidence,
        rates(),
        config(),
    );
    check_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    let ecr_test_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &ecr_test_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let finding_view = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let (projected, recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            resource: &key,
            record: &record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(projected, classification);
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            evidence,
            rates(),
            config()
        ),
        Classification::NotEligible
    );
    check!(matches!(
        evidence_from_inventory(
            CheckId::UnreferencedEcrLayerBytes,
            &provider_key()?,
            &record,
            fields()?
        ),
        Err(InventoryEvidenceError::ResourceKindMismatch)
    ));

    let ecr_test_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let view = view_for(
        &ecr_test_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let finding_view = view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let (projected, recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            resource: &key,
            record: &record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(projected, classification);
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn inventory_provider_valid_adverse_active_and_recovery_publish_no_stale_result()
-> Result<(), Box<dyn Error>> {
    run_inventory_provider_valid_adverse_active_and_recovery_publish_no_stale_result()
}

fn run_inventory_provider_valid_adverse_active_and_recovery_publish_no_stale_result()
-> Result<(), Box<dyn Error>> {
    let key = provider_key()?;
    let subject = b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE";
    let valid_record = provider_record(Some(0), false)?;
    let valid_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &valid_record,
        fields()?,
    )?;
    let valid = classify(
        CheckId::EmptyEcsCapacityProvider,
        valid_evidence,
        rates(),
        config(),
    );
    check_eq!(
        valid,
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    let valid_finding = provider_finding(subject)?;
    let valid_view = view_for(
        &valid_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    let valid_finding_view = valid_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    check_eq!(valid_finding_view.resource(), &key);
    let (valid, valid_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::EmptyEcsCapacityProvider,
            resource: &key,
            record: &valid_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: valid_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        valid,
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    let valid_safe = safe_report(&valid_view, true)?;
    let valid_csv = encode_savings_csv(&valid_view, &valid_safe, &[valid_recommendation])?;
    check_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let missing_record = provider_record(None, false)?;
    let missing_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &missing_record,
        fields()?,
    )?;
    check_eq!(missing_evidence.running_tasks, None);
    let missing = classify(
        CheckId::EmptyEcsCapacityProvider,
        missing_evidence,
        rates(),
        config(),
    );
    check_eq!(
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
    );
    let missing_finding = finding(RULE_PROVIDER, subject, AmountBasis::Absent)?;
    let missing_view = view_for(
        &missing_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let missing_recommendation = recommendation(
        &missing_view,
        CheckId::EmptyEcsCapacityProvider,
        &missing,
        None,
    )?;
    let missing_safe = safe_report(&missing_view, true)?;
    let missing_csv = encode_savings_csv(&missing_view, &missing_safe, &[missing_recommendation])?;
    check_eq!(
        missing_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let active_record = provider_record(Some(0), true)?;
    let active_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &active_record,
        fields()?,
    )?;
    let active = classify(
        CheckId::EmptyEcsCapacityProvider,
        active_evidence,
        rates(),
        config(),
    );
    check_eq!(active, Classification::NotEligible);
    let active_finding = finding(RULE_PROVIDER, subject, AmountBasis::Absent)?;
    let active_view = view_for(
        &active_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let active_finding_view = active_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    check_eq!(active_finding_view.resource(), &key);
    check!(
        project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::EmptyEcsCapacityProvider,
                resource: &key,
                record: &active_record,
                fields: fields()?,
                rates: rates(),
                config: config(),
                finding: active_finding_view,
                amount: None,
            },
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    let active_safe = safe_report(&active_view, true)?;
    check!(encode_savings_csv(&active_view, &active_safe, &[valid_recommendation]).is_err());
    let active_csv = encode_savings_csv(&active_view, &active_safe, &[])?;
    check_eq!(active_csv, SAVINGS_CSV_HEADER);

    let recovered_record = provider_record(Some(0), false)?;
    let recovered_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &recovered_record,
        fields()?,
    )?;
    check_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            recovered_evidence,
            rates(),
            config(),
        ),
        valid
    );
    let recovered_finding = provider_finding(subject)?;
    let recovered_view = view_for(
        &recovered_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    let recovered_finding_view = recovered_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let (recovered_projection, recovered_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::EmptyEcsCapacityProvider,
            resource: &key,
            record: &recovered_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: recovered_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(recovered_projection, valid);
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
fn inventory_missing_provider_cluster_association_publishes_unknown_then_recovers()
-> Result<(), Box<dyn Error>> {
    run_inventory_missing_provider_cluster_association_publishes_unknown_then_recovers()
}

fn run_inventory_missing_provider_cluster_association_publishes_unknown_then_recovers()
-> Result<(), Box<dyn Error>> {
    let key = provider_key()?;
    let subject = b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE";
    let missing_cluster_record = record(vec![
        (1, Value::Bool(true)),
        (3, Value::Int(0)),
        (4, Value::Bool(false)),
    ])?;
    let missing_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &missing_cluster_record,
        fields()?,
    )?;
    check_eq!(missing_evidence.scope_observed, Some(true));
    check_eq!(missing_evidence.associated_clusters, None);
    let missing = classify(
        CheckId::EmptyEcsCapacityProvider,
        missing_evidence,
        rates(),
        config(),
    );
    check_eq!(
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    let finding = finding(RULE_PROVIDER, subject, AmountBasis::Absent)?;
    let view = view_for(
        &finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let recommendation = recommendation(&view, CheckId::EmptyEcsCapacityProvider, &missing, None)?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!csv.contains(",0,"));

    let recovered_record = provider_record(Some(0), false)?;
    let recovered_evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &recovered_record,
        fields()?,
    )?;
    check_eq!(recovered_evidence.associated_clusters, Some(1));
    let recovered_finding = provider_finding(subject)?;
    let recovered_view = view_for(
        &recovered_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    let recovered_finding_view = recovered_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    let (recovered_projection, recovered_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::EmptyEcsCapacityProvider,
            resource: &key,
            record: &recovered_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: recovered_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        recovered_projection,
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    check!(recovered_recommendation.amount().is_none());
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
    check_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            recovered_evidence,
            rates(),
            config(),
        ),
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    Ok(())
}

#[test]
fn inventory_provider_duplicates_publish_once_and_conflict_rejected() -> Result<(), Box<dyn Error>>
{
    run_inventory_provider_duplicates_publish_once_and_conflict_rejected()
}

fn run_inventory_provider_duplicates_publish_once_and_conflict_rejected()
-> Result<(), Box<dyn Error>> {
    let key = provider_key()?;
    let provider_record_current = provider_record(Some(0), false)?;
    let evidence = evidence_from_inventory(
        CheckId::EmptyEcsCapacityProvider,
        &key,
        &provider_record_current,
        fields()?,
    )?;
    let classification = classify(
        CheckId::EmptyEcsCapacityProvider,
        evidence,
        rates(),
        config(),
    );
    let finding = finding(
        RULE_PROVIDER,
        b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE",
        AmountBasis::Absent,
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
    let fresh = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
        check: CheckId::EmptyEcsCapacityProvider,
        resource: &key,
        record: &provider_record_current,
        fields: fields()?,
        rates: rates(),
        config: config(),
        finding: view_finding,
        amount: None,
    };
    let second_record = provider_record(Some(0), false)?;
    let duplicate = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
        record: &second_record,
        ..fresh
    };
    let preserved = inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
        &[fresh, duplicate],
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|error| std::io::Error::other(format!("batch projection: {error:?}")))?;
    check_eq!(preserved.len(), 1);
    let preserved_first = preserved.first().ok_or("missing preserved assessment")?;
    check_eq!(
        preserved_first.classification(),
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    check!(preserved_first.recommendation().amount().is_none());
    let safe = safe_report(&view, true)?;
    let csv_inputs =
        inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(
            &preserved,
        )
        .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
    let csv = encode_savings_csv(&view, &safe, &csv_inputs)?;
    check_eq!(csv.matches("\r\n").count(), 2);
    check_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let conflicting_record = record(vec![
        (1, Value::Bool(true)),
        (2, Value::Int(2)),
        (3, Value::Int(0)),
        (4, Value::Bool(false)),
    ])?;
    let conflicting = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
        record: &conflicting_record,
        ..fresh
    };
    check!(matches!(
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
            &[fresh, conflicting],
            "USD",
            BillingPeriod::Monthly
        ),
        Err(SavingsBatchProjectionError::ConflictingEvidence)
    ));
    check!(matches!(
        inventory_assessment::waste::wcontainers07::savings_projection::project_savings_recommendation(
            CheckId::EmptyEcsCapacityProvider,
            view_finding,
            &classification,
            None,
            "USD",
            BillingPeriod::Monthly
        ),
        Err(SavingsProjectionError::InventoryEvidenceRequired)
    ));
    Ok(())
}

#[test]
fn inventory_ecr_missing_lookback_then_recovery_remains_unpriced() -> Result<(), Box<dyn Error>> {
    run_inventory_ecr_missing_lookback_then_recovery_remains_unpriced()
}

fn run_inventory_ecr_missing_lookback_then_recovery_remains_unpriced() -> Result<(), Box<dyn Error>>
{
    let key = ecr_key()?;
    let bytes = 20 * 1_073_741_824_i64;
    let missing_record = ecr_record(bytes, None, false, false)?;
    let missing_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &key,
        &missing_record,
        fields()?,
    )?;
    let missing = classify(
        CheckId::UnreferencedEcrLayerBytes,
        missing_evidence,
        rates(),
        config(),
    );
    check_eq!(
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    let missing_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let missing_view = view_for(
        &missing_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let missing_recommendation = recommendation(
        &missing_view,
        CheckId::UnreferencedEcrLayerBytes,
        &missing,
        None,
    )?;
    let missing_safe = safe_report(&missing_view, true)?;
    let missing_csv = encode_savings_csv(&missing_view, &missing_safe, &[missing_recommendation])?;
    check_eq!(
        missing_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovered_record = ecr_record(bytes, Some(true), false, false)?;
    let recovered_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &key,
        &recovered_record,
        fields()?,
    )?;
    let recovered = classify(
        CheckId::UnreferencedEcrLayerBytes,
        recovered_evidence,
        rates(),
        config(),
    );
    check_eq!(
        recovered,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    let active_record = ecr_record(bytes, Some(false), false, false)?;
    let active_evidence = evidence_from_inventory(
        CheckId::UnreferencedEcrLayerBytes,
        &key,
        &active_record,
        fields()?,
    )?;
    check_eq!(active_evidence.unreferenced_age_ms, Some(LOOKBACK_MS - 1));
    check_eq!(
        classify(
            CheckId::UnreferencedEcrLayerBytes,
            active_evidence,
            rates(),
            config(),
        ),
        Classification::NotEligible
    );
    let active_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let active_view = view_for(
        &active_finding,
        &key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let active_finding_view = active_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no finding")?;
    check!(matches!(
        project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::UnreferencedEcrLayerBytes,
                resource: &key,
                record: &active_record,
                fields: fields()?,
                rates: rates(),
                config: config(),
                finding: active_finding_view,
                amount: None,
            },
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(InventorySavingsProjectionError::Projection(
            SavingsProjectionError::ClassificationDoesNotMatchCheck
        ))
    ));
    let active_batch = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
        check: CheckId::UnreferencedEcrLayerBytes,
        resource: &key,
        record: &active_record,
        fields: fields()?,
        rates: rates(),
        config: config(),
        finding: active_finding_view,
        amount: None,
    };
    check!(matches!(
        inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
            &[active_batch],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsBatchProjectionError::Projection(
            SavingsProjectionError::ClassificationDoesNotMatchCheck
        ))
    ));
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
fn inventory_both_checks_missing_scope_recover_through_savings_consumer()
-> Result<(), Box<dyn Error>> {
    run_inventory_both_checks_missing_scope_recover_through_savings_consumer()
}

fn run_inventory_both_checks_missing_scope_recover_through_savings_consumer()
-> Result<(), Box<dyn Error>> {
    let provider_key = provider_key()?;
    let provider_subject = b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE";
    let provider_adverse_record = record(vec![
        (1, Value::Bool(false)),
        (2, Value::Int(1)),
        (3, Value::Int(0)),
        (4, Value::Bool(false)),
    ])?;
    let provider_adverse_finding = finding_with_context(
        RULE_PROVIDER,
        provider_subject,
        AmountBasis::Absent,
        EvidenceContext::unknown_scope(Eligibility::Eligible),
    )?;
    let provider_adverse_view = view_for(
        &provider_adverse_finding,
        &provider_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let provider_adverse_finding_view = provider_adverse_view
        .sections()
        .first()
        .ok_or("view has no provider finding")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no provider finding")?;
    let (provider_adverse, provider_adverse_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::EmptyEcsCapacityProvider,
            resource: &provider_key,
            record: &provider_adverse_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: provider_adverse_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        provider_adverse,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    let provider_adverse_safe = safe_report(&provider_adverse_view, true)?;
    let provider_adverse_csv = encode_savings_csv(
        &provider_adverse_view,
        &provider_adverse_safe,
        &[provider_adverse_recommendation],
    )?;
    check_eq!(
        provider_adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!provider_adverse_csv.contains(",0,"));

    let provider_recovered_record = provider_record(Some(0), false)?;
    let provider_recovered_finding = provider_finding(provider_subject)?;
    let provider_recovered_view = view_for(
        &provider_recovered_finding,
        &provider_key,
        b"aws.containers.scan",
        SectionStatus::Complete,
    )?;
    let provider_recovered_finding_view = provider_recovered_view
        .sections()
        .first()
        .ok_or("view has no section")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no provider finding")?;
    let (provider_recovered, provider_recovered_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::EmptyEcsCapacityProvider,
            resource: &provider_key,
            record: &provider_recovered_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: provider_recovered_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        provider_recovered,
        Classification::Unpriced(UnpricedReason::NoDirectCharge)
    );
    check!(provider_recovered_recommendation.amount().is_none());
    let provider_recovered_safe = safe_report(&provider_recovered_view, true)?;
    let provider_recovered_csv = encode_savings_csv(
        &provider_recovered_view,
        &provider_recovered_safe,
        &[provider_recovered_recommendation],
    )?;
    check_eq!(
        provider_recovered_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!provider_recovered_csv.contains(",0,"));

    let ecr_key = ecr_key()?;
    let ecr_adverse_record = record(vec![
        (1, Value::Bool(false)),
        (5, Value::Int(20 * 1_073_741_824_i64)),
        (6, Value::Int(i64::try_from(LOOKBACK_MS)?)),
        (7, Value::Bool(false)),
        (8, Value::Bool(false)),
    ])?;
    let ecr_adverse_finding = finding_with_context(
        RULE_ECR,
        b"backend-images",
        AmountBasis::Absent,
        EvidenceContext::unknown_scope(Eligibility::Eligible),
    )?;
    let ecr_adverse_view = view_for(
        &ecr_adverse_finding,
        &ecr_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )?;
    let ecr_adverse_finding_view = ecr_adverse_view
        .sections()
        .first()
        .ok_or("view has no ECR finding")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no ECR finding")?;
    let (ecr_adverse, ecr_adverse_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            resource: &ecr_key,
            record: &ecr_adverse_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: ecr_adverse_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        ecr_adverse,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    let ecr_adverse_safe = safe_report(&ecr_adverse_view, true)?;
    let ecr_adverse_csv = encode_savings_csv(
        &ecr_adverse_view,
        &ecr_adverse_safe,
        &[ecr_adverse_recommendation],
    )?;
    check_eq!(
        ecr_adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!ecr_adverse_csv.contains(",0,"));

    let ecr_recovered_record = ecr_record(20 * 1_073_741_824_i64, Some(true), false, false)?;
    let ecr_recovered_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
    let ecr_recovered_view = view_for(
        &ecr_recovered_finding,
        &ecr_key,
        b"aws.containers.scan",
        SectionStatus::Partial,
    )
    .map_err(|error| std::io::Error::other(format!("ECR recovery view construction: {error}")))?;
    let ecr_recovered_finding_view = ecr_recovered_view
        .sections()
        .first()
        .ok_or("view has no ECR finding")?
        .findings()
        .first()
        .copied()
        .ok_or("view has no ECR finding")?;
    let (ecr_recovered, ecr_recovered_recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check: CheckId::UnreferencedEcrLayerBytes,
            resource: &ecr_key,
            record: &ecr_recovered_record,
            fields: fields()?,
            rates: rates(),
            config: config(),
            finding: ecr_recovered_finding_view,
            amount: None,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    check_eq!(
        ecr_recovered,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    let ecr_recovered_safe = safe_report(&ecr_recovered_view, true)?;
    let ecr_recovered_csv = encode_savings_csv(
        &ecr_recovered_view,
        &ecr_recovered_safe,
        &[ecr_recovered_recommendation],
    )?;
    check_eq!(
        ecr_recovered_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    check!(!ecr_recovered_csv.contains(",0,"));
    Ok(())
}

#[test]
fn inventory_ecr_retention_and_protection_block_cleanup_without_savings()
-> Result<(), Box<dyn Error>> {
    run_inventory_ecr_retention_and_protection_block_cleanup_without_savings()
}

fn run_inventory_ecr_retention_and_protection_block_cleanup_without_savings()
-> Result<(), Box<dyn Error>> {
    for (retained, protected, reason) in [
        (true, false, UnpricedReason::RetentionBlocksCleanup),
        (false, true, UnpricedReason::ProtectionBlocksCleanup),
    ] {
        let key = ecr_key()?;
        let record = ecr_record(100 * 1_073_741_824_i64, Some(true), retained, protected)?;
        let evidence =
            evidence_from_inventory(CheckId::UnreferencedEcrLayerBytes, &key, &record, fields()?)?;
        let classification = classify(
            CheckId::UnreferencedEcrLayerBytes,
            evidence,
            rates(),
            config(),
        );
        check_eq!(classification, Classification::Unpriced(reason));
        check!(!carries_savings_claim(&classification));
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
    }
    Ok(())
}

#[test]
fn containers_inventory_batches_deduplicate_exact_facts_and_reject_conflicts()
-> Result<(), Box<dyn Error>> {
    run_containers_inventory_batches_deduplicate_exact_facts_and_reject_conflicts()
}

fn run_containers_inventory_batches_deduplicate_exact_facts_and_reject_conflicts()
-> Result<(), Box<dyn Error>> {
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 16,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0007),
        ..ProptestConfig::default()
    });
    runner
        .run(&(1_i64..=8, 1_i64..=8), |(clusters, image_gib)| {
            let result = (|| -> Result<(), Box<dyn Error>> {
                let key = provider_key()?;
                let subject = b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE";
                let make_record = |count| {
                    record(vec![
                        (1, Value::Bool(true)),
                        (2, Value::Int(count)),
                        (3, Value::Int(0)),
                        (4, Value::Bool(false)),
                    ])
                };
                let first_record = make_record(clusters)?;
                let duplicate_record = make_record(clusters)?;
                let provider_finding = provider_finding(subject)?;
                let view = view_for(
                    &provider_finding,
                    &key,
                    b"aws.containers.scan",
                    SectionStatus::Complete,
                )?;
                let finding_view = view.sections().first().ok_or("view has no section")?
                    .findings()
                    .first()
                    .copied()
                    .ok_or("view has no provider finding")?;
                let first = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    check: CheckId::EmptyEcsCapacityProvider,
                    resource: &key,
                    record: &first_record,
                    fields: fields()?,
                    rates: rates(),
                    config: config(),
                    finding: finding_view,
                    amount: None,
                };
                let duplicate = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    record: &duplicate_record,
                    ..first
                };
                let projected = inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                    &[first, duplicate],
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| std::io::Error::other(format!("duplicate projection: {error:?}")))?;
                let provider_result = projected.first().ok_or("missing projected assessment")?;
                check_eq!(provider_result.check(), CheckId::EmptyEcsCapacityProvider);
                check_eq!(provider_result.resource(), &key);
                check_eq!(
                    provider_result.evidence().map(|evidence| (
                        evidence.kind,
                        evidence.scope_observed,
                        evidence.associated_clusters,
                        evidence.running_tasks,
                        evidence.provider_referenced,
                    )),
                    Some((
                        SubjectKind::EcsCapacityProvider,
                        Some(true),
                        Some(i128::from(clusters)),
                        Some(0),
                        Some(false),
                    ))
                );
                if projected.len() != 1
                    || provider_result.recommendation().amount().is_some()
                    || provider_result.classification()
                        != Classification::Unpriced(UnpricedReason::NoDirectCharge)
                {
                    return Err(std::io::Error::other(format!(
                        "expected one no-direct-charge amountless recommendation, got {}",
                        projected.len()
                    ))
                    .into());
                }
                let safe = safe_report(&view, true)?;
                let recommendations = inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(&projected)
                    .map_err(|error| std::io::Error::other(format!("CSV inputs: {error:?}")))?;
                let csv = encode_savings_csv(&view, &safe, &recommendations)?;
                let expected = format!(
                    "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
                );
                if csv != expected || csv.matches("\r\n").count() != 2 {
                    return Err(std::io::Error::other(format!(
                        "duplicate consumer output differed from one amountless row: {csv:?}"
                    ))
                    .into());
                }

                let conflicting_clusters = clusters
                    .checked_add(1)
                    .ok_or("cluster count overflow")?;
                let conflicting_record = make_record(conflicting_clusters)?;
                let conflict = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    record: &conflicting_record,
                    ..first
                };
                if !matches!(
                    inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                        &[first, conflict],
                        "USD",
                        BillingPeriod::Monthly,
                    ),
                    Err(SavingsBatchProjectionError::ConflictingEvidence)
                ) {
                    return Err(std::io::Error::other(
                        "different provider inventory evidence was not rejected as conflict",
                    )
                    .into());
                }
                let active_record = record(vec![
                    (1, Value::Bool(true)),
                    (2, Value::Int(clusters)),
                    (3, Value::Int(0)),
                    (4, Value::Bool(true)),
                ])?;
                let active = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    record: &active_record,
                    ..first
                };
                if !matches!(
                    inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                        &[active],
                        "USD",
                        BillingPeriod::Monthly,
                    ),
                    Err(SavingsBatchProjectionError::Projection(
                        SavingsProjectionError::ClassificationDoesNotMatchCheck
                    ))
                ) {
                    return Err(std::io::Error::other(
                        "active provider evidence was not rejected by the consumer projection",
                    )
                    .into());
                }
                let provider_recovered =
                    inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                        &[first],
                        "USD",
                        BillingPeriod::Monthly,
                    )
                    .map_err(|error| std::io::Error::other(format!("provider recovery projection: {error:?}")))?;
                let recovered_result = provider_recovered.first().ok_or("missing provider recovery result")?;
                check_eq!(recovered_result.check(), CheckId::EmptyEcsCapacityProvider);
                check_eq!(recovered_result.resource(), &key);
                check_eq!(
                    recovered_result.classification(),
                    Classification::Unpriced(UnpricedReason::NoDirectCharge)
                );
                let recovered_recommendations = inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(&provider_recovered)
                    .map_err(|error| std::io::Error::other(format!("provider recovery CSV inputs: {error:?}")))?;
                let recovered_csv = encode_savings_csv(&view, &safe, &recovered_recommendations)?;
                if recovered_csv != expected {
                    return Err(std::io::Error::other(format!(
                        "provider recovery consumer output differed: {recovered_csv:?}"
                    ))
                    .into());
                }

                let ecr_key = ecr_key()?;
                let bytes = image_gib
                    .checked_mul(1_073_741_824_i64)
                    .ok_or("image byte count overflow")?;
                let ecr_first_record = ecr_record(bytes, Some(true), false, false)?;
                let ecr_duplicate_record = ecr_record(bytes, Some(true), false, false)?;
                let ecr_finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
                let ecr_view = view_for(
                    &ecr_finding,
                    &ecr_key,
                    b"aws.containers.scan",
                    SectionStatus::Partial,
                )?;
                let ecr_finding_view = ecr_view.sections().first().ok_or("view has no section")?
                    .findings()
                    .first()
                    .copied()
                    .ok_or("view has no ECR finding")?;
                let ecr_first = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    check: CheckId::UnreferencedEcrLayerBytes,
                    resource: &ecr_key,
                    record: &ecr_first_record,
                    fields: fields()?,
                    rates: rates(),
                    config: config(),
                    finding: ecr_finding_view,
                    amount: None,
                };
                let ecr_duplicate = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    record: &ecr_duplicate_record,
                    ..ecr_first
                };
                let ecr_projected = inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                    &[ecr_first, ecr_duplicate],
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| std::io::Error::other(format!("ECR duplicate projection: {error:?}")))?;
                let ecr_result = ecr_projected.first().ok_or("missing projected assessment")?;
                check_eq!(ecr_result.check(), CheckId::UnreferencedEcrLayerBytes);
                check_eq!(ecr_result.resource(), &ecr_key);
                check_eq!(
                    ecr_result.evidence().map(|evidence| (
                        evidence.kind,
                        evidence.scope_observed,
                        evidence.unreferenced_bytes,
                        evidence.unreferenced_age_ms,
                        evidence.retention_governed,
                        evidence.protected,
                    )),
                    Some((
                        SubjectKind::EcrRepository,
                        Some(true),
                        Some(i128::from(bytes)),
                        Some(LOOKBACK_MS),
                        Some(false),
                        Some(false),
                    ))
                );
                if ecr_projected.len() != 1
                    || ecr_result.recommendation().amount().is_some()
                    || ecr_result.classification()
                        != Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                {
                    return Err(std::io::Error::other(format!(
                        "expected one unpriced ECR recommendation, got {}",
                        ecr_projected.len()
                    ))
                    .into());
                }
                let conflicting_bytes = bytes
                    .checked_add(1)
                    .ok_or("conflicting ECR byte count overflow")?;
                let ecr_conflict_record = ecr_record(conflicting_bytes, Some(true), false, false)?;
                let ecr_conflict = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    record: &ecr_conflict_record,
                    ..ecr_first
                };
                if !matches!(
                    inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                        &[ecr_first, ecr_conflict],
                        "USD",
                        BillingPeriod::Monthly,
                    ),
                    Err(SavingsBatchProjectionError::ConflictingEvidence)
                ) {
                    return Err(std::io::Error::other(
                        "different ECR inventory evidence was not rejected as conflict",
                    )
                    .into());
                }
                let ecr_adverse_record = record(vec![
                    (1, Value::Bool(false)),
                    (5, Value::Int(bytes)),
                    (6, Value::Int(i64::try_from(LOOKBACK_MS)?)),
                    (7, Value::Bool(false)),
                    (8, Value::Bool(false)),
                ])?;
                let ecr_adverse_finding = finding_with_context(
                    RULE_ECR,
                    b"backend-images",
                    AmountBasis::Absent,
                    EvidenceContext::unknown_scope(Eligibility::Eligible),
                )?;
                let ecr_adverse_view = view_for(
                    &ecr_adverse_finding,
                    &ecr_key,
                    b"aws.containers.scan",
                    SectionStatus::Partial,
                )?;
                let ecr_adverse_finding_view = ecr_adverse_view.sections().first().ok_or("missing ECR adverse section")?
                    .findings().first().copied().ok_or("missing ECR adverse finding")?;
                let ecr_adverse = inventory_assessment::waste::wcontainers07::savings_projection::InventorySavingsAssessment {
                    resource: &ecr_key,
                    record: &ecr_adverse_record,
                    finding: ecr_adverse_finding_view,
                    ..ecr_first
                };
                let adverse_results = inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                    &[ecr_adverse],
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| std::io::Error::other(format!("ECR adverse projection: {error:?}")))?;
                let adverse_result = adverse_results.first().ok_or("missing ECR adverse result")?;
                check_eq!(adverse_result.check(), CheckId::UnreferencedEcrLayerBytes);
                check_eq!(adverse_result.resource(), &ecr_key);
                check_eq!(
                    adverse_result.evidence().map(|evidence| evidence.scope_observed),
                    Some(Some(false))
                );
                check_eq!(
                    adverse_result.classification(),
                    Classification::NotAssessed(NotAssessedReason::MissingScope)
                );
                let adverse_safe = safe_report(&ecr_adverse_view, true)?;
                let adverse_recommendations = inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(&adverse_results)
                    .map_err(|error| std::io::Error::other(format!("ECR adverse CSV inputs: {error:?}")))?;
                let adverse_csv = encode_savings_csv(&ecr_adverse_view, &adverse_safe, &adverse_recommendations)?;
                if adverse_csv != format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n") {
                    return Err(std::io::Error::other(format!(
                        "ECR adverse consumer output differed: {adverse_csv:?}"
                    ))
                    .into());
                }
                let ecr_recovered_results = inventory_assessment::waste::wcontainers07::savings_projection::project_unique_inventory_assessments(
                    &[ecr_first],
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| std::io::Error::other(format!("ECR recovery projection: {error:?}")))?;
                let ecr_recovered_result = ecr_recovered_results.first().ok_or("missing ECR recovery result")?;
                check_eq!(ecr_recovered_result.check(), CheckId::UnreferencedEcrLayerBytes);
                check_eq!(ecr_recovered_result.resource(), &ecr_key);
                check_eq!(
                    ecr_recovered_result.classification(),
                    Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                );
                let ecr_recovered_recommendations = inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(&ecr_recovered_results)
                    .map_err(|error| std::io::Error::other(format!("ECR recovery CSV inputs: {error:?}")))?;
                let ecr_recovered_csv = encode_savings_csv(&ecr_view, &safe_report(&ecr_view, true)?, &ecr_recovered_recommendations)?;
                if ecr_recovered_csv != format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n") {
                    return Err(std::io::Error::other(format!(
                        "ECR recovery consumer output differed: {ecr_recovered_csv:?}"
                    ))
                    .into());
                }
                let ecr_safe = safe_report(&ecr_view, true)?;
                let ecr_recommendations = inventory_assessment::waste::wcontainers07::savings_projection::csv_recommendations(&ecr_projected)
                    .map_err(|error| std::io::Error::other(format!("ECR CSV inputs: {error:?}")))?;
                let ecr_csv = encode_savings_csv(&ecr_view, &ecr_safe, &ecr_recommendations)?;
                let expected_ecr = format!(
                    "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
                );
                if ecr_csv != expected_ecr || ecr_csv.matches("\r\n").count() != 2 {
                    return Err(std::io::Error::other(format!(
                        "ECR duplicate consumer output differed from one amountless row: {ecr_csv:?}"
                    ))
                    .into());
                }
                Ok(())
            })();
            result.map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
        })
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

#[test]
fn inventory_ecr_no_quote_means_threshold_is_not_authoritative() -> Result<(), Box<dyn Error>> {
    run_inventory_ecr_no_quote_means_threshold_is_not_authoritative()
}

fn run_inventory_ecr_no_quote_means_threshold_is_not_authoritative() -> Result<(), Box<dyn Error>> {
    for threshold in [30, 31] {
        let key = ecr_key()?;
        let record = ecr_record(10 * 1_073_741_824_i64, Some(true), false, false)?;
        let finding = finding(RULE_ECR, b"backend-images", AmountBasis::Absent)?;
        let view = view_for(
            &finding,
            &key,
            b"aws.containers.scan",
            SectionStatus::Partial,
        )?;
        let finding_view = view
            .sections()
            .first()
            .ok_or("view has no section")?
            .findings()
            .first()
            .copied()
            .ok_or("view has no ECR finding")?;
        let (classification, recommendation) = project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::UnreferencedEcrLayerBytes,
                resource: &key,
                record: &record,
                fields: fields()?,
                rates: rates(),
                config: ThresholdConfig {
                    ecr_min_monthly_savings: threshold,
                    lookback_ms: config().lookback_ms,
                },
                finding: finding_view,
                amount: None,
            },
            "USD",
            BillingPeriod::Monthly,
        )?;
        check_eq!(
            classification,
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
        );
        check!(recommendation.amount().is_none());
        let safe = safe_report(&view, true)?;
        let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
        check_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        check!(!csv.contains(",0,"));
    }
    Ok(())
}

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

use std::collections::BTreeMap;
use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, Finding, ObservationInput, ReasonCode,
};
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wcontainers07::inventory::InventoryFields;
use inventory_assessment::waste::wcontainers07::savings_projection::{
    InventorySavingsAssessment, SavingsBatchProjectionError, project_inventory_savings,
    project_unique_inventory_assessments,
};
use inventory_assessment::waste::wcontainers07::{
    AccountRegionFindingLogs, CheckId, Classification, FindingLogError,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::{FieldId, Key, Record, Value};

const RULE_ECR: &[u8] = b"containers.unreferenced_ecr_layer_bytes";
const RULE_PROVIDER: &[u8] = b"containers.empty_ecs_capacity_provider";
const PERIOD: u64 = 17;

fn scoped_observation<'a>(context: EvidenceContext, subject: &'a [u8]) -> ObservationInput<'a> {
    ObservationInput {
        rule_id: RULE_PROVIDER,
        rule_version: b"2",
        subject_key: subject,
        evidence_source: b"aws.containers.scan",
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        period: PERIOD,
        context,
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Absent,
    }
}

#[test]
fn finding_logs_are_scoped_by_account_and_region_and_require_resource_subject()
-> Result<(), Box<dyn Error>> {
    let provider = provider_key()?;
    let ecr = ecr_key()?;
    let mut other_region = ecr_key()?;
    other_region.region = Region::parse("us-west-2")?;
    let mut logs = AccountRegionFindingLogs::default();
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;

    assert_eq!(
        logs.record_observation(
            &provider,
            scoped_observation(context, provider.id.as_str().as_bytes()),
        )?,
        DedupOutcome::Added
    );
    assert!(matches!(
        logs.record_observation(
            &provider,
            scoped_observation(context, provider.id.as_str().as_bytes()),
        )?,
        DedupOutcome::Duplicate { .. }
    ));
    assert_eq!(
        logs.record_observation(
            &ecr,
            scoped_observation(context, ecr.id.as_str().as_bytes())
        )?,
        DedupOutcome::Added
    );
    assert_eq!(
        logs.record_observation(
            &other_region,
            scoped_observation(context, other_region.id.as_str().as_bytes()),
        )?,
        DedupOutcome::Added
    );
    assert_eq!(logs.scope_count(), 2);
    assert_eq!(logs.finding_count(), 3);
    assert!(matches!(
        logs.record_observation(
            &provider,
            scoped_observation(context, ecr.id.as_str().as_bytes())
        ),
        Err(FindingLogError::SubjectKeyMismatch)
    ));
    Ok(())
}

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
    amount: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let (coverage, reason) = if amount == AmountBasis::Absent {
        (CoverageClass::NoCoverage, ReasonCode::FieldAbsent)
    } else {
        (CoverageClass::Fresh, ReasonCode::None)
    };
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: amount,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id,
            rule_version: b"2",
            subject_key,
            evidence_source: b"aws.containers.scan",
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: PERIOD,
            envelope,
        },
    )?)
}

fn fields() -> Result<InventoryFields, Box<dyn Error>> {
    Ok(InventoryFields {
        scope_observed: FieldId::new(1)?,
        active_instances: FieldId::new(2)?,
        service_references: FieldId::new(3)?,
        referenced: FieldId::new(4)?,
        unreferenced_bytes: FieldId::new(5)?,
        observation_window_days: FieldId::new(6)?,
        scheduled_scaling: FieldId::new(7)?,
        standby: FieldId::new(8)?,
    })
}

fn record(entries: Vec<(u32, Value)>) -> Result<Record, Box<dyn Error>> {
    let mut values = BTreeMap::new();
    for (id, value) in entries {
        values.insert(Key::Field(FieldId::new(id)?), value);
    }
    Ok(Record::encode(&Value::Map(values))?)
}

fn provider_record(
    instances: Option<i64>,
    services: Option<i64>,
) -> Result<Record, Box<dyn Error>> {
    let mut entries = vec![
        (1, Value::Bool(true)),
        (6, Value::Int(30)),
        (7, Value::Bool(false)),
        (8, Value::Bool(false)),
    ];
    if let Some(present_instances) = instances {
        entries.push((2, Value::Int(present_instances)));
    }
    if let Some(present_services) = services {
        entries.push((3, Value::Int(present_services)));
    }
    record(entries)
}

fn ecr_record(
    bytes: Option<i64>,
    referenced: Option<bool>,
    complete: bool,
) -> Result<Record, Box<dyn Error>> {
    let mut entries = vec![(1, Value::Bool(complete))];
    if let Some(present_bytes) = bytes {
        entries.push((5, Value::Int(present_bytes)));
    }
    if let Some(present_referenced) = referenced {
        entries.push((4, Value::Bool(present_referenced)));
    }
    record(entries)
}

fn project(
    check: CheckId,
    key: &ResourceKey,
    record: &Record,
    finding: &Finding,
) -> Result<Classification, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        b"aws.containers.scan",
    )];
    let source_links = [(key, b"aws.containers.scan" as &'static [u8])];
    let findings = [finding as &Finding];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers-waste",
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
    })?;
    let view = builder.finish();
    let next_finding = view.sections()[0].findings()[0];
    let (classification, recommendation) = project_inventory_savings(
        InventorySavingsAssessment {
            check,
            resource: key,
            record,
            fields: fields()?,
            finding: next_finding,
        },
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recommendation.amount(), None);
    Ok(classification)
}

fn provider_finding() -> Result<Finding, Box<dyn Error>> {
    finding(
        RULE_PROVIDER,
        b"arn:aws:ecs:us-east-1:123456789012:capacity-provider/FARGATE",
        AmountBasis::Absent,
    )
}

fn ecr_finding() -> Result<Finding, Box<dyn Error>> {
    finding(RULE_ECR, b"backend-images", AmountBasis::Absent)
}

#[test]
fn unpriced_amount_basis_before_usd_monthly_order() -> Result<(), Box<dyn Error>> {
    let provider = provider_key()?;
    let provider_record = provider_record(Some(0), Some(0))?;
    let coverage = [ResourceCoverageEvidence::new(
        &provider,
        Eligibility::Eligible,
        true,
        b"aws.containers.scan",
    )];
    let source_links = [(&provider, b"aws.containers.scan" as &'static [u8])];
    let findings = [&provider_finding()? as &Finding];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers-waste",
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
    })?;
    let view = builder.finish();
    let next_finding = view.sections()[0].findings()[0];
    assert!(
        project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::EmptyEcsCapacityProvider,
                resource: &provider,
                record: &provider_record,
                fields: fields()?,
                finding: next_finding
            },
            "EUR",
            BillingPeriod::Monthly
        )
        .is_ok()
    );
    assert!(
        project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::EmptyEcsCapacityProvider,
                resource: &provider,
                record: &provider_record,
                fields: fields()?,
                finding: next_finding
            },
            "USD",
            BillingPeriod::Annual
        )
        .is_ok()
    );
    assert!(
        project_inventory_savings(
            InventorySavingsAssessment {
                check: CheckId::EmptyEcsCapacityProvider,
                resource: &provider,
                record: &provider_record,
                fields: fields()?,
                finding: next_finding
            },
            "USD",
            BillingPeriod::Monthly
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn inventory_projection_accepts_only_isolated_contract_examples() -> Result<(), Box<dyn Error>> {
    let provider = provider_key()?;
    let provider_record = provider_record(Some(0), Some(0))?;
    assert_eq!(
        project(
            CheckId::EmptyEcsCapacityProvider,
            &provider,
            &provider_record,
            &provider_finding()?,
        )?,
        Classification::Finding
    );

    let ecr = ecr_key()?;
    let ecr_record = ecr_record(Some(4096), Some(false), true)?;
    assert_eq!(
        project(
            CheckId::UnreferencedEcrLayerBytes,
            &ecr,
            &ecr_record,
            &ecr_finding()?,
        )?,
        Classification::Finding
    );
    Ok(())
}

#[test]
fn missing_evidence_adverse_records_and_sequential_recovery_stay_unknown()
-> Result<(), Box<dyn Error>> {
    let provider = provider_key()?;
    let good_provider = provider_record(Some(0), Some(0))?;
    let missing_service_inventory = provider_record(Some(0), None)?;
    assert_eq!(
        project(
            CheckId::EmptyEcsCapacityProvider,
            &provider,
            &good_provider,
            &provider_finding()?
        )?,
        Classification::Finding
    );
    assert!(matches!(
        project(
            CheckId::EmptyEcsCapacityProvider,
            &provider,
            &missing_service_inventory,
            &provider_finding()?
        )?,
        Classification::NotAssessed(_)
    ));
    assert_eq!(
        project(
            CheckId::EmptyEcsCapacityProvider,
            &provider,
            &good_provider,
            &provider_finding()?
        )?,
        Classification::Finding
    );

    let ecr = ecr_key()?;
    let good_registry = ecr_record(Some(64), Some(false), true)?;
    let partial_registry = ecr_record(Some(64), Some(false), false)?;
    assert!(matches!(
        project(
            CheckId::UnreferencedEcrLayerBytes,
            &ecr,
            &partial_registry,
            &ecr_finding()?
        )?,
        Classification::NotAssessed(_)
    ));
    assert_eq!(
        project(
            CheckId::UnreferencedEcrLayerBytes,
            &ecr,
            &good_registry,
            &ecr_finding()?
        )?,
        Classification::Finding
    );
    Ok(())
}

#[test]
fn inventory_provider_duplicates_publish_once_and_conflicts_reject_in_either_order()
-> Result<(), Box<dyn Error>> {
    let key = provider_key()?;
    let current = provider_record(Some(0), Some(0))?;
    let same = provider_record(Some(0), Some(0))?;
    let conflicting_record = provider_record(Some(0), Some(1))?;
    let finding = provider_finding()?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"aws.containers.scan",
    )];
    let source_links = [(&key, b"aws.containers.scan" as &'static [u8])];
    let findings = [&finding];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers-waste",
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
    })?;
    let view = builder.finish();
    let view_finding = view.sections()[0].findings()[0];
    let fresh = InventorySavingsAssessment {
        check: CheckId::EmptyEcsCapacityProvider,
        resource: &key,
        record: &current,
        fields: fields()?,
        finding: view_finding,
    };
    let duplicate = InventorySavingsAssessment {
        record: &same,
        ..fresh
    };
    let unique =
        project_unique_inventory_assessments(&[fresh, duplicate], "USD", BillingPeriod::Monthly)
            .map_err(|error| format!("{error:?}"))?;
    assert_eq!(unique.len(), 1);
    let [only] = unique.as_slice() else {
        return Err("expected one projected assessment".into());
    };
    assert_eq!(only.classification(), Classification::Finding);
    assert_eq!(only.recommendation().amount(), None);

    let conflicting = InventorySavingsAssessment {
        record: &conflicting_record,
        ..fresh
    };
    for pair in [[fresh, conflicting], [conflicting, fresh]] {
        assert!(matches!(
            project_unique_inventory_assessments(&pair, "USD", BillingPeriod::Monthly),
            Err(SavingsBatchProjectionError::ConflictingEvidence)
        ));
    }
    Ok(())
}

#[test]
fn registry_and_provider_counterexamples_do_not_match() -> Result<(), Box<dyn Error>> {
    let provider = provider_key()?;
    let active = provider_record(Some(0), Some(1))?;
    assert_eq!(
        project(
            CheckId::EmptyEcsCapacityProvider,
            &provider,
            &active,
            &provider_finding()?
        )?,
        Classification::NotEligible
    );

    let ecr = ecr_key()?;
    let referenced = ecr_record(Some(64), Some(true), true)?;
    assert_eq!(
        project(
            CheckId::UnreferencedEcrLayerBytes,
            &ecr,
            &referenced,
            &ecr_finding()?
        )?,
        Classification::NotEligible
    );
    Ok(())
}

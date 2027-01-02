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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::finance::bill::BillFile;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wml02::consumer::{
    MlSignal, MonthlyEvidence, SavingsProjectionError, project_savings_batch, project_savings_row,
};
use inventory_assessment::waste::wml02::{
    CheckId, Classification, MlEvidence, MlKind, NotAssessedReason, assess_batch,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

fn one<T>(values: &[T; 1]) -> &T {
    let [value] = values;
    value
}

const LOOKBACK_HOURS: i128 = 30 * 24;

fn notebook(usage: Option<i128>) -> MlEvidence {
    MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some([8; 32]),
        committed_spend_usd_micros: Some(12_340_000),
        observed_usage_events: usage,
        usage_deployed_resource_digest: Some([8; 32]),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
        spend_window_start: Some(1),
        spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some([9; 32]),
        attached_storage_owner_digest: Some([8; 32]),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    }
}

const SOURCE: &[u8] = b"cur://ml";

fn resource_key(kind: &str, subject: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    })
}

fn ml_finding(
    check: CheckId,
    subject: &str,
    gross_usd_micros: u64,
    evidence_byte: u8,
    period: u64,
) -> Result<Finding, Box<dyn std::error::Error>> {
    ml_finding_for_account(
        check,
        subject,
        gross_usd_micros,
        evidence_byte,
        period,
        "123456789012",
    )
}

fn ml_finding_for_account(
    check: CheckId,
    subject: &str,
    gross_usd_micros: u64,
    evidence_byte: u8,
    period: u64,
    account: &str,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let scope = format!("aws/{account}");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: u64::try_from(gross_usd_micros)?,
        },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
            envelope,
        },
    )?)
}

fn ml_view<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, SOURCE)).collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let resource_count = u32::try_from(findings.len())?;
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "ml-waste",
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
            observed_at_ms: 1_735_689_600_000,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn safe_ml_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn monthly_evidence(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'_>,
    key: &ResourceKey,
    spend: i128,
    usage_amount: &str,
    usage_start: &str,
    usage_end: &str,
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    monthly_evidence_with_usage(
        check,
        finding,
        key,
        spend,
        usage_amount,
        match check {
            CheckId::InactiveNotebook => "TimedStorage-ByteHrs",
            CheckId::UnusedProvisionedBedrockThroughput => "USE1-ProvisionedModelUnits",
        },
        usage_start,
        usage_end,
    )
}

fn monthly_evidence_with_usage(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'_>,
    key: &ResourceKey,
    spend: i128,
    usage_amount: &str,
    usage: &str,
    usage_start: &str,
    usage_end: &str,
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    monthly_evidence_with_row_overrides(
        check,
        finding,
        key,
        spend,
        usage_amount,
        usage,
        usage_start,
        usage_end,
        None,
        None,
        None,
        None,
    )
}

fn monthly_evidence_with_row_overrides(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'_>,
    key: &ResourceKey,
    spend: i128,
    usage_amount: &str,
    usage: &str,
    usage_start: &str,
    usage_end: &str,
    service_override: Option<&str>,
    region_override: Option<&str>,
    account_override: Option<&str>,
    resource_id_override: Option<&str>,
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    let amount = format!("{}.{:010}", spend / 1_000_000, (spend % 1_000_000) * 10_000);
    let storage_byte_hours = 1i128;
    let storage_usage_amount = "1";
    let service = match check {
        CheckId::InactiveNotebook => "Amazon SageMaker",
        CheckId::UnusedProvisionedBedrockThroughput => "AmazonBedrock",
    };
    let storage = if check == CheckId::InactiveNotebook {
        Some(ResourceKey {
            account: key.account.clone(),
            region: key.region.clone(),
            kind: Kind::parse("AWS::EC2::Volume")
                .map_err(|_| SavingsProjectionError::EvidenceBindingMismatch)?,
            id: ResourceId::parse("vol-0abc1234")
                .map_err(|_| SavingsProjectionError::EvidenceBindingMismatch)?,
        })
    } else {
        None
    };
    let row_resource_id = storage
        .as_ref()
        .map_or(key.id.as_str(), |volume| volume.id.as_str());
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some(key.account.as_str()),
        usage_account: Some(account_override.unwrap_or(key.account.as_str())),
        region: Some(region_override.unwrap_or(key.region.as_str())),
        service: Some(service_override.unwrap_or(service)),
        usage: Some(usage),
        usage_start: Some(usage_start),
        usage_end: Some(usage_end),
        usage_amount: Some(if check == CheckId::InactiveNotebook {
            storage_usage_amount
        } else {
            usage_amount
        }),
        amount: Some(amount.as_str()),
        currency: Some("USD"),
        resource_id: Some(resource_id_override.unwrap_or(row_resource_id)),
        bedrock_model: None,
    };
    let file = BillFile::ingest("ml-monthly", &[row])
        .map_err(|_| SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    match storage.as_ref() {
        Some(storage) => MonthlyEvidence::from_notebook_storage_bill_line(
            &file,
            0,
            finding,
            key,
            &storage,
            MlEvidence {
                kind: MlKind::SageMakerNotebook,
                deployed_resource_digest: Some(*key.digest().as_bytes()),
                committed_spend_usd_micros: Some(spend),
                observed_usage_events: Some(0),
                usage_deployed_resource_digest: Some(*key.digest().as_bytes()),
                usage_lookback_hours: Some(LOOKBACK_HOURS),
                usage_window_start: Some(1),
                usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
                spend_window_start: Some(1),
                spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
                lookback_hours: Some(LOOKBACK_HOURS),
                provisioned_unit_hours: None,
                reserved_or_dr_capacity: None,
                notebook_stopped: Some(true),
                attached_storage_resource_digest: Some(*storage.digest().as_bytes()),
                attached_storage_owner_digest: Some(*key.digest().as_bytes()),
                attached_storage_byte_hours: Some(storage_byte_hours),
                retention_guard: false,
            },
        ),
        None => MonthlyEvidence::from_bill_line(&file, 0, check, finding),
    }
}

fn notebook_storage_monthly(
    finding: inventory_assessment::evidence::view::FindingView<'_>,
    key: &ResourceKey,
    spend: i128,
    storage_usage_amount: &str,
    line_item_type: &str,
    storage_byte_hours: i128,
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    let amount = format!("{}.{:010}", spend / 1_000_000, (spend % 1_000_000) * 10_000);
    let storage = ResourceKey {
        account: key.account.clone(),
        region: key.region.clone(),
        kind: Kind::parse("AWS::EC2::Volume")
            .map_err(|_| SavingsProjectionError::EvidenceBindingMismatch)?,
        id: ResourceId::parse("vol-0abc1234")
            .map_err(|_| SavingsProjectionError::EvidenceBindingMismatch)?,
    };
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some(key.account.as_str()),
        usage_account: Some(key.account.as_str()),
        region: Some(key.region.as_str()),
        service: Some("Amazon SageMaker"),
        usage: Some("TimedStorage-ByteHrs"),
        usage_start: Some("2026-01-01T00:00:00Z"),
        usage_end: Some("2026-02-01T00:00:00Z"),
        usage_amount: Some(storage_usage_amount),
        amount: Some(amount.as_str()),
        currency: Some("USD"),
        resource_id: Some(storage.id.as_str()),
        bedrock_model: None,
    };
    let file = BillFile::ingest("ml-monthly", &[row])
        .map_err(|_| SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    MonthlyEvidence::from_notebook_storage_bill_line(
        &file,
        0,
        finding,
        key,
        &storage,
        MlEvidence {
            kind: MlKind::SageMakerNotebook,
            deployed_resource_digest: Some(*key.digest().as_bytes()),
            committed_spend_usd_micros: Some(spend),
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(*key.digest().as_bytes()),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
            spend_window_start: Some(1),
            spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
            lookback_hours: Some(LOOKBACK_HOURS),
            provisioned_unit_hours: None,
            reserved_or_dr_capacity: None,
            notebook_stopped: Some(true),
            attached_storage_resource_digest: Some(*storage.digest().as_bytes()),
            attached_storage_owner_digest: Some(*key.digest().as_bytes()),
            attached_storage_byte_hours: Some(storage_byte_hours),
            retention_guard: false,
        },
    )
}

fn ml_signal<'view>(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'view>,
    key: &ResourceKey,
    spend: i128,
    usage: Option<i128>,
    _period: u64,
    evidence_byte: u8,
) -> Result<MlSignal<'view>, Box<dyn std::error::Error>> {
    let monthly_spend = if spend > 0 { spend } else { 1_000_000 };
    let monthly = monthly_evidence(
        check,
        finding,
        key,
        monthly_spend,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?;
    let storage_digest = if check == CheckId::InactiveNotebook {
        Some(
            ResourceKey {
                account: key.account.clone(),
                region: key.region.clone(),
                kind: Kind::parse("AWS::EC2::Volume")?,
                id: ResourceId::parse("vol-0abc1234")?,
            }
            .digest()
            .as_bytes()
            .to_owned(),
        )
    } else {
        None
    };
    Ok(MlSignal {
        check,
        finding,
        evidence: MlEvidence {
            kind: match check {
                CheckId::InactiveNotebook => MlKind::SageMakerNotebook,
                CheckId::UnusedProvisionedBedrockThroughput => MlKind::BedrockProvisionedThroughput,
            },
            deployed_resource_digest: Some(*key.digest().as_bytes()),
            committed_spend_usd_micros: Some(spend),
            observed_usage_events: usage,
            usage_deployed_resource_digest: Some(*key.digest().as_bytes()),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
            spend_window_start: Some(1),
            spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
            lookback_hours: Some(LOOKBACK_HOURS),
            provisioned_unit_hours: Some(1),
            reserved_or_dr_capacity: Some(false),
            notebook_stopped: Some(true),
            attached_storage_resource_digest: storage_digest,
            attached_storage_owner_digest: (check == CheckId::InactiveNotebook)
                .then(|| *key.digest().as_bytes()),
            attached_storage_byte_hours: (check == CheckId::InactiveNotebook).then_some(1),
            retention_guard: false,
        },
        monthly_evidence: Some(monthly),
        source: SOURCE,
        period: finding.finding().period(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
    })
}

fn project_observation(
    check: CheckId,
    kind: &str,
    subject: &str,
    finding_spend: i128,
    evidence_spend: i128,
    usage: Option<i128>,
    period: u64,
    evidence_byte: u8,
) -> Result<String, String> {
    let key = resource_key(kind, subject).map_err(|error| error.to_string())?;
    let finding = ml_finding(
        check,
        subject,
        u64::try_from(finding_spend).map_err(|error| error.to_string())?,
        evidence_byte,
        period,
    )
    .map_err(|error| error.to_string())?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys).map_err(|error| error.to_string())?;
    let safe = safe_ml_report(&view).map_err(|error| error.to_string())?;
    let finding_view = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == check.finding_rule_id())
        .ok_or_else(|| "missing finding".to_string())?;
    let signal = ml_signal(
        check,
        finding_view,
        one(&keys),
        evidence_spend,
        usage,
        period,
        evidence_byte,
    )
    .map_err(|error| error.to_string())?;
    project_savings_row(&view, &safe, signal).map_err(|error| error.to_string())
}

#[test]
fn external_consumer_only_receives_nonfinancial_candidates()
-> Result<(), Box<dyn std::error::Error>> {
    let first = assess_batch(&[(CheckId::InactiveNotebook, notebook(Some(0)))]);
    let bedrock_check = CheckId::UnusedProvisionedBedrockThroughput;
    let bedrock_evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some([7; 32]),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some([7; 32]),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
        spend_window_start: Some(1),
        spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some([9; 32]),
        attached_storage_owner_digest: Some([8; 32]),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    };
    let bedrock_success = assess_batch(&[(bedrock_check, bedrock_evidence)]);
    assert_eq!(
        bedrock_success.items(),
        &[(
            bedrock_check,
            Classification::Candidate {
                lookback_spend_usd_micros: 50_000_000,
            },
        )]
    );
    assert_eq!(
        bedrock_success.items(),
        &[(
            bedrock_check,
            Classification::Candidate {
                lookback_spend_usd_micros: 50_000_000
            }
        )]
    );

    for (check, evidence, expected) in [
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            MlEvidence {
                observed_usage_events: Some(1),
                ..bedrock_evidence
            },
            Classification::NotEligible,
        ),
        (
            CheckId::InactiveNotebook,
            MlEvidence {
                observed_usage_events: Some(1),
                ..notebook(Some(1))
            },
            Classification::NotEligible,
        ),
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            MlEvidence {
                lookback_hours: Some(0),
                ..bedrock_evidence
            },
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        ),
        (
            CheckId::InactiveNotebook,
            MlEvidence {
                lookback_hours: Some(0),
                ..notebook(Some(0))
            },
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        ),
    ] {
        let rejected = assess_batch(&[(check, evidence)]);
        assert_eq!(rejected.items(), &[(check, expected)]);
    }
    assert_eq!(
        first.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::Candidate {
                lookback_spend_usd_micros: 12_340_000,
            },
        )]
    );
    assert_eq!(
        first.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::Candidate {
                lookback_spend_usd_micros: 12_340_000
            }
        )]
    );

    let later = assess_batch(&[(CheckId::InactiveNotebook, notebook(None))]);
    assert_eq!(
        later.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
        )]
    );
    assert!(matches!(later.items()[0].1, Classification::NotAssessed(_)));

    let valid = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        12_340_000,
        Some(0),
        202601,
        23,
    )
    .map_err(std::io::Error::other)?;
    assert!(valid.ends_with(",,USD,monthly,unknown\r\n"), "{valid}");

    let adverse = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        12_340_000,
        None,
        202601,
        24,
    )
    .err()
    .ok_or_else(|| std::io::Error::other("unknown usage must not reuse a prior success"))?;
    assert!(adverse.contains("MissingUsageObservation"), "{adverse}");

    let recovered = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        12_340_000,
        Some(0),
        202601,
        25,
    )
    .map_err(std::io::Error::other)?;
    assert_eq!(recovered, valid);

    for evidence_byte in [26, 27] {
        let repeat_adverse = project_observation(
            CheckId::InactiveNotebook,
            "AWS::SageMaker::NotebookInstance",
            "notebook-0abc1234",
            12_340_000,
            12_340_000,
            None,
            202601,
            evidence_byte,
        )
        .err()
        .ok_or_else(|| std::io::Error::other("adverse evidence reused publication"))?;
        assert!(
            repeat_adverse.contains("MissingUsageObservation"),
            "{repeat_adverse}"
        );
    }

    let negative = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        -1,
        Some(0),
        202601,
        28,
    )
    .err()
    .ok_or_else(|| std::io::Error::other("negative quantity was accepted"))?;
    assert!(negative.contains("InvalidQuantity"), "{negative}");
    Ok(())
}

#[test]
fn monthly_evidence_floors_nonintegral_usd_micro_rate() -> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::UnusedProvisionedBedrockThroughput;
    let key = resource_key(
        "AWS::Bedrock::ProvisionedThroughput",
        "bedrock-rate-0abc1234",
    )?;
    let finding = ml_finding(check, "bedrock-rate-0abc1234", 1_000_000, 61, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("monthly rate fixture finding missing"))?;

    let monthly = monthly_evidence(
        check,
        finding_view,
        one(&keys),
        1_000_000,
        "3",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?;
    assert_eq!(monthly.monthly_spend_usd_micros(), 1_000_000);
    assert_eq!(monthly.usage_rate_usd_micros(), 333_333);
    Ok(())
}

#[test]
fn monthly_evidence_accepts_sub_unit_usd_micro_rate_floor() -> Result<(), Box<dyn std::error::Error>>
{
    let check = CheckId::UnusedProvisionedBedrockThroughput;
    let key = resource_key(
        "AWS::Bedrock::ProvisionedThroughput",
        "bedrock-rate-floor-0abc1234",
    )?;
    let finding = ml_finding(check, "bedrock-rate-floor-0abc1234", 1_000_000, 62, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("monthly rate floor finding missing"))?;

    let monthly = monthly_evidence(
        check,
        finding_view,
        one(&keys),
        1,
        "3",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?;
    assert_eq!(monthly.monthly_spend_usd_micros(), 1);
    assert_eq!(monthly.usage_rate_usd_micros(), 0);
    Ok(())
}

#[test]
fn notebook_publication_rejects_compute_spend_beyond_bound_storage_bill()
-> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::InactiveNotebook;
    let key = resource_key(
        "AWS::SageMaker::NotebookInstance",
        "notebook-compute-0abc1234",
    )?;
    let finding = ml_finding(check, "notebook-compute-0abc1234", 12_340_000, 41, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("compute-spend finding view missing"))?;
    let mut signal = ml_signal(
        check,
        finding_view,
        one(&keys),
        12_340_000,
        Some(0),
        202601,
        41,
    )
    .map_err(|error| std::io::Error::other(format!("monthly evidence: {error:?}")))?;
    signal.monthly_evidence = Some(monthly_evidence(
        check,
        finding_view,
        one(&keys),
        5_000_000,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?);
    assert_eq!(
        project_savings_row(&view, &safe, signal),
        Err(SavingsProjectionError::QuantityMismatch),
        "committed notebook spend above the bound storage bill would claim unbilled compute",
    );
    Ok(())
}

#[test]
fn bedrock_publication_rejects_bill_spend_different_from_committed_spend()
-> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::UnusedProvisionedBedrockThroughput;
    let key = resource_key(
        "AWS::Bedrock::ProvisionedThroughput",
        "bedrock-bill-0abc1234",
    )?;
    let finding = ml_finding(check, "bedrock-bill-0abc1234", 50_000_000, 42, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("Bedrock bill-spend finding view missing"))?;
    let mut signal = ml_signal(
        check,
        finding_view,
        one(&keys),
        50_000_000,
        Some(0),
        202601,
        42,
    )
    .map_err(|error| std::io::Error::other(format!("monthly evidence: {error:?}")))?;
    signal.monthly_evidence = Some(monthly_evidence(
        check,
        finding_view,
        one(&keys),
        40_000_000,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?);
    assert_eq!(
        project_savings_row(&view, &safe, signal),
        Err(SavingsProjectionError::QuantityMismatch),
        "published Bedrock savings must equal the authenticated monthly bill, not committed spend",
    );
    Ok(())
}

#[test]
fn notebook_storage_row_must_bind_attached_byte_hours_and_usage_type()
-> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::InactiveNotebook;
    let key = resource_key("AWS::SageMaker::NotebookInstance", "notebook-bind-0abc1234")?;
    let finding = ml_finding(check, "notebook-bind-0abc1234", 12_340_000, 43, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let finding_view = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == check.finding_rule_id())
        .ok_or_else(|| "missing finding".to_string())?;
    let key = one(&keys);
    notebook_storage_monthly(finding_view, key, 12_340_000, "1", "Usage", 1)?;
    assert_eq!(
        notebook_storage_monthly(finding_view, key, 12_340_000, "2", "Usage", 1),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
        "billed usage amount must equal the attached byte-hours (scaled)",
    );
    assert_eq!(
        notebook_storage_monthly(finding_view, key, 12_340_000, "1", "Usage", 2),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
        "attached byte-hours must equal the billed usage amount (scaled)",
    );
    assert_eq!(
        notebook_storage_monthly(finding_view, key, 12_340_000, "1", "Credit", 1),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
        "only Usage rows bind storage quantity",
    );
    Ok(())
}

#[test]
fn mixed_finding_consumer_projects_only_the_selected_check_and_resource()
-> Result<(), Box<dyn std::error::Error>> {
    let bedrock_check = CheckId::UnusedProvisionedBedrockThroughput;
    let notebook_check = CheckId::InactiveNotebook;
    let mut bedrock_key = resource_key(
        "AWS::Bedrock::ProvisionedThroughput",
        "bedrock-mixed-0abc1234",
    )?;
    bedrock_key.account = AccountId::parse("111111111111")?;
    let mut notebook_key = resource_key(
        "AWS::SageMaker::NotebookInstance",
        "notebook-mixed-0abc1234",
    )?;
    notebook_key.account = AccountId::parse("222222222222")?;
    let bedrock_finding = ml_finding_for_account(
        bedrock_check,
        "bedrock-mixed-0abc1234",
        50_000_000,
        71,
        202601,
        "111111111111",
    )?;
    let notebook_finding = ml_finding_for_account(
        notebook_check,
        "notebook-mixed-0abc1234",
        12_340_000,
        72,
        202601,
        "222222222222",
    )?;
    let findings = [&bedrock_finding, &notebook_finding];
    let keys = [bedrock_key, notebook_key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    assert_eq!(view.findings().count(), 2);
    let selected = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == notebook_check.finding_rule_id())
        .ok_or_else(|| std::io::Error::other("selected notebook finding is missing"))?;
    assert_eq!(selected.finding(), &notebook_finding);
    let signal = ml_signal(
        notebook_check,
        selected,
        &keys[1],
        12_340_000,
        Some(0),
        202601,
        72,
    )?;
    let output = project_savings_row(&view, &safe, signal)?;
    assert_eq!(output.matches("\r\n").count(), 2);
    assert!(
        output.ends_with("222222222222,,USD,monthly,unknown\r\n"),
        "{output}"
    );
    assert!(!output.contains("111111111111"), "{output}");
    Ok(())
}

#[test]
fn finding_bound_consumer_rejects_active_usage_for_both_checks()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, kind, subject, spend, evidence_byte) in [
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            "AWS::Bedrock::ProvisionedThroughput",
            "bedrock-active-0abc1234",
            50_000_000,
            41,
        ),
        (
            CheckId::InactiveNotebook,
            "AWS::SageMaker::NotebookInstance",
            "notebook-active-0abc1234",
            12_340_000,
            42,
        ),
    ] {
        let key = resource_key(kind, subject)?;
        let finding = ml_finding(check, subject, u64::try_from(spend)?, evidence_byte, 202601)?;
        let findings = [&finding];
        let keys = [key];
        let view = ml_view(&findings, &keys)?;
        let safe = safe_ml_report(&view)?;
        let signal = ml_signal(
            check,
            view.findings()
                .next()
                .ok_or_else(|| std::io::Error::other("active finding view missing"))?,
            one(&keys),
            spend,
            Some(1),
            202601,
            evidence_byte,
        )?;
        assert_eq!(
            project_savings_row(&view, &safe, signal),
            Err(SavingsProjectionError::NotPriced(
                Classification::NotEligible
            )),
            "active usage must not match {check:?}",
        );
        let zero_window = MlSignal {
            evidence: MlEvidence {
                lookback_hours: Some(0),
                ..signal.evidence
            },
            ..signal
        };
        assert_eq!(
            project_savings_row(&view, &safe, zero_window),
            Err(SavingsProjectionError::NotPriced(
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            )),
            "a zero-hour window cannot prove inactivity for {check:?}",
        );
    }
    Ok(())
}

#[test]
fn bedrock_consumer_rejects_missing_usage_after_success_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::UnusedProvisionedBedrockThroughput;
    let key = resource_key("AWS::Bedrock::ProvisionedThroughput", "bedrock-0abc1234")?;
    let finding = ml_finding(check, "bedrock-0abc1234", 50_000_000, 51, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("finding view missing"))?;
    let valid = ml_signal(
        check,
        finding_view,
        one(&keys),
        50_000_000,
        Some(0),
        202601,
        51,
    )?;

    let published = project_savings_row(&view, &safe, valid)?;
    assert!(
        published.ends_with(",,USD,monthly,unknown\r\n"),
        "{published}"
    );

    let missing_usage = MlSignal {
        evidence: MlEvidence {
            observed_usage_events: None,
            ..valid.evidence
        },
        ..valid
    };
    let mismatched_resource = MlSignal {
        evidence: MlEvidence {
            usage_deployed_resource_digest: Some([9; 32]),
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, mismatched_resource),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "usage evidence for another deployed resource must not publish",
    );

    let missing_usage_identity = MlSignal {
        evidence: MlEvidence {
            usage_deployed_resource_digest: None,
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, missing_usage_identity),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "zero usage without a bound deployed identity must not publish",
    );

    let mismatched_window = MlSignal {
        evidence: MlEvidence {
            usage_window_start: Some(10),
            usage_window_end: Some(754),
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, mismatched_window),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        )),
        "usage evidence from another observation interval must not publish",
    );
    let incomplete_usage_window = MlSignal {
        evidence: MlEvidence {
            usage_window_end: None,
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, incomplete_usage_window),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "incomplete usage interval must not publish",
    );
    let incomplete_spend_window = MlSignal {
        evidence: MlEvidence {
            spend_window_start: None,
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, incomplete_spend_window),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "incomplete spend interval must not publish",
    );

    assert_eq!(
        project_savings_row(&view, &safe, missing_usage),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "missing Bedrock usage must not publish after prior success",
    );

    let recovered = project_savings_row(&view, &safe, valid)?;
    assert_eq!(recovered, published);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(20261221),
        ..ProptestConfig::default()
    })]

    #[test]
    fn bounded_usage_and_spend_oracle_holds_through_public_consumer(
        notebook_check in any::<bool>(),
        spend in 1i128..10_000,
        usage in 0i128..5,
    ) {
        let (check, kind, subject, evidence_byte) = if notebook_check {
            (
                CheckId::InactiveNotebook,
                "AWS::SageMaker::NotebookInstance",
                "notebook-property-0abc1234",
                61,
            )
        } else {
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                "AWS::Bedrock::ProvisionedThroughput",
                "bedrock-property-0abc1234",
                62,
            )
        };
        let key = resource_key(kind, subject)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let finding_quantity = u64::try_from(spend)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let finding = ml_finding(check, subject, finding_quantity, evidence_byte, 202601)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let findings = [&finding];
        let keys = [key];
        let view = ml_view(&findings, &keys)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let safe = safe_ml_report(&view)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let finding_view = view
            .findings()
            .next()
            .ok_or_else(|| TestCaseError::fail("property finding view is missing"))?;
        prop_assert_eq!(finding_view.finding().rule_id(), check.finding_rule_id());
        prop_assert_eq!(view.findings().count(), 1);
        let signal = ml_signal(
            check,
            finding_view,
            one(&keys),
            spend,
            Some(usage),
            202601,
            evidence_byte,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;

        let actual = project_savings_row(&view, &safe, signal);
        if usage > 0 {
            prop_assert_eq!(
                actual,
                Err(SavingsProjectionError::NotPriced(Classification::NotEligible)),
            );
        } else if spend > 0 {
            let row = actual
                .map_err(|error| TestCaseError::fail(format!("unexpected projection error: {error:?}")))?;
            prop_assert!(row.ends_with(",,USD,monthly,unknown\r\n"), "{row}");
        } else {
            prop_assert_eq!(
                actual,
                Err(SavingsProjectionError::NotPriced(
                    Classification::BelowThreshold { delta: spend }
                )),
            );
        }
    }
}

#[test]
fn finding_bound_consumer_reports_unknown_coverage_without_authoritative_lookback_evidence() {
    for (check, kind, subject, spend, evidence_byte) in [
        (
            CheckId::InactiveNotebook,
            "AWS::SageMaker::NotebookInstance",
            "notebook-0abc1234",
            12_340_000,
            23,
        ),
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            "AWS::Bedrock::ProvisionedThroughput",
            "bedrock-0abc1234",
            50_000_000,
            24,
        ),
    ] {
        let result = project_observation(
            check,
            kind,
            subject,
            spend,
            spend,
            Some(0),
            202601,
            evidence_byte,
        );
        assert!(
            result
                .as_ref()
                .is_ok_and(|csv| csv.ends_with(",,USD,monthly,unknown\r\n")),
            "unauthenticated lookback coverage leaves savings unpublished for {check:?}: {result:?}",
        );
    }
}

#[test]
fn finding_bound_consumer_rejects_forged_bindings_and_quantities()
-> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::InactiveNotebook;
    let key = resource_key("AWS::SageMaker::NotebookInstance", "notebook-0abc1234")?;
    let finding = ml_finding(check, "notebook-0abc1234", 12_340_000, 23, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("finding view missing"))?;
    let valid = ml_signal(
        check,
        finding_view,
        one(&keys),
        12_340_000,
        Some(0),
        202601,
        23,
    )
    .map_err(|error| std::io::Error::other(format!("monthly evidence: {error:?}")))?;
    let initial = project_savings_row(&view, &safe, valid)?;
    assert!(initial.ends_with(",,USD,monthly,unknown\r\n"), "{initial}");
    let stale_month = ml_finding(check, "notebook-0abc1234", 12_340_000, 23, 202602)?;
    let stale_findings = [&stale_month];
    let stale_view = ml_view(&stale_findings, &keys)?;
    let stale_finding_view = stale_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("stale-month finding view missing"))?;
    assert_eq!(
        monthly_evidence(
            check,
            stale_finding_view,
            one(&keys),
            12_340_000,
            "100",
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );

    let mut wrong_source = valid;
    wrong_source.source = b"cur://other";
    assert_eq!(
        project_savings_row(&view, &safe, wrong_source),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_period = valid;
    wrong_period.period = 202602;
    assert_eq!(
        project_savings_row(&view, &safe, wrong_period),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_reference = valid;
    wrong_reference.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_reference),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_digest = valid;
    let mut mismatched_digest = *one(&keys).digest().as_bytes();
    let [first, ..] = &mut mismatched_digest;
    *first ^= 1;
    wrong_digest.evidence.deployed_resource_digest = Some(mismatched_digest);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_digest),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let recovered = project_savings_row(&view, &safe, valid)?;
    assert_eq!(recovered, initial);

    let mut wrong_quantity = valid;
    wrong_quantity.evidence.committed_spend_usd_micros = Some(12_340_001);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_quantity),
        Err(SavingsProjectionError::QuantityMismatch)
    );
    let mut missing_monthly = valid;
    missing_monthly.monthly_evidence = None;
    assert_eq!(
        project_savings_row(&view, &safe, missing_monthly),
        Err(SavingsProjectionError::MonthlyQuantityNotEstablished)
    );
    let mut distinct_monthly = valid;
    distinct_monthly.evidence.committed_spend_usd_micros = Some(12_340_001);
    distinct_monthly.monthly_evidence = Some(monthly_evidence(
        check,
        finding_view,
        one(&keys),
        12_340_001,
        "0.5",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?);
    assert_eq!(
        project_savings_row(&view, &safe, distinct_monthly),
        Err(SavingsProjectionError::QuantityMismatch),
        "complete CUR month data does not authenticate caller-supplied lookback usage",
    );

    let bedrock_key = resource_key("AWS::Bedrock::ProvisionedThroughput", "bedrock-0abc1234")?;
    let bedrock_finding = ml_finding(
        CheckId::UnusedProvisionedBedrockThroughput,
        "bedrock-0abc1234",
        50_000_000,
        31,
        202601,
    )?;
    let bedrock_findings = [&bedrock_finding];
    let bedrock_keys = [bedrock_key];
    let wrong_region_key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-west-2")?,
        kind: Kind::parse("AWS::Bedrock::ProvisionedThroughput")?,
        id: ResourceId::parse("bedrock-0abc1234")?,
    };
    let wrong_region_keys = [wrong_region_key];
    let wrong_region_view = ml_view(&bedrock_findings, &wrong_region_keys)?;
    let wrong_region_finding_view = wrong_region_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("Bedrock finding view missing"))?;
    assert_eq!(
        monthly_evidence_with_usage(
            CheckId::UnusedProvisionedBedrockThroughput,
            wrong_region_finding_view,
            one(&wrong_region_keys),
            50_000_000,
            "100",
            "USE1-ProvisionedModelUnits",
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );
    let bedrock_view = ml_view(&bedrock_findings, &bedrock_keys)?;
    let bedrock_finding_view = bedrock_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("Bedrock finding view missing"))?;

    for wrong_usage in [
        "USE1-Storage",
        "USW2-ProvisionedModelUnits",
        "us1-ProvisionedModelUnits",
        "USE1-ProvisionedModelUnits:Extra",
        "USE1ProvisionedModelUnits",
        "USE1-OtherOperation-ProvisionedModelUnits",
    ] {
        assert_eq!(
            monthly_evidence_with_usage(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_finding_view,
                one(&bedrock_keys),
                50_000_000,
                "100",
                wrong_usage,
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z",
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    let prefixed_storage = monthly_evidence_with_usage(
        check,
        finding_view,
        one(&keys),
        12_340_000,
        "100",
        "USE1-TimedStorage-ByteHrs",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )?;
    let mut prefixed_signal = valid;
    prefixed_signal.monthly_evidence = Some(prefixed_storage);
    assert_eq!(
        project_savings_row(&view, &safe, prefixed_signal),
        Ok(initial.clone()),
        "valid region-prefixed storage usage must remain bound to its exact notebook volume",
    );
    for (usage, service, region, account, resource) in [
        ("USW2-TimedStorage-ByteHrs", None, None, None, None),
        (
            "TimedStorage-ByteHrs",
            Some("AWS Data Transfer"),
            None,
            None,
            None,
        ),
        ("TimedStorage-ByteHrs", None, Some("us-west-2"), None, None),
        (
            "TimedStorage-ByteHrs",
            None,
            None,
            Some("999999999999"),
            None,
        ),
        (
            "TimedStorage-ByteHrs",
            None,
            None,
            None,
            Some("vol-0deadbeef"),
        ),
    ] {
        assert_eq!(
            monthly_evidence_with_row_overrides(
                check,
                finding_view,
                one(&keys),
                12_340_000,
                "100",
                usage,
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z",
                service,
                region,
                account,
                resource,
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
            "billing row must reject wrong usage/service/region/account/storage identity",
        );
    }
    for wrong_usage in [
        "NotebookInstance:ml.t3.medium",
        "USE1-Storage",
        "USW2-TimedStorage-ByteHrs",
    ] {
        assert_eq!(
            monthly_evidence_with_usage(
                check,
                finding_view,
                one(&keys),
                12_340_000,
                "100",
                wrong_usage,
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z",
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    let hourly = monthly_evidence(
        check,
        finding_view,
        one(&keys),
        12_340_000,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-01-01T01:00:00Z",
    )
    .err()
    .ok_or_else(|| std::io::Error::other("hourly quantity was accepted as monthly"))?;
    assert_eq!(
        hourly,
        SavingsProjectionError::MonthlyQuantityNotEstablished
    );

    assert_eq!(
        project_savings_batch(&view, &safe, &[valid, valid]),
        Err(SavingsProjectionError::DuplicateBinding)
    );

    let cross_check = MlSignal {
        check: CheckId::UnusedProvisionedBedrockThroughput,
        evidence: MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_batch(&view, &safe, &[valid, cross_check]),
        Err(SavingsProjectionError::DuplicateBinding)
    );
    Ok(())
}

#[test]
fn external_consumer_gets_fail_closed_conflict_for_both_orders() {
    let complete = notebook(Some(0));
    let incomplete = notebook(None);
    let complete_first = [
        (CheckId::InactiveNotebook, complete),
        (CheckId::InactiveNotebook, incomplete),
    ];
    let incomplete_first = [
        (CheckId::InactiveNotebook, incomplete),
        (CheckId::InactiveNotebook, complete),
    ];
    for rows in [&complete_first[..], &incomplete_first[..]] {
        let assessment = assess_batch(rows);
        assert_eq!(
            assessment.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
            )]
        );
        assert!(
            assessment
                .items()
                .iter()
                .all(|(_, result)| !matches!(result, Classification::Candidate { .. }))
        );
    }
}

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
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wml02::consumer::{
    MlSignal, MonthlyEvidence, SavingsProjectionError, project_savings_batch, project_savings_row,
};
use inventory_assessment::waste::wml02::{
    CheckId, Classification, MlEvidence, MlKind, NotAssessedReason, assess_batch,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn notebook(usage: Option<i128>) -> MlEvidence {
    MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some([8; 32]),
        committed_spend_usd_micros: Some(12_340_000),
        observed_usage_events: usage,
        lookback_hours: Some(744),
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
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: gross_usd_micros,
        },
    )?;
    Ok(Finding::new(
        check.finding_rule_id(),
        b"1",
        subject.as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
        envelope,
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
            CheckId::InactiveNotebook => "USE1-NotebookInstance:ml.t3.medium",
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
    // CUR2 amounts have ten decimal places; USD micros are 10^4 scaled units.
    let amount = format!("{}.{:010}", spend / 1_000_000, (spend % 1_000_000) * 10_000);
    let service = match check {
        CheckId::InactiveNotebook => "Amazon SageMaker",
        CheckId::UnusedProvisionedBedrockThroughput => "AmazonBedrock",
    };
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some(key.account.as_str()),
        usage_account: Some(key.account.as_str()),
        region: Some(key.region.as_str()),
        service: Some(service),
        usage: Some(usage),
        usage_start: Some(usage_start),
        usage_end: Some(usage_end),
        usage_amount: Some(usage_amount),
        amount: Some(amount.as_str()),
        currency: Some("USD"),
        resource_id: Some(key.id.as_str()),
        bedrock_model: None,
    };
    let file = BillFile::ingest("ml-monthly", &[row])
        .map_err(|_| SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    MonthlyEvidence::from_bill_line(&file, 0, check, finding)
}

fn ml_signal<'view>(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'view>,
    key: &ResourceKey,
    spend: i128,
    usage: Option<i128>,
    period: u64,
    evidence_byte: u8,
) -> MlSignal<'view> {
    // Invalid classifier quantities must reach the classifier, not fail while
    // constructing an otherwise unrelated monthly fixture.
    let monthly_spend = if spend > 0 { spend } else { 1_000_000 };
    let monthly = monthly_evidence(
        check,
        finding,
        key,
        monthly_spend,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-02-01T00:00:00Z",
    )
    .expect("valid source-bound monthly fixture");
    MlSignal {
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
            lookback_hours: Some(744),
            retention_guard: false,
        },
        monthly_evidence: Some(monthly),
        source: SOURCE,
        period: finding.finding().period(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
    }
}

fn project_observation(
    check: CheckId,
    kind: &str,
    subject: &str,
    finding_spend: u64,
    evidence_spend: i128,
    usage: Option<i128>,
    period: u64,
    evidence_byte: u8,
) -> Result<String, String> {
    let key = resource_key(kind, subject).map_err(|error| error.to_string())?;
    let finding = ml_finding(check, subject, finding_spend, evidence_byte, period)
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
        &keys[0],
        evidence_spend,
        usage,
        period,
        evidence_byte,
    );
    project_savings_row(&view, &safe, signal, 100).map_err(|error| error.to_string())
}

#[test]
fn external_consumer_only_receives_successfully_assessed_priced_items() {
    let first = assess_batch(&[(CheckId::InactiveNotebook, notebook(Some(0)))], 100);
    let bedrock_check = CheckId::UnusedProvisionedBedrockThroughput;
    let bedrock_evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some([7; 32]),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        lookback_hours: Some(744),
        retention_guard: false,
    };
    let bedrock_success = assess_batch(&[(bedrock_check, bedrock_evidence)], 100);
    assert_eq!(
        bedrock_success.items(),
        &[(
            bedrock_check,
            Classification::Priced {
                monthly_savings: 50_000_000,
            },
        )]
    );
    assert_eq!(
        bedrock_success.publication(),
        &[(bedrock_check, 50_000_000)]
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
        let rejected = assess_batch(&[(check, evidence)], 100);
        assert_eq!(rejected.items(), &[(check, expected)]);
        assert!(rejected.publication().is_empty());
    }
    assert_eq!(
        first.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::Priced {
                monthly_savings: 12_340_000,
            },
        )]
    );
    assert_eq!(
        first.publication(),
        &[(CheckId::InactiveNotebook, 12_340_000)]
    );

    let later = assess_batch(&[(CheckId::InactiveNotebook, notebook(None))], 100);
    assert_eq!(
        later.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
        )]
    );
    assert!(later.publication().is_empty());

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
    .expect("initial valid projection");
    assert!(valid.contains("12.340000"));

    let adverse = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        12_340_000,
        None,
        202602,
        24,
    )
    .expect_err("unknown usage must not reuse a prior success");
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
    .expect("new valid observation recovers projection");
    assert!(recovered.contains("12.340000"));

    for (period, evidence_byte) in [(202602, 26), (202603, 27)] {
        let repeat_adverse = project_observation(
            CheckId::InactiveNotebook,
            "AWS::SageMaker::NotebookInstance",
            "notebook-0abc1234",
            12_340_000,
            12_340_000,
            None,
            period,
            evidence_byte,
        )
        .expect_err("adverse evidence after recovery must not reuse publication");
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
    .expect_err("negative quantity cannot become savings");
    assert!(negative.contains("InvalidQuantity"), "{negative}");
}

#[test]
fn finding_bound_consumer_rejects_active_usage_for_both_checks() {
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
        let key = resource_key(kind, subject).expect("resource key");
        let finding = ml_finding(check, subject, spend as u64, evidence_byte, 202601)
            .expect("active finding");
        let findings = [&finding];
        let keys = [key];
        let view = ml_view(&findings, &keys).expect("active view");
        let safe = safe_ml_report(&view).expect("safe report");
        let signal = ml_signal(
            check,
            view.findings().next().expect("finding view"),
            &keys[0],
            spend,
            Some(1),
            202601,
            evidence_byte,
        );
        assert_eq!(
            project_savings_row(&view, &safe, signal, 100),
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
            project_savings_row(&view, &safe, zero_window, 100),
            Err(SavingsProjectionError::NotPriced(
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            )),
            "a zero-hour window cannot prove inactivity for {check:?}",
        );
    }
}

#[test]
fn bedrock_consumer_rejects_missing_usage_after_success_and_recovers() {
    let check = CheckId::UnusedProvisionedBedrockThroughput;
    let key = resource_key("AWS::Bedrock::ProvisionedThroughput", "bedrock-0abc1234")
        .expect("resource key");
    let finding =
        ml_finding(check, "bedrock-0abc1234", 50_000_000, 51, 202601).expect("Bedrock finding");
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys).expect("Bedrock view");
    let safe = safe_ml_report(&view).expect("safe report");
    let finding_view = view.findings().next().expect("finding view");
    let valid = ml_signal(
        check,
        finding_view,
        &keys[0],
        50_000_000,
        Some(0),
        202601,
        51,
    );

    let published = project_savings_row(&view, &safe, valid, 100).expect("valid Bedrock row");
    assert!(published.contains("50.000000"));

    let missing_usage = MlSignal {
        evidence: MlEvidence {
            observed_usage_events: None,
            ..valid.evidence
        },
        ..valid
    };
    assert_eq!(
        project_savings_row(&view, &safe, missing_usage, 100),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "missing Bedrock usage must reject publication immediately after success",
    );

    assert!(
        project_savings_row(&view, &safe, valid, 100).is_ok(),
        "a later valid Bedrock observation recovers through the consumer",
    );
}

#[test]
fn finding_bound_consumer_projects_notebook_and_bedrock() {
    let notebook_csv = project_observation(
        CheckId::InactiveNotebook,
        "AWS::SageMaker::NotebookInstance",
        "notebook-0abc1234",
        12_340_000,
        12_340_000,
        Some(0),
        202601,
        23,
    )
    .expect("notebook finding projection");
    assert_eq!(
        notebook_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,12.340000,USD,monthly,known\r\n")
    );

    let bedrock_csv = project_observation(
        CheckId::UnusedProvisionedBedrockThroughput,
        "AWS::Bedrock::ProvisionedThroughput",
        "bedrock-0abc1234",
        50_000_000,
        50_000_000,
        Some(0),
        202601,
        24,
    )
    .expect("Bedrock finding projection");
    assert_eq!(
        bedrock_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,50.000000,USD,monthly,known\r\n")
    );
}

#[test]
fn finding_bound_consumer_rejects_forged_bindings_and_quantities() {
    let check = CheckId::InactiveNotebook;
    let key = resource_key("AWS::SageMaker::NotebookInstance", "notebook-0abc1234")
        .expect("resource key");
    let finding = ml_finding(check, "notebook-0abc1234", 12_340_000, 23, 202601).expect("finding");
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys).expect("view");
    let safe = safe_ml_report(&view).expect("safe report");
    let finding_view = view.findings().next().expect("finding view");
    let valid = ml_signal(
        check,
        finding_view,
        &keys[0],
        12_340_000,
        Some(0),
        202601,
        23,
    );
    let initial = project_savings_row(&view, &safe, valid, 100);
    assert!(initial.is_ok());
    let stale_month = ml_finding(check, "notebook-0abc1234", 12_340_000, 23, 202602)
        .expect("stale-month finding");
    let stale_findings = [&stale_month];
    let stale_view = ml_view(&stale_findings, &keys).expect("stale-month view");
    let stale_finding_view = stale_view
        .findings()
        .next()
        .expect("stale-month finding view");
    assert_eq!(
        monthly_evidence(
            check,
            stale_finding_view,
            &keys[0],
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
        project_savings_row(&view, &safe, wrong_source, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_period = valid;
    wrong_period.period = 202602;
    assert_eq!(
        project_savings_row(&view, &safe, wrong_period, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_reference = valid;
    wrong_reference.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_reference, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_digest = valid;
    let mut mismatched_digest = *keys[0].digest().as_bytes();
    mismatched_digest[0] ^= 1;
    wrong_digest.evidence.deployed_resource_digest = Some(mismatched_digest);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_digest, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let recovered = project_savings_row(&view, &safe, valid, 100);
    assert!(recovered.is_ok());

    let mut wrong_quantity = valid;
    wrong_quantity.evidence.committed_spend_usd_micros = Some(12_340_001);
    assert_eq!(
        project_savings_row(&view, &safe, wrong_quantity, 100),
        Err(SavingsProjectionError::QuantityMismatch)
    );
    let mut hourly_without_monthly = valid;
    hourly_without_monthly.evidence.lookback_hours = Some(1);
    hourly_without_monthly.monthly_evidence = None;
    assert_eq!(
        project_savings_row(&view, &safe, hourly_without_monthly, 100),
        Err(SavingsProjectionError::MonthlyQuantityNotEstablished)
    );
    let mut distinct_monthly = valid;
    distinct_monthly.evidence.lookback_hours = Some(1);
    distinct_monthly.monthly_evidence = Some(
        monthly_evidence(
            check,
            finding_view,
            &keys[0],
            12_340_001,
            "0.5",
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
        )
        .expect("distinct full-month evidence"),
    );
    let distinct = project_savings_row(&view, &safe, distinct_monthly, 100)
        .expect("a true monthly amount may differ from lookback spend");
    assert!(distinct.contains("12.340001"), "{distinct}");

    let bedrock_key = resource_key("AWS::Bedrock::ProvisionedThroughput", "bedrock-0abc1234")
        .expect("Bedrock key");
    let bedrock_finding = ml_finding(
        CheckId::UnusedProvisionedBedrockThroughput,
        "bedrock-0abc1234",
        50_000_000,
        31,
        202601,
    )
    .expect("Bedrock finding");
    let bedrock_findings = [&bedrock_finding];
    let bedrock_keys = [bedrock_key];
    let wrong_region_key = ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-west-2").expect("region"),
        kind: Kind::parse("AWS::Bedrock::ProvisionedThroughput").expect("kind"),
        id: ResourceId::parse("bedrock-0abc1234").expect("resource id"),
    };
    let wrong_region_keys = [wrong_region_key];
    let wrong_region_view =
        ml_view(&bedrock_findings, &wrong_region_keys).expect("Bedrock view for region binding");
    let wrong_region_finding_view = wrong_region_view.findings().next().expect("finding view");
    assert_eq!(
        monthly_evidence_with_usage(
            CheckId::UnusedProvisionedBedrockThroughput,
            wrong_region_finding_view,
            &wrong_region_keys[0],
            50_000_000,
            "100",
            "USE1-ProvisionedModelUnits",
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );
    let bedrock_view = ml_view(&bedrock_findings, &bedrock_keys).expect("Bedrock view");
    let bedrock_finding_view = bedrock_view
        .findings()
        .next()
        .expect("Bedrock finding view");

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
                &bedrock_keys[0],
                50_000_000,
                "100",
                wrong_usage,
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z",
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    for wrong_usage in [
        "NotebookInstance:ml.t3.medium",
        "US-Wrong-NotebookInstance:ml.t3.medium",
        "USE1-NotebookInstance:ml.t3.medium-extra",
    ] {
        assert_eq!(
            monthly_evidence_with_usage(
                check,
                finding_view,
                &keys[0],
                12_340_000,
                "100",
                wrong_usage,
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z",
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    let stale_checksum = ml_finding(check, "notebook-0abc1234", 12_340_000, 32, 202601)
        .expect("same-month row with changed provenance finding");
    let stale_checksum_findings = [&stale_checksum];
    let stale_checksum_view =
        ml_view(&stale_checksum_findings, &keys).expect("same-month changed-provenance view");
    assert_eq!(
        monthly_evidence(
            check,
            stale_checksum_view.findings().next().expect("finding view"),
            &keys[0],
            12_340_000,
            "100",
            "2026-01-01T00:00:00Z",
            "2026-02-01T00:00:00Z",
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );

    let hourly = monthly_evidence(
        check,
        finding_view,
        &keys[0],
        12_340_000,
        "1",
        "2026-01-01T00:00:00Z",
        "2026-01-01T01:00:00Z",
    );
    assert_eq!(
        hourly,
        Err(SavingsProjectionError::MonthlyQuantityNotEstablished)
    );

    assert_eq!(
        project_savings_batch(&view, &safe, &[valid, valid], 100),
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
    // A deployed digest is global across check IDs, so changing only the check
    // cannot publish the same finding a second time.
    assert_eq!(
        project_savings_batch(&view, &safe, &[valid, cross_check], 100),
        Err(SavingsProjectionError::DuplicateBinding)
    );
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
        let assessment = assess_batch(rows, 100);
        assert_eq!(
            assessment.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
            )]
        );
        assert!(assessment.publication().is_empty());
    }
}

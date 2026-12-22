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
    CheckId, Classification, MlEvidence, MlKind, NotAssessedReason, assess_batch, classify,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

fn one<T>(values: &[T; 1]) -> &T {
    let [value] = values;
    value
}
macro_rules! assert_eq_result {
    ($left:expr, $right:expr, $message:expr $(, $argument:expr)* $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!($message, $($argument),*)).into());
        }
    }};
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!(
                "assertion failed: left={left:?}, right={right:?}"
            )).into());
        }
    }};
}
macro_rules! assert_result {
    ($condition:expr, $message:expr $(, $argument:expr)* $(,)?) => {{
        if !$condition {
            return Err(std::io::Error::other(format!($message, $($argument),*)).into());
        }
    }};
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(std::io::Error::other("assertion failed").into());
        }
    }};
}

fn notebook(usage: Option<i128>) -> MlEvidence {
    MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some([8; 32]),
        committed_spend_usd_micros: Some(12_340_000),
        observed_usage_events: usage,
        usage_deployed_resource_digest: Some([8; 32]),
        usage_lookback_hours: Some(744),
        usage_window_start: Some(1),
        usage_window_end: Some(745),
        spend_window_start: Some(1),
        spend_window_end: Some(745),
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
    ml_finding_for_account(
        "123456789012",
        check,
        subject,
        gross_usd_micros,
        evidence_byte,
        period,
    )
}

fn ml_finding_for_account(
    account: &str,
    check: CheckId,
    subject: &str,
    gross_usd_micros: u64,
    evidence_byte: u8,
    period: u64,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let scope = format!("aws/{account}");
    let context = EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?;
    let envelope = Envelope::new(
        context,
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

fn safe_ml_report<'data>(
    view: &AssessmentView<'data>,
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
    spend: i128,
    usage_amount: &str,
    interval: (&str, &str),
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    monthly_evidence_with_usage(
        check,
        finding,
        spend,
        usage_amount,
        (
            match check {
                CheckId::InactiveNotebook => "USE1-NotebookInstance:ml.t3.medium",
                CheckId::UnusedProvisionedBedrockThroughput => "USE1-ProvisionedModelUnits",
            },
            interval.0,
            interval.1,
        ),
    )
}

fn monthly_evidence_with_usage(
    check: CheckId,
    finding: inventory_assessment::evidence::view::FindingView<'_>,
    spend: i128,
    usage_amount: &str,
    usage_and_interval: (&str, &str, &str),
) -> Result<MonthlyEvidence, SavingsProjectionError> {
    let key = finding.resource();
    let major = spend
        .checked_div(1_000_000)
        .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    let minor = spend
        .checked_rem(1_000_000)
        .and_then(|minor| minor.checked_mul(10_000))
        .ok_or(SavingsProjectionError::MonthlyQuantityNotEstablished)?;
    let amount = format!("{major}.{minor:010}");
    let (usage, usage_start, usage_end) = usage_and_interval;
    let billing_period_start = usage_start;
    let service = match check {
        CheckId::InactiveNotebook => "Amazon SageMaker",
        CheckId::UnusedProvisionedBedrockThroughput => "AmazonBedrock",
    };
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some(billing_period_start),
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
    spend: i128,
    usage: Option<i128>,
) -> Result<MlSignal<'view>, Box<dyn std::error::Error>> {
    let period = finding.finding().period();
    let monthly_evidence = if spend > 0 {
        let year = period
            .checked_div(100)
            .and_then(|year| u16::try_from(year).ok())
            .filter(|year| (1..=9999).contains(year))
            .ok_or_else(|| std::io::Error::other("invalid finding year"))?;
        let month = period
            .checked_rem(100)
            .and_then(|month| u8::try_from(month).ok())
            .filter(|month| (1..=12).contains(month))
            .ok_or_else(|| std::io::Error::other("invalid finding month"))?;
        let (end_year, end_month) = if month == 12 {
            (
                year.checked_add(1)
                    .ok_or_else(|| std::io::Error::other("invalid next year"))?,
                1,
            )
        } else {
            (
                year,
                month
                    .checked_add(1)
                    .ok_or_else(|| std::io::Error::other("invalid next month"))?,
            )
        };
        let start = format!("{year:04}-{month:02}-01T00:00:00Z");
        let end = format!("{end_year:04}-{end_month:02}-01T00:00:00Z");
        Some(monthly_evidence(
            check,
            finding,
            spend,
            "1",
            (&start, &end),
        )?)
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
            deployed_resource_digest: Some(*finding.resource().digest().as_bytes()),
            committed_spend_usd_micros: Some(spend),
            observed_usage_events: usage,
            usage_deployed_resource_digest: Some(*finding.resource().digest().as_bytes()),
            usage_lookback_hours: Some(744),
            usage_window_start: Some(1),
            usage_window_end: Some(745),
            spend_window_start: Some(1),
            spend_window_end: Some(745),
            lookback_hours: Some(744),
            retention_guard: false,
        },
        monthly_evidence,
        source: finding.finding().evidence_source(),
        period,
        evidence_reference: finding.finding().selected_provenance().evidence_reference(),
    })
}

struct ProjectionObservation<'a> {
    check: CheckId,
    kind: &'a str,
    subject: &'a str,
    finding_spend: u64,
    evidence_spend: i128,
    usage: Option<i128>,
    period: u64,
    evidence_byte: u8,
}

fn project_observation(observation: ProjectionObservation<'_>) -> Result<String, String> {
    let ProjectionObservation {
        check,
        kind,
        subject,
        finding_spend,
        evidence_spend,
        usage,
        period,
        evidence_byte,
    } = observation;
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
    let signal =
        ml_signal(check, finding_view, evidence_spend, usage).map_err(|error| error.to_string())?;
    project_savings_row(&view, &safe, signal, 100).map_err(|error| error.to_string())
}

#[test]
fn external_consumer_only_receives_nonfinancial_candidates()
-> Result<(), Box<dyn std::error::Error>> {
    let first = assess_batch(&[(CheckId::InactiveNotebook, notebook(Some(0)))], 100);
    let bedrock_check = CheckId::UnusedProvisionedBedrockThroughput;
    let bedrock_evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some([7; 32]),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some([7; 32]),
        usage_lookback_hours: Some(744),
        usage_window_start: Some(1),
        usage_window_end: Some(745),
        spend_window_start: Some(1),
        spend_window_end: Some(745),
        lookback_hours: Some(744),
        retention_guard: false,
    };
    let bedrock_success = assess_batch(&[(bedrock_check, bedrock_evidence)], 100);
    assert_eq_result!(
        bedrock_success.items(),
        &[(
            bedrock_check,
            Classification::Candidate {
                lookback_spend_usd_micros: 50_000_000,
            },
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
        let rejected = assess_batch(&[(check, evidence)], 100);
        assert_eq_result!(rejected.items(), &[(check, expected)]);
    }
    assert_eq_result!(
        first.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::Candidate {
                lookback_spend_usd_micros: 12_340_000,
            },
        )]
    );

    let later = assess_batch(&[(CheckId::InactiveNotebook, notebook(None))], 100);
    let later_item = later
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("missing assessed item"))?;
    assert_eq_result!(
        later.items(),
        &[(
            CheckId::InactiveNotebook,
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
        )]
    );
    assert_result!(matches!(later_item.1, Classification::NotAssessed(_)));

    let valid = project_observation(ProjectionObservation {
        check: CheckId::InactiveNotebook,
        kind: "AWS::SageMaker::NotebookInstance",
        subject: "notebook-0abc1234",
        finding_spend: 12_340_000,
        evidence_spend: 12_340_000,
        usage: Some(0),
        period: 202601,
        evidence_byte: 23,
    })
    .map_err(std::io::Error::other)?;
    assert_result!(valid.ends_with(",,USD,monthly,unknown\r\n"), "{valid}");

    let adverse = project_observation(ProjectionObservation {
        check: CheckId::InactiveNotebook,
        kind: "AWS::SageMaker::NotebookInstance",
        subject: "notebook-0abc1234",
        finding_spend: 12_340_000,
        evidence_spend: 12_340_000,
        usage: None,
        period: 202602,
        evidence_byte: 24,
    })
    .err()
    .ok_or_else(|| std::io::Error::other("unknown usage must not reuse a prior success"))?;
    assert_result!(adverse.contains("MissingUsageObservation"), "{adverse}");

    let recovered = project_observation(ProjectionObservation {
        check: CheckId::InactiveNotebook,
        kind: "AWS::SageMaker::NotebookInstance",
        subject: "notebook-0abc1234",
        finding_spend: 12_340_000,
        evidence_spend: 12_340_000,
        usage: Some(0),
        period: 202601,
        evidence_byte: 25,
    })
    .map_err(std::io::Error::other)?;
    assert_eq_result!(recovered, valid);

    for (period, evidence_byte) in [(202602, 26), (202603, 27)] {
        let repeat_adverse = project_observation(ProjectionObservation {
            check: CheckId::InactiveNotebook,
            kind: "AWS::SageMaker::NotebookInstance",
            subject: "notebook-0abc1234",
            finding_spend: 12_340_000,
            evidence_spend: 12_340_000,
            usage: None,
            period,
            evidence_byte,
        })
        .err()
        .ok_or_else(|| std::io::Error::other("adverse evidence reused publication"))?;
        assert_result!(
            repeat_adverse.contains("MissingUsageObservation"),
            "{repeat_adverse}"
        );
    }

    let negative = project_observation(ProjectionObservation {
        check: CheckId::InactiveNotebook,
        kind: "AWS::SageMaker::NotebookInstance",
        subject: "notebook-0abc1234",
        finding_spend: 12_340_000,
        evidence_spend: -1,
        usage: Some(0),
        period: 202601,
        evidence_byte: 28,
    })
    .err()
    .ok_or_else(|| std::io::Error::other("negative quantity was accepted"))?;
    assert_result!(negative.contains("InvalidQuantity"), "{negative}");
    Ok(())
}

#[test]
fn monthly_evidence_rejects_nonintegral_usd_micro_rate() -> Result<(), Box<dyn std::error::Error>> {
    let check = CheckId::InactiveNotebook;
    let key = resource_key("AWS::SageMaker::NotebookInstance", "notebook-rate-0abc1234")?;
    let finding = ml_finding(check, "notebook-rate-0abc1234", 1_000_000, 61, 202601)?;
    let findings = [&finding];
    let keys = [key];
    let view = ml_view(&findings, &keys)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("monthly rate fixture finding missing"))?;

    let error = monthly_evidence(
        check,
        finding_view,
        1_000_000,
        "3",
        ("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
    )
    .err()
    .ok_or_else(|| std::io::Error::other("fractional USD-micro rate was accepted"))?;
    assert_eq_result!(error, SavingsProjectionError::MonthlyQuantityNotEstablished);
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
        "111111111111",
        bedrock_check,
        "bedrock-mixed-0abc1234",
        50_000_000,
        71,
        202601,
    )?;
    let notebook_finding = ml_finding_for_account(
        "222222222222",
        notebook_check,
        "notebook-mixed-0abc1234",
        12_340_000,
        72,
        202601,
    )?;
    let findings = [&bedrock_finding, &notebook_finding];
    let keys = [bedrock_key, notebook_key];
    let view = ml_view(&findings, &keys)?;
    let safe = safe_ml_report(&view)?;
    assert_eq_result!(view.findings().count(), 2);
    let selected = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == notebook_check.finding_rule_id())
        .ok_or_else(|| std::io::Error::other("selected notebook finding is missing"))?;
    assert_eq_result!(selected.finding(), &notebook_finding);
    let signal = ml_signal(notebook_check, selected, 12_340_000, Some(0))?;
    let output = project_savings_row(&view, &safe, signal, 100)?;
    assert_eq_result!(output.matches("\r\n").count(), 2);
    assert_result!(
        output.ends_with("222222222222,,USD,monthly,unknown\r\n"),
        "{output}"
    );
    assert_result!(!output.contains("111111111111"), "{output}");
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
            spend,
            Some(1),
        )?;
        assert_eq_result!(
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
        assert_eq_result!(
            project_savings_row(&view, &safe, zero_window, 100),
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
    let valid = ml_signal(check, finding_view, 50_000_000, Some(0))?;

    let published = project_savings_row(&view, &safe, valid, 100)?;
    assert_result!(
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
    assert_eq_result!(
        project_savings_row(&view, &safe, mismatched_resource, 100),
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
    assert_eq_result!(
        project_savings_row(&view, &safe, missing_usage_identity, 100),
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
    assert_eq_result!(
        project_savings_row(&view, &safe, mismatched_window, 100),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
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
    assert_eq_result!(
        project_savings_row(&view, &safe, incomplete_usage_window, 100),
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
    assert_eq_result!(
        project_savings_row(&view, &safe, incomplete_spend_window, 100),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "incomplete spend interval must not publish",
    );

    assert_eq_result!(
        project_savings_row(&view, &safe, missing_usage, 100),
        Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        )),
        "missing Bedrock usage must not publish after prior success",
    );

    let recovered = project_savings_row(&view, &safe, valid, 100)?;
    assert_eq_result!(recovered, published);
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
        const THRESHOLD: i128 = 100;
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
            spend,
            Some(usage),
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;

        let actual = project_savings_row(&view, &safe, signal, THRESHOLD);
        if usage > 0 {
            prop_assert_eq!(
                actual,
                Err(SavingsProjectionError::NotPriced(Classification::NotEligible)),
            );
        } else if spend >= THRESHOLD {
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
fn public_consumer_preserves_inclusive_threshold_for_both_checks()
-> Result<(), Box<dyn std::error::Error>> {
    for (check, kind, subject, evidence_byte) in [
        (
            CheckId::InactiveNotebook,
            "AWS::SageMaker::NotebookInstance",
            "notebook-threshold-0abc1234",
            63,
        ),
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            "AWS::Bedrock::ProvisionedThroughput",
            "bedrock-threshold-0abc1234",
            64,
        ),
    ] {
        for (spend, expected) in [
            (99, Classification::BelowThreshold { delta: 99 }),
            (
                100,
                Classification::Candidate {
                    lookback_spend_usd_micros: 100,
                },
            ),
            (
                101,
                Classification::Candidate {
                    lookback_spend_usd_micros: 101,
                },
            ),
        ] {
            let key = resource_key(kind, subject)?;
            let finding = ml_finding(check, subject, spend, evidence_byte, 202601)?;
            let findings = [&finding];
            let keys = [key];
            let view = ml_view(&findings, &keys)?;
            let safe = safe_ml_report(&view)?;
            let finding_view = view
                .findings()
                .next()
                .ok_or_else(|| std::io::Error::other("threshold finding view missing"))?;
            assert_eq_result!(finding_view.resource().id.as_str(), subject);
            let signal = ml_signal(check, finding_view, i128::from(spend), Some(0))?;
            assert_eq_result!(classify(check, signal.evidence, 100), expected);
            match expected {
                Classification::BelowThreshold { .. } => assert_eq_result!(
                    project_savings_row(&view, &safe, signal, 100),
                    Err(SavingsProjectionError::NotPriced(expected)),
                ),
                Classification::Candidate { .. } => assert_result!(
                    project_savings_row(&view, &safe, signal, 100).is_ok(),
                    "candidate spend {spend} must publish for {check:?}",
                ),
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}

#[test]
fn finding_bound_consumer_reports_unknown_coverage_without_authoritative_lookback_evidence()
-> Result<(), Box<dyn std::error::Error>> {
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
        let result = project_observation(ProjectionObservation {
            check,
            kind,
            subject,
            finding_spend: spend,
            evidence_spend: i128::from(spend),
            usage: Some(0),
            period: 202601,
            evidence_byte,
        });
        assert_result!(
            result
                .as_ref()
                .is_ok_and(|csv| csv.ends_with(",,USD,monthly,unknown\r\n")),
            "unauthenticated lookback coverage leaves savings unpublished for {check:?}: {result:?}",
        );
    }
    Ok(())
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
    let valid = ml_signal(check, finding_view, 12_340_000, Some(0))
        .map_err(|error| std::io::Error::other(format!("monthly evidence: {error:?}")))?;
    let initial = project_savings_row(&view, &safe, valid, 100)?;
    assert_result!(initial.ends_with(",,USD,monthly,unknown\r\n"), "{initial}");
    let stale_month = ml_finding(check, "notebook-0abc1234", 12_340_000, 23, 202602)?;
    let stale_findings = [&stale_month];
    let stale_view = ml_view(&stale_findings, &keys)?;
    let stale_finding_view = stale_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("stale-month finding view missing"))?;
    assert_eq_result!(
        monthly_evidence(
            check,
            stale_finding_view,
            12_340_000,
            "100",
            ("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );

    let mut wrong_source = valid;
    wrong_source.source = b"cur://other";
    assert_eq_result!(
        project_savings_row(&view, &safe, wrong_source, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_period = valid;
    wrong_period.period = 202602;
    assert_eq_result!(
        project_savings_row(&view, &safe, wrong_period, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_reference = valid;
    wrong_reference.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    assert_eq_result!(
        project_savings_row(&view, &safe, wrong_reference, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let mut wrong_digest = valid;
    let mut mismatched_digest = *one(&keys).digest().as_bytes();
    let [first, ..] = &mut mismatched_digest;
    *first ^= 1;
    wrong_digest.evidence.deployed_resource_digest = Some(mismatched_digest);
    assert_eq_result!(
        project_savings_row(&view, &safe, wrong_digest, 100),
        Err(SavingsProjectionError::EvidenceBindingMismatch)
    );
    let recovered = project_savings_row(&view, &safe, valid, 100)?;
    assert_eq_result!(recovered, initial);

    let mut wrong_quantity = valid;
    wrong_quantity.evidence.committed_spend_usd_micros = Some(12_340_001);
    assert_eq_result!(
        project_savings_row(&view, &safe, wrong_quantity, 100),
        Err(SavingsProjectionError::QuantityMismatch)
    );
    let mut hourly_without_monthly = valid;
    hourly_without_monthly.evidence.lookback_hours = Some(1);
    hourly_without_monthly.evidence.usage_lookback_hours = Some(1);
    hourly_without_monthly.evidence.usage_window_start = Some(1);
    hourly_without_monthly.evidence.usage_window_end = Some(2);
    hourly_without_monthly.evidence.spend_window_start = Some(1);
    hourly_without_monthly.evidence.spend_window_end = Some(2);
    hourly_without_monthly.monthly_evidence = None;
    assert_eq_result!(
        project_savings_row(&view, &safe, hourly_without_monthly, 100),
        Err(SavingsProjectionError::MonthlyQuantityNotEstablished)
    );
    let mut distinct_monthly = valid;
    distinct_monthly.evidence.lookback_hours = Some(1);
    distinct_monthly.monthly_evidence = Some(monthly_evidence(
        check,
        finding_view,
        12_340_001,
        "0.5",
        ("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
    )?);
    assert_eq_result!(
        project_savings_row(&view, &safe, distinct_monthly, 100)?,
        initial,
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
    assert_eq_result!(
        monthly_evidence_with_usage(
            CheckId::UnusedProvisionedBedrockThroughput,
            wrong_region_finding_view,
            50_000_000,
            "100",
            (
                "USE1-ProvisionedModelUnits",
                "2026-01-01T00:00:00Z",
                "2026-02-01T00:00:00Z"
            ),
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
        assert_eq_result!(
            monthly_evidence_with_usage(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_finding_view,
                50_000_000,
                "100",
                (wrong_usage, "2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    for wrong_usage in [
        "NotebookInstance:ml.t3.medium",
        "US-Wrong-NotebookInstance:ml.t3.medium",
        "USE1-NotebookInstance:ml.t3.medium-extra",
    ] {
        assert_eq_result!(
            monthly_evidence_with_usage(
                check,
                finding_view,
                12_340_000,
                "100",
                (wrong_usage, "2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
            ),
            Err(SavingsProjectionError::EvidenceBindingMismatch),
        );
    }
    let stale_checksum = ml_finding(check, "notebook-0abc1234", 12_340_000, 32, 202601)?;
    let stale_checksum_findings = [&stale_checksum];
    let stale_checksum_view = ml_view(&stale_checksum_findings, &keys)?;
    assert_eq_result!(
        monthly_evidence(
            check,
            stale_checksum_view
                .findings()
                .next()
                .ok_or_else(|| std::io::Error::other("stale-checksum finding view missing"))?,
            12_340_000,
            "100",
            ("2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
        ),
        Err(SavingsProjectionError::EvidenceBindingMismatch),
    );

    assert_result!(matches!(
        monthly_evidence(
            check,
            finding_view,
            12_340_000,
            "1",
            ("2026-01-01T00:00:00Z", "2026-01-01T01:00:00Z"),
        ),
        Err(SavingsProjectionError::MonthlyQuantityNotEstablished)
    ));

    assert_eq_result!(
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
    assert_eq_result!(
        project_savings_batch(&view, &safe, &[valid, cross_check], 100),
        Err(SavingsProjectionError::DuplicateBinding)
    );
    Ok(())
}

#[test]
fn external_consumer_gets_fail_closed_conflict_for_both_orders()
-> Result<(), Box<dyn std::error::Error>> {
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
        assert_eq_result!(
            assessment.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
            )]
        );
        assert_result!(
            assessment
                .items()
                .iter()
                .all(|(_, result)| !matches!(result, Classification::Candidate { .. }))
        );
    }
    Ok(())
}

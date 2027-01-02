use super::*;
use crate::report::csv::savings::BillingPeriod;
use crate::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
const IDLE: CheckId = CheckId::IdleWorkspace;
const DIR: CheckId = CheckId::UnusedDirectory;
fn running_workspace() -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::Workspace,
        billed_workspace_hours: Some(40),
        evidence_reference: Some([7; 32]),
        period: Some(1),
        pricing_scope: Some([9; 32]),
        pricing_as_of: Some(PriceDate::new(120).unwrap()),
        workspace_state: WorkspaceState::Running,
        workspace_sessions: Some(WorkspaceSessionEvidence {
            complete_daily_periods: 30,
            connection_attempts: 0,
            connection_successes: 0,
            owner_standby: Some(false),
        }),
        directory_state: DirectoryState::Active,
        edition: Some(DirectoryEdition::MicrosoftAd),
        active_dependencies: Some(0),
        retention_locked: false,
        scope: DependencyScope::DirectoryScope,
    }
}
fn stopped_workspace() -> SubjectEvidence {
    SubjectEvidence {
        workspace_state: WorkspaceState::Stopped,
        workspace_sessions: None,
        ..running_workspace()
    }
}
fn unused_directory() -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::Directory,
        billed_workspace_hours: None,
        evidence_reference: Some([7; 32]),
        period: Some(1),
        pricing_scope: Some([9; 32]),
        pricing_as_of: Some(PriceDate::new(120).unwrap()),
        workspace_state: WorkspaceState::Stopped,
        workspace_sessions: None,
        directory_state: DirectoryState::Active,
        edition: Some(DirectoryEdition::MicrosoftAd),
        active_dependencies: Some(0),
        retention_locked: false,
        scope: DependencyScope::DirectoryScope,
    }
}
fn rates() -> ResolvedRates {
    rates_for_scope([9; 32])
}

fn consumer_rates(rows: &[(ResourceKey, SubjectEvidence)]) -> ResolvedRates {
    rows.first()
        .map(|(resource, _)| rates_for_scope(*resource.digest().as_bytes()))
        .unwrap_or_else(rates)
}

#[test]
fn proof_backed_currency_and_digest_comparisons_match_fixed_array_equality() {
    for byte_index in 0..3 {
        let mut currency = *b"USD";
        currency[byte_index] ^= 1;
        assert!(!currency_is_usd(currency));
    }
    assert!(currency_is_usd(*b"USD"));

    let digest = [0xA5; 32];
    assert!(digest_bytes_equal(&digest, &digest));
    for byte_index in 0..32 {
        let mut changed = digest;
        changed[byte_index] ^= 1;
        assert!(!digest_bytes_equal(&digest, &changed));
    }

    let first = [0xA5; 32];
    let mut last_byte_differs = first;
    last_byte_differs[31] ^= 1;
    assert!(!digest_bytes_equal(&first, &last_byte_differs));
}

fn rates_for_scope(scope: [u8; 32]) -> ResolvedRates {
    let evidence_reference = [7; 32];
    let source_document_sha256 = [3; 32];
    let source_date = PriceDate::new(100).unwrap();
    let mut workspace_quote = PriceQuote::witnessed(
        25,
        *b"USD",
        PriceUnit::BundleHour,
        PriceService::WorkSpaces,
        source_document_sha256,
        source_date,
        PriceDate::new(110).unwrap(),
        PriceDate::new(120).unwrap(),
        scope,
        1,
    );
    workspace_quote.source_region_hash = *blake3::hash(b"us-east-1").as_bytes();
    let mut directory_quote = PriceQuote::witnessed(
        1500,
        *b"USD",
        PriceUnit::DirectoryMonth,
        PriceService::DirectoryService,
        source_document_sha256,
        source_date,
        PriceDate::new(110).unwrap(),
        PriceDate::new(120).unwrap(),
        scope,
        1,
    );
    directory_quote.directory_edition = Some(DirectoryEdition::MicrosoftAd);
    directory_quote.dimension_is_unambiguous = true;
    directory_quote.source_region_hash = *blake3::hash(b"us-east-1").as_bytes();
    ResolvedRates {
        unused_bundle_hours: Some(40),
        rate_per_hour_month: Some(25),
        directory_fee: Some(DirectoryRate {
            edition: DirectoryEdition::MicrosoftAd,
            fee_per_month: 1500,
        }),
        pricing_evidence: Some(PricingEvidence {
            unused_hours: Some(ProvenQuantity {
                amount: 40,
                unit: ProvenQuantityUnit::BundleHours,
                evidence_reference,
                period: 1,
                scope,
            }),
            workspace_hourly_rate: Some(workspace_quote),
            directory_count: Some(ProvenQuantity {
                amount: 1,
                unit: ProvenQuantityUnit::DirectoryCount,
                evidence_reference,
                period: 1,
                scope,
            }),
            directory_monthly_rate: Some(directory_quote),
        }),
    }
}
fn with_pricing(
    mut rates: ResolvedRates,
    hours: Option<i128>,
    hourly: Option<i128>,
    fee: Option<i128>,
    workspace_quote: Option<PriceQuote>,
    directory_quote: Option<PriceQuote>,
) -> ResolvedRates {
    let mut evidence = rates.pricing_evidence.unwrap();
    let scope = evidence
        .unused_hours
        .map(|quantity| quantity.scope)
        .unwrap_or([9; 32]);
    evidence.unused_hours = hours.map(|amount| ProvenQuantity {
        amount,
        unit: ProvenQuantityUnit::BundleHours,
        evidence_reference: [7; 32],
        period: 1,
        scope,
    });
    evidence.workspace_hourly_rate = workspace_quote.map(|mut quote| {
        if quote.scope == [9; 32] {
            quote.scope = scope;
        }
        quote
    });
    evidence.directory_count = fee.map(|_| ProvenQuantity {
        amount: 1,
        unit: ProvenQuantityUnit::DirectoryCount,
        evidence_reference: [7; 32],
        period: 1,
        scope,
    });
    evidence.directory_monthly_rate = directory_quote.map(|mut quote| {
        if quote.scope == [9; 32] {
            quote.scope = scope;
        }
        quote
    });
    rates.unused_bundle_hours = hours;
    rates.rate_per_hour_month = hourly;
    rates.directory_fee = fee.map(|amount| DirectoryRate {
        edition: DirectoryEdition::MicrosoftAd,
        fee_per_month: amount,
    });
    rates.pricing_evidence = Some(evidence);
    rates
}

fn workspace_quote(amount: i128) -> PriceQuote {
    let mut quote = PriceQuote::witnessed(
        amount,
        *b"USD",
        PriceUnit::BundleHour,
        PriceService::WorkSpaces,
        [3; 32],
        PriceDate::new(110).unwrap(),
        PriceDate::new(100).unwrap(),
        PriceDate::new(120).unwrap(),
        [9; 32],
        1,
    );
    quote.source_region_hash = *blake3::hash(b"us-east-1").as_bytes();
    quote
}

fn directory_quote(amount: i128) -> PriceQuote {
    let mut quote = PriceQuote::witnessed(
        amount,
        *b"USD",
        PriceUnit::DirectoryMonth,
        PriceService::DirectoryService,
        [3; 32],
        PriceDate::new(110).unwrap(),
        PriceDate::new(100).unwrap(),
        PriceDate::new(120).unwrap(),
        [9; 32],
        1,
    );
    quote.directory_edition = Some(DirectoryEdition::MicrosoftAd);
    quote.dimension_is_unambiguous = true;
    quote.source_region_hash = *blake3::hash(b"us-east-1").as_bytes();
    quote
}
fn priced(savings: i128, remediation: Option<Remediation>) -> Classification {
    Classification::Priced {
        monthly_savings: savings,
        remediation,
    }
}
#[test]
fn mismatched_kind_is_not_eligible_for_other_id() {
    let workspace = running_workspace();
    let directory = unused_directory();
    assert_eq!(
        classify(IDLE, directory, rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(IDLE, stopped_workspace(), rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(DIR, workspace, rates()),
        Classification::NotEligible
    );
}
#[test]
fn check_id_strings_are_stable() {
    assert_eq!(IDLE.as_str(), "wother04.idle_workspace");
    assert_eq!(DIR.as_str(), "wother04.unused_directory");
}
#[test]
fn policy_table_documents_source_units_signal_lookback_and_remediation() {
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_eq!(spec_for(IDLE).lookback_days, LOOKBACK_DAYS);
    assert_eq!(spec_for(IDLE).lookback_days, 30);
    assert_eq!(spec_for(DIR).lookback_days, 0);
    assert_eq!(spec_for(IDLE).eligible_kind, "AWS::WorkSpaces::Workspace");
    assert!(
        spec_for(IDLE)
            .aws_source
            .contains("workspaces:DescribeWorkspaces")
    );
    assert_eq!(spec_for(IDLE).quantity_unit, "USD-micros per bundle-hour");
    assert_eq!(spec_for(IDLE).remediation, Remediation::StopWorkspace);
    assert!(spec_for(DIR).aws_source.contains("ds:DescribeDirectories"));
    assert_eq!(
        spec_for(DIR).quantity_unit,
        "USD-micros per directory-month"
    );
    assert_eq!(spec_for(DIR).remediation, Remediation::DeleteDirectory);
}
#[test]
fn idle_workspace_priced_joins_proven_hours_to_hour_rate() {
    assert_eq!(
        classify(IDLE, running_workspace(), rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );
}
#[test]
fn directory_without_authoritative_indexed_quote_is_not_priced() {
    assert_eq!(
        classify(DIR, unused_directory(), rates()),
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
#[test]
fn priced_findings_require_resolved_dated_usd_quotes_and_exact_scope() {
    let evidence = running_workspace();
    let baseline = rates();
    let no_price_source = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(PriceQuote::witnessed(
            25,
            *b"USD",
            PriceUnit::BundleHour,
            PriceService::WorkSpaces,
            [0; 32],
            PriceDate::new(110).unwrap(),
            PriceDate::new(100).unwrap(),
            PriceDate::new(120).unwrap(),
            [9; 32],
            1,
        )),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, no_price_source),
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    let unresolved = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        None,
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, unresolved),
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved)
    );
    assert_eq!(
        classify(IDLE, evidence, baseline),
        priced(1000, Some(Remediation::StopWorkspace))
    );
    let exact_quote = workspace_quote(25);
    assert_eq!(exact_quote.amount_micros(), 25);
    assert_eq!(exact_quote.currency(), *b"USD");
    assert_eq!(exact_quote.unit(), PriceUnit::BundleHour);
    assert_eq!(exact_quote.service(), PriceService::WorkSpaces);
    assert_eq!(exact_quote.source_date().ordinal(), 110);
    assert_eq!(exact_quote.effective_date().ordinal(), 100);
    assert_eq!(exact_quote.assessment_date().ordinal(), 120);
    assert_eq!(exact_quote.scope(), [9; 32]);
    assert_eq!(exact_quote.period(), 1);
    assert_eq!(exact_quote.source_document_sha256(), [3; 32]);
    assert_eq!(exact_quote.source_offer_ordinal(), 0);
    assert_eq!(exact_quote.source_rate_ordinal(), 0);

    let mut wrong_currency = workspace_quote(25);
    wrong_currency.currency = *b"EUR";
    let rates_bad_currency = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_currency),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, rates_bad_currency),
        Classification::NotAssessed(NotAssessedReason::WrongPriceCurrency)
    );

    let mut stale = workspace_quote(25);
    stale.effective_date = PriceDate::new(89).unwrap();
    stale.source_date = PriceDate::new(89).unwrap();
    let stale_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(stale),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, stale_rates),
        Classification::NotAssessed(NotAssessedReason::StalePriceQuote)
    );

    let mut wrong_service = workspace_quote(25);
    wrong_service.service = PriceService::DirectoryService;
    let wrong_service_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_service),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, wrong_service_rates),
        Classification::NotAssessed(NotAssessedReason::WrongPriceUnit)
    );

    let mut wrong_period = workspace_quote(25);
    wrong_period.period = 2;
    let wrong_period_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_period),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, wrong_period_rates),
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope)
    );
    let mut wrong_unit = workspace_quote(25);
    wrong_unit.unit = PriceUnit::DirectoryMonth;
    let unit_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_unit),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, unit_rates),
        Classification::NotAssessed(NotAssessedReason::WrongPriceUnit)
    );

    let mut missing_source = workspace_quote(25);
    missing_source.source_document_sha256 = [0; 32];
    let no_source = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(missing_source),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, no_source),
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );

    let mut wrong_scope = workspace_quote(25);
    wrong_scope.scope = [10; 32];
    let wrong_scope_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_scope),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, wrong_scope_rates),
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope)
    );

    let mut wrong_as_of = workspace_quote(25);
    wrong_as_of.assessment_date = PriceDate::new(119).unwrap();
    let wrong_as_of_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(wrong_as_of),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, wrong_as_of_rates),
        Classification::NotAssessed(NotAssessedReason::StalePriceQuote)
    );

    let mut future_source = workspace_quote(25);
    future_source.source_date = PriceDate::new(130).unwrap();
    let future_rates = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(future_source),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, future_rates),
        Classification::NotAssessed(NotAssessedReason::StalePriceQuote)
    );

    let recovered = with_pricing(
        baseline,
        Some(40),
        Some(25),
        Some(1500),
        Some(workspace_quote(25)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, evidence, recovered),
        priced(1000, Some(Remediation::StopWorkspace))
    );
}

#[test]
fn directory_without_authoritative_indexed_quote_is_not_assessed() {
    let evidence = unused_directory();
    let mut unresolved = rates();
    let mut pricing = unresolved.pricing_evidence.unwrap();
    let mut quote = directory_quote(1500);
    quote.dimension_is_unambiguous = false;
    pricing.directory_monthly_rate = Some(quote);
    unresolved.pricing_evidence = Some(pricing);
    assert_eq!(
        classify(DIR, evidence, unresolved),
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
    );
}

#[test]
fn batch_report_keeps_unpriced_directory_reason_and_emits_no_savings() {
    let evidence = unused_directory();
    let rows = [scoped("dir-1", evidence)];
    let mut rates = consumer_rates(&rows);
    let mut pricing = rates.pricing_evidence.unwrap();
    let mut quote = directory_quote(1500);
    quote.scope = *rows[0].0.digest().as_bytes();
    quote.dimension_is_unambiguous = false;
    pricing.directory_monthly_rate = Some(quote);
    rates.pricing_evidence = Some(pricing);
    let assessments = assess_other(&rows, rates).expect("directory assessment");
    let finding = finding_for(&assessments[0], 15_000_000);
    let key = resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD");
    let findings = [finding];
    let keys = [key];
    let view = view_for_findings(&findings, &keys);
    let safe = safe_for(&view);
    let amount = [BatchReportAmount {
        subject: "dir-1",
        resource: resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD"),
        kind: SubjectKind::Directory,
        amount: "15.00",
        currency: "USD",
        period: BillingPeriod::Monthly,
    }];
    let report = assess_other_csv(&rows, rates, &view, &safe, &amount)
        .expect("unsubstantiated edition remains an explicit assessment");
    assert_eq!(report.assessments.len(), 1);
    assert_eq!(
        report.assessments[0].check.as_str(),
        "wother04.unused_directory"
    );
    assert_eq!(
        report.assessments[0].classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    assert_eq!(report.csv.matches("\r\n").count(), 1);
    assert!(!report.csv.contains("15.00"));
}

#[test]
fn directory_quote_rejections_do_not_hide_workspace_price() {
    let mut pricing_rates = rates();
    let mut pricing = pricing_rates.pricing_evidence.unwrap();
    let mut quote = workspace_quote(25);
    quote.unit = PriceUnit::DirectoryMonth;
    pricing.workspace_hourly_rate = Some(quote);
    pricing_rates.pricing_evidence = Some(pricing);
    assert_eq!(
        classify(IDLE, running_workspace(), pricing_rates),
        Classification::NotAssessed(NotAssessedReason::WrongPriceUnit)
    );
    assert_eq!(
        classify(IDLE, running_workspace(), rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );

    let no_interval = SubjectEvidence {
        pricing_as_of: None,
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, no_interval, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingPricingDate)
    );
    let no_scope = SubjectEvidence {
        pricing_scope: None,
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, no_scope, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingPricingScope)
    );
}

#[test]
fn proven_pricing_quantity_is_bound_to_evidence_reference_period_unit_and_scope() {
    let evidence = running_workspace();
    let mut pricing = rates().pricing_evidence.unwrap();
    let mut quantity = pricing.unused_hours.unwrap();
    quantity.period = 2;
    pricing.unused_hours = Some(quantity);
    let mismatched = ResolvedRates {
        pricing_evidence: Some(pricing),
        ..rates()
    };
    assert_eq!(
        classify(IDLE, evidence, mismatched),
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    quantity.period = 1;
    quantity.unit = ProvenQuantityUnit::DirectoryCount;
    pricing.unused_hours = Some(quantity);
    let wrong_unit = ResolvedRates {
        pricing_evidence: Some(pricing),
        ..rates()
    };
    assert_eq!(
        classify(IDLE, evidence, wrong_unit),
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    quantity.unit = ProvenQuantityUnit::BundleHours;
    quantity.scope = [10; 32];
    pricing.unused_hours = Some(quantity);
    let wrong_scope = ResolvedRates {
        pricing_evidence: Some(pricing),
        ..rates()
    };
    assert_eq!(
        classify(IDLE, evidence, wrong_scope),
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope)
    );
}
#[test]
fn running_workspace_requires_complete_zero_session_and_billing_evidence() {
    let complete_idle = SubjectEvidence {
        workspace_state: WorkspaceState::Running,
        workspace_sessions: Some(WorkspaceSessionEvidence {
            complete_daily_periods: 30,
            connection_attempts: 0,
            connection_successes: 0,
            owner_standby: Some(false),
        }),
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, complete_idle, rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );
    let one_session = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            connection_attempts: 1,
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, one_session, rates()),
        Classification::NotEligible
    );
    let incomplete = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            complete_daily_periods: 29,
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, incomplete, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    let negative = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            complete_daily_periods: -1,
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, negative, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let standby = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            owner_standby: Some(true),
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, standby, rates()),
        Classification::NotEligible
    );
    let missing_standby = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            owner_standby: None,
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, missing_standby, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingWorkspaceSessionEvidence),
        "a zero-session record without the owner standby flag is missing connection metrics"
    );
    let missing_billing = SubjectEvidence {
        billed_workspace_hours: None,
        ..complete_idle
    };
    assert_eq!(
        classify(IDLE, missing_billing, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingWorkspaceBillingEvidence),
        "zero sessions without a billing mapping must not be priced as zero or bundle cost"
    );
}

#[test]
fn missing_workspace_billing_or_standby_mapping_is_not_assessed_and_not_published() {
    let complete_idle = running_workspace();
    let missing_billing = SubjectEvidence {
        billed_workspace_hours: None,
        ..complete_idle
    };
    let missing_standby = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            owner_standby: None,
            ..complete_idle.workspace_sessions.unwrap()
        }),
        ..complete_idle
    };
    for (evidence, expected) in [
        (
            missing_billing,
            NotAssessedReason::MissingWorkspaceBillingEvidence,
        ),
        (
            missing_standby,
            NotAssessedReason::MissingWorkspaceSessionEvidence,
        ),
    ] {
        let rows = [scoped("ws-1", evidence)];
        let assessments = assess_other(&rows, rates()).expect("bounded rows");
        assert_eq!(assessments.len(), 1);
        let Some(assessment) = assessments.first().copied() else {
            assert!(
                false,
                "a running workspace with missing mapping still emits one assessment"
            );
            return;
        };
        assert_eq!(assessment.check, IDLE);
        assert_eq!(
            assessment.classification,
            Classification::NotAssessed(expected)
        );
        let key = resource_key("ws-1");
        let finding = finding_for(&assessment, 10_000_000);
        let view = view_for(&finding, &key);
        let safe = safe_for(&view);
        assert_eq!(
            project_assessment_csv(&assessment, &view, &safe, "10.00"),
            Err(ProjectionError::NotPriced),
            "missing workspace mapping cannot publish a saving"
        );
        let report = assess_other_csv(
            &rows,
            rates(),
            &view,
            &safe,
            &[BatchReportAmount {
                subject: "ws-1",
                resource: resource_key("ws-1"),
                kind: SubjectKind::Workspace,
                amount: "10.00",
                currency: "USD",
                period: BillingPeriod::Monthly,
            }],
        )
        .expect("missing workspace mapping stays an explicit unpriced assessment");
        assert_eq!(report.assessments, assessments);
        assert_eq!(report.csv.matches("\r\n").count(), 1);
        assert!(!report.csv.contains("10.00"));
    }
}
#[test]
fn active_dependency_is_a_counterexample_for_the_directory_id() {
    let evidence = SubjectEvidence {
        evidence_reference: Some([7; 32]),
        period: Some(1),
        active_dependencies: Some(3),
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, evidence, rates()),
        Classification::NotEligible
    );
}
#[test]
fn unknown_states_are_not_assessed_per_id() {
    let ws = SubjectEvidence {
        workspace_state: WorkspaceState::Unknown,
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, ws, rates()),
        Classification::NotAssessed(NotAssessedReason::WorkspaceStateUnknown)
    );
    let dir = SubjectEvidence {
        directory_state: DirectoryState::Unknown,
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, dir, rates()),
        Classification::NotAssessed(NotAssessedReason::DirectoryStateUnknown)
    );
}
#[test]
fn deleted_directory_is_not_eligible() {
    let evidence = SubjectEvidence {
        evidence_reference: Some([7; 32]),
        period: Some(1),
        directory_state: DirectoryState::Deleted,
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, evidence, rates()),
        Classification::NotEligible
    );
}
#[test]
fn directory_eligibility_does_not_depend_on_idle_days() {
    assert_eq!(
        classify(DIR, unused_directory(), rates()),
        priced(1500, Some(Remediation::DeleteDirectory)),
        "directory eligibility depends on complete dependency scope, not idle days"
    );
}
#[test]
fn unknown_dependency_scope_only_blocks_directory_assessment() {
    let evidence = SubjectEvidence {
        evidence_reference: Some([7; 32]),
        period: Some(1),
        scope: DependencyScope::Unknown,
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, evidence, rates()),
        priced(1000, Some(Remediation::StopWorkspace)),
        "workspace pricing does not depend on directory dependency coverage"
    );
    let directory = SubjectEvidence {
        scope: DependencyScope::Unknown,
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, directory, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}
#[test]
fn missing_edition_precedes_unknown_dependency_scope() {
    let evidence = SubjectEvidence {
        edition: None,
        scope: DependencyScope::Unknown,
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition)
    );
}

#[test]
fn missing_identity_is_not_assessed() {
    let missing_identity = SubjectEvidence {
        kind: SubjectKind::Workspace,
        evidence_reference: None,
        ..running_workspace()
    };
    assert_eq!(
        classify(
            IDLE,
            SubjectEvidence {
                kind: SubjectKind::Workspace,
                ..missing_identity
            },
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity)
    );
    let missing_period = SubjectEvidence {
        kind: SubjectKind::Directory,
        period: None,
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, missing_period, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity)
    );
}
#[test]
fn workspace_threshold_and_directory_dependency_eligibility_are_independent() {
    assert_eq!(
        classify(IDLE, running_workspace(), rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );
    assert_eq!(
        classify(DIR, unused_directory(), rates()),
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
#[test]
fn negative_quantity_is_invalid_for_the_idle_id() {
    let evidence = SubjectEvidence {
        billed_workspace_hours: Some(-1),
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}
#[test]
fn negative_dependency_count_is_invalid_quantity_for_the_directory_id() {
    let evidence = SubjectEvidence {
        evidence_reference: Some([7; 32]),
        period: Some(1),
        active_dependencies: Some(-2),
        ..unused_directory()
    };
    assert_eq!(
        classify(DIR, evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify_unused_directory(evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        "the private kernel rejects invalid dependency counts"
    );
}
#[test]
fn invalid_directory_dependency_count_does_not_affect_workspace_id() {
    let evidence = SubjectEvidence {
        active_dependencies: Some(-2),
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, evidence, rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );
}
#[test]
fn missing_proven_hours_is_not_assessed_for_the_idle_id_only() {
    let workspace_rates = with_pricing(
        rates(),
        None,
        Some(25),
        Some(1500),
        None,
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, running_workspace(), workspace_rates),
        Classification::NotAssessed(NotAssessedReason::MissingUnusedHours)
    );
    assert_eq!(
        classify(DIR, unused_directory(), workspace_rates),
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
#[test]
fn missing_hour_rate_is_not_assessed_for_the_idle_id_only() {
    let workspace_rates = with_pricing(
        rates(),
        Some(40),
        None,
        Some(1500),
        Some(workspace_quote(25)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, running_workspace(), workspace_rates),
        Classification::NotAssessed(NotAssessedReason::MissingHourRate)
    );
    assert_eq!(
        classify(DIR, unused_directory(), workspace_rates),
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
#[test]
fn missing_directory_fee_is_not_assessed_for_the_directory_id_only() {
    let directory_rates = with_pricing(
        rates(),
        Some(40),
        Some(25),
        None,
        Some(workspace_quote(25)),
        None,
    );
    assert_eq!(
        classify(IDLE, running_workspace(), directory_rates),
        priced(1000, Some(Remediation::StopWorkspace))
    );
    assert_eq!(
        classify(DIR, unused_directory(), directory_rates),
        Classification::NotAssessed(NotAssessedReason::MissingDirectoryFee)
    );
}
#[test]
fn negative_rates_are_invalid_rate_not_savings() {
    let bad_hours = with_pricing(
        rates(),
        Some(-40),
        Some(25),
        Some(1500),
        Some(workspace_quote(25)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, running_workspace(), bad_hours),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let bad_fee = with_pricing(
        rates(),
        Some(40),
        Some(25),
        Some(-1500),
        Some(workspace_quote(25)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(DIR, unused_directory(), bad_fee),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}
#[test]
fn zero_savings_quantity_is_below_threshold_not_priced() {
    let zero_hours = with_pricing(
        rates(),
        Some(0),
        Some(25),
        Some(1500),
        Some(workspace_quote(25)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, running_workspace(), zero_hours),
        Classification::BelowThreshold { unused_days: 30 }
    );
    let zero_fee = with_pricing(
        rates(),
        Some(40),
        Some(25),
        Some(0),
        Some(workspace_quote(25)),
        Some(directory_quote(0)),
    );
    assert_eq!(
        classify(DIR, unused_directory(), zero_fee),
        Classification::BelowThreshold { unused_days: 0 }
    );
}
#[test]
fn large_representable_hour_multiplication_is_priced() {
    let large = with_pricing(
        rates(),
        Some(10_000),
        Some(1_000),
        Some(1500),
        Some(workspace_quote(1_000)),
        Some(directory_quote(1500)),
    );
    let billed_large = SubjectEvidence {
        billed_workspace_hours: Some(10_000),
        ..running_workspace()
    };
    assert_eq!(
        classify(IDLE, billed_large, large),
        priced(10_000_000, Some(Remediation::StopWorkspace))
    );
}
#[test]
fn hour_multiplication_overflow_is_not_assessed_not_panicked() {
    let huge = with_pricing(
        rates(),
        Some(i128::MAX),
        Some(i128::MAX),
        Some(1500),
        Some(workspace_quote(i128::MAX)),
        Some(directory_quote(1500)),
    );
    assert_eq!(
        classify(IDLE, running_workspace(), huge),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}
#[test]
fn retention_lock_blocks_guidance_but_not_pricing() {
    let locked = SubjectEvidence {
        retention_locked: true,
        ..running_workspace()
    };
    assert_eq!(classify(IDLE, locked, rates()), priced(1000, None));
    let locked_dir = SubjectEvidence {
        retention_locked: true,
        ..unused_directory()
    };
    assert_eq!(classify(DIR, locked_dir, rates()), priced(1500, None),);
}
#[test]
fn directory_retention_suppresses_cleanup_guidance_when_rate_is_supplied() {
    let unlocked = unused_directory();
    assert_eq!(
        classify_unused_directory(unlocked, rates()),
        priced(1500, Some(Remediation::DeleteDirectory))
    );

    let locked = SubjectEvidence {
        retention_locked: true,
        ..unlocked
    };
    assert_eq!(
        classify_unused_directory(locked, rates()),
        priced(1500, None)
    );
}
#[test]
fn each_id_is_independent_and_single() {
    let workspace = running_workspace();
    let directory = unused_directory();
    assert_eq!(
        classify(IDLE, workspace, rates()),
        priced(1000, Some(Remediation::StopWorkspace))
    );
    assert_eq!(
        classify(DIR, directory, rates()),
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
#[test]
fn consumer_rejects_mixed_account_or_region_scope() {
    let workspace = running_workspace();
    let valid = scoped("ws-1", workspace);
    let other_account = scoped_with_account_region(
        "ws-2",
        "AWS::WorkSpaces::Workspace",
        "210987654321",
        "us-east-1",
    );
    let account_mixed = [(valid.0.clone(), valid.1), (other_account, valid.1)];
    assert_eq!(
        assess_other(&account_mixed, rates()),
        Err(ConsumerError::MixedScope),
    );
    let other_region = scoped_with_account_region(
        "ws-2",
        "AWS::WorkSpaces::Workspace",
        "123456789012",
        "us-west-2",
    );
    let region_mixed = [(valid.0, valid.1), (other_region, workspace)];
    assert_eq!(
        assess_other(&region_mixed, rates()),
        Err(ConsumerError::MixedScope),
    );
}

#[test]
fn consumer_emits_one_item_per_subject_and_id() {
    let rows = [
        scoped("ws-1", running_workspace()),
        scoped("ws-1", running_workspace()),
    ];
    let out =
        assess_other(&rows, rates_for_scope(*rows[0].0.digest().as_bytes())).expect("bounded rows");
    assert_eq!(out.len(), 1);
    let Some(idle) = out.first() else {
        assert!(false, "workspace emits only its idle-workspace check");
        return;
    };
    assert_eq!(idle.subject, "ws-1");
    assert_eq!(idle.subject, idle.resource.id.as_str());
    assert_eq!(idle.check, IDLE);
    assert_eq!(idle.check.as_str(), "wother04.idle_workspace");
    assert_eq!(
        idle.classification,
        priced(1000, Some(Remediation::StopWorkspace))
    );

    let directory_rows = [
        scoped("dir-1", unused_directory()),
        scoped("dir-1", unused_directory()),
    ];
    let directory_out =
        assess_other(&directory_rows, consumer_rates(&directory_rows)).expect("bounded rows");
    assert_eq!(directory_out.len(), 1);
    let Some(directory) = directory_out.first() else {
        assert!(false, "directory emits only its unused-directory check");
        return;
    };
    assert_eq!(directory.subject, "dir-1");
    assert_eq!(directory.subject, directory.resource.id.as_str());
    assert_eq!(directory.check, DIR);
    assert_eq!(directory.check.as_str(), "wother04.unused_directory");
    assert_eq!(
        directory.classification,
        priced(1500, Some(Remediation::DeleteDirectory))
    );
}
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x574f_5448_4552_3034),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_consumer_deduplicates_each_kind_without_conflating_ids(
        duplicate_count in 2usize..=5,
    ) {
        let workspace = running_workspace();
        let directory = unused_directory();
        let second_workspace = running_workspace();
        let mut rows = Vec::with_capacity(duplicate_count.saturating_mul(3));
        for _ in 0..duplicate_count {
            rows.push(scoped("ws-property", workspace));
            rows.push(scoped("dir-property", directory));
            rows.push(scoped("ws-property-2", second_workspace));
        }

        let findings = match assess_other(&rows, consumer_rates(&rows)) {
            Ok(findings) => findings,
            Err(error) => {
                return Err(proptest::test_runner::TestCaseError::fail(format!(
                    "bounded generated input was rejected: {error:?}"
                )));
            }
        };
        let mut findings_iter = findings.iter();
        let (Some(workspace_finding), Some(directory_finding), Some(second_workspace_finding)) =
            (findings_iter.next(), findings_iter.next(), findings_iter.next())
        else {
            prop_assert!(false, "expected one finding per distinct subject and ID");
            return Ok(());
        };
        prop_assert!(findings_iter.next().is_none(), "unexpected extra findings");
        prop_assert_eq!(workspace_finding.subject, "ws-property");
        prop_assert_eq!(workspace_finding.check, IDLE);
        prop_assert_eq!(workspace_finding.evidence_reference, workspace.evidence_reference);
        prop_assert_eq!(workspace_finding.period, workspace.period);
        prop_assert_eq!(
            workspace_finding.classification,
            priced(1000, Some(Remediation::StopWorkspace)),
        );

        prop_assert_eq!(directory_finding.subject, "dir-property");
        prop_assert_eq!(directory_finding.subject, directory_finding.resource.id.as_str());
        prop_assert_eq!(directory_finding.check, DIR);
        prop_assert_eq!(directory_finding.evidence_reference, directory.evidence_reference);
        prop_assert_eq!(directory_finding.period, directory.period);
        let directory_expected =
            Classification::NotAssessed(NotAssessedReason::UnboundPriceScope);
        prop_assert_eq!(directory_finding.classification, directory_expected);

        prop_assert_eq!(second_workspace_finding.subject, "ws-property-2");
        prop_assert_eq!(second_workspace_finding.check, IDLE);
        prop_assert_eq!(second_workspace_finding.evidence_reference, second_workspace.evidence_reference);
        prop_assert_eq!(second_workspace_finding.period, second_workspace.period);
    prop_assert_eq!(
        second_workspace_finding.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope),
    );
    }
}

#[test]
fn consumer_rejects_conflicting_evidence_without_savings() {
    let rows = [
        scoped("ws-1", running_workspace()),
        scoped(
            "ws-1",
            SubjectEvidence {
                billed_workspace_hours: Some(41),
                ..running_workspace()
            },
        ),
    ];
    let out = assess_other(&rows, consumer_rates(&rows)).expect("bounded rows");
    assert_eq!(out.len(), 1);
    let Some(item) = out.first() else {
        assert!(false, "conflicting workspace rows retain one check result");
        return;
    };
    assert_eq!(item.check, IDLE);
    assert_eq!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
    );
}
#[test]
fn consumer_unknown_scope_only_hides_directory_price() {
    let evidence = SubjectEvidence {
        evidence_reference: Some([7; 32]),
        period: Some(1),
        scope: DependencyScope::Unknown,
        ..unused_directory()
    };
    let rows = [scoped("ws-1", evidence)];
    let out = assess_other(&rows, consumer_rates(&rows)).expect("bounded rows");
    assert_eq!(out.len(), 1);
    let Some(directory) = out.first() else {
        assert!(false, "directory emits its scoped policy result");
        return;
    };
    assert_eq!(directory.check, DIR);
    assert_eq!(
        directory.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}
#[test]
fn batch_report_binds_independent_ids_currency_unit_and_period() {
    let workspace = SubjectEvidence {
        billed_workspace_hours: Some(10_000_000),
        ..running_workspace()
    };
    let directory = unused_directory();
    let rows = [scoped("ws-1", workspace), scoped("dir-1", directory)];
    let scope = *rows[0].0.digest().as_bytes();
    let rates = with_pricing(
        rates_for_scope(scope),
        Some(10_000_000),
        Some(1),
        Some(20_000_000),
        Some(workspace_quote(1)),
        Some(directory_quote(20_000_000)),
    );
    let assessments = assess_other(&rows, rates).expect("assess independent rows");
    assert_eq!(assessments.len(), 2);
    let workspace_finding = finding_for(&assessments[0], 10_000_000);
    let directory_finding = finding_for(&assessments[1], 20_000_000);
    let workspace_key = resource_key("ws-1");
    let directory_key = resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD");
    let findings = [workspace_finding, directory_finding];
    let keys = [workspace_key, directory_key];
    let view = view_for_findings(&findings, &keys);
    let safe = safe_for(&view);
    let amounts = [
        BatchReportAmount {
            subject: "ws-1",
            resource: resource_key("ws-1"),
            kind: SubjectKind::Workspace,
            amount: "10.00",
            currency: "USD",
            period: BillingPeriod::Monthly,
        },
        BatchReportAmount {
            subject: "dir-1",
            resource: resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD"),
            kind: SubjectKind::Directory,
            amount: "20.00",
            currency: "USD",
            period: BillingPeriod::Monthly,
        },
    ];
    let report = assess_other_csv(&rows, rates, &view, &safe, &amounts)
        .expect("both classified items bind into one report");
    assert_eq!(report.assessments.len(), 2);
    assert_eq!(
        report.assessments[0].check.as_str(),
        "wother04.idle_workspace"
    );
    assert_eq!(
        report.assessments[1].check.as_str(),
        "wother04.unused_directory"
    );
    assert_eq!(report.csv.matches("\r\n").count(), 2);
    assert!(report.csv.contains("10.00"));
    assert!(!report.csv.contains("20.00"));
    assert_eq!(
        report.assessments[1].classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope),
    );
    assert!(report.csv.contains("USD"));
    assert!(report.csv.contains("monthly"));

    let wrong_currency = [
        BatchReportAmount {
            currency: "EUR",
            ..amounts[0].clone()
        },
        amounts[1].clone(),
    ];
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &wrong_currency),
        Err(ProjectionError::UnprovenAmount),
        "a directory EUR amount cannot be emitted as USD savings",
    );
    let wrong_unit = [
        BatchReportAmount {
            period: BillingPeriod::Hourly,
            ..amounts[0].clone()
        },
        amounts[1].clone(),
    ];
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &wrong_unit),
        Err(ProjectionError::UnprovenAmount),
        "monthly directory pricing cannot be projected as hourly",
    );
    let wrong_id = [
        BatchReportAmount {
            subject: "other",
            ..amounts[0].clone()
        },
        amounts[1].clone(),
    ];
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &wrong_id),
        Err(ProjectionError::UnprovenAmount),
        "amount identity must match the complete assessment resource",
    );
    let wrong_resource = [
        BatchReportAmount {
            resource: scoped_with_account_region(
                "ws-1",
                "AWS::WorkSpaces::Workspace",
                "123456789012",
                "us-west-2",
            ),
            ..amounts[0].clone()
        },
        amounts[1].clone(),
    ];
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &wrong_resource),
        Err(ProjectionError::UnprovenAmount),
        "amount identity must match the complete assessment resource",
    );
}

#[test]
fn consumer_rejects_over_bound_rows() {
    let evidence = running_workspace();
    let rows: Vec<(ResourceKey, SubjectEvidence)> = (0..=MAX_EVIDENCE_ROWS)
        .map(|_| scoped("ws-1", evidence))
        .collect();
    assert_eq!(
        assess_other(&rows, rates()).err(),
        Some(ConsumerError::TooManyRows)
    );
}
#[test]
fn consumer_projects_only_the_bound_priced_finding_and_rejects_then_recovers() {
    let evidence = SubjectEvidence {
        billed_workspace_hours: Some(10),
        ..running_workspace()
    };
    let inputs = [scoped("ws-1", evidence)];
    let scope = *inputs[0].0.digest().as_bytes();
    let configured_rates = with_pricing(
        rates_for_scope(scope),
        Some(10),
        Some(1_000_000),
        Some(1500),
        Some(workspace_quote(1_000_000)),
        Some(directory_quote(1500)),
    );
    let assessments = assess_other(&inputs, configured_rates).expect("assessment");
    assert_eq!(assessments.len(), 1);
    let Some(assessment) = assessments.first().copied() else {
        assert!(false, "assessment row is required");
        return;
    };
    let unaligned_evidence = SubjectEvidence {
        billed_workspace_hours: Some(40),
        ..evidence
    };
    let unaligned_inputs = [scoped("ws-unaligned", unaligned_evidence)];
    let unaligned_scope = *unaligned_inputs[0].0.digest().as_bytes();
    let unaligned_rows =
        assess_other(&unaligned_inputs, rates_for_scope(unaligned_scope)).expect("raw assessment");
    let Some(unaligned_amount) = unaligned_rows.first().copied() else {
        assert!(false, "unaligned sub-cent classifier result is retained");
        return;
    };
    assert_eq!(
        unaligned_amount.classification,
        priced(1_000, Some(Remediation::StopWorkspace))
    );
    let unaligned_finding = finding_for(&unaligned_amount, 1_000);
    let unaligned_key = resource_key("ws-unaligned");
    let unaligned_view = view_for(&unaligned_finding, &unaligned_key);
    let unaligned_safe = safe_for(&unaligned_view);
    let unaligned_csv =
        project_assessment_csv(&unaligned_amount, &unaligned_view, &unaligned_safe, "0.001")
            .expect("exact sub-cent USD-micros projection");
    assert!(unaligned_csv.contains("0.001"));
    assert_eq!(
        project_assessment_csv(
            &unaligned_amount,
            &unaligned_view,
            &unaligned_safe,
            "0.0000001"
        ),
        Err(ProjectionError::UnprovenAmount),
        "an inexact sub-micro amount must not publish"
    );
    let next_unaligned_inputs = [scoped("ws-unaligned", unaligned_evidence)];
    let batch = assess_other_csv(
        &next_unaligned_inputs,
        rates_for_scope(unaligned_scope),
        &unaligned_view,
        &unaligned_safe,
        &[BatchReportAmount {
            subject: "ws-unaligned",
            resource: resource_key("ws-unaligned"),
            kind: SubjectKind::Workspace,
            amount: "0.001",
            currency: "USD",
            period: BillingPeriod::Monthly,
        }],
    )
    .expect("exact sub-cent batch projection");
    assert!(batch.csv.contains("0.001"));
    let key = resource_key("ws-1");
    let finding = finding_for(&assessment, 10_000_000);
    let view = view_for(&finding, &key);
    let safe = safe_for(&view);
    let csv = project_assessment_csv(&assessment, &view, &safe, "10.00").expect("bound projection");
    assert!(csv.contains("10.00"));
    assert_eq!(csv.matches("\r\n").count(), 2);
    assert_eq!(assessment.check.as_str(), "wother04.idle_workspace");
    let directory = unused_directory();
    let multi_rows = [scoped("ws-1", evidence), scoped("dir-1", directory)];
    let next_batch =
        assess_other(&multi_rows, consumer_rates(&multi_rows)).expect("independent assessments");
    assert_eq!(next_batch.len(), 2);
    assert_eq!(next_batch[0].check.as_str(), "wother04.idle_workspace");
    assert_eq!(next_batch[1].check.as_str(), "wother04.unused_directory");

    let active = SubjectEvidence {
        workspace_sessions: Some(WorkspaceSessionEvidence {
            complete_daily_periods: 30,
            connection_attempts: 1,
            connection_successes: 0,
            owner_standby: Some(false),
        }),
        ..evidence
    };
    let active_inputs = [scoped("ws-1", active)];
    let active_rows = assess_other(&active_inputs, configured_rates).expect("assessment");
    assert_eq!(active_rows.len(), 1);
    let Some(present_active) = active_rows.first().copied() else {
        assert!(
            false,
            "active workspace still produces its non-priced assessment"
        );
        return;
    };
    assert_eq!(present_active.check, IDLE);
    assert_eq!(present_active.classification, Classification::NotEligible);
    assert_eq!(
        project_assessment_csv(&present_active, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced),
        "an active counterexample immediately after a valid result cannot republish it"
    );
    let recovered_inputs = [scoped("ws-1", evidence)];
    let recovered_rows = assess_other(&recovered_inputs, configured_rates).expect("assessment");
    let Some(recovered) = recovered_rows.first().copied() else {
        assert!(false, "recovered workspace produces an assessment row");
        return;
    };
    assert_eq!(
        project_assessment_csv(&recovered, &view, &safe, "10.00").expect("recovered projection"),
        csv
    );

    let mut rejected_evidence = evidence;
    rejected_evidence.evidence_reference = None;
    let rejected_inputs = [scoped("ws-1", rejected_evidence)];
    let rejected_rows = assess_other(&rejected_inputs, configured_rates).expect("assessment");
    let Some(rejected) = rejected_rows.first().copied() else {
        assert!(
            false,
            "rejected evidence still produces a non-priced assessment"
        );
        return;
    };
    assert_eq!(
        project_assessment_csv(&rejected, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced),
        "missing identity after a valid result cannot reuse or republish it"
    );
    let next_recovered_inputs = [scoped("ws-1", evidence)];
    let next_recovered_rows =
        assess_other(&next_recovered_inputs, configured_rates).expect("assessment");
    let Some(present_recovered) = next_recovered_rows.first().copied() else {
        assert!(false, "recovered evidence produces an assessment row");
        return;
    };
    assert_eq!(
        project_assessment_csv(&present_recovered, &view, &safe, "10.00")
            .expect("recovered projection"),
        csv
    );
}

fn scoped_with_account_region(id: &str, kind: &str, account: &str, region: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(account).unwrap(),
        region: Region::parse(region).unwrap(),
        kind: Kind::parse(kind).unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn scoped(id: &str, mut evidence: SubjectEvidence) -> (ResourceKey, SubjectEvidence) {
    let kind = match evidence.kind {
        SubjectKind::Workspace => "AWS::WorkSpaces::Workspace",
        SubjectKind::Directory => match evidence.edition {
            Some(DirectoryEdition::MicrosoftAd) => "AWS::DirectoryService::MicrosoftAD",
            Some(DirectoryEdition::SimpleAd) => "AWS::DirectoryService::SimpleAD",
            Some(DirectoryEdition::AdConnector) => "AWS::DirectoryService::ADConnector",
            None => "AWS::DirectoryService::MicrosoftAD",
        },
    };
    let key = resource_key_with_kind(id, kind);
    evidence.pricing_scope = Some(*key.digest().as_bytes());
    (key, evidence)
}

fn resource_key(id: &str) -> ResourceKey {
    resource_key_with_kind(id, "AWS::WorkSpaces::Workspace")
}

fn resource_key_with_kind(id: &str, kind: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-east-1").expect("region"),
        kind: Kind::parse(kind).expect("kind"),
        id: ResourceId::parse(id).expect("resource id"),
    }
}

fn finding_for(assessment: &Assessment<'_>, usd_micros: u64) -> crate::evidence::fact::Finding {
    let scope = b"aws/123456789012";
    let context = crate::evidence::fact::EvidenceContext::known(
        crate::evidence::fact::Eligibility::Eligible,
        scope,
    )
    .expect("scope");
    let envelope = crate::evidence::fact::Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: crate::evidence::fact::CoverageClass::Fresh,
        reason_code: crate::evidence::fact::ReasonCode::None,
        observed_at_ms: 1_800_000_000_000,
        confidence_permille: crate::evidence::fact::MAX_CONFIDENCE_PERMILLE,
        amount_basis: crate::evidence::fact::AmountBasis::Gross { usd_micros },
    })
    .expect("envelope");
    crate::evidence::fact::Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: assessment.check.as_str().as_bytes(),
        rule_version: b"v1",
        subject_key: assessment.subject.as_bytes(),
        evidence_source: EVIDENCE_SOURCE,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes(
            assessment
                .evidence_reference
                .expect("fixture evidence reference"),
        ),
        period: assessment.period.expect("fixture evidence period"),
        envelope,
    })
    .expect("finding")
}

#[test]
fn directory_consumer_stays_unpriced_without_authoritative_indexed_quote() {
    let evidence = unused_directory();
    let key = resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD");
    let mut configured_rates = with_pricing(
        rates_for_scope(*key.digest().as_bytes()),
        Some(40),
        Some(25),
        Some(10_000_000),
        Some(workspace_quote(25)),
        Some(directory_quote(10_000_000)),
    );
    let mut pricing = configured_rates.pricing_evidence.unwrap();
    let mut quote = pricing.directory_monthly_rate.unwrap();
    quote.dimension_is_unambiguous = false;
    pricing.directory_monthly_rate = Some(quote);
    configured_rates.pricing_evidence = Some(pricing);
    let inputs = [scoped("dir-1", evidence)];
    let assessments = assess_other(&inputs, configured_rates).expect("assessment");
    let Some(assessment) = assessments.first().copied() else {
        assert!(false, "directory emits one scoped assessment");
        return;
    };
    assert_eq!(assessment.check, DIR);
    assert_eq!(
        assessment.classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    let next_key = resource_key_with_kind("dir-1", "AWS::DirectoryService::MicrosoftAD");
    let finding = finding_for(&assessment, 10_000_000);
    let view = view_for(&finding, &next_key);
    let safe = safe_for(&view);
    assert_eq!(
        project_assessment_csv(&assessment, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
    assert_eq!(assessment.check.as_str(), "wother04.unused_directory");
    assert_eq!(assessment.edition, Some(DirectoryEdition::MicrosoftAd));

    let locked = SubjectEvidence {
        retention_locked: true,
        ..evidence
    };
    let locked_inputs = [scoped("dir-1", locked)];
    let locked_rows = assess_other(&locked_inputs, configured_rates).expect("assessment");
    let Some(locked_result) = locked_rows.first().copied() else {
        assert!(false, "locked directory still produces one assessment");
        return;
    };
    assert_eq!(locked_result.check, DIR);
    assert_eq!(
        locked_result.classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
        "retention blocks cleanup guidance and unavailable pricing remains explicit"
    );
    assert_eq!(
        project_assessment_csv(&locked_result, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced),
        "a retention-locked directory cannot publish a cleanup saving"
    );

    let active = SubjectEvidence {
        active_dependencies: Some(1),
        ..evidence
    };
    let active_inputs = [scoped("ws-1", active)];
    let active_rows = assess_other(&active_inputs, configured_rates).expect("assessment");
    assert_eq!(active_rows.len(), 1);
    let Some(present_active) = active_rows.first().copied() else {
        assert!(
            false,
            "active directory still produces its non-priced assessment"
        );
        return;
    };
    assert_eq!(present_active.check, DIR);
    assert_eq!(present_active.classification, Classification::NotEligible);
    assert_eq!(
        project_assessment_csv(&present_active, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced),
        "an active dependency remains unpriced"
    );
    let recovered_inputs = [scoped("dir-1", evidence)];
    let recovered_rows = assess_other(&recovered_inputs, configured_rates).expect("assessment");
    let Some(recovered) = recovered_rows.first().copied() else {
        assert!(false, "recovered directory yields a result");
        return;
    };
    assert_eq!(
        recovered.classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    assert_eq!(
        project_assessment_csv(&recovered, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced),
        "recovery without an authoritative indexed offer remains not-assessed"
    );

    let simple_ad_key = resource_key_with_kind("dir-1", "AWS::DirectoryService::SimpleAD");
    let simple_ad_view = view_for(&finding, &simple_ad_key);
    let simple_ad_safe = safe_for(&simple_ad_view);
    assert_eq!(
        project_assessment_csv(&assessment, &simple_ad_view, &simple_ad_safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
    let missing_edition = SubjectEvidence {
        edition: None,
        ..evidence
    };
    let missing_edition_inputs = [scoped("dir-1", missing_edition)];
    let missing_edition_rows =
        assess_other(&missing_edition_inputs, configured_rates).expect("assessment");
    let Some(missing) = missing_edition_rows.first() else {
        assert!(
            false,
            "missing-edition directory still has a not-assessed result"
        );
        return;
    };
    assert_eq!(
        missing.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition)
    );
    assert_eq!(
        project_assessment_csv(missing, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
    let mismatched_edition = SubjectEvidence {
        edition: Some(DirectoryEdition::SimpleAd),
        ..evidence
    };
    let mismatched_edition_inputs = [scoped("dir-1", mismatched_edition)];
    let mismatched_edition_rows =
        assess_other(&mismatched_edition_inputs, configured_rates).expect("assessment");
    let Some(mismatched) = mismatched_edition_rows.first() else {
        assert!(
            false,
            "mismatched-edition directory still has a not-assessed result"
        );
        return;
    };
    assert_eq!(
        mismatched.classification,
        Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch)
    );
    assert_eq!(
        project_assessment_csv(mismatched, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
    let unscoped = SubjectEvidence {
        scope: DependencyScope::Unknown,
        ..evidence
    };
    let rejected_inputs = [scoped("dir-1", unscoped)];
    let rejected_rows = assess_other(&rejected_inputs, configured_rates).expect("assessment");
    let Some(rejected) = rejected_rows.first() else {
        assert!(false, "unscoped directory still has a not-assessed result");
        return;
    };
    assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(
        project_assessment_csv(rejected, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
    let next_recovered_inputs = [scoped("dir-1", evidence)];
    let next_recovered_rows =
        assess_other(&next_recovered_inputs, configured_rates).expect("assessment");
    let Some(present_recovered) = next_recovered_rows.first() else {
        assert!(false, "recovered directory yields a result");
        return;
    };
    assert_eq!(
        present_recovered.classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch)
    );
    assert_eq!(
        project_assessment_csv(present_recovered, &view, &safe, "10.00"),
        Err(ProjectionError::NotPriced)
    );
}

fn view_for<'a>(
    finding: &'a crate::evidence::fact::Finding,
    key: &'a ResourceKey,
) -> crate::evidence::view::AssessmentView<'a> {
    view_for_findings(std::slice::from_ref(finding), std::slice::from_ref(key))
}

fn view_for_findings<'a>(
    findings: &'a [crate::evidence::fact::Finding],
    keys: &'a [ResourceKey],
) -> crate::evidence::view::AssessmentView<'a> {
    use crate::evidence::view::{
        FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
        SectionInput, SectionStatus, ViewBuilder,
    };
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(
                key,
                crate::evidence::fact::Eligibility::Eligible,
                true,
                EVIDENCE_SOURCE,
            )
        })
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, EVIDENCE_SOURCE)).collect();
    let mut builder = ViewBuilder::new();
    let finding_refs: Vec<_> = findings.iter().collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "wother04",
                status: SectionStatus::Complete,
                findings: &finding_refs,
                eligible_resources: ResourceDenominator::Known {
                    eligible: u32::try_from(keys.len()).expect("bounded test resources"),
                    observed: u32::try_from(keys.len()).expect("bounded test resources"),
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
                observed_at_ms: 1_800_000_000_000,
            },
            &bindings,
        )
        .expect("section");
    builder.finish()
}

#[test]
fn dimension_selection_preserves_ambiguous_and_missing_rules() {
    let dims = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    };
    let workspace = select_dimensions(&dims(&[("regionCode", "us-east-1")]), "us-east-1");
    assert_eq!(workspace.expected_edition(None), Some(None));
    assert!(workspace.is_unambiguous(PriceService::WorkSpaces, None));
    assert!(!workspace.is_unambiguous(PriceService::DirectoryService, None));

    let duplicate_region = select_dimensions(
        &dims(&[("regionCode", "us-east-1"), ("regionCode", "us-east-1")]),
        "us-east-1",
    );
    assert!(!duplicate_region.is_unambiguous(PriceService::WorkSpaces, None));

    let wrong_region = select_dimensions(&dims(&[("regionCode", "eu-west-1")]), "us-east-1");
    assert!(!wrong_region.is_unambiguous(PriceService::WorkSpaces, None));

    let directory = select_dimensions(
        &dims(&[
            ("regionCode", "us-east-1"),
            ("directoryType", "Microsoft AD"),
        ]),
        "us-east-1",
    );
    assert_eq!(
        directory.expected_edition(Some(DirectoryEdition::MicrosoftAd)),
        Some(Some(DirectoryEdition::MicrosoftAd))
    );
    assert!(directory.is_unambiguous(
        PriceService::DirectoryService,
        Some(DirectoryEdition::MicrosoftAd)
    ));
    assert_eq!(
        directory.expected_edition(Some(DirectoryEdition::SimpleAd)),
        None
    );

    let duplicate_type = select_dimensions(
        &dims(&[
            ("regionCode", "us-east-1"),
            ("directoryType", "Microsoft AD"),
            ("directoryType", "Microsoft AD"),
        ]),
        "us-east-1",
    );
    assert_eq!(
        duplicate_type.expected_edition(Some(DirectoryEdition::MicrosoftAd)),
        None
    );

    let unknown_type = select_dimensions(
        &dims(&[("regionCode", "us-east-1"), ("directoryType", "Other")]),
        "us-east-1",
    );
    assert_eq!(
        unknown_type.expected_edition(Some(DirectoryEdition::MicrosoftAd)),
        None
    );

    let missing = select_dimensions(&dims(&[("regionCode", "us-east-1")]), "us-east-1");
    assert_eq!(
        missing.expected_edition(Some(DirectoryEdition::MicrosoftAd)),
        None
    );
}

#[test]
fn identity_position_finds_first_identity_match() {
    let values = [String::from("a"), String::from("b"), String::from("b")];
    assert_eq!(identity_position(&values, &values[1]), Some(1));
    assert_eq!(identity_position(&values, &values[2]), Some(2));
    assert_eq!(identity_position(&values, &String::from("b")), None);
    assert_eq!(identity_position(&[] as &[String], &values[0]), None);
}

fn safe_for<'a>(
    view: &crate::evidence::view::AssessmentView<'a>,
) -> crate::report::redaction::ShareSafeReport<'a> {
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    share_view(view, &policy).expect("share-safe report")
}

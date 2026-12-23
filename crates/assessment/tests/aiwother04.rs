use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    MAX_CONFIDENCE_PERMILLE, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wother04::{
    BatchReportAmount, CheckId, Classification, DependencyScope, DirectoryEdition, DirectoryRate,
    DirectoryState, EVIDENCE_SOURCE, NotAssessedReason, PriceDate, PriceQuote, PriceService,
    PriceUnit, PricingEvidence, ProjectionError, ProvenQuantity, ProvenQuantityUnit, Remediation,
    ResolvedRates, SubjectEvidence, SubjectKind, WorkspaceState, assess_other, assess_other_csv,
    project_assessment_csv,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::json;

const SUBJECT: &str = "ws-1";
const DIRECTORY: &str = "dir-1";
const WORKSPACE: &str = "ws-1";
const PERIOD: u64 = 17;
const REFERENCE: [u8; 32] = [7; 32];
const ASSESSMENT_DAY: i128 = 739_689;
const OBSERVED_AT_MS: u64 = 1_800_000_000_000;
const REPORT_ACCOUNT: &str = "aws/123456789012";

fn indexed_offer(
    family: &str,
    sku: &str,
    unit: &str,
    amount: &str,
    directory_edition: Option<DirectoryEdition>,
) -> PriceIndex {
    let term_code = "T1";
    let term_key = format!("{sku}.T1");
    let rate_code = format!("{term_key}.SharedRate");
    let mut attributes = serde_json::Map::new();
    attributes.insert("regionCode".to_owned(), json!("us-east-1"));
    if let Some(edition) = directory_edition {
        attributes.insert(
            "directoryType".to_owned(),
            json!(match edition {
                DirectoryEdition::MicrosoftAd => "Microsoft AD",
                DirectoryEdition::SimpleAd => "Simple AD",
                DirectoryEdition::AdConnector => "AD Connector",
            }),
        );
    }
    let document = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-15T00:00:00Z",
        "products": {
            (sku): {
                "sku": sku,
                "productFamily": family,
                "attributes": attributes
            }
        },
        "terms": {
            "OnDemand": {
                (sku): {
                    (term_key.clone()): {
                        "sku": sku,
                        "offerTermCode": term_code.clone(),
                        "effectiveDate": "2026-03-01T00:00:00Z",
                        "termAttributes": {},
                        "priceDimensions": {
                            (rate_code.clone()): {
                                "rateCode": rate_code,
                                "description": "indexed public regression rate",
                                "unit": unit,
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": amount}
                            }
                        }
                    }
                }
            }
        }
    });
    let bytes = serde_json::to_vec(&document).expect("fixture serializes");
    ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").expect("region"),
        &bytes,
    )
    .expect("indexed AWS offer")
}

fn workspace_index() -> PriceIndex {
    indexed_offer("Amazon WorkSpaces", "WS-SKU", "Hrs", "0.000025", None)
}

fn directory_index() -> PriceIndex {
    indexed_offer("AWS Directory Service", "DS-SKU", "Month", "0.001", None)
}

fn directory_index_for(edition: DirectoryEdition) -> PriceIndex {
    indexed_offer(
        "AWS Directory Service",
        "DS-SKU",
        "Month",
        "0.001",
        Some(edition),
    )
}

fn indexed_rate<'a>(index: &'a PriceIndex, sku: &'a str, code: &'a str) -> ResolvedRate<'a> {
    let region = Region::parse("us-east-1").expect("region");
    let at = PriceInstant::parse("2026-03-15T00:00:00Z").expect("instant");
    let dimensions = &[("regionCode", "us-east-1")];
    resolve_rate(
        index,
        RateQuery {
            region: &region,
            sku,
            dimensions,
            term_type: "OnDemand",
            dimension_code: code,
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
    .expect("indexed USD rate resolves")
}

fn indexed_directory_rate<'a>(
    index: &'a PriceIndex,
    edition: DirectoryEdition,
) -> ResolvedRate<'a> {
    let region = Region::parse("us-east-1").expect("region");
    let at = PriceInstant::parse("2026-03-15T00:00:00Z").expect("instant");
    let directory_type = match edition {
        DirectoryEdition::MicrosoftAd => "Microsoft AD",
        DirectoryEdition::SimpleAd => "Simple AD",
        DirectoryEdition::AdConnector => "AD Connector",
    };
    resolve_rate(
        index,
        RateQuery {
            region: &region,
            sku: "DS-SKU",
            dimensions: &[
                ("regionCode", "us-east-1"),
                ("directoryType", directory_type),
            ],
            term_type: "OnDemand",
            dimension_code: "DS-SKU.T1.SharedRate",
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
    .expect("indexed USD directory edition rate resolves")
}

fn resource_scope(subject: &str, kind: &str) -> [u8; 32] {
    resource_key(subject, kind).digest().as_bytes().to_owned()
}

fn indexed_workspace_quote(index: &PriceIndex, subject: &str) -> PriceQuote {
    let resolved = indexed_rate(index, "WS-SKU", "WS-SKU.T1.SharedRate");
    PriceQuote::from_indexed_rate(
        index,
        resolved,
        PriceUnit::BundleHour,
        PriceService::WorkSpaces,
        PriceDate::new(ASSESSMENT_DAY).expect("assessment date"),
        resource_scope(subject, "AWS::WorkSpaces::Workspace"),
        PERIOD,
    )
    .expect("exact indexed hourly quote")
}

fn workspace_evidence_with_state(days: Option<i128>, state: WorkspaceState) -> SubjectEvidence {
    workspace_evidence_for(SUBJECT, days, state)
}

fn workspace_evidence_for(
    subject: &str,
    days: Option<i128>,
    state: WorkspaceState,
) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::Workspace,
        evidence_reference: Some(REFERENCE),
        period: Some(PERIOD),
        pricing_scope: Some(resource_scope(subject, "AWS::WorkSpaces::Workspace")),
        pricing_as_of: Some(PriceDate::new(ASSESSMENT_DAY).expect("assessment date")),
        workspace_state: state,
        directory_state: DirectoryState::Active,
        edition: None,
        unused_days: days,
        active_dependencies: None,
        retention_locked: false,
        scope: DependencyScope::Unknown,
    }
}

fn workspace_evidence(days: Option<i128>) -> SubjectEvidence {
    workspace_evidence_with_state(days, WorkspaceState::Stopped)
}

fn workspace_rates(quote: PriceQuote) -> ResolvedRates {
    ResolvedRates {
        unused_bundle_hours: Some(40),
        rate_per_hour_month: Some(25),
        directory_fee: None,
        pricing_evidence: Some(PricingEvidence {
            unused_hours: Some(ProvenQuantity {
                amount: 40,
                unit: ProvenQuantityUnit::BundleHours,
                evidence_reference: REFERENCE,
                period: PERIOD,
                scope: quote.scope(),
            }),
            workspace_hourly_rate: Some(quote),
            directory_count: None,
            directory_monthly_rate: None,
        }),
    }
}

fn directory_evidence(days: Option<i128>) -> SubjectEvidence {
    directory_evidence_for(DIRECTORY, days, DirectoryEdition::MicrosoftAd)
}

fn directory_evidence_for(
    subject: &str,
    days: Option<i128>,
    edition: DirectoryEdition,
) -> SubjectEvidence {
    let kind = match edition {
        DirectoryEdition::MicrosoftAd => "AWS::DirectoryService::MicrosoftAD",
        DirectoryEdition::SimpleAd => "AWS::DirectoryService::SimpleAD",
        DirectoryEdition::AdConnector => "AWS::DirectoryService::ADConnector",
    };
    SubjectEvidence {
        kind: SubjectKind::Directory,
        evidence_reference: Some(REFERENCE),
        period: Some(PERIOD),
        pricing_scope: Some(resource_scope(subject, kind)),
        pricing_as_of: Some(PriceDate::new(ASSESSMENT_DAY).expect("assessment date")),
        workspace_state: WorkspaceState::Unknown,
        directory_state: DirectoryState::Active,
        edition: Some(edition),
        unused_days: days,
        active_dependencies: Some(0),
        retention_locked: false,
        scope: DependencyScope::DirectoryScope,
    }
}

fn directory_rates() -> ResolvedRates {
    ResolvedRates {
        unused_bundle_hours: None,
        rate_per_hour_month: None,
        directory_fee: Some(DirectoryRate {
            edition: DirectoryEdition::MicrosoftAd,
            fee_per_month: 10,
        }),
        pricing_evidence: Some(PricingEvidence {
            unused_hours: None,
            workspace_hourly_rate: None,
            directory_count: Some(ProvenQuantity {
                amount: 1,
                unit: ProvenQuantityUnit::DirectoryCount,
                evidence_reference: REFERENCE,
                period: PERIOD,
                scope: resource_scope(DIRECTORY, "AWS::DirectoryService::MicrosoftAD"),
            }),
            directory_monthly_rate: None,
        }),
    }
}

fn resource_key(subject: &str, kind: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-east-1").expect("region"),
        kind: Kind::parse(kind).expect("resource kind"),
        id: ResourceId::parse(subject).expect("resource ID"),
    }
}

fn scoped(subject: &str, evidence: SubjectEvidence) -> (ResourceKey, SubjectEvidence) {
    let kind = match evidence.kind {
        SubjectKind::Workspace => "AWS::WorkSpaces::Workspace",
        SubjectKind::Directory => match evidence.edition {
            Some(DirectoryEdition::MicrosoftAd) => "AWS::DirectoryService::MicrosoftAD",
            Some(DirectoryEdition::SimpleAd) => "AWS::DirectoryService::SimpleAD",
            Some(DirectoryEdition::AdConnector) => "AWS::DirectoryService::ADConnector",
            None => "AWS::DirectoryService::MicrosoftAD",
        },
    };
    (resource_key(subject, kind), evidence)
}

fn finding(subject: &str, rule: &str, kind: &str, amount: AmountBasis) -> (Finding, ResourceKey) {
    let context = EvidenceContext::known(Eligibility::Eligible, REPORT_ACCOUNT.as_bytes())
        .expect("known eligible scope");
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        MAX_CONFIDENCE_PERMILLE,
        amount,
    )
    .expect("consistent finding envelope");
    let fact = Finding::new(
        rule.as_bytes(),
        b"v1",
        subject.as_bytes(),
        EVIDENCE_SOURCE,
        EvidenceReference::from_bytes(REFERENCE),
        PERIOD,
        envelope,
    )
    .expect("finding");
    (fact, resource_key(subject, kind))
}

fn view_for_many<'a>(facts: &'a [Finding], keys: &'a [ResourceKey]) -> AssessmentView<'a> {
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, EVIDENCE_SOURCE))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, EVIDENCE_SOURCE)).collect();
    let finding_references: Vec<_> = facts.iter().collect();
    let finding_resources: Vec<_> = facts
        .iter()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let count = u32::try_from(keys.len()).expect("bounded fixture resource count");
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "wother04",
                status: SectionStatus::Complete,
                findings: &finding_references,
                eligible_resources: ResourceDenominator::Known {
                    eligible: count,
                    observed: count,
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
            },
            &finding_resources,
        )
        .expect("complete multi-resource assessment section");
    builder.finish()
}

fn view_for<'a>(fact: &'a Finding, key: &'a ResourceKey) -> AssessmentView<'a> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        EVIDENCE_SOURCE,
    )];
    let findings = [fact];
    let mut builder = ViewBuilder::new();
    builder
        .add_section(SectionInput {
            id: "wother04",
            status: SectionStatus::Complete,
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
            source_links: &[(key, EVIDENCE_SOURCE)],
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        })
        .expect("complete assessment section");
    builder.finish()
}

fn safe_report<'a>(view: &AssessmentView<'a>) -> ShareSafeReport<'a> {
    share_view(
        view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .expect("share-safe report with cost consent")
}

fn view_without_findings(key: &ResourceKey) -> AssessmentView<'_> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        EVIDENCE_SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder
        .add_section(SectionInput {
            id: "wother04",
            status: SectionStatus::Complete,
            findings: &[],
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
            source_links: &[(key, EVIDENCE_SOURCE)],
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        })
        .expect("complete section without a fabricated finding");
    builder.finish()
}

fn amount<'a>(subject: &'a str, kind: SubjectKind, value: &'a str) -> [BatchReportAmount<'a>; 1] {
    let resource_kind = match kind {
        SubjectKind::Workspace => "AWS::WorkSpaces::Workspace",
        SubjectKind::Directory => "AWS::DirectoryService::MicrosoftAD",
    };
    amount_for_kind(subject, kind, resource_kind, value)
}

fn amount_for_kind<'a>(
    subject: &'a str,
    kind: SubjectKind,
    resource_kind: &str,
    value: &'a str,
) -> [BatchReportAmount<'a>; 1] {
    [BatchReportAmount {
        subject,
        resource: resource_key(subject, resource_kind),
        kind,
        amount: value,
        currency: "USD",
        period: BillingPeriod::Monthly,
    }]
}

#[test]
fn same_local_name_across_other_kinds_survives_order_replay_and_projection() {
    let subject = "shared-local-name";
    let workspace = workspace_evidence_for(subject, Some(30), WorkspaceState::Stopped);
    let directory = directory_evidence_for(subject, Some(60), DirectoryEdition::MicrosoftAd);
    let workspace_quote = indexed_workspace_quote(&workspace_index(), subject);
    let mut rates = workspace_rates(workspace_quote);
    rates.directory_fee = Some(DirectoryRate {
        edition: DirectoryEdition::MicrosoftAd,
        fee_per_month: 10,
    });
    let mut pricing = rates.pricing_evidence.expect("workspace pricing");
    pricing.directory_count = Some(ProvenQuantity {
        amount: 1,
        unit: ProvenQuantityUnit::DirectoryCount,
        evidence_reference: REFERENCE,
        period: PERIOD,
        scope: resource_scope(subject, "AWS::DirectoryService::MicrosoftAD"),
    });
    rates.pricing_evidence = Some(pricing);

    let (wrong_kind_finding, wrong_kind_key) = finding(
        subject,
        CheckId::IdleWorkspace.as_str(),
        "AWS::DirectoryService::SimpleAD",
        AmountBasis::Gross { usd_micros: 1_000 },
    );
    let wrong_kind_facts = [wrong_kind_finding];
    let wrong_kind_keys = [wrong_kind_key];
    let wrong_kind_view = view_for_many(&wrong_kind_facts, &wrong_kind_keys);
    let wrong_kind_safe = safe_report(&wrong_kind_view);
    let (right_kind_finding, right_kind_key) = finding(
        subject,
        CheckId::IdleWorkspace.as_str(),
        "AWS::WorkSpaces::Workspace",
        AmountBasis::Gross { usd_micros: 1_000 },
    );
    let (directory_finding, directory_key) = finding(
        subject,
        CheckId::UnusedDirectory.as_str(),
        "AWS::DirectoryService::MicrosoftAD",
        AmountBasis::Gross { usd_micros: 1_000 },
    );
    let facts = [right_kind_finding, directory_finding];
    let keys = [right_kind_key, directory_key];
    let view = view_for_many(&facts, &keys);
    let safe = safe_report(&view);
    let amounts = [
        BatchReportAmount {
            subject,
            resource: resource_key(subject, "AWS::DirectoryService::MicrosoftAD"),
            kind: SubjectKind::Directory,
            amount: "0.00001",
            currency: "USD",
            period: BillingPeriod::Monthly,
        },
        BatchReportAmount {
            subject,
            resource: resource_key(subject, "AWS::WorkSpaces::Workspace"),
            kind: SubjectKind::Workspace,
            amount: "0.001",
            currency: "USD",
            period: BillingPeriod::Monthly,
        },
    ];
    let reversed_amounts = [amounts[1].clone(), amounts[0].clone()];
    let workspace_first = [
        scoped(subject, workspace),
        scoped(subject, directory),
        scoped(subject, workspace),
    ];
    let directory_first = [
        scoped(subject, directory),
        scoped(subject, workspace),
        scoped(subject, directory),
    ];
    let mut workspace_csv = None;
    for rows in [&workspace_first, &directory_first] {
        let assessments = assess_other(rows, rates).expect("distinct deployed kinds stay distinct");
        assert_eq!(assessments.len(), 2);
        let workspace_result = assessments
            .iter()
            .find(|item| item.check == CheckId::IdleWorkspace)
            .expect("workspace check remains present");
        assert_eq!(workspace_result.kind, SubjectKind::Workspace);
        assert_eq!(workspace_result.subject, subject);
        assert_eq!(workspace_result.evidence_reference, Some(REFERENCE));
        assert_eq!(workspace_result.period, Some(PERIOD));
        assert_eq!(
            workspace_result.classification,
            Classification::Priced {
                monthly_savings: 1_000,
                remediation: Some(
                    inventory_assessment::waste::wother04::Remediation::StopWorkspace
                ),
            }
        );
        let directory_result = assessments
            .iter()
            .find(|item| item.check == CheckId::UnusedDirectory)
            .expect("directory check remains present");
        assert_eq!(directory_result.kind, SubjectKind::Directory);
        assert_eq!(directory_result.subject, subject);
        assert_eq!(directory_result.edition, directory.edition);
        assert_eq!(directory_result.evidence_reference, Some(REFERENCE));
        assert_eq!(directory_result.period, Some(PERIOD));
        assert_eq!(
            directory_result.classification,
            Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved),
        );
        assert_eq!(
            assess_other(rows, rates).expect("identical input replay"),
            assessments
        );
        let batch_amounts = if rows[0].1.kind == SubjectKind::Workspace {
            &amounts
        } else {
            &reversed_amounts
        };
        let report = assess_other_csv(rows, rates, &view, &safe, batch_amounts)
            .expect("typed same-name entries bind independently");
        assert_eq!(report.assessments, assessments);
        assert_eq!(report.csv.matches("\r\n").count(), 2);
        assert_eq!(
            report.csv,
            "account,amount,currency,period,coverage\r\n123456789012,0.001,USD,monthly,known\r\n",
            "a same-ID directory finding cannot be projected as workspace savings",
        );
        if let Some(expected) = &workspace_csv {
            assert_eq!(
                &report.csv, expected,
                "input order cannot change savings binding"
            );
        } else {
            workspace_csv = Some(report.csv.clone());
        }
        assert_eq!(
            assess_other_csv(rows, rates, &view, &safe, batch_amounts)
                .expect("identical report replay"),
            report,
        );
        assert_eq!(
            project_assessment_csv(workspace_result, &view, &safe, "0.001")
                .expect("typed workspace projection"),
            report.csv,
        );
        assert_eq!(
            project_assessment_csv(
                workspace_result,
                &wrong_kind_view,
                &wrong_kind_safe,
                "0.001",
            ),
            Err(ProjectionError::UnboundFinding),
            "same bare subject and rule cannot bind a directory resource as a workspace",
        );
        assert_eq!(
            project_assessment_csv(directory_result, &view, &safe, "0.00001"),
            Err(ProjectionError::NotPriced),
            "the directory without authoritative indexed edition cannot become priced",
        );
    }

    for rows in [
        [
            scoped(subject, workspace),
            scoped(subject, workspace_evidence(Some(31))),
            scoped(subject, directory),
        ],
        [
            scoped(subject, workspace_evidence(Some(31))),
            scoped(subject, workspace),
            scoped(subject, directory),
        ],
    ] {
        let assessments = assess_other(&rows, rates).expect("same-resource conflict is retained");
        assert_eq!(assessments.len(), 2);
        assert_eq!(
            assessments
                .iter()
                .find(|item| item.check == CheckId::IdleWorkspace)
                .unwrap()
                .classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
        );
        assert_eq!(
            assessments
                .iter()
                .find(|item| item.check == CheckId::UnusedDirectory)
                .unwrap()
                .classification,
            Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved),
        );
        let report = assess_other_csv(&rows, rates, &view, &safe, &amounts)
            .expect("conflicted workspace cannot yield a partial savings row");
        assert_eq!(report.assessments, assessments);
        assert_eq!(report.csv.matches("\r\n").count(), 1);
        assert!(!report.csv.contains("0.001"));
    }
    for rows in [&workspace_first, &directory_first] {
        assert_eq!(
            assess_other(rows, rates)
                .expect("recovery after conflict")
                .len(),
            2
        );
        assert_eq!(
            assess_other_csv(rows, rates, &view, &safe, &amounts)
                .expect("scoped projection recovers without stale conflict")
                .csv,
            workspace_csv
                .as_deref()
                .expect("successful projection recorded"),
        );
    }
}

#[test]
fn indexed_workspace_prices_projects_and_recovers_at_real_consumer_boundary() {
    let index = workspace_index();
    let quote = indexed_workspace_quote(&index, SUBJECT);
    assert_eq!(quote.amount_micros(), 25);
    assert_eq!(quote.currency(), *b"USD");
    assert_eq!(quote.source_document_sha256(), *index.source_sha256());
    assert_eq!(quote.source_date().ordinal(), ASSESSMENT_DAY);
    assert_ne!(quote.source_document_sha256(), [0; 32]);
    assert_eq!(quote.unit(), PriceUnit::BundleHour);
    assert_eq!(quote.service(), PriceService::WorkSpaces);
    assert_eq!(
        quote.scope(),
        resource_scope(SUBJECT, "AWS::WorkSpaces::Workspace")
    );
    assert_eq!(quote.period(), PERIOD);
    assert_eq!(quote.source_offer_ordinal(), 0);
    assert_eq!(quote.source_rate_ordinal(), 0);
    assert_eq!(quote.effective_date().ordinal(), ASSESSMENT_DAY - 14);
    assert_eq!(quote.assessment_date().ordinal(), ASSESSMENT_DAY);

    let rates = workspace_rates(quote);
    let valid = workspace_evidence(Some(30));
    let rows = [scoped(SUBJECT, valid)];
    let mut assessments = assess_other(&rows, rates).expect("consumer assessment");
    assert_eq!(assessments.len(), 1);
    let accepted = assessments.remove(0);
    assert_eq!(accepted.subject, SUBJECT);
    assert_eq!(accepted.check, CheckId::IdleWorkspace);
    assert_eq!(accepted.edition, None);
    assert_eq!(
        accepted.classification,
        Classification::Priced {
            monthly_savings: 1_000,
            remediation: Some(inventory_assessment::waste::wother04::Remediation::StopWorkspace),
        }
    );

    let (fact, key) = finding(
        SUBJECT,
        CheckId::IdleWorkspace.as_str(),
        "AWS::WorkSpaces::Workspace",
        AmountBasis::Gross { usd_micros: 1_000 },
    );
    let view = view_for(&fact, &key);
    let safe = safe_report(&view);
    let amount_rows = amount(SUBJECT, SubjectKind::Workspace, "0.001");
    let report = assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
        .expect("indexed, assessed workspace projects");
    assert_eq!(report.assessments, [accepted]);
    assert_eq!(
        report.csv,
        "account,amount,currency,period,coverage\r\n123456789012,0.001,USD,monthly,known\r\n"
    );
    assert_eq!(report.assessments[0].evidence_reference, Some(REFERENCE));
    assert_eq!(report.assessments[0].period, Some(PERIOD));
    assert_eq!(report.assessments[0].edition, None);
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
            .expect("repeated accepted case")
            .csv,
        report.csv,
    );
    assert_eq!(
        project_assessment_csv(&accepted, &view, &safe, "0.001").expect("individual projection"),
        report.csv,
    );

    for (days, expected) in [
        (Some(29), Classification::BelowThreshold { unused_days: 29 }),
        (
            None,
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
        ),
    ] {
        let adverse_rows = [scoped(SUBJECT, workspace_evidence(days))];
        let adverse = assess_other(&adverse_rows, rates).expect("adverse assessment");
        assert_eq!(adverse.len(), 1);
        assert_eq!(adverse[0].classification, expected);
        assert_eq!(
            project_assessment_csv(&adverse[0], &view, &safe, "0.001"),
            Err(ProjectionError::NotPriced),
        );
        let adverse_report = assess_other_csv(&adverse_rows, rates, &view, &safe, &amount_rows)
            .expect("adverse evidence remains explicitly unpriced");
        assert_eq!(adverse_report.assessments[0].classification, expected);
        assert_eq!(adverse_report.csv.matches("\r\n").count(), 1);
        assert!(!adverse_report.csv.contains("0.001"));
    }
    let wrong_resource_scope = SubjectEvidence {
        pricing_scope: Some(resource_scope(
            "another-workspace",
            "AWS::WorkSpaces::Workspace",
        )),
        ..valid
    };
    let wrong_scope_rows = [scoped(SUBJECT, wrong_resource_scope)];
    let wrong_scope_assessment = assess_other(&wrong_scope_rows, rates)
        .expect("mismatched resource scope remains an explicit assessment");
    assert_eq!(
        wrong_scope_assessment[0].classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceScope),
    );
    let (wrong_resource_fact, mut wrong_resource_key) = finding(
        SUBJECT,
        CheckId::IdleWorkspace.as_str(),
        "AWS::WorkSpaces::Workspace",
        AmountBasis::Gross { usd_micros: 1_000 },
    );
    wrong_resource_key.region = Region::parse("us-west-2").expect("different resource region");
    let wrong_resource_view = view_for(&wrong_resource_fact, &wrong_resource_key);
    let wrong_resource_safe = safe_report(&wrong_resource_view);
    let wrong_resource_inputs = [scoped(SUBJECT, valid)];
    let wrong_resource_report = assess_other_csv(
        &wrong_resource_inputs,
        rates,
        &wrong_resource_view,
        &wrong_resource_safe,
        &amount_rows,
    );
    assert!(matches!(
        wrong_resource_report,
        Err(ProjectionError::UnboundFinding)
    ));
    let missing_identity = SubjectEvidence {
        evidence_reference: None,
        ..valid
    };
    let missing_identity_rows = [scoped(SUBJECT, missing_identity)];
    let missing_identity_assessment =
        assess_other(&missing_identity_rows, rates).expect("missing required identity");
    assert_eq!(missing_identity_assessment.len(), 1);
    assert_eq!(
        missing_identity_assessment[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity),
    );
    let missing_identity_report =
        assess_other_csv(&missing_identity_rows, rates, &view, &safe, &amount_rows)
            .expect("missing identity produces no savings publication");
    assert_eq!(
        missing_identity_report.assessments,
        missing_identity_assessment,
    );
    assert_eq!(missing_identity_report.csv.matches("\r\n").count(), 1);
    assert!(!missing_identity_report.csv.contains("0.001"));
    for days in [30, 31] {
        let threshold_rows = [scoped(SUBJECT, workspace_evidence(Some(days)))];
        let threshold_assessment = assess_other(&threshold_rows, rates).expect("threshold case");
        assert_eq!(threshold_assessment, [accepted]);
        assert_eq!(
            project_assessment_csv(&threshold_assessment[0], &view, &safe, "0.001")
                .expect("threshold quote projects"),
            report.csv,
        );
    }
    let duplicate = [scoped(SUBJECT, valid), scoped(SUBJECT, valid)];
    let deduplicated = assess_other(&duplicate, rates).expect("duplicate evidence");
    assert_eq!(deduplicated, [accepted]);
    let conflict = [
        scoped(SUBJECT, valid),
        scoped(SUBJECT, workspace_evidence(Some(31))),
    ];
    let conflicted = assess_other(&conflict, rates).expect("conflicting duplicate evidence");
    assert_eq!(conflicted.len(), 1);
    assert_eq!(
        conflicted[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
    );
    let conflict_report = assess_other_csv(&conflict, rates, &view, &safe, &amount_rows)
        .expect("conflicting workspace input publishes no partial result");
    assert_eq!(conflict_report.assessments, conflicted);
    assert_eq!(conflict_report.csv.matches("\r\n").count(), 1);
    assert!(!conflict_report.csv.contains("0.001"));
    let rejected_rows = [scoped(
        SUBJECT,
        workspace_evidence_with_state(Some(30), WorkspaceState::Running),
    )];
    let rejected = assess_other(&rejected_rows, rates).expect("workspace running counterexample");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].classification, Classification::NotEligible);
    assert_eq!(
        assess_other_csv(&rejected_rows, rates, &view, &safe, &amount_rows)
            .expect("running workspace has no projected savings")
            .csv
            .matches("\r\n")
            .count(),
        1,
    );
    assert_eq!(
        assess_other_csv(&duplicate, rates, &view, &safe, &amount_rows)
            .expect("duplicate projects once")
            .csv,
        report.csv,
    );
    let recovered = assess_other(&rows, rates).expect("valid recovery after rejection");
    assert_eq!(recovered, [accepted]);
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
            .expect("valid report recovery")
            .csv,
        report.csv,
    );

    let locked = SubjectEvidence {
        retention_locked: true,
        ..valid
    };
    let locked_rows = [scoped(SUBJECT, locked)];
    let locked_assessment = assess_other(&locked_rows, rates).expect("retained workspace");
    assert_eq!(
        locked_assessment[0].classification,
        Classification::Priced {
            monthly_savings: 1_000,
            remediation: None,
        },
    );
}

#[test]
fn indexed_directory_edition_prices_projects_and_recovers_at_consumer_boundary() {
    let generic_index = directory_index();
    assert!(
        PriceQuote::from_indexed_directory_rate(
            &generic_index,
            indexed_rate(&generic_index, "DS-SKU", "DS-SKU.T1.SharedRate"),
            DirectoryEdition::MicrosoftAd,
            PriceDate::new(ASSESSMENT_DAY).expect("assessment date"),
            resource_scope(DIRECTORY, "AWS::DirectoryService::MicrosoftAD"),
            PERIOD,
        )
        .is_none()
    );
    for (subject, edition, kind) in [
        (
            DIRECTORY,
            DirectoryEdition::MicrosoftAd,
            "AWS::DirectoryService::MicrosoftAD",
        ),
        (
            "dir-simple",
            DirectoryEdition::SimpleAd,
            "AWS::DirectoryService::SimpleAD",
        ),
        (
            "dir-connector",
            DirectoryEdition::AdConnector,
            "AWS::DirectoryService::ADConnector",
        ),
    ] {
        let index = directory_index_for(edition);
        let scope = resource_scope(subject, kind);
        let quote = PriceQuote::from_indexed_directory_rate(
            &index,
            indexed_directory_rate(&index, edition),
            edition,
            PriceDate::new(ASSESSMENT_DAY).expect("assessment date"),
            scope,
            PERIOD,
        )
        .expect("directory edition is bound to a verified indexed monthly quote");
        assert_eq!(quote.amount_micros(), 1_000);
        assert_eq!(quote.scope(), scope);
        assert_eq!(quote.unit(), PriceUnit::DirectoryMonth);
        assert_eq!(quote.service(), PriceService::DirectoryService);
        assert_eq!(quote.period(), PERIOD);
        assert_eq!(quote.source_document_sha256(), *index.source_sha256());
        let configured_rates = ResolvedRates {
            unused_bundle_hours: None,
            rate_per_hour_month: None,
            directory_fee: Some(DirectoryRate {
                edition,
                fee_per_month: quote.amount_micros(),
            }),
            pricing_evidence: Some(PricingEvidence {
                unused_hours: None,
                workspace_hourly_rate: None,
                directory_count: Some(ProvenQuantity {
                    amount: 1,
                    unit: ProvenQuantityUnit::DirectoryCount,
                    evidence_reference: REFERENCE,
                    period: PERIOD,
                    scope,
                }),
                directory_monthly_rate: Some(quote),
            }),
        };
        let evidence = directory_evidence_for(subject, Some(30), edition);
        let rows = [scoped(subject, evidence)];
        let mut assessments =
            assess_other(&rows, configured_rates).expect("directory consumer assessment");
        assert_eq!(assessments.len(), 1);
        let accepted = assessments.remove(0);
        assert_eq!(accepted.subject, subject);
        assert_eq!(accepted.kind, SubjectKind::Directory);
        assert_eq!(accepted.check, CheckId::UnusedDirectory);
        assert_eq!(accepted.evidence_reference, Some(REFERENCE));
        assert_eq!(accepted.period, Some(PERIOD));
        assert_eq!(accepted.edition, Some(edition));
        assert_eq!(
            accepted.classification,
            Classification::Priced {
                monthly_savings: 1_000,
                remediation: Some(
                    inventory_assessment::waste::wother04::Remediation::DeleteDirectory,
                ),
            }
        );
        assert_eq!(
            assess_other(&rows, configured_rates).expect("repeated assessment"),
            [accepted]
        );

        let (fact, key) = finding(
            subject,
            CheckId::UnusedDirectory.as_str(),
            kind,
            AmountBasis::Gross { usd_micros: 1_000 },
        );
        let view = view_for(&fact, &key);
        let safe = safe_report(&view);
        let amount_rows = amount_for_kind(subject, SubjectKind::Directory, kind, "0.001");
        let report = assess_other_csv(&rows, configured_rates, &view, &safe, &amount_rows)
            .expect("indexed directory assessment projects with matching resource identity");
        assert_eq!(report.assessments, [accepted]);
        assert_eq!(
            report.csv,
            "account,amount,currency,period,coverage\r\n123456789012,0.001,USD,monthly,known\r\n"
        );
        assert_eq!(
            project_assessment_csv(&accepted, &view, &safe, "0.001")
                .expect("typed directory projection"),
            report.csv,
        );
        assert_eq!(
            assess_other_csv(&rows, configured_rates, &view, &safe, &amount_rows)
                .expect("repeated projected assessment"),
            report,
        );

        let mismatched_edition = if edition == DirectoryEdition::MicrosoftAd {
            DirectoryEdition::SimpleAd
        } else {
            DirectoryEdition::MicrosoftAd
        };
        let mismatched_index = directory_index_for(mismatched_edition);
        let mismatched_quote = PriceQuote::from_indexed_directory_rate(
            &mismatched_index,
            indexed_directory_rate(&mismatched_index, mismatched_edition),
            mismatched_edition,
            PriceDate::new(ASSESSMENT_DAY).expect("assessment date"),
            scope,
            PERIOD,
        )
        .expect("quote is bound to its indexed edition");
        let mut mismatched_pricing = configured_rates
            .pricing_evidence
            .expect("directory pricing");
        mismatched_pricing.directory_monthly_rate = Some(mismatched_quote);
        let mismatched_rates = ResolvedRates {
            pricing_evidence: Some(mismatched_pricing),
            ..configured_rates
        };
        let mismatched = assess_other(&rows, mismatched_rates).expect("edition mismatch rejected");
        assert_eq!(mismatched.len(), 1);
        assert_eq!(
            mismatched[0].classification,
            Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
        );
        let mismatched_report =
            assess_other_csv(&rows, mismatched_rates, &view, &safe, &amount_rows)
                .expect("edition mismatch publishes no savings");
        assert_eq!(mismatched_report.assessments, mismatched);
        assert_eq!(mismatched_report.csv.matches("\r\n").count(), 1);
        assert!(!mismatched_report.csv.contains("0.001"));

        for (rejected_evidence, expected) in [
            (
                SubjectEvidence {
                    unused_days: None,
                    ..evidence
                },
                Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
            ),
            (
                SubjectEvidence {
                    scope: DependencyScope::Unknown,
                    ..evidence
                },
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            ),
            (
                SubjectEvidence {
                    active_dependencies: Some(1),
                    ..evidence
                },
                Classification::NotEligible,
            ),
        ] {
            let rejected_rows = [scoped(subject, rejected_evidence)];
            let rejected =
                assess_other(&rejected_rows, configured_rates).expect("directory rejection");
            assert_eq!(rejected.len(), 1);
            assert_eq!(rejected[0].subject, subject);
            assert_eq!(rejected[0].classification, expected);
            assert!(!matches!(
                rejected[0].classification,
                Classification::Priced { .. }
            ));
            let rejected_report =
                assess_other_csv(&rejected_rows, configured_rates, &view, &safe, &amount_rows)
                    .expect("rejected directory does not publish stale savings");
            assert_eq!(rejected_report.assessments, rejected);
            assert_eq!(rejected_report.csv.matches("\r\n").count(), 1);
            assert!(!rejected_report.csv.contains("0.001"));
            assert_eq!(
                project_assessment_csv(&rejected[0], &view, &safe, "0.001"),
                Err(ProjectionError::NotPriced),
            );
        }

        for (days, expected) in [
            (29, Classification::BelowThreshold { unused_days: 29 }),
            (
                31,
                Classification::Priced {
                    monthly_savings: 1_000,
                    remediation: Some(
                        inventory_assessment::waste::wother04::Remediation::DeleteDirectory,
                    ),
                },
            ),
        ] {
            let boundary_rows = [scoped(
                subject,
                directory_evidence_for(subject, Some(days), edition),
            )];
            let boundary =
                assess_other(&boundary_rows, configured_rates).expect("directory threshold");
            assert_eq!(boundary.len(), 1);
            assert_eq!(boundary[0].classification, expected);
        }
        let duplicate_rows = [scoped(subject, evidence), scoped(subject, evidence)];
        assert_eq!(
            assess_other(&duplicate_rows, configured_rates).expect("duplicate directory evidence"),
            [accepted],
        );
        let retained = SubjectEvidence {
            retention_locked: true,
            ..evidence
        };
        let retained_rows = [scoped(subject, retained)];
        assert_eq!(
            assess_other(&retained_rows, configured_rates).expect("retained directory assessment")
                [0]
            .classification,
            Classification::Priced {
                monthly_savings: 1_000,
                remediation: None,
            },
        );
        assert_eq!(
            assess_other(&rows, configured_rates).expect("recovery after rejected cases"),
            [accepted],
        );
        assert_eq!(
            assess_other_csv(&rows, configured_rates, &view, &safe, &amount_rows)
                .expect("projected recovery after rejected cases"),
            report,
        );
    }
}

#[test]
fn directory_public_boundary_deduplicates_and_rejects_stale_results() {
    let workspace_rows = [scoped(WORKSPACE, workspace_evidence(Some(30)))];
    let workspace_price_index = workspace_index();
    let workspace_rates =
        workspace_rates(indexed_workspace_quote(&workspace_price_index, WORKSPACE));
    let priced_workspace =
        assess_other(&workspace_rows, workspace_rates).expect("priced workspace before directory");
    assert_eq!(priced_workspace.len(), 1);
    assert_eq!(
        priced_workspace[0].classification,
        Classification::Priced {
            monthly_savings: 1_000,
            remediation: Some(inventory_assessment::waste::wother04::Remediation::StopWorkspace),
        }
    );

    let evidence = directory_evidence(Some(30));
    let duplicate_rows = [scoped(DIRECTORY, evidence), scoped(DIRECTORY, evidence)];
    let assessed = assess_other(&duplicate_rows, directory_rates()).expect("directory boundary");
    assert_eq!(assessed.len(), 1);
    assert_eq!(assessed[0].subject, DIRECTORY);
    assert_eq!(assessed[0].check, CheckId::UnusedDirectory);
    assert_eq!(
        assessed[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved)
    );

    let active = SubjectEvidence {
        active_dependencies: Some(1),
        ..evidence
    };
    let active_rows = [scoped(DIRECTORY, active)];
    let active_assessed = assess_other(&active_rows, directory_rates()).expect("active directory");
    assert_eq!(active_assessed.len(), 1);
    assert_eq!(
        active_assessed[0].classification,
        Classification::NotEligible
    );
    assert_eq!(active_assessed[0].subject, DIRECTORY);
    assert!(!matches!(
        active_assessed[0].classification,
        Classification::Priced { .. }
    ));

    let missing_interval = SubjectEvidence {
        unused_days: None,
        ..evidence
    };
    let missing_rows = [scoped(DIRECTORY, missing_interval)];
    let missing_assessed =
        assess_other(&missing_rows, directory_rates()).expect("missing interval");
    assert_eq!(missing_assessed.len(), 1);
    assert_eq!(
        missing_assessed[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(missing_assessed[0].subject, DIRECTORY);
    assert!(!matches!(
        missing_assessed[0].classification,
        Classification::Priced { .. }
    ));

    let rows = [scoped(DIRECTORY, evidence)];
    let rates_with_evidence = directory_rates();
    let unresolved_with_evidence =
        assess_other(&rows, rates_with_evidence).expect("unresolved directory quote");
    let mut rates_without_evidence = rates_with_evidence;
    rates_without_evidence.pricing_evidence = None;
    let unresolved_without_evidence = assess_other(&rows, rates_without_evidence)
        .expect("unresolved directory quote without pricing evidence");
    assert_eq!(unresolved_with_evidence.len(), 1);
    assert_eq!(
        unresolved_with_evidence[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved)
    );
    assert_eq!(unresolved_with_evidence[0].subject, DIRECTORY);
    assert!(!matches!(
        unresolved_with_evidence[0].classification,
        Classification::Priced { .. }
    ));
    assert_eq!(unresolved_without_evidence, unresolved_with_evidence);
    assert_eq!(
        assess_other(&workspace_rows, workspace_rates).expect("workspace recovery"),
        priced_workspace
    );
}
fn directory_indexed_month_stays_unpriced_without_edition_provenance() {
    let directory_price_index = directory_index();
    let directory_resolved = indexed_rate(&directory_price_index, "DS-SKU", "DS-SKU.T1.SharedRate");
    assert_eq!(
        directory_resolved.offer().product_family(),
        Some("AWS Directory Service")
    );
    assert_eq!(directory_resolved.rate().unit(), "Month");
    assert_eq!(directory_resolved.rate().amount().scaled_units(), 100_000);
    let directory_month = PriceQuote::from_indexed_rate(
        &directory_price_index,
        directory_resolved,
        PriceUnit::DirectoryMonth,
        PriceService::DirectoryService,
        PriceDate::new(ASSESSMENT_DAY).expect("assessment date"),
        resource_scope(DIRECTORY, "AWS::DirectoryService::MicrosoftAD"),
        PERIOD,
    );
    let directory_month = directory_month.expect("valid indexed directory-month quote");
    assert_eq!(directory_month.amount_micros(), 1_000);
    let mut rates = directory_rates();
    rates.pricing_evidence = Some(PricingEvidence {
        unused_hours: None,
        workspace_hourly_rate: None,
        directory_count: Some(ProvenQuantity {
            amount: 1,
            unit: ProvenQuantityUnit::DirectoryCount,
            evidence_reference: REFERENCE,
            period: PERIOD,
            scope: resource_scope(DIRECTORY, "AWS::DirectoryService::MicrosoftAD"),
        }),
        directory_monthly_rate: Some(directory_month),
    });
    rates.directory_fee = Some(DirectoryRate {
        edition: DirectoryEdition::MicrosoftAd,
        fee_per_month: directory_month.amount_micros(),
    });
    let valid = directory_evidence(Some(30));
    let rows = [scoped(DIRECTORY, valid)];
    let assessment = assess_other(&rows, rates).expect("directory assessment");
    assert_eq!(assessment.len(), 1);
    assert_eq!(assessment[0].check, CheckId::UnusedDirectory);
    assert_eq!(assessment[0].subject, DIRECTORY);
    assert_eq!(
        assessment[0].classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
    );
    let key = resource_key(DIRECTORY, "AWS::DirectoryService::MicrosoftAD");
    let view = view_without_findings(&key);
    let safe = safe_report(&view);
    let amount_rows = amount(DIRECTORY, SubjectKind::Directory, "0.000001");
    let report = assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
        .expect("unpriced directory report");
    assert_eq!(report.assessments, assessment);
    assert_eq!(report.csv.matches("\r\n").count(), 1);
    assert!(!report.csv.contains("0.000001"));
    assert_eq!(
        assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
            .expect("repeat explicit unpriced directory report"),
        report,
    );
    assert_eq!(
        project_assessment_csv(&assessment[0], &view, &safe, "0.000001"),
        Err(ProjectionError::NotPriced),
    );

    let below_rows = [scoped(DIRECTORY, directory_evidence(Some(29)))];
    let below = assess_other(&below_rows, rates).expect("below-threshold directory");
    let threshold_rows = [scoped(DIRECTORY, directory_evidence(Some(30)))];
    let at_threshold = assess_other(&threshold_rows, rates).expect("threshold directory");
    assert_eq!(
        at_threshold[0].classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
    );
    let above_threshold_rows = [scoped(DIRECTORY, directory_evidence(Some(31)))];
    let above_threshold =
        assess_other(&above_threshold_rows, rates).expect("above-threshold directory");
    assert_eq!(
        above_threshold[0].classification,
        Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch),
    );
    assert_eq!(
        below[0].classification,
        Classification::BelowThreshold { unused_days: 29 }
    );
    let missing_scope = SubjectEvidence {
        scope: DependencyScope::Unknown,
        ..valid
    };
    let missing_scope_rows = [scoped(DIRECTORY, missing_scope)];
    let rejected = assess_other(&missing_scope_rows, rates).expect("scope rejection");
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    );
    let rejected_report = assess_other_csv(&missing_scope_rows, rates, &view, &safe, &amount_rows)
        .expect("missing directory scope publishes no partial saving");
    assert_eq!(rejected_report.assessments, rejected);
    assert_eq!(rejected_report.csv.matches("\r\n").count(), 1);
    assert!(!rejected_report.csv.contains("0.000001"));
    let active = SubjectEvidence {
        active_dependencies: Some(1),
        ..valid
    };
    let active_rows = [scoped(DIRECTORY, active)];
    let active_result = assess_other(&active_rows, rates).expect("active dependency");
    assert_eq!(active_result[0].classification, Classification::NotEligible);
    let active_report = assess_other_csv(&active_rows, rates, &view, &safe, &amount_rows)
        .expect("active directory publishes no saving");
    assert_eq!(active_report.assessments, active_result);
    assert_eq!(active_report.csv.matches("\r\n").count(), 1);
    assert!(!active_report.csv.contains("0.000001"));
    let recovered =
        assess_other(&rows, rates).expect("recovery preserves explicit unpriced reason");
    assert_eq!(recovered, assessment);
    let recovered_report = assess_other_csv(&rows, rates, &view, &safe, &amount_rows)
        .expect("directory report recovers without a stale result");
    assert_eq!(recovered_report.assessments, assessment);
    assert_eq!(recovered_report.csv, report.csv);

    for (subject, edition, kind) in [
        (
            DIRECTORY,
            DirectoryEdition::MicrosoftAd,
            "AWS::DirectoryService::MicrosoftAD",
        ),
        (
            "dir-simple",
            DirectoryEdition::SimpleAd,
            "AWS::DirectoryService::SimpleAD",
        ),
        (
            "dir-connector",
            DirectoryEdition::AdConnector,
            "AWS::DirectoryService::ADConnector",
        ),
    ] {
        let directory = directory_evidence_for(subject, Some(30), edition);
        let directory_rows = [scoped(subject, directory)];
        let results = assess_other(&directory_rows, rates).expect("deployed directory ID");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].subject, subject);
        assert_eq!(results[0].check, CheckId::UnusedDirectory);
        assert_eq!(
            results[0].classification,
            Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved),
        );
        assert_eq!(results[0].evidence_reference, Some(REFERENCE));
        assert_eq!(results[0].period, Some(PERIOD));
        let directory_key = resource_key(subject, kind);
        let directory_view = view_without_findings(&directory_key);
        let directory_safe = safe_report(&directory_view);
        let duplicate_rows = [scoped(subject, directory), scoped(subject, directory)];
        assert_eq!(
            assess_other(&duplicate_rows, rates)
                .expect("duplicate directory evidence yields one result"),
            results,
        );
        let directory_report = assess_other_csv(
            &directory_rows,
            rates,
            &directory_view,
            &directory_safe,
            &amount(subject, SubjectKind::Directory, "0.00001"),
        )
        .expect("single directory report");
        assert_eq!(
            assess_other_csv(
                &duplicate_rows,
                rates,
                &directory_view,
                &directory_safe,
                &amount(subject, SubjectKind::Directory, "0.00001"),
            )
            .expect("duplicate directory report"),
            directory_report,
        );
        let unpriced = directory_report;
        assert_eq!(unpriced.assessments, results);
        assert_eq!(unpriced.csv.matches("\r\n").count(), 1);
        assert!(!unpriced.csv.contains("0.00001"));
        assert_eq!(
            project_assessment_csv(&results[0], &directory_view, &directory_safe, "0.00001"),
            Err(ProjectionError::NotPriced),
        );
        let missing_dependencies = SubjectEvidence {
            active_dependencies: None,
            ..directory
        };
        let missing_dependency_rows = [scoped(subject, missing_dependencies)];
        let missing_report = assess_other_csv(
            &missing_dependency_rows,
            rates,
            &directory_view,
            &directory_safe,
            &amount(subject, SubjectKind::Directory, "0.00001"),
        )
        .expect("missing dependency count report");
        assert_eq!(missing_report.assessments.len(), 1);
        assert_eq!(missing_report.assessments[0].subject, subject);
        assert_eq!(
            missing_report.assessments[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        );
        assert_eq!(missing_report.csv.matches("\r\n").count(), 1);
        assert!(!missing_report.csv.contains("0.00001"));
        assert_eq!(
            assess_other_csv(
                &[scoped(subject, missing_dependencies)],
                rates,
                &directory_view,
                &directory_safe,
                &amount(subject, SubjectKind::Directory, "0.00001"),
            )
            .expect("missing dependency case after valid report"),
            missing_report,
        );
        for (rejected_evidence, expected) in [
            (
                SubjectEvidence {
                    unused_days: None,
                    ..directory
                },
                Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
            ),
            (
                SubjectEvidence {
                    scope: DependencyScope::Unknown,
                    ..directory
                },
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            ),
            (
                SubjectEvidence {
                    active_dependencies: None,
                    ..directory
                },
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            ),
            (
                SubjectEvidence {
                    active_dependencies: Some(1),
                    ..directory
                },
                Classification::NotEligible,
            ),
        ] {
            let rejected_rows = [scoped(subject, rejected_evidence)];
            let rejected = assess_other(&rejected_rows, rates).expect("directory adverse input");
            assert_eq!(rejected.len(), 1);
            assert_eq!(rejected[0].subject, subject);
            assert_eq!(rejected[0].classification, expected);
            let rejected_report = assess_other_csv(
                &rejected_rows,
                rates,
                &directory_view,
                &directory_safe,
                &amount(subject, SubjectKind::Directory, "0.00001"),
            )
            .expect("directory rejection has no partial publication");
            assert_eq!(rejected_report.assessments, rejected);
            assert_eq!(rejected_report.csv.matches("\r\n").count(), 1);
            assert!(!rejected_report.csv.contains("0.00001"));
        }
        let recovery_rows = [scoped(subject, directory)];
        let recovered = assess_other(&recovery_rows, rates).expect("directory recovery");
        assert_eq!(recovered, results);
        assert_eq!(unpriced.csv.matches("\r\n").count(), 1);
        assert!(!unpriced.csv.contains("0.00001"));
        assert_eq!(
            assess_other_csv(
                &[scoped(subject, directory)],
                rates,
                &directory_view,
                &directory_safe,
                &amount(subject, SubjectKind::Directory, "0.00001"),
            )
            .expect("directory recovery has no stale result"),
            unpriced,
        );
    }
}

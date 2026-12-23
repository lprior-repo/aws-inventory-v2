use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::PriceDate;
use inventory_assessment::prices::p02::ingest_offer_file;
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, rows as savings_rows,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wrds05::consumer::{
    DbObservation, RateSpecification, SavingsProjectionError, SavingsRow, project_savings_batch,
    project_savings_row,
};
use inventory_assessment::waste::wrds05::{
    CheckId, Classification, CleanupGuards, DbEvidence, DbKind, NotAssessedReason,
    REQUIRED_LOOKBACK_HOURS, Rates,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const OBSERVED_AT_MS: u64 = 1_770_000_000_000;
const PERIOD: u64 = 11;
const SOURCE: &[u8] = b"cloudwatch://lookback";
const RDS_DIMENSIONS: [(&str, &str); 2] =
    [("servicecode", "AmazonRDS"), ("regionCode", "us-east-1")];

const RDS_PRICE_DOCUMENT: &[u8] = br#"{
    "formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z",
    "products":{
        "THROUGHPUT-SKU":{"sku":"THROUGHPUT-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
        "UNRELATED-THROUGHPUT-SKU":{"sku":"UNRELATED-THROUGHPUT-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
        "STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
        "UNRELATED-STORAGE-SKU":{"sku":"UNRELATED-STORAGE-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}
    },
    "terms":{"OnDemand":{
        "THROUGHPUT-SKU":{"THROUGHPUT-SKU.OD":{"sku":"THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"THROUGHPUT-SKU.OD.mb":{"rateCode":"THROUGHPUT-SKU.OD.mb","description":"monthly throughput","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
        "UNRELATED-THROUGHPUT-SKU":{"UNRELATED-THROUGHPUT-SKU.OD":{"sku":"UNRELATED-THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"UNRELATED-THROUGHPUT-SKU.OD.mb":{"rateCode":"UNRELATED-THROUGHPUT-SKU.OD.mb","description":"unrelated throughput offer","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
        "STORAGE-SKU":{"STORAGE-SKU.OD":{"sku":"STORAGE-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"STORAGE-SKU.OD.gb":{"rateCode":"STORAGE-SKU.OD.gb","description":"storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0000000000"}}}}},
        "UNRELATED-STORAGE-SKU":{"UNRELATED-STORAGE-SKU.OD":{"sku":"UNRELATED-STORAGE-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"UNRELATED-STORAGE-SKU.OD.gb":{"rateCode":"UNRELATED-STORAGE-SKU.OD.gb","description":"unrelated storage offer","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0000000000"}}}}}
    }}
}"#;

#[derive(Clone, Copy)]
struct Case {
    check: CheckId,
    evidence: DbEvidence,
    missing: DbEvidence,
    active: DbEvidence,
    missing_reason: NotAssessedReason,
    unpriced_reason: NotAssessedReason,
}

fn cases() -> [Case; 2] {
    let throughput = DbEvidence {
        db_kind: DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        provisioned_throughput_mbps: Some(500),
        observed_peak_throughput_mbps: Some(0),
        observed_peak_utilization_percent: None,
        dependency_scope_proven: true,
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
    };
    let storage = DbEvidence {
        db_kind: DbKind::GeneralPurpose,
        allocated_gib: 400,
        provisioned_throughput_mbps: None,
        observed_peak_throughput_mbps: None,
        observed_peak_utilization_percent: Some(5),
        dependency_scope_proven: true,
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
    };
    [
        Case {
            check: CheckId::ExcessThroughput,
            evidence: throughput,
            missing: DbEvidence {
                observed_peak_throughput_mbps: None,
                ..throughput
            },
            active: DbEvidence {
                observed_peak_throughput_mbps: Some(600),
                ..throughput
            },
            missing_reason: NotAssessedReason::MissingThroughputObservation,
            unpriced_reason: NotAssessedReason::MissingThroughputRate,
        },
        Case {
            check: CheckId::UnderusedStorage,
            evidence: storage,
            missing: DbEvidence {
                observed_peak_utilization_percent: None,
                ..storage
            },
            active: DbEvidence {
                observed_peak_utilization_percent: Some(10),
                ..storage
            },
            missing_reason: NotAssessedReason::MissingObservation,
            unpriced_reason: NotAssessedReason::MissingStorageRate,
        },
    ]
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse("db-0abc1234")?,
    })
}

fn finding(
    check: CheckId,
    resource: &ResourceKey,
    evidence: DbEvidence,
) -> Result<Finding, Box<dyn Error>> {
    let observation = DbObservation::for_deployed_resource(resource, check, PERIOD, evidence);
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let version: &[u8] = match check {
        CheckId::ExcessThroughput => b"2",
        CheckId::UnderusedStorage => b"3",
    };
    Ok(Finding::new(
        check.finding_rule_id(),
        version,
        resource.id.as_str().as_bytes(),
        SOURCE,
        observation.evidence_reference(),
        PERIOD,
        envelope,
    )?)
}

fn published_rates(region: &Region) -> Result<Rates, Box<dyn Error>> {
    let index = ingest_offer_file(Partition::Aws, region.clone(), RDS_PRICE_DOCUMENT)?;
    Ok(Rates::from_price_index(
        &index,
        Some(RateSpecification {
            region,
            sku: "THROUGHPUT-SKU",
            dimensions: &RDS_DIMENSIONS,
            dimension_code: "THROUGHPUT-SKU.OD.mb",
            at: PriceDate::parse("2026-01-15")?,
        }),
        Some(RateSpecification {
            region,
            sku: "STORAGE-SKU",
            dimensions: &RDS_DIMENSIONS,
            dimension_code: "STORAGE-SKU.OD.gb",
            at: PriceDate::parse("2026-01-15")?,
        }),
    ))
}

fn row<'view>(
    finding: FindingView<'view>,
    evidence: DbEvidence,
    rates: Rates,
    cleanup_guards: CleanupGuards,
) -> Result<SavingsRow<'view>, Box<dyn Error>> {
    let observation = DbObservation::from_finding(finding, evidence)?;
    Ok(SavingsRow::from_observation(
        finding,
        observation,
        rates,
        100,
        cleanup_guards,
    )?)
}

fn assert_not_assessed(result: &Result<String, SavingsProjectionError>, reason: NotAssessedReason) {
    assert!(matches!(
        result,
        Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(actual)))
            if *actual == reason
    ));
}

fn assert_not_eligible(result: &Result<String, SavingsProjectionError>) {
    assert!(matches!(
        result,
        Err(SavingsProjectionError::NotPriced(
            Classification::NotEligible
        ))
    ));
}

fn with_report<T>(
    case_inputs: &[Case],
    run: impl FnOnce(
        &AssessmentView<'_>,
        &ShareSafeReport<'_>,
        &[FindingView<'_>],
        Rates,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let key = resource_key()?;
    let findings: Vec<Finding> = case_inputs
        .iter()
        .map(|case| finding(case.check, &key, case.evidence))
        .collect::<Result<_, _>>()?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let finding_refs: Vec<&Finding> = findings.iter().collect();
    let source_links = [(&key, SOURCE.as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status: SectionStatus::Partial,
        findings: &finding_refs,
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
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    let view = builder.finish();
    let accounts = vec![key.account.clone()];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let view_findings: Vec<FindingView<'_>> = view.findings().collect();
    let region = key.region.clone();
    let rates = published_rates(&region)?;
    run(&view, &safe, &view_findings, rates)
}

#[test]
fn public_batch_keeps_distinct_check_ids_for_one_rds_resource() -> Result<(), Box<dyn Error>> {
    let fixture_cases = cases();
    with_report(&fixture_cases, |view, safe, findings, rates| {
        let mut rows = Vec::with_capacity(fixture_cases.len());
        let mut typed_inputs = Vec::with_capacity(fixture_cases.len());
        for case in fixture_cases {
            let finding = findings
                .iter()
                .copied()
                .find(|finding| finding.finding().rule_id() == case.check.finding_rule_id())
                .ok_or("missing finding for distinct RDS check")?;
            assert_eq!(finding.resource().id.as_str(), "db-0abc1234");
            rows.push(SavingsRow::from_observation(
                finding,
                DbObservation::from_finding(finding, case.evidence)?,
                rates,
                100,
                CleanupGuards::default(),
            )?);
            typed_inputs.push(SavingsRecommendationInput::new(
                finding,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?);
        }
        let typed_rows = savings_rows(view, safe, &typed_inputs)?.collect::<Vec<_>>();
        assert_eq!(typed_rows.len(), 2);
        let mut typed_rule_ids = typed_rows
            .iter()
            .map(|row| row.finding_id())
            .collect::<Vec<_>>();
        typed_rule_ids.sort_unstable();
        let mut expected_rule_ids = findings
            .iter()
            .filter(|finding| {
                fixture_cases
                    .iter()
                    .any(|case| case.check.finding_rule_id() == finding.finding().rule_id())
            })
            .map(|finding| finding.stable_id())
            .collect::<Vec<_>>();
        expected_rule_ids.sort_unstable();
        assert_eq!(typed_rule_ids, expected_rule_ids);
        for typed_row in &typed_rows {
            assert_eq!(
                findings
                    .iter()
                    .copied()
                    .find(|finding| finding.stable_id() == typed_row.finding_id())
                    .ok_or("missing typed RDS finding")?
                    .resource()
                    .id
                    .as_str(),
                "db-0abc1234"
            );
        }
        for (case, row) in fixture_cases.iter().zip(&rows) {
            let projected = project_savings_row(view, safe, row)?;
            assert!(projected.ends_with(match case.check {
                CheckId::ExcessThroughput => "123456789012,984.000000,USD,monthly,known\r\n",
                CheckId::UnderusedStorage => "123456789012,300.000000,USD,monthly,known\r\n",
            }));
        }
        let batch = project_savings_batch(view, safe, &rows)?;
        assert!(batch.contains("123456789012,984.000000,USD,monthly,known\r\n"));
        assert!(batch.contains("123456789012,300.000000,USD,monthly,known\r\n"));
        for case in fixture_cases {
            let recovery_case = Case {
                check: case.check,
                evidence: case.evidence,
                ..case
            };
            with_report(
                std::slice::from_ref(&recovery_case),
                |recovery_view, recovery_safe, recovery_findings, recovery_rates| {
                    let recovery_finding = recovery_findings
                        .first()
                        .copied()
                        .ok_or("missing RDS recovery finding")?;
                    let recovered = row(
                        recovery_finding,
                        recovery_case.evidence,
                        recovery_rates,
                        CleanupGuards::default(),
                    )?;
                    let result = project_savings_row(recovery_view, recovery_safe, &recovered)?;
                    assert!(result.ends_with(match case.check {
                        CheckId::ExcessThroughput =>
                            "123456789012,984.000000,USD,monthly,known\r\n",
                        CheckId::UnderusedStorage =>
                            "123456789012,300.000000,USD,monthly,known\r\n",
                    }));
                    Ok(())
                },
            )?;
        }
        assert_ne!(typed_rows[0].finding_id(), typed_rows[1].finding_id());
        assert_ne!(
            typed_rows[0].evidence_reference(),
            typed_rows[1].evidence_reference()
        );
        assert_eq!(project_savings_batch(view, safe, &rows)?, batch);
        Ok(())
    })
}

#[test]
fn unrelated_same_unit_sku_cannot_authorize_public_savings() -> Result<(), Box<dyn Error>> {
    for case in cases() {
        with_report(std::slice::from_ref(&case), |view, safe, findings, _| {
            let region = Region::parse("us-east-1")?;
            let index = ingest_offer_file(Partition::Aws, region.clone(), RDS_PRICE_DOCUMENT)?;
            let (sku, dimension_code) = match case.check {
                CheckId::ExcessThroughput => {
                    ("UNRELATED-THROUGHPUT-SKU", "UNRELATED-THROUGHPUT-SKU.OD.mb")
                }
                CheckId::UnderusedStorage => {
                    ("UNRELATED-STORAGE-SKU", "UNRELATED-STORAGE-SKU.OD.gb")
                }
            };
            let spec = RateSpecification {
                region: &region,
                sku,
                dimensions: &RDS_DIMENSIONS,
                dimension_code,
                at: PriceDate::parse("2026-01-15")?,
            };
            let rates = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(spec), None),
                CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(spec)),
            };
            assert!(rates.rate(case.check).is_none());
            assert!(rates.authority(case.check).is_none());
            let finding = findings.first().copied().ok_or("missing RDS finding")?;
            let observation = DbObservation::from_finding(finding, case.evidence)?;
            let row = SavingsRow::from_observation(
                finding,
                observation,
                rates,
                100,
                CleanupGuards::default(),
            )?;
            assert_not_assessed(&project_savings_row(view, safe, &row), case.unpriced_reason);
            Ok(())
        })?;
    }
    Ok(())
}

fn public_bindings_repeat_reject_and_recover_without_inventing_sku_pricing()
-> Result<(), Box<dyn Error>> {
    let fixture_cases = cases();
    for case in fixture_cases {
        with_report(
            std::slice::from_ref(&case),
            |view, safe, findings, rates| {
                assert!(rates.rate(case.check).is_some());
                let finding = findings
                    .iter()
                    .copied()
                    .find(|finding| finding.finding().rule_id() == case.check.finding_rule_id())
                    .ok_or("missing RDS finding")?;
                let observation = DbObservation::from_finding(finding, case.evidence)?;
                assert_eq!(
                    observation.evidence_reference(),
                    finding.finding().selected_provenance().evidence_reference(),
                );
                let valid_row = SavingsRow::from_observation(
                    finding,
                    observation,
                    rates,
                    100,
                    CleanupGuards::default(),
                )?;
                let untrusted_observation = DbObservation::for_deployed_resource(
                    finding.resource(),
                    case.check,
                    finding.finding().period(),
                    case.missing,
                );
                let untrusted_row = SavingsRow::from_observation(
                    finding,
                    untrusted_observation,
                    rates,
                    100,
                    CleanupGuards::default(),
                )?;
                assert!(matches!(
                    project_savings_row(view, safe, &untrusted_row),
                    Err(SavingsProjectionError::ObservationReferenceMismatch)
                ));

                let recommendation = [SavingsRecommendationInput::new(
                    finding,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )?];
                let typed_rows = savings_rows(view, safe, &recommendation)?.collect::<Vec<_>>();
                let [typed_row] = typed_rows.as_slice() else {
                    return Err("missing typed RDS savings result".into());
                };
                assert_eq!(finding.finding().rule_id(), case.check.finding_rule_id());
                assert_eq!(
                    findings
                        .iter()
                        .copied()
                        .find(|candidate| candidate.stable_id() == typed_row.finding_id())
                        .ok_or("missing typed RDS finding")?
                        .resource()
                        .id
                        .as_str(),
                    "db-0abc1234"
                );
                assert_eq!(
                    finding.finding().subject_key(),
                    finding.resource().id.as_str().as_bytes()
                );
                assert_eq!(typed_row.finding_id(), recommendation[0].finding_id());
                assert_eq!(
                    typed_row.evidence_reference(),
                    recommendation[0].evidence_reference()
                );
                assert_eq!(
                    typed_row.evidence_period(),
                    recommendation[0].evidence_period()
                );
                assert_eq!(typed_row.amount().map(|amount| amount.as_str()), None);
                let projected = project_savings_row(view, safe, &valid_row)?;
                assert!(projected.ends_with(match case.check {
                    CheckId::ExcessThroughput => "123456789012,984.000000,USD,monthly,known\r\n",
                    CheckId::UnderusedStorage => "123456789012,300.000000,USD,monthly,known\r\n",
                }));
                assert_eq!(
                    typed_row.to_csv_record()?,
                    "123456789012,,USD,monthly,unknown\r\n"
                );
                let missing_case = Case {
                    evidence: case.missing,
                    ..case
                };
                with_report(
                    std::slice::from_ref(&missing_case),
                    |missing_view, missing_safe, missing_findings, missing_rates| {
                        let missing_finding = missing_findings
                            .first()
                            .copied()
                            .ok_or("missing RDS finding")?;
                        let missing_row = row(
                            missing_finding,
                            missing_case.evidence,
                            missing_rates,
                            CleanupGuards::default(),
                        )?;
                        assert_not_assessed(
                            &project_savings_row(missing_view, missing_safe, &missing_row),
                            case.missing_reason,
                        );
                        Ok(())
                    },
                )?;
                assert_eq!(project_savings_row(view, safe, &valid_row)?, projected);
                let active_observation = DbObservation::from_finding(finding, case.active)?;
                let active_row = SavingsRow::from_observation(
                    finding,
                    active_observation,
                    rates,
                    100,
                    CleanupGuards::default(),
                )?;
                assert!(matches!(
                    project_savings_row(view, safe, &active_row),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotEligible
                    ))
                ));
                assert_eq!(project_savings_row(view, safe, &valid_row)?, projected);
                let guarded_row = row(
                    finding,
                    case.evidence,
                    rates,
                    CleanupGuards {
                        deletion_protection: true,
                        retention_locked: false,
                    },
                )?;
                assert!(matches!(
                    project_savings_row(view, safe, &guarded_row),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotEligible
                    ))
                ));
                let active_case = Case {
                    evidence: case.active,
                    ..case
                };
                with_report(
                    std::slice::from_ref(&active_case),
                    |active_view, active_safe, active_findings, active_rates| {
                        let active_finding = active_findings
                            .first()
                            .copied()
                            .ok_or("missing RDS finding")?;
                        let active_row = row(
                            active_finding,
                            active_case.evidence,
                            active_rates,
                            CleanupGuards::default(),
                        )?;
                        assert!(matches!(
                            project_savings_row(active_view, active_safe, &active_row),
                            Err(SavingsProjectionError::NotPriced(
                                Classification::NotEligible
                            ))
                        ));
                        Ok(())
                    },
                )?;
                assert!(matches!(
                    project_savings_batch(view, safe, &[valid_row, valid_row]),
                    Err(SavingsProjectionError::DuplicateBinding)
                ));
                Ok(())
            },
        )?;
    }
    Ok(())
}

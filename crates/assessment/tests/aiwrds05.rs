//! Public RDS savings-consumer coverage. The observations are bound to real
//! finding provenance, while quote resolution alone must never supply deployed
//! SKU attribution or turn an unpriced observation into a savings claim.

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
        "STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}
    },
    "terms":{"OnDemand":{
        "THROUGHPUT-SKU":{"THROUGHPUT-SKU.OD":{"sku":"THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"THROUGHPUT-SKU.OD.mb":{"rateCode":"THROUGHPUT-SKU.OD.mb","description":"monthly throughput","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
        "STORAGE-SKU":{"STORAGE-SKU.OD":{"sku":"STORAGE-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"STORAGE-SKU.OD.gb":{"rateCode":"STORAGE-SKU.OD.gb","description":"storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0000000000"}}}}}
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
    evidence_reference: [u8; 32],
) -> Result<Finding, Box<dyn Error>> {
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
        EvidenceReference::from_bytes(evidence_reference),
        PERIOD,
        envelope,
    )?)
}

fn published_rates(region: &Region) -> Result<Rates, Box<dyn Error>> {
    let index = ingest_offer_file(Partition::Aws, *region, RDS_PRICE_DOCUMENT)?;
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
    run: impl FnOnce(
        &AssessmentView<'_>,
        &ShareSafeReport<'_>,
        &[FindingView<'_>],
        Rates,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let key = resource_key()?;
    let findings = [
        finding(CheckId::ExcessThroughput, &key, [17; 32])?,
        finding(CheckId::UnderusedStorage, &key, [23; 32])?,
    ];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let finding_refs = [&findings[0], &findings[1]];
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
fn public_bindings_repeat_reject_and_recover_without_inventing_sku_pricing()
-> Result<(), Box<dyn Error>> {
    with_report(|view, safe, findings, rates| {
        for case in cases() {
            assert!(rates.rate(case.check).is_some());
            let finding = findings
                .iter()
                .copied()
                .find(|finding| finding.finding().rule_id() == case.check.finding_rule_id())
                .ok_or("missing RDS finding")?;
            let valid_row = row(finding, case.evidence, rates, CleanupGuards::default())?;

            let valid = project_savings_row(view, safe, &valid_row);
            assert_not_assessed(&valid, case.unpriced_reason);
            let repeated = project_savings_row(view, safe, &valid_row);
            assert_eq!(valid, repeated);
            assert_not_assessed(
                &project_savings_batch(view, safe, std::slice::from_ref(&valid_row)),
                case.unpriced_reason,
            );
            assert!(matches!(
                project_savings_batch(view, safe, &[valid_row, valid_row]),
                Err(SavingsProjectionError::DuplicateBinding)
            ));

            let missing_row = row(finding, case.missing, rates, CleanupGuards::default())?;
            assert_not_assessed(
                &project_savings_row(view, safe, &missing_row),
                case.missing_reason,
            );
            let guarded_row = row(
                finding,
                case.evidence,
                rates,
                CleanupGuards {
                    deletion_protection: true,
                    retention_locked: false,
                },
            )?;
            assert_not_eligible(&project_savings_row(view, safe, &guarded_row));
            let active_row = row(finding, case.active, rates, CleanupGuards::default())?;
            assert_not_eligible(&project_savings_row(view, safe, &active_row));

            let recovered = project_savings_row(view, safe, &valid_row);
            assert_eq!(recovered, valid);
        }
        Ok(())
    })
}

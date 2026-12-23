//! Savings-projection consumer boundary tests: valid -> rejected -> recovered,
//! exercised through the existing public API only.

use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::rate::RateQuery;
use crate::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsProjectionError, UNKNOWN_SAVINGS_COVERAGE,
};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use crate::waste::wother05::{
    AssessmentItem, OtherProjectionError, OtherReport, PriceQuoteError, QuotedAssessmentInput,
    encode_other_savings_csv, evaluate_quoted, resolve_unit_rate,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

// =====================================================================

fn report_item<'report, 'subject>(
    report: &'report OtherReport<'subject>,
    check: CheckId,
    subject: &str,
) -> Result<&'report AssessmentItem<'subject>, Box<dyn std::error::Error>> {
    report
        .item_for(check, subject)
        .ok_or_else(|| "expected report item missing".into())
}

// =====================================================================
// Savings-projection consumer boundary: the only join that may produce a
// billing claim is a priced classification joined to a proven currency,
// subject proof and period through the existing public API.
// =====================================================================

fn arn_account_region(subject: &str) -> Result<(&str, &str), Box<dyn std::error::Error>> {
    let mut fields = subject.splitn(6, ':');
    if fields.next() != Some("arn") {
        return Err("subject is not an ARN".into());
    }
    let partition = fields.next().ok_or("ARN partition missing")?;
    let service = fields.next().ok_or("ARN service missing")?;
    let region = fields.next().ok_or("ARN region missing")?;
    let account = fields.next().ok_or("ARN account missing")?;
    let resource = fields.next().ok_or("ARN resource missing")?;
    if partition.is_empty() || service.is_empty() || region.is_empty() || resource.is_empty() {
        return Err("ARN component is empty".into());
    }
    Ok((account, region))
}

fn resource_key(kind: &str, subject: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let (account, region) = arn_account_region(subject)?;
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    })
}

fn scoped_envelope(
    account: &str,
    micros: Option<i128>,
) -> Result<Envelope, Box<dyn std::error::Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(account.len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account.as_bytes());
    let (coverage, reason, basis) = match micros {
        Some(micros) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: u64::try_from(micros)?,
            },
        ),
        None => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    };
    Ok(Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage,
        reason,
        1_735_689_600_000,
        1000,
        basis,
    )?)
}

fn wother_finding(
    check: CheckId,
    subject: &str,
    reference: [u8; 32],
    micros: Option<i128>,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let (account, _) = arn_account_region(subject)?;
    wother_finding_in_account(check, subject, account, reference, micros)
}

fn wother_finding_in_account(
    check: CheckId,
    subject: &str,
    account: &str,
    reference: [u8; 32],
    micros: Option<i128>,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let source = definition(check).kind.as_str();
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        source.as_bytes(),
        EvidenceReference::from_bytes(reference),
        42,
        scoped_envelope(account, micros)?,
    )?)
}

fn savings_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status,
        findings: &[finding],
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
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe_report<'a>(
    view: &AssessmentView<'a>,
) -> Result<ShareSafeReport<'a>, Box<dyn std::error::Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

const DMS_SUBJECT: &str = "arn:aws:dms:us-east-1:123456789012:rep:i-stale";
const STALE_USD: &str = "0.002400";
const PIPELINE_SUBJECT: &str = "arn:aws:codepipeline:us-east-1:123456789012:stale-pipeline";
const DMS_SAVINGS_MICROS: i128 = 24 * 100;
const DMS_DIMENSIONS: [(&str, &str); 2] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AWSDatabaseMigrationService"),
];
const INDEX_QUERY_AS_OF: &str = "2026-12-20";
const PIPELINE_DIMENSIONS: [(&str, &str); 2] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AWSCodePipeline"),
];

// Synthetic AWS Pricing API shape used only to exercise index ingestion and the
// production quote resolver. Its fixture price is not a claim about a live AWS
// tariff; production policy embeds no DMS amount.
const DMS_OFFER: &str = r#"{
  "formatVersion":"v1.0","publicationDate":"2026-12-01T00:00:00Z",
  "products":{"DMS-SKU":{"sku":"DMS-SKU","productFamily":"Database Migration Service","attributes":{"servicecode":"AWSDatabaseMigrationService","regionCode":"us-east-1"}}},
  "terms":{"OnDemand":{"DMS-SKU":{"DMS-SKU.DMS-TERM":{"sku":"DMS-SKU","offerTermCode":"DMS-TERM","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"DMS-SKU.DMS-TERM.DMS-HOUR":{"rateCode":"DMS-SKU.DMS-TERM.DMS-HOUR","description":"Replication instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0001"}}}}}}}
}"#;

fn dms_price_index() -> TestResult<PriceIndex> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        DMS_OFFER.as_bytes(),
    )?)
}

fn pipeline_quote_query(region: &Region) -> Result<RateQuery<'_>, Box<dyn std::error::Error>> {
    Ok(RateQuery {
        region,
        sku: "PIPELINE-SKU",
        dimensions: &PIPELINE_DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: "PIPELINE-MONTH",
        currency: Currency::USD,
        at: PriceInstant::midnight(PriceDate::parse(INDEX_QUERY_AS_OF)?),
        tier: 0,
    })
}

fn dms_quote_query(region: &Region) -> Result<RateQuery<'_>, Box<dyn std::error::Error>> {
    Ok(RateQuery {
        region,
        sku: "DMS-SKU",
        dimensions: &DMS_DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: "DMS-SKU.DMS-TERM.DMS-HOUR",
        currency: Currency::USD,
        at: PriceInstant::midnight(PriceDate::parse(INDEX_QUERY_AS_OF)?),
        tier: 0,
    })
}
fn dms_query_with_date<'a>(
    region: &'a Region,
    date: &'a str,
) -> Result<RateQuery<'a>, Box<dyn std::error::Error>> {
    Ok(RateQuery {
        region,
        sku: "DMS-SKU",
        dimensions: &DMS_DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: "DMS-SKU.DMS-TERM.DMS-HOUR",
        currency: Currency::USD,
        at: PriceInstant::midnight(PriceDate::parse(date)?),
        tier: 0,
    })
}

fn known_row(amount: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
}

fn unknown_row() -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
}

#[test]
fn consumer_boundary_valid_rejected_recovered_tracks_priced_claim() -> TestResult {
    let key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
    let source = DMS_SOURCE.as_bytes();

    // Valid: the indexed DMS offer prices the proven monthly instance-hours.
    let price_index = dms_price_index()?;
    let query = dms_quote_query(price_index.region())?;
    let valid_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(valid_report.savings_total()?, 2_400);

    let valid_item = report_item(&valid_report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?;
    let quote = valid_item.rate();
    assert_eq!(quote.per_unit(), Some(100));
    let authority = quote
        .authority()
        .ok_or("indexed quote must carry typed price authority")?;
    use sha2::{Digest as _, Sha256};
    assert_eq!(authority.check, CheckId::UnusedDmsInstance);
    let expected_sku_hash: [u8; 32] = Sha256::digest(b"DMS-SKU").into();
    assert_eq!(authority.sku_sha256, expected_sku_hash);
    let expected_dimension_hash: [u8; 32] = Sha256::digest(b"DMS-SKU.DMS-TERM.DMS-HOUR").into();
    assert_eq!(authority.dimension_sha256, expected_dimension_hash);
    assert_eq!(authority.currency, Currency::USD);
    assert_eq!(authority.region, Region::parse("us-east-1")?);
    assert_eq!(authority.region, *price_index.region());
    assert_eq!(authority.unit, crate::prices::p01::Unit::Hours);
    assert_eq!(authority.service, "AWSDatabaseMigrationService");
    assert_eq!(authority.term_type, "OnDemand");
    assert_eq!(authority.tier, 0);
    assert_eq!(authority.query_date, query.at.date());
    assert_eq!(
        authority.source_date,
        crate::prices::p01::PriceDate::parse("2026-12-01")?
    );
    assert_eq!(authority.source_date, price_index.source_date());
    assert_eq!(authority.source_sha256, *price_index.source_sha256());
    assert_ne!(authority.source_sha256, [0; 32]);
    assert_eq!(
        authority.rate_date,
        crate::prices::p01::PriceDate::parse("2026-01-01")?
    );
    assert_eq!(query.currency, authority.currency);
    assert_eq!(query.at.date(), PriceDate::parse("2026-12-20")?);
    assert_eq!(
        valid_item.classification(),
        Classification::Priced {
            monthly_savings: 24 * 100
        }
    );

    let active_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 30, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(
        report_item(&active_report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?.classification(),
        Classification::NotEligible
    );
    assert_eq!(active_report.savings_total()?, 0);

    // Scope mismatch and absent quote evidence fail closed in the production boundary.
    let wrong_region = Region::parse("us-west-2")?;
    let unpriced_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: dms_quote_query(&wrong_region)?,
        }],
        &price_index,
    )?;
    assert_eq!(
        report_item(&unpriced_report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let unpriced_item = report_item(&unpriced_report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?;
    assert_eq!(unpriced_item.rate().per_unit(), None);
    assert_eq!(unpriced_item.rate().authority(), None);
    assert_eq!(unpriced_report.savings_total()?, 0);
    let unpriced_finding = wother_finding(
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        [13; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let unpriced_view = savings_view(&unpriced_finding, &key, source, SectionStatus::Partial)?;
    let unpriced_safe = safe_report(&unpriced_view)?;
    assert_eq!(
        encode_other_savings_csv(
            &unpriced_report,
            CheckId::UnusedDmsInstance,
            DMS_SUBJECT,
            &unpriced_view,
            &unpriced_safe,
        )?,
        unknown_row(),
    );

    // Currency and billed-unit mismatches must reject a rate even when the
    // exact SKU is otherwise available in the regional index.
    let wrong_currency = RateQuery {
        currency: Currency::parse("EUR")?,
        ..query
    };
    let wrong_unit = RateQuery {
        dimension_code: "DMS-PIPELINE-MONTH",
        ..query
    };
    let wrong_sku = RateQuery {
        sku: "OTHER-SKU",
        ..query
    };
    let wrong_term = RateQuery {
        term_type: "Reserved",
        ..query
    };
    let wrong_tier = RateQuery { tier: 1, ..query };
    let before_effective = RateQuery {
        at: PriceInstant::midnight(crate::prices::p01::PriceDate::parse("2025-12-31")?),
        ..query
    };
    let wrong_service_dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AWSCodePipeline"),
    ];
    let wrong_service = RateQuery {
        dimensions: &wrong_service_dimensions,
        ..query
    };
    let duplicate_region_dimensions = [
        ("regionCode", "us-east-1"),
        ("regionCode", "us-east-1"),
        ("servicecode", "AWSDatabaseMigrationService"),
    ];
    let duplicate_region = RateQuery {
        dimensions: &duplicate_region_dimensions,
        ..query
    };
    let wrong_region_dimensions = [
        ("regionCode", "us-west-2"),
        ("servicecode", "AWSDatabaseMigrationService"),
    ];
    let wrong_region_dimensions_query = RateQuery {
        dimensions: &wrong_region_dimensions,
        ..query
    };
    for (bad_query, expected_error) in [
        (wrong_currency, PriceQuoteError::ScopeMismatch),
        (wrong_unit, PriceQuoteError::Unresolved),
        (wrong_sku, PriceQuoteError::Unresolved),
        (wrong_term, PriceQuoteError::ScopeMismatch),
        (wrong_tier, PriceQuoteError::ScopeMismatch),
        (before_effective, PriceQuoteError::Unresolved),
        (wrong_service, PriceQuoteError::ScopeMismatch),
        (duplicate_region, PriceQuoteError::ScopeMismatch),
        (
            wrong_region_dimensions_query,
            PriceQuoteError::ScopeMismatch,
        ),
    ] {
        assert_eq!(
            resolve_unit_rate(CheckId::UnusedDmsInstance, &price_index, bad_query),
            Err(expected_error),
            "unexpected error for query {bad_query:?}"
        );
        let report = evaluate_quoted(
            &[QuotedAssessmentInput {
                subject: DMS_SUBJECT,
                check: CheckId::UnusedDmsInstance,
                evidence: dms_evidence(0, 31, 24),
                query: bad_query,
            }],
            &price_index,
        )?;
        let item = report_item(&report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?;
        assert_eq!(
            item.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(item.rate().authority(), None);
        assert_eq!(report.savings_total()?, 0);
    }

    // Recovery: query the matching region through the same production boundary.
    let recovered = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(recovered.savings_total()?, 2_400);
    assert!(
        report_item(&recovered, CheckId::UnusedDmsInstance, DMS_SUBJECT)?
            .classification()
            .is_priced()
    );
    assert_eq!(valid_report.items().len(), 1);
    assert_eq!(valid_item.check(), CheckId::UnusedDmsInstance);
    assert_eq!(valid_item.evidence(), dms_evidence(0, 31, 24));
    assert_eq!(
        valid_item.classification(),
        Classification::Priced {
            monthly_savings: 2_400
        }
    );
    // Deliberately disagree with the report: only report pricing may reach CSV,
    // including report absence for the rejected case below.
    let valid_finding = wother_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [1; 32], Some(1))?;
    let valid_view = savings_view(&valid_finding, &key, source, SectionStatus::Complete)?;
    let valid_safe = safe_report(&valid_view)?;
    let valid_csv = encode_other_savings_csv(
        &valid_report,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &valid_view,
        &valid_safe,
    )?;
    assert_eq!(valid_csv, known_row(STALE_USD));

    // Rejected: absent dependency scope remains unknown despite valid price evidence.
    let rejected_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 31, 24)
            },
            query,
        }],
        &price_index,
    )?;
    assert_eq!(rejected_report.savings_total()?, 0);
    assert_eq!(rejected_report.items().len(), 1);
    let rejected_item = rejected_report
        .item_for(CheckId::UnusedDmsInstance, DMS_SUBJECT)
        .ok_or("rejected DMS assessment missing")?;
    assert_eq!(rejected_item.check(), CheckId::UnusedDmsInstance);
    assert_eq!(
        rejected_item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    let rejected_finding =
        wother_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [2; 32], Some(1))?;
    let rejected_view = savings_view(&rejected_finding, &key, source, SectionStatus::Partial)?;
    let rejected_safe = safe_report(&rejected_view)?;
    let rejected_csv = encode_other_savings_csv(
        &rejected_report,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &rejected_view,
        &rejected_safe,
    )?;
    assert_eq!(rejected_csv, unknown_row());
    assert!(!rejected_csv.contains(",0,"));

    // Recovered: exact quote evidence and proven quantities restore the report row.
    let recovered_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    let recovered_finding =
        wother_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [3; 32], Some(1))?;
    let recovered_view = savings_view(&recovered_finding, &key, source, SectionStatus::Complete)?;
    let recovered_safe = safe_report(&recovered_view)?;
    let recovered_csv = encode_other_savings_csv(
        &recovered_report,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &recovered_view,
        &recovered_safe,
    )?;
    assert_eq!(recovered_csv, valid_csv);
    Ok(())
}

#[test]
fn consumer_boundary_without_amount_or_consent_reports_unknown() -> TestResult {
    // Cost consent still withholds a report-derived amount rather than
    // fabricating a zero claim.
    let key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    let finding = wother_finding(
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        [4; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(
        &finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let consentless = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?;
    let csv = encode_other_savings_csv(
        &report,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &view,
        &consentless,
    )?;
    assert_eq!(csv, unknown_row());
    Ok(())
}

#[test]
fn consumer_boundary_foreign_view_is_unbound() -> TestResult {
    // A share bound to a different evidence reference is rejected by the
    // production Other projection boundary.
    let key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    let view_finding = wother_finding(
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        [6; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(
        &view_finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let foreign_finding = wother_finding(
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        [7; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let foreign_view = savings_view(
        &foreign_finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let foreign_safe = safe_report(&foreign_view)?;
    assert_eq!(
        encode_other_savings_csv(
            &report,
            CheckId::UnusedDmsInstance,
            DMS_SUBJECT,
            &view,
            &foreign_safe,
        ),
        Err(OtherProjectionError::Projection(
            SavingsProjectionError::UnboundEvidence
        )),
    );
    Ok(())
}

#[test]
fn consumer_boundary_cross_service_arn_is_rejected() -> TestResult {
    let foreign_subject = "arn:aws:codepipeline:us-east-1:123456789012:rep:i-stale";
    let key = resource_key(DMS_SOURCE, foreign_subject)?;
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    let finding = wother_finding(
        CheckId::UnusedDmsInstance,
        foreign_subject,
        [12; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(
        &finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let safe = safe_report(&view)?;
    assert_eq!(
        encode_other_savings_csv(
            &report,
            CheckId::UnusedDmsInstance,
            foreign_subject,
            &view,
            &safe,
        ),
        Err(OtherProjectionError::ResourceIdentityMismatch),
    );
    Ok(())
}

#[test]
fn consumer_boundary_foreign_resource_identity_is_rejected() -> TestResult {
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    for (account, region) in [("210987654321", "us-east-1"), ("123456789012", "us-west-2")] {
        // The subject stays unchanged. Each view is independently valid for
        // its foreign key, including an envelope scoped to that key's account.
        let mut key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
        key.account = AccountId::parse(account)?;
        key.region = Region::parse(region)?;
        let finding = wother_finding_in_account(
            CheckId::UnusedDmsInstance,
            DMS_SUBJECT,
            account,
            [11; 32],
            Some(DMS_SAVINGS_MICROS),
        )?;
        let view = savings_view(
            &finding,
            &key,
            DMS_SOURCE.as_bytes(),
            SectionStatus::Complete,
        )?;
        let safe = safe_report(&view)?;
        assert_eq!(
            encode_other_savings_csv(
                &report,
                CheckId::UnusedDmsInstance,
                DMS_SUBJECT,
                &view,
                &safe,
            ),
            Err(OtherProjectionError::ResourceIdentityMismatch),
        );
    }
    Ok(())
}

#[test]
fn consumer_boundary_quote_region_must_match_subject_arn() -> TestResult {
    let west_region = Region::parse("us-west-2")?;
    let west_dimensions = [
        ("regionCode", "us-west-2"),
        ("servicecode", "AWSDatabaseMigrationService"),
    ];
    let west_offer = DMS_OFFER.replace("us-east-1", "us-west-2");
    let west_index = ingest_offer_file(Partition::Aws, west_region.clone(), west_offer.as_bytes())?;
    let query = RateQuery {
        region: west_index.region(),
        sku: "DMS-SKU",
        dimensions: &west_dimensions,
        term_type: "OnDemand",
        dimension_code: "DMS-SKU.DMS-TERM.DMS-HOUR",
        currency: Currency::USD,
        at: PriceInstant::midnight(PriceDate::parse(INDEX_QUERY_AS_OF)?),
        tier: 0,
    };

    // The west-region indexed tariff is valid, but this resource ARN is east.
    let rate = resolve_unit_rate(CheckId::UnusedDmsInstance, &west_index, query)?;
    assert_eq!(rate.per_unit(), Some(100));
    assert_eq!(
        rate.authority().ok_or("indexed authority missing")?.region,
        west_region
    );
    let report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &west_index,
    )?;
    let item = report_item(&report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?;
    assert_eq!(
        item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    assert_eq!(item.rate().per_unit(), None);
    assert_eq!(item.rate().authority(), None);
    assert_eq!(report.savings_total()?, 0);

    // A subject without an ARN has no region to bind to the price query.
    let east_index = dms_price_index()?;
    let east_query = dms_quote_query(east_index.region())?;
    let unscoped_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: "dms-instance-without-arn",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: east_query,
        }],
        &east_index,
    )?;
    let unscoped_item = report_item(
        &unscoped_report,
        CheckId::UnusedDmsInstance,
        "dms-instance-without-arn",
    )?;
    assert_eq!(
        unscoped_item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    assert_eq!(unscoped_report.savings_total()?, 0);
    Ok(())
}

#[test]
fn consumer_boundary_query_date_is_recorded_in_pricing_authority() -> TestResult {
    let price_index = dms_price_index()?;
    let region = price_index.region();
    let query = dms_query_with_date(region, "2026-12-21")?;
    let rate = resolve_unit_rate(CheckId::UnusedDmsInstance, &price_index, query)?;
    let authority = rate.authority().ok_or("indexed authority missing")?;
    assert_eq!(authority.query_date, PriceDate::parse("2026-12-21")?);
    assert_eq!(authority.source_date, price_index.source_date());
    assert_eq!(authority.source_sha256, *price_index.source_sha256());
    assert_eq!(rate.per_unit(), Some(100));

    let report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(report.savings_total()?, 2_400);
    assert_eq!(
        report_item(&report, CheckId::UnusedDmsInstance, DMS_SUBJECT)?.classification(),
        Classification::Priced {
            monthly_savings: 2_400
        },
    );

    assert!(authority.query_date >= authority.source_date);
    assert!(authority.query_date >= authority.rate_date);
    Ok(())
}

#[test]
fn consumer_boundary_pipeline_without_published_unit_price_is_unknown() -> TestResult {
    let source = definition(CheckId::StaleCodepipeline)
        .kind
        .as_str()
        .as_bytes();
    let key = resource_key("AWS::CodePipeline::Pipeline", PIPELINE_SUBJECT)?;
    let price_index = dms_price_index()?;
    let report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: PIPELINE_SUBJECT,
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            query: pipeline_quote_query(price_index.region())?,
        }],
        &price_index,
    )?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(
        report_item(&report, CheckId::StaleCodepipeline, PIPELINE_SUBJECT)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let finding = wother_finding(
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        [8; 32],
        Some(1),
    )?;
    let view = savings_view(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view)?;
    assert_eq!(
        encode_other_savings_csv(
            &report,
            CheckId::StaleCodepipeline,
            PIPELINE_SUBJECT,
            &view,
            &safe
        )?,
        unknown_row()
    );
    Ok(())
}

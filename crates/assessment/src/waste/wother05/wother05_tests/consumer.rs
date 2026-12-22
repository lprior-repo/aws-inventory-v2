use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::rate::RateQuery;
use crate::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsProjectionError, UNKNOWN_SAVINGS_COVERAGE,
};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use crate::waste::wother05::{
    OtherProjectionError, QuotedAssessmentInput, encode_other_savings_csv,
    evaluate_and_encode_other_savings_csv, evaluate_quoted,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use sha2::{Digest as _, Sha256};

fn arn_account_region(subject: &str) -> Result<(&str, &str, &str), Box<dyn std::error::Error>> {
    let mut fields = subject.splitn(6, ':');
    if fields.next() != Some("arn") {
        return Err("subject is not an ARN".into());
    }
    let partition = fields.next().ok_or("ARN partition missing")?;
    let service = fields.next().ok_or("ARN service missing")?;
    let region = fields.next().ok_or("ARN region missing")?;
    let account = fields.next().ok_or("ARN account missing")?;
    let resource = fields.next().ok_or("ARN resource missing")?;
    if partition.is_empty()
        || service.is_empty()
        || region.is_empty()
        || account.is_empty()
        || resource.is_empty()
    {
        return Err("ARN component is empty".into());
    }
    Ok((account, region, resource))
}

fn canonical_subject(subject: &str) -> Result<&str, Box<dyn std::error::Error>> {
    if !subject.starts_with("arn:") {
        return Ok(subject);
    }
    let (_, _, resource) = arn_account_region(subject)?;
    Ok(resource)
}

fn resource_key(kind: &str, subject: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let (account, region, resource) = arn_account_region(subject)?;
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(resource)?,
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
    let (account, _, _) = arn_account_region(subject)?;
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
    let subject_key = canonical_subject(subject)?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject_key.as_bytes(),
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
const DMS_SAVINGS_MICROS: i128 = 24 * DMS_RATE;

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

fn dms_quote_query(region: &Region) -> RateQuery<'_> {
    RateQuery {
        region,
        sku: "DMS-SKU",
        dimensions: &[
            ("regionCode", "us-east-1"),
            ("servicecode", "AWSDatabaseMigrationService"),
        ],
        term_type: "OnDemand",
        dimension_code: "DMS-SKU.DMS-TERM.DMS-HOUR",
        currency: Currency::USD,
        at: PriceInstant::midnight(crate::prices::p01::PriceDate::parse("2026-12-20").unwrap()),
        tier: 0,
    }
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

    let price_index = dms_price_index()?;
    let query = dms_quote_query(price_index.region());
    let first_quoted_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    let quote = first_quoted_report.items()[0].rate();
    assert_eq!(quote.per_unit(), Some(100));
    let authority = quote.authority().expect("indexed quote carries authority");
    assert_eq!(authority.check, CheckId::UnusedDmsInstance);
    assert_eq!(authority.currency, Currency::USD);
    assert_eq!(&authority.region, price_index.region());
    assert_eq!(
        authority.source_date,
        crate::prices::p01::PriceDate::parse("2026-12-01")?
    );
    assert_eq!(authority.source_date, price_index.source_date());
    assert_eq!(
        authority.rate_date,
        crate::prices::p01::PriceDate::parse("2026-01-01")?
    );
    assert_eq!(authority.source_sha256, *price_index.source_sha256());
    let sku_sha256: [u8; 32] = Sha256::digest(b"DMS-SKU").into();
    assert_eq!(authority.sku_sha256, sku_sha256);
    let dimension_sha256: [u8; 32] = Sha256::digest(b"DMS-SKU.DMS-TERM.DMS-HOUR").into();
    assert_eq!(authority.dimension_sha256, dimension_sha256);
    assert_eq!(authority.unit, crate::prices::p01::Unit::Hours);
    let quoted_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(quoted_report.savings_total()?, 2_400);
    assert!(quoted_report.items()[0].classification().is_priced());
    let valid_report = quoted_report.clone();

    let wrong_region = Region::parse("us-west-2")?;
    assert!(
        crate::waste::wother05::resolve_unit_rate(
            CheckId::UnusedDmsInstance,
            &price_index,
            dms_quote_query(&wrong_region),
        )
        .is_err()
    );
    let unpriced_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: dms_quote_query(&wrong_region),
        }],
        &price_index,
    )?;
    assert!(!unpriced_report.items()[0].classification().is_priced());
    assert_eq!(unpriced_report.savings_total()?, 0);
    assert_eq!(
        unpriced_report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let wrong_service_query = RateQuery {
        dimensions: &[
            ("regionCode", "us-east-1"),
            ("servicecode", "AWSCodePipeline"),
        ],
        ..query
    };
    let wrong_service_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: wrong_service_query,
        }],
        &price_index,
    )?;
    assert_eq!(
        wrong_service_report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let before_effective_date = RateQuery {
        at: PriceInstant::midnight(crate::prices::p01::PriceDate::parse("2025-12-31")?),
        ..query
    };
    let expired_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: before_effective_date,
        }],
        &price_index,
    )?;
    assert_eq!(
        expired_report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let wrong_currency = RateQuery {
        currency: Currency::EUR,
        ..query
    };
    let currency_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: wrong_currency,
        }],
        &price_index,
    )?;
    assert_eq!(
        currency_report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let recovered_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: dms_quote_query(price_index.region()),
        }],
        &price_index,
    )?;
    assert_eq!(recovered_report.savings_total()?, 2_400);
    assert!(recovered_report.items()[0].classification().is_priced());
    assert_eq!(first_quoted_report.items().len(), 1);
    let valid_item = valid_report
        .item_for(CheckId::UnusedDmsInstance, DMS_SUBJECT)
        .ok_or("DMS assessment missing")?;
    assert_eq!(valid_item.check(), CheckId::UnusedDmsInstance);
    assert_eq!(valid_item.evidence(), dms_evidence(0, 31, 24));
    assert_eq!(
        valid_item.classification(),
        Classification::Priced {
            monthly_savings: 2_400
        }
    );
    let valid_finding = wother_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [1; 32], Some(1))?;
    let valid_view = savings_view(&valid_finding, &key, source, SectionStatus::Complete)?;
    let valid_safe = safe_report(&valid_view)?;
    let valid_csv = evaluate_and_encode_other_savings_csv(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &valid_view,
        &valid_safe,
    )?;
    assert_eq!(valid_csv, known_row(STALE_USD));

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

    let recovered_report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
    )?;
    assert_eq!(recovered_report.savings_total()?, 2_400);
    assert!(recovered_report.items()[0].classification().is_priced());
    let recovered_finding =
        wother_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [3; 32], Some(1))?;
    let recovered_view = savings_view(&recovered_finding, &key, source, SectionStatus::Complete)?;
    let recovered_safe = safe_report(&recovered_view)?;
    let recovered_csv = evaluate_and_encode_other_savings_csv(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query,
        }],
        &price_index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &recovered_view,
        &recovered_safe,
    )?;
    assert_eq!(recovered_csv, valid_csv);
    Ok(())
}

#[test]
fn consumer_boundary_cross_service_arn_is_rejected() -> TestResult {
    let foreign_subject = "arn:aws:codepipeline:us-east-1:123456789012:rep:i-stale";
    let key = resource_key(DMS_SOURCE, foreign_subject)?;
    let report = evaluate(&[dms_input(foreign_subject, dms_evidence(0, 31, 24))])?;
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
fn consumer_boundary_without_amount_or_consent_reports_unknown() -> TestResult {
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
fn consumer_boundary_missing_dms_activity_projects_unknown_and_zero_savings() -> TestResult {
    let key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
    let source = DMS_SOURCE.as_bytes();
    let price_index = dms_price_index()?;
    let report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: DMS_SUBJECT,
            check: CheckId::UnusedDmsInstance,
            evidence: OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 31, 24)
            },
            query: dms_quote_query(price_index.region()),
        }],
        &price_index,
    )?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(
        report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let finding = wother_finding(
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        [13; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view)?;
    assert_eq!(
        encode_other_savings_csv(
            &report,
            CheckId::UnusedDmsInstance,
            DMS_SUBJECT,
            &view,
            &safe,
        )?,
        unknown_row()
    );
    Ok(())
}

#[test]
fn consumer_boundary_quote_region_must_match_subject_region() -> TestResult {
    let west_subject = "arn:aws:dms:us-west-2:123456789012:rep:west-instance";
    let key = resource_key(DMS_SOURCE, west_subject)?;
    let price_index = dms_price_index()?;
    let report = evaluate_quoted(
        &[QuotedAssessmentInput {
            subject: west_subject,
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 31, 24),
            query: dms_quote_query(price_index.region()),
        }],
        &price_index,
    )?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(
        report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let finding = wother_finding(
        CheckId::UnusedDmsInstance,
        west_subject,
        [14; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(
        &finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Partial,
    )?;
    let safe = safe_report(&view)?;
    assert_eq!(
        encode_other_savings_csv(
            &report,
            CheckId::UnusedDmsInstance,
            west_subject,
            &view,
            &safe,
        )?,
        unknown_row()
    );
    Ok(())
}

#[test]
fn consumer_boundary_foreign_resource_identity_is_rejected() -> TestResult {
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    for (account, region) in [("210987654321", "us-east-1"), ("123456789012", "us-west-2")] {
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
fn consumer_boundary_same_account_region_wrong_resource_identity_is_rejected() -> TestResult {
    let report = evaluate(&[dms_input(DMS_SUBJECT, dms_evidence(0, 31, 24))])?;
    let wrong_subject = "arn:aws:dms:us-east-1:123456789012:rep:i-other";
    let wrong_key = resource_key(DMS_SOURCE, wrong_subject)?;
    let finding = wother_finding(
        CheckId::UnusedDmsInstance,
        wrong_subject,
        [19; 32],
        Some(DMS_SAVINGS_MICROS),
    )?;
    let view = savings_view(
        &finding,
        &wrong_key,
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
    Ok(())
}

#[test]
fn consumer_boundary_pipeline_accepted_adverse_recovered_is_unknown() -> TestResult {
    let source = definition(CheckId::StaleCodepipeline)
        .kind
        .as_str()
        .as_bytes();
    let key = resource_key("AWS::CodePipeline::Pipeline", PIPELINE_SUBJECT)?;
    let price_index = dms_price_index()?;
    let query = dms_quote_query(price_index.region());
    let finding = wother_finding(
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        [8; 32],
        Some(1),
    )?;
    let accepted_view = savings_view(&finding, &key, source, SectionStatus::Partial)?;
    let accepted_safe = safe_report(&accepted_view)?;

    let accepted = [QuotedAssessmentInput {
        subject: PIPELINE_SUBJECT,
        check: CheckId::StaleCodepipeline,
        evidence: pipeline_evidence(0, 400),
        query,
    }];
    let accepted_csv = evaluate_and_encode_other_savings_csv(
        &accepted,
        &price_index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &accepted_view,
        &accepted_safe,
    )?;
    assert_eq!(accepted_csv, unknown_row());

    let adverse = [QuotedAssessmentInput {
        subject: PIPELINE_SUBJECT,
        check: CheckId::StaleCodepipeline,
        evidence: pipeline_evidence(1, 400),
        query,
    }];
    let adverse_report = evaluate_quoted(&adverse, &price_index)?;
    assert_eq!(adverse_report.items().len(), 1);
    assert_eq!(
        adverse_report.items()[0].check(),
        CheckId::StaleCodepipeline
    );
    assert_eq!(
        adverse_report.items()[0].evidence(),
        pipeline_evidence(1, 400)
    );
    assert_eq!(
        adverse_report.items()[0].classification(),
        Classification::NotEligible
    );
    assert_eq!(adverse_report.savings_total()?, 0);
    let adverse_csv = evaluate_and_encode_other_savings_csv(
        &adverse,
        &price_index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &accepted_view,
        &accepted_safe,
    )?;
    assert_eq!(adverse_csv, unknown_row());

    let recovered = [QuotedAssessmentInput {
        subject: PIPELINE_SUBJECT,
        check: CheckId::StaleCodepipeline,
        evidence: pipeline_evidence(0, 400),
        query,
    }];
    let recovered_report = evaluate_quoted(&recovered, &price_index)?;
    assert_eq!(recovered_report.items().len(), 1);
    assert_eq!(
        recovered_report.items()[0].check(),
        CheckId::StaleCodepipeline
    );
    assert_eq!(
        recovered_report.items()[0].evidence(),
        pipeline_evidence(0, 400)
    );
    assert_eq!(
        recovered_report.items()[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(recovered_report.savings_total()?, 0);
    let recovered_csv = evaluate_and_encode_other_savings_csv(
        &recovered,
        &price_index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &accepted_view,
        &accepted_safe,
    )?;
    assert_eq!(recovered_csv, accepted_csv);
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
            query: dms_quote_query(price_index.region()),
        }],
        &price_index,
    )?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(report.items()[0].check(), CheckId::StaleCodepipeline);
    assert_eq!(report.items()[0].evidence(), pipeline_evidence(0, 400));
    assert_eq!(
        report.items()[0].classification(),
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

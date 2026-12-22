use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, PriceDate, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::RateQuery;
use inventory_assessment::report::csv::savings::{SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wother05::{
    CheckId, Classification, NotAssessedReason, OtherError, OtherEvidence,
    OtherQuoteEvaluationError, OtherReport, PriceQuoteError, Protection, QuotedAssessmentInput,
    ResourceKind, definition, evaluate_and_encode_other_savings_csv, evaluate_quoted,
    resolve_unit_rate,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::json;

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: `{}` == `{}`; left: {:?}; right: {:?}",
                stringify!($left),
                stringify!($right),
                left,
                right
            )
            .into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("assertion failed: `{}`", stringify!($condition)).into());
        }
    }};
}

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const DMS_SUBJECT: &str = "arn:aws:dms:us-east-1:123456789012:rep:i-stale";
const PIPELINE_SUBJECT: &str = "arn:aws:codepipeline:us-east-1:123456789012:stale-pipeline";
const DMS_SOURCE: &str = "AWS::DMS::ReplicationInstance";
const PIPELINE_SOURCE: &str = "AWS::CodePipeline::Pipeline";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const DMS_DIMENSIONS: [(&str, &str); 2] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AWSDatabaseMigrationService"),
];

fn price_index(rate: &str) -> TestResult<PriceIndex> {
    let offer = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-01T00:00:00Z",
        "products": {
            "DMS-SKU": {
                "sku": "DMS-SKU",
                "productFamily": "Database Migration Service",
                "attributes": {
                    "servicecode": "AWSDatabaseMigrationService",
                    "regionCode": "us-east-1"
                }
            }
        },
        "terms": {
            "OnDemand": {
                "DMS-SKU": {
                    "DMS-SKU.DMS-TERM": {
                        "sku": "DMS-SKU",
                        "offerTermCode": "DMS-TERM",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "DMS-SKU.DMS-TERM.DMS-HOUR": {
                                "rateCode": "DMS-SKU.DMS-TERM.DMS-HOUR",
                                "description": "Replication instance hour",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": rate}
                            }
                        }
                    }
                }
            }
        }
    }))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        &offer,
    )?)
}

fn dms_query(index: &PriceIndex) -> TestResult<RateQuery<'_>> {
    Ok(RateQuery {
        region: index.region(),
        sku: "DMS-SKU",
        dimensions: &DMS_DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: "DMS-SKU.DMS-TERM.DMS-HOUR",
        currency: Currency::USD,
        at: PriceInstant::midnight(PriceDate::parse("2026-12-20")?),
        tier: 0,
    })
}

fn quoted<'a>(
    subject: &'a str,
    check: CheckId,
    evidence: OtherEvidence,
    query: RateQuery<'a>,
) -> QuotedAssessmentInput<'a> {
    QuotedAssessmentInput {
        subject,
        check,
        evidence,
        query,
    }
}

fn dms_evidence(
    dependents: Option<i128>,
    last_activity_days_ago: Option<i128>,
    billed_quantity: i128,
) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::DmsReplicationInstance,
        dependents,
        executions_in_lookback: None,
        last_activity_days_ago,
        billed_quantity,
        protection: Protection::None,
    }
}

fn pipeline_evidence(
    executions_in_lookback: Option<i128>,
    last_activity_days_ago: Option<i128>,
    billed_quantity: i128,
) -> OtherEvidence {
    OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback,
        last_activity_days_ago,
        billed_quantity,
        protection: Protection::None,
    }
}

fn assert_priced(
    report: &OtherReport<'_>,
    check: CheckId,
    subject: &str,
    evidence: OtherEvidence,
    expected_micros: i128,
) -> TestResult {
    ensure_eq!(report.items().len(), 1);
    let other = match check {
        CheckId::UnusedDmsInstance => CheckId::StaleCodepipeline,
        CheckId::StaleCodepipeline => CheckId::UnusedDmsInstance,
    };
    ensure!(report.item_for(other, subject).is_none());
    let item = report
        .item_for(check, subject)
        .ok_or("assessment item missing")?;
    ensure_eq!(item.check(), check);
    ensure_eq!(item.evidence(), evidence);
    ensure_eq!(
        item.classification(),
        Classification::Priced {
            monthly_savings: expected_micros,
        }
    );
    ensure_eq!(report.savings_total()?, expected_micros);
    ensure_eq!(report.unpriced_count(), 0);
    let amount = report
        .savings_amount(check, subject)?
        .ok_or("priced savings amount missing")?;
    ensure_eq!(amount.usd_micros(), expected_micros);
    Ok(())
}

fn assert_unpriced(
    report: &OtherReport<'_>,
    check: CheckId,
    subject: &str,
    evidence: OtherEvidence,
    expected: Classification,
) -> TestResult {
    ensure_eq!(report.items().len(), 1);
    let other = match check {
        CheckId::UnusedDmsInstance => CheckId::StaleCodepipeline,
        CheckId::StaleCodepipeline => CheckId::UnusedDmsInstance,
    };
    ensure!(report.item_for(other, subject).is_none());
    let item = report
        .item_for(check, subject)
        .ok_or("assessment item missing")?;
    ensure_eq!(item.check(), check);
    ensure_eq!(item.evidence(), evidence);
    ensure_eq!(item.classification(), expected);
    ensure_eq!(report.savings_total()?, 0);
    ensure_eq!(report.unpriced_count(), 1);
    ensure!(report.savings_amount(check, subject)?.is_none());
    Ok(())
}

fn arn_account_region(subject: &str) -> TestResult<(&str, &str, &str)> {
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

fn resource_key(kind: &str, subject: &str) -> TestResult<ResourceKey> {
    let (account, region, resource) = arn_account_region(subject)?;
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(resource)?,
    })
}

fn scoped_envelope(account: &str, micros: Option<i128>) -> TestResult<Envelope> {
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
        OBSERVED_AT_MS,
        1000,
        basis,
    )?)
}

fn other_finding(
    check: CheckId,
    subject: &str,
    reference: [u8; 32],
    micros: Option<i128>,
) -> TestResult<Finding> {
    let source = definition(check).kind.as_str();
    let (account, subject_key) = if subject.starts_with("arn:") {
        let (account, _, resource) = arn_account_region(subject)?;
        (account, resource)
    } else {
        ("123456789012", subject)
    };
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
) -> TestResult<AssessmentView<'a>> {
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
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn safe_report<'data>(view: &AssessmentView<'data>) -> TestResult<ShareSafeReport<'data>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn known_row(amount: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
}

fn unknown_row() -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
}

#[test]
fn public_dms_quote_repeat_adverse_recovery_projects_priced_claim() -> TestResult {
    let index = price_index("0.0001")?;
    let query = dms_query(&index)?;
    let valid_evidence = dms_evidence(Some(0), Some(31), 24);
    let valid_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        valid_evidence,
        query,
    );

    let resolved = resolve_unit_rate(CheckId::UnusedDmsInstance, &index, query)?;
    ensure_eq!(resolved.per_unit(), Some(100));
    let first = evaluate_quoted(&[valid_input], &index)?;
    assert_priced(
        &first,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        valid_evidence,
        2_400,
    )?;
    let quote = first
        .items()
        .first()
        .ok_or("priced DMS item missing")?
        .rate();
    ensure_eq!(quote.per_unit(), Some(100));
    let authority = quote.authority().ok_or("indexed quote authority missing")?;
    ensure_eq!(authority.check, CheckId::UnusedDmsInstance);
    ensure_eq!(authority.currency, Currency::USD);
    ensure_eq!(authority.unit, Unit::Hours);
    ensure_eq!(&authority.region, index.region());
    ensure_eq!(authority.source_date, PriceDate::parse("2026-12-01")?);
    ensure_eq!(authority.rate_date, PriceDate::parse("2026-01-01")?);
    ensure_eq!(authority.source_sha256, *index.source_sha256());
    let amount = first
        .savings_amount(CheckId::UnusedDmsInstance, DMS_SUBJECT)?
        .ok_or("DMS savings amount missing")?;
    ensure_eq!(amount.as_str(), "0.002400");

    let repeated = evaluate_quoted(&[valid_input], &index)?;
    assert_priced(
        &repeated,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        valid_evidence,
        2_400,
    )?;

    let valid_key = resource_key(DMS_SOURCE, DMS_SUBJECT)?;
    ensure_eq!(valid_key.account.as_str(), "123456789012");
    ensure_eq!(valid_key.region.as_str(), "us-east-1");
    ensure_eq!(valid_key.id.as_str(), "rep:i-stale");
    let valid_finding = other_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [1; 32], Some(1))?;
    let valid_view = savings_view(
        &valid_finding,
        &valid_key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let valid_safe = safe_report(&valid_view)?;
    let valid_csv = evaluate_and_encode_other_savings_csv(
        &[valid_input],
        &index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &valid_view,
        &valid_safe,
    )?;
    ensure_eq!(valid_csv, known_row("0.002400"));
    let repeated_csv = evaluate_and_encode_other_savings_csv(
        &[valid_input],
        &index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &valid_view,
        &valid_safe,
    )?;
    ensure_eq!(repeated_csv, valid_csv);

    let adverse_evidence = OtherEvidence {
        dependents: None,
        ..valid_evidence
    };
    let adverse_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        adverse_evidence,
        query,
    );
    let adverse = evaluate_quoted(&[adverse_input], &index)?;
    assert_unpriced(
        &adverse,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        adverse_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )?;
    let adverse_finding = other_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [2; 32], Some(1))?;
    let adverse_view = savings_view(
        &adverse_finding,
        &valid_key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Partial,
    )?;
    let adverse_safe = safe_report(&adverse_view)?;
    let adverse_csv = evaluate_and_encode_other_savings_csv(
        &[adverse_input],
        &index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &adverse_view,
        &adverse_safe,
    )?;
    ensure_eq!(adverse_csv, unknown_row());
    ensure!(!adverse_csv.contains(",0,"));

    let active_evidence = dms_evidence(Some(1), Some(31), 24);
    let active_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        active_evidence,
        query,
    );
    let active = evaluate_quoted(&[active_input], &index)?;
    assert_unpriced(
        &active,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        active_evidence,
        Classification::NotEligible,
    )?;
    let active_csv = evaluate_and_encode_other_savings_csv(
        &[active_input],
        &index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &adverse_view,
        &adverse_safe,
    )?;
    ensure_eq!(active_csv, unknown_row());

    let recovered = evaluate_quoted(&[valid_input], &index)?;
    assert_priced(
        &recovered,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        valid_evidence,
        2_400,
    )?;
    let recovered_finding =
        other_finding(CheckId::UnusedDmsInstance, DMS_SUBJECT, [3; 32], Some(1))?;
    let recovered_view = savings_view(
        &recovered_finding,
        &valid_key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let recovered_safe = safe_report(&recovered_view)?;
    let recovered_csv = evaluate_and_encode_other_savings_csv(
        &[valid_input],
        &index,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        &recovered_view,
        &recovered_safe,
    )?;
    ensure_eq!(recovered_csv, valid_csv);
    Ok(())
}

#[test]
fn public_projection_rejects_unqualified_subject_id() -> TestResult {
    let subject = "i-stale";
    let index = price_index("0.0001")?;
    let query = dms_query(&index)?;
    let evidence = dms_evidence(Some(0), Some(31), 24);
    let input = quoted(subject, CheckId::UnusedDmsInstance, evidence, query);
    for (region, fingerprint) in [("us-east-1", [18; 32]), ("us-west-2", [19; 32])] {
        let key = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse(region)?,
            kind: Kind::parse(DMS_SOURCE)?,
            id: ResourceId::parse(subject)?,
        };
        let finding = other_finding(CheckId::UnusedDmsInstance, subject, fingerprint, Some(2400))?;
        let view = savings_view(
            &finding,
            &key,
            DMS_SOURCE.as_bytes(),
            SectionStatus::Complete,
        )?;
        let safe = safe_report(&view)?;
        ensure!(matches!(
            evaluate_and_encode_other_savings_csv(
                &[input],
                &index,
                CheckId::UnusedDmsInstance,
                subject,
                &view,
                &safe,
            ),
            Err(inventory_assessment::waste::wother05::OtherProjectionError::ResourceIdentityMismatch)
        ));
    }
    Ok(())
}

#[test]
fn public_projection_rejects_same_id_in_wrong_region() -> TestResult {
    let subject = DMS_SUBJECT;
    let index = price_index("0.0001")?;
    let query = dms_query(&index)?;
    let evidence = dms_evidence(Some(0), Some(31), 24);
    let input = quoted(subject, CheckId::UnusedDmsInstance, evidence, query);
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-west-2")?,
        kind: Kind::parse(DMS_SOURCE)?,
        id: ResourceId::parse("rep:i-stale")?,
    };
    let finding = other_finding(CheckId::UnusedDmsInstance, subject, [18; 32], Some(2400))?;
    let view = savings_view(
        &finding,
        &key,
        DMS_SOURCE.as_bytes(),
        SectionStatus::Complete,
    )?;
    let safe = safe_report(&view)?;
    ensure!(matches!(
        evaluate_and_encode_other_savings_csv(
            &[input],
            &index,
            CheckId::UnusedDmsInstance,
            subject,
            &view,
            &safe,
        ),
        Err(inventory_assessment::waste::wother05::OtherProjectionError::ResourceIdentityMismatch)
    ));
    Ok(())
}

#[test]
fn public_pipeline_unpriced_repeat_adverse_recovery_stays_unknown() -> TestResult {
    let index = price_index("0.0001")?;
    let query = dms_query(&index)?;
    ensure!(matches!(
        resolve_unit_rate(CheckId::StaleCodepipeline, &index, query),
        Err(PriceQuoteError::UnsupportedCheck)
    ));
    let accepted_evidence = pipeline_evidence(Some(0), Some(400), 1);
    let accepted_input = quoted(
        PIPELINE_SUBJECT,
        CheckId::StaleCodepipeline,
        accepted_evidence,
        query,
    );
    let accepted = evaluate_quoted(&[accepted_input], &index)?;
    assert_unpriced(
        &accepted,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        accepted_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )?;
    let accepted_item = accepted
        .item_for(CheckId::StaleCodepipeline, PIPELINE_SUBJECT)
        .ok_or("accepted pipeline hygiene finding missing")?;
    ensure_eq!(accepted_item.check(), CheckId::StaleCodepipeline);
    ensure_eq!(accepted_item.evidence(), accepted_evidence);
    ensure_eq!(accepted_item.rate().per_unit(), None);
    ensure!(accepted_item.rate().authority().is_none());
    ensure_eq!(accepted.savings_total()?, 0);
    ensure_eq!(accepted.unpriced_count(), 1);
    ensure_eq!(accepted.items().len(), 1);
    ensure_eq!(accepted_item.subject(), PIPELINE_SUBJECT);
    ensure_eq!(
        accepted_item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let pipeline_key = resource_key(PIPELINE_SOURCE, PIPELINE_SUBJECT)?;
    ensure_eq!(pipeline_key.account.as_str(), "123456789012");
    ensure_eq!(pipeline_key.region.as_str(), "us-east-1");
    ensure_eq!(pipeline_key.id.as_str(), "stale-pipeline");
    let pipeline_finding = other_finding(
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        [8; 32],
        Some(1),
    )?;
    let pipeline_view = savings_view(
        &pipeline_finding,
        &pipeline_key,
        PIPELINE_SOURCE.as_bytes(),
        SectionStatus::Partial,
    )?;
    let pipeline_safe = safe_report(&pipeline_view)?;
    let accepted_csv = evaluate_and_encode_other_savings_csv(
        &[accepted_input],
        &index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &pipeline_view,
        &pipeline_safe,
    )?;
    ensure_eq!(accepted_csv, unknown_row());

    let repeated = evaluate_quoted(&[accepted_input], &index)?;
    assert_unpriced(
        &repeated,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        accepted_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )?;
    let repeated_csv = evaluate_and_encode_other_savings_csv(
        &[accepted_input],
        &index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &pipeline_view,
        &pipeline_safe,
    )?;
    ensure_eq!(repeated_csv, accepted_csv);

    let adverse_evidence = pipeline_evidence(Some(1), Some(400), 1);
    let adverse_input = quoted(
        PIPELINE_SUBJECT,
        CheckId::StaleCodepipeline,
        adverse_evidence,
        query,
    );
    let adverse = evaluate_quoted(&[adverse_input], &index)?;
    assert_unpriced(
        &adverse,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        adverse_evidence,
        Classification::NotEligible,
    )?;
    let adverse_csv = evaluate_and_encode_other_savings_csv(
        &[adverse_input],
        &index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &pipeline_view,
        &pipeline_safe,
    )?;
    ensure_eq!(adverse_csv, unknown_row());

    let missing_observation_evidence = OtherEvidence {
        last_activity_days_ago: None,
        ..accepted_evidence
    };
    let missing_observation_input = quoted(
        PIPELINE_SUBJECT,
        CheckId::StaleCodepipeline,
        missing_observation_evidence,
        query,
    );
    let missing_observation = evaluate_quoted(&[missing_observation_input], &index)?;
    assert_unpriced(
        &missing_observation,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        missing_observation_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )?;
    let missing_observation_csv = evaluate_and_encode_other_savings_csv(
        &[missing_observation_input],
        &index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &pipeline_view,
        &pipeline_safe,
    )?;
    ensure_eq!(missing_observation_csv, unknown_row());

    let recovered = evaluate_quoted(&[accepted_input], &index)?;
    assert_unpriced(
        &recovered,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        accepted_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )?;
    let recovered_csv = evaluate_and_encode_other_savings_csv(
        &[accepted_input],
        &index,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        &pipeline_view,
        &pipeline_safe,
    )?;
    ensure_eq!(recovered_csv, accepted_csv);
    Ok(())
}

#[test]
fn public_other_threshold_duplicate_and_protection_boundaries() -> TestResult {
    let index = price_index("0.000001")?;
    let query = dms_query(&index)?;
    ensure_eq!(
        resolve_unit_rate(CheckId::UnusedDmsInstance, &index, query)?.per_unit(),
        Some(1)
    );

    let below_evidence = dms_evidence(Some(0), Some(31), 999);
    let below_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        below_evidence,
        query,
    );
    let below = evaluate_quoted(&[below_input], &index)?;
    assert_unpriced(
        &below,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        below_evidence,
        Classification::BelowThreshold { monthly_cost: 999 },
    )?;

    let exact_evidence = dms_evidence(Some(0), Some(31), 1000);
    let exact_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        exact_evidence,
        query,
    );
    let exact = evaluate_quoted(&[exact_input], &index)?;
    assert_priced(
        &exact,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        exact_evidence,
        1000,
    )?;

    let above_evidence = dms_evidence(Some(0), Some(31), 1001);
    let above_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        above_evidence,
        query,
    );
    let above = evaluate_quoted(&[above_input], &index)?;
    assert_priced(
        &above,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        above_evidence,
        1001,
    )?;

    let duplicated = evaluate_quoted(&[exact_input, exact_input], &index)?;
    assert_priced(
        &duplicated,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        exact_evidence,
        1000,
    )?;
    let conflicting = QuotedAssessmentInput {
        evidence: dms_evidence(Some(1), Some(31), 100),
        ..exact_input
    };
    ensure!(matches!(
        evaluate_quoted(&[exact_input, conflicting], &index),
        Err(OtherQuoteEvaluationError::Assessment(
            OtherError::ConflictingDuplicate
        ))
    ));

    let missing_observation_evidence = OtherEvidence {
        last_activity_days_ago: None,
        ..exact_evidence
    };
    let missing_observation_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        missing_observation_evidence,
        query,
    );
    let missing_observation = evaluate_quoted(&[missing_observation_input], &index)?;
    assert_unpriced(
        &missing_observation,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        missing_observation_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )?;

    let protected_evidence = OtherEvidence {
        protection: Protection::RetentionHold,
        ..exact_evidence
    };
    let protected_input = quoted(
        DMS_SUBJECT,
        CheckId::UnusedDmsInstance,
        protected_evidence,
        query,
    );
    let protected = evaluate_quoted(&[protected_input], &index)?;
    assert_unpriced(
        &protected,
        CheckId::UnusedDmsInstance,
        DMS_SUBJECT,
        protected_evidence,
        Classification::Blocked(Protection::RetentionHold),
    )?;

    for billed in [99_i128, 100, 101] {
        let evidence = pipeline_evidence(Some(0), Some(400), billed);
        let input = quoted(
            PIPELINE_SUBJECT,
            CheckId::StaleCodepipeline,
            evidence,
            query,
        );
        let report = evaluate_quoted(&[input], &index)?;
        assert_unpriced(
            &report,
            CheckId::StaleCodepipeline,
            PIPELINE_SUBJECT,
            evidence,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        )?;
    }

    let pipeline_missing_scope_evidence = OtherEvidence {
        executions_in_lookback: None,
        ..pipeline_evidence(Some(0), Some(400), 1)
    };
    let pipeline_missing_scope_input = quoted(
        PIPELINE_SUBJECT,
        CheckId::StaleCodepipeline,
        pipeline_missing_scope_evidence,
        query,
    );
    let pipeline_missing_scope = evaluate_quoted(&[pipeline_missing_scope_input], &index)?;
    assert_unpriced(
        &pipeline_missing_scope,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        pipeline_missing_scope_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )?;

    let pipeline_protected_evidence = OtherEvidence {
        protection: Protection::RetentionHold,
        ..pipeline_evidence(Some(0), Some(400), 1)
    };
    let pipeline_protected_input = quoted(
        PIPELINE_SUBJECT,
        CheckId::StaleCodepipeline,
        pipeline_protected_evidence,
        query,
    );
    let pipeline_protected = evaluate_quoted(&[pipeline_protected_input], &index)?;
    assert_unpriced(
        &pipeline_protected,
        CheckId::StaleCodepipeline,
        PIPELINE_SUBJECT,
        pipeline_protected_evidence,
        Classification::Blocked(Protection::RetentionHold),
    )?;
    Ok(())
}

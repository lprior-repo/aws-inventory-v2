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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::ops::rds_cost::{RdsManagedDbEvidence, SupportWindow};
use inventory_assessment::ops::rds_lifecycle::EngineId;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wrds06::consumer::{
    BoundRdsEvidence, CheckPriceEvidence, CheckPriceQueries, SavingsProjectionError,
    SavingsProjectionRow, project_savings_batch_outcome,
};
use inventory_assessment::waste::wrds06::{CheckId, GenerationClass, RdsEvidence};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SOURCE: &[u8] = b"cloudwatch://rds-lookback";
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{"BASE":{"sku":"BASE","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"PREMIUM":{"sku":"PREMIUM","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"PREVIOUS":{"sku":"PREVIOUS","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}},"CURRENT":{"sku":"CURRENT","productFamily":"Database Instance","attributes":{"databaseEngine":"MySQL","deploymentOption":"Single-AZ","regionCode":"us-east-1","servicecode":"AmazonRDS"}}},"terms":{"OnDemand":{"BASE":{"BASE.TERM":{"sku":"BASE","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"BASE.TERM.hourly":{"rateCode":"BASE.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0002400000"}}}}},"PREMIUM":{"PREMIUM.TERM":{"sku":"PREMIUM","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"PREMIUM.TERM.hourly":{"rateCode":"PREMIUM.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000600000"}}}}},"PREVIOUS":{"PREVIOUS.TERM":{"sku":"PREVIOUS","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"PREVIOUS.TERM.hourly":{"rateCode":"PREVIOUS.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0003000000"}}}}},"CURRENT":{"CURRENT.TERM":{"sku":"CURRENT","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"CURRENT.TERM.hourly":{"rateCode":"CURRENT.TERM.hourly","description":"instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0001200000"}}}}}}}}"#;

fn rds_evidence(check: CheckId, running: Option<i128>) -> RdsEvidence {
    RdsEvidence {
        lookback_hours: Some(720),
        observed_running_hours: running,
        extended_support_observed: check == CheckId::ExtendedSupportPremium,
        generation_class: if check == CheckId::PreviousGenerationDelta {
            GenerationClass::Previous
        } else {
            GenerationClass::Current
        },
    }
}

fn price_evidence<'a>(
    check: CheckId,
    all: [RdsManagedDbEvidence<'a>; 4],
) -> CheckPriceEvidence<'a> {
    let [base, premium, previous, current] = all;
    CheckPriceEvidence {
        base: (check == CheckId::ExtendedSupportPremium).then_some(base),
        adverse: if check == CheckId::ExtendedSupportPremium {
            premium
        } else {
            previous
        },
        current: (check == CheckId::PreviousGenerationDelta).then_some(current),
    }
}

fn price_evidence_for<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    at: PriceInstant,
) -> Result<[RdsManagedDbEvidence<'a>; 4], Box<dyn Error>> {
    let support = SupportWindow::new(1_733_011_200, 1_735_603_200)?;
    Ok([
        RdsManagedDbEvidence {
            resource,
            engine,
            cores: Some(2),
            multi_az: Some(false),
            support: Some(support),
            sku: Some("BASE"),
            dimension_code: Some("BASE.TERM.hourly"),
            currency: Currency::USD,
            at,
        },
        RdsManagedDbEvidence {
            resource,
            engine,
            cores: Some(2),
            multi_az: Some(false),
            support: Some(support),
            sku: Some("PREMIUM"),
            dimension_code: Some("PREMIUM.TERM.hourly"),
            currency: Currency::USD,
            at,
        },
        RdsManagedDbEvidence {
            resource,
            engine,
            cores: Some(2),
            multi_az: Some(false),
            support: Some(support),
            sku: Some("PREVIOUS"),
            dimension_code: Some("PREVIOUS.TERM.hourly"),
            currency: Currency::USD,
            at,
        },
        RdsManagedDbEvidence {
            resource,
            engine,
            cores: Some(2),
            multi_az: Some(false),
            support: Some(support),
            sku: Some("CURRENT"),
            dimension_code: Some("CURRENT.TERM.hourly"),
            currency: Currency::USD,
            at,
        },
    ])
}

fn row<'view, 'prices>(
    view: &inventory_assessment::evidence::view::AssessmentView<'view>,
    check: CheckId,
    finding: FindingView<'view>,
    evidence: RdsEvidence,
    index: &PriceIndex,
    price_evidence: CheckPriceEvidence<'prices>,
) -> Result<SavingsProjectionRow<'prices, 'view>, SavingsProjectionError> {
    let bound =
        BoundRdsEvidence::from_finding(view, check, finding, evidence, index, price_evidence)?;
    let queries = match check {
        CheckId::ExtendedSupportPremium => CheckPriceQueries {
            base: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence
                    .base
                    .ok_or(SavingsProjectionError::InvalidPriceQuery)?,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
            adverse: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence.adverse,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
            current: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence.adverse,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
        },
        CheckId::PreviousGenerationDelta => CheckPriceQueries {
            base: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence.adverse,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
            adverse: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence.adverse,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
            current: inventory_assessment::ops::rds_cost::resolve_rds_managed_db(
                price_evidence
                    .current
                    .ok_or(SavingsProjectionError::InvalidPriceQuery)?,
            )
            .map_err(|_| SavingsProjectionError::InvalidPriceQuery)?,
        },
    };
    Ok((check, finding, bound, queries, 100))
}

#[test]
fn public_rds_intake_accepts_identity_bound_unpriced_findings() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: region.clone(),
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse("db-intake")?,
    };
    let make_finding = |check: CheckId, reference| -> Result<_, Box<dyn Error>> {
        Ok(Finding::new(
            &inventory_assessment::evidence::fact::FindingInput {
                rule_id: check.finding_rule_id(),
                rule_version: b"1",
                subject_key: key.id.as_str().as_bytes(),
                evidence_source: SOURCE,
                evidence_reference: EvidenceReference::from_bytes(reference),
                period: 202412,
                envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                    context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                    coverage_class: CoverageClass::Fresh,
                    reason_code: ReasonCode::None,
                    observed_at_ms: OBSERVED_AT_MS,
                    confidence_permille: 1000,
                    amount_basis: AmountBasis::Gross { usd_micros: 1 },
                })?,
            },
        )?)
    };
    let findings = [
        make_finding(CheckId::ExtendedSupportPremium, [31; 32])?,
        make_finding(CheckId::PreviousGenerationDelta, [32; 32])?,
    ];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "rds-waste",
        status: SectionStatus::Partial,
        findings: &[&findings[0], &findings[1]],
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
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    let view = builder.finish();
    let safe: ShareSafeReport<'_> = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let premium_finding = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::ExtendedSupportPremium.finding_rule_id()
        })
        .ok_or("premium finding absent")?;
    let previous_finding = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::PreviousGenerationDelta.finding_rule_id()
        })
        .ok_or("previous-generation finding absent")?;
    assert_eq!(premium_finding.resource(), previous_finding.resource());

    let index = ingest_offer_file(Partition::Aws, region.clone(), OFFER)?;
    let at = PriceInstant::parse("2024-12-01T00:00:00Z")?;
    let engine = EngineId::parse("mysql")?;
    let all_price_evidence = price_evidence_for(&key, &engine, at)?;
    let wrong_key = ResourceKey {
        account: key.account.clone(),
        region: region.clone(),
        kind: key.kind.clone(),
        id: ResourceId::parse("other-db")?,
    };
    let wrong_identity_evidence = price_evidence_for(&wrong_key, &engine, at)?;
    assert!(matches!(
        BoundRdsEvidence::from_finding(
            &view,
            CheckId::ExtendedSupportPremium,
            premium_finding,
            rds_evidence(CheckId::ExtendedSupportPremium, Some(720)),
            &index,
            price_evidence(CheckId::ExtendedSupportPremium, wrong_identity_evidence),
        ),
        Err(SavingsProjectionError::InvalidPriceQuery)
    ));

    let premium_row = row(
        &view,
        CheckId::ExtendedSupportPremium,
        premium_finding,
        rds_evidence(CheckId::ExtendedSupportPremium, Some(720)),
        &index,
        price_evidence(CheckId::ExtendedSupportPremium, all_price_evidence),
    )?;
    let previous_row = row(
        &view,
        CheckId::PreviousGenerationDelta,
        previous_finding,
        rds_evidence(CheckId::PreviousGenerationDelta, Some(720)),
        &index,
        price_evidence(CheckId::PreviousGenerationDelta, all_price_evidence),
    )?;
    let rows = [premium_row, previous_row];
    let accepted = project_savings_batch_outcome(&view, &safe, &rows, &index)?;
    assert_eq!(accepted.rows.len(), 2);
    assert_eq!(
        accepted.csv,
        format!(
            "{}123456789012,,USD,monthly,unknown\r\n123456789012,,USD,monthly,unknown\r\n",
            inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER
        )
    );
    for (row, check, finding) in [
        (
            &accepted.rows[0],
            CheckId::ExtendedSupportPremium,
            premium_finding,
        ),
        (
            &accepted.rows[1],
            CheckId::PreviousGenerationDelta,
            previous_finding,
        ),
    ] {
        assert_eq!(row.check, check);
        assert_eq!(row.finding_id, finding.stable_id());
        assert_eq!(row.resource_digest, *finding.resource().digest().as_bytes());
        assert_eq!(
            row.classification,
            inventory_assessment::waste::wrds06::Classification::NotAssessed(
                inventory_assessment::waste::wrds06::NotAssessedReason::MissingLookbackHours
            )
        );
    }
    let caller_adverse_rows = [
        row(
            &view,
            CheckId::ExtendedSupportPremium,
            premium_finding,
            rds_evidence(CheckId::ExtendedSupportPremium, Some(-1)),
            &index,
            price_evidence(CheckId::ExtendedSupportPremium, all_price_evidence),
        )?,
        row(
            &view,
            CheckId::PreviousGenerationDelta,
            previous_finding,
            rds_evidence(CheckId::PreviousGenerationDelta, Some(i128::MAX)),
            &index,
            price_evidence(CheckId::PreviousGenerationDelta, all_price_evidence),
        )?,
    ];
    assert_eq!(
        project_savings_batch_outcome(&view, &safe, &caller_adverse_rows, &index)?,
        accepted
    );
    let mut caller_false_eligibility = [
        rds_evidence(CheckId::ExtendedSupportPremium, Some(0)),
        rds_evidence(CheckId::PreviousGenerationDelta, Some(0)),
    ];
    caller_false_eligibility[0].extended_support_observed = false;
    caller_false_eligibility[1].generation_class = GenerationClass::Unknown;
    let caller_false_rows = [
        row(
            &view,
            CheckId::ExtendedSupportPremium,
            premium_finding,
            caller_false_eligibility[0],
            &index,
            price_evidence(CheckId::ExtendedSupportPremium, all_price_evidence),
        )?,
        row(
            &view,
            CheckId::PreviousGenerationDelta,
            previous_finding,
            caller_false_eligibility[1],
            &index,
            price_evidence(CheckId::PreviousGenerationDelta, all_price_evidence),
        )?,
    ];
    assert_eq!(
        project_savings_batch_outcome(&view, &safe, &caller_false_rows, &index)?,
        accepted
    );
    let caller_missing_rows = [
        row(
            &view,
            CheckId::ExtendedSupportPremium,
            premium_finding,
            rds_evidence(CheckId::ExtendedSupportPremium, None),
            &index,
            price_evidence(CheckId::ExtendedSupportPremium, all_price_evidence),
        )?,
        row(
            &view,
            CheckId::PreviousGenerationDelta,
            previous_finding,
            rds_evidence(CheckId::PreviousGenerationDelta, None),
            &index,
            price_evidence(CheckId::PreviousGenerationDelta, all_price_evidence),
        )?,
    ];
    assert_eq!(
        project_savings_batch_outcome(&view, &safe, &caller_missing_rows, &index)?,
        accepted
    );
    assert_eq!(accepted.rows.len(), 2);
    assert_eq!(accepted.rows[0].check, CheckId::ExtendedSupportPremium);
    assert_eq!(accepted.rows[0].finding_id, premium_finding.stable_id());
    assert_eq!(
        accepted.rows[0].classification,
        inventory_assessment::waste::wrds06::Classification::NotAssessed(
            inventory_assessment::waste::wrds06::NotAssessedReason::MissingLookbackHours
        )
    );
    assert_eq!(accepted.rows[1].check, CheckId::PreviousGenerationDelta);
    assert_eq!(accepted.rows[1].finding_id, previous_finding.stable_id());
    assert_eq!(
        accepted.rows[1].classification,
        inventory_assessment::waste::wrds06::Classification::NotAssessed(
            inventory_assessment::waste::wrds06::NotAssessedReason::MissingLookbackHours
        )
    );
    assert!(accepted.csv.contains(",,USD,monthly,unknown\r\n"));
    assert_eq!(accepted.csv.matches("\r\n").count(), 3);
    assert_eq!(
        project_savings_batch_outcome(&view, &safe, &rows, &index)?,
        accepted
    );

    assert_eq!(
        project_savings_batch_outcome(
            &view,
            &safe,
            &[premium_row, previous_row, premium_row],
            &index,
        )?,
        accepted
    );
    assert_eq!(
        project_savings_batch_outcome(
            &view,
            &safe,
            &[premium_row, premium_row, previous_row],
            &index,
        )?,
        accepted
    );
    assert_eq!(
        project_savings_batch_outcome(&view, &safe, &rows, &index)?,
        accepted
    );

    let wrong_policy = (
        CheckId::PreviousGenerationDelta,
        premium_finding,
        premium_row.2,
        premium_row.3,
        premium_row.4,
    );
    assert!(matches!(
        project_savings_batch_outcome(&view, &safe, &[wrong_policy], &index),
        Err(SavingsProjectionError::FindingRuleMismatch)
    ));
    let stale_identity = price_evidence_for(&wrong_key, &engine, at)?;
    assert!(matches!(
        row(
            &view,
            CheckId::ExtendedSupportPremium,
            premium_finding,
            rds_evidence(CheckId::ExtendedSupportPremium, None),
            &index,
            price_evidence(CheckId::ExtendedSupportPremium, stale_identity),
        ),
        Err(SavingsProjectionError::InvalidPriceQuery)
    ));
    Ok(())
}

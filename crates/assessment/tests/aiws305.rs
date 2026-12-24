//! End-to-end ws305 from deterministic S3 evidence through the production
//! intake adapter and current savings recommendation boundary.
#[path = "aiws305/public_report.rs"]
mod public_report;
#[path = "aiws305/recovery.rs"]
mod recovery;

use std::error::Error;

use inventory_assessment::evidence::fact::FindingLog;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::RateQuery;
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::ws305::intake::{
    BucketEvidenceRecord, BucketEvidenceSource, BucketFindingIdentity, BucketIntakeError,
    BucketPriceQuote, BucketSections, REPLICATION_RULE_ID, RULE_VERSION, RateProvenance,
    TRANSITION_RULE_ID, TransitionMeasurement, TransitionPriceQuote, classify_and_record_bucket,
    current_savings_recommendation, resource_key,
};
use inventory_assessment::waste::ws305::{
    AccessLogCoverage, BucketEvidence, CheckId, Classification, NotAssessedReason,
    ObjectBillingEvidence, ObservedGib, RateTable, Remediation, ReplicationConfig,
    ReplicationScope, TransitionRule, classify, cleanup_guidance,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const PRICE_SOURCE: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S3-IA":{"sku":"S3-IA","productFamily":"Storage","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","storageClass":"Standard-IA"}},"S3-REQUEST":{"sku":"S3-REQUEST","productFamily":"API Request","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","operation":"S3-SIATransition","usagetype":"Requests-Tier4"}},"S3-RETRIEVAL":{"sku":"S3-RETRIEVAL","productFamily":"Data Transfer","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","operation":"","usagetype":"Retrieval-SIA"}},"S3-GLACIER":{"sku":"S3-GLACIER","productFamily":"Storage","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","storageClass":"Glacier Flexible Retrieval"}},"S3-GLACIER-REQUEST":{"sku":"S3-GLACIER-REQUEST","productFamily":"API Request","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","operation":"S3-GlacierTransition","usagetype":"Requests-Tier3"}},"S3-GLACIER-RETRIEVAL":{"sku":"S3-GLACIER-RETRIEVAL","productFamily":"Data Transfer","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","operation":"RestoreObject","usagetype":"Standard-Retrieval-Bytes"}},"S3-GIR-REQUEST":{"sku":"S3-GIR-REQUEST","productFamily":"API Request","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","operation":"S3-GIRTransition","usagetype":"Requests-Tier4"}},"S3-STANDARD":{"sku":"S3-STANDARD","productFamily":"Storage","attributes":{"regionCode":"us-east-1","servicecode":"AmazonS3","storageClass":"Standard"}}},"terms":{"OnDemand":{"S3-IA":{"S3-IA.T1":{"sku":"S3-IA","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-IA.T1.GBMonth":{"rateCode":"S3-IA.T1.GBMonth","description":"S3 Standard-IA storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0125000000"}}}}},"S3-REQUEST":{"S3-REQUEST.T1":{"sku":"S3-REQUEST","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-REQUEST.T1.Requests":{"rateCode":"S3-REQUEST.T1.Requests","description":"S3 Standard-IA transition requests","unit":"Requests","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000100000"}}}}},"S3-RETRIEVAL":{"S3-RETRIEVAL.T1":{"sku":"S3-RETRIEVAL","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-RETRIEVAL.T1.GB":{"rateCode":"S3-RETRIEVAL.T1.GB","description":"S3 retrieval","unit":"GB","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0100000000"}}}}},"S3-GLACIER":{"S3-GLACIER.T1":{"sku":"S3-GLACIER","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-GLACIER.T1.GBMonth":{"rateCode":"S3-GLACIER.T1.GBMonth","description":"S3 Glacier Flexible Retrieval storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0040000000"}}}}},"S3-GLACIER-REQUEST":{"S3-GLACIER-REQUEST.T1":{"sku":"S3-GLACIER-REQUEST","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-GLACIER-REQUEST.T1.Requests":{"rateCode":"S3-GLACIER-REQUEST.T1.Requests","description":"S3 Glacier transition requests","unit":"Requests","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000100000"}}}}},"S3-GLACIER-RETRIEVAL":{"S3-GLACIER-RETRIEVAL.T1":{"sku":"S3-GLACIER-RETRIEVAL","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-GLACIER-RETRIEVAL.T1.GB":{"rateCode":"S3-GLACIER-RETRIEVAL.T1.GB","description":"S3 Glacier standard retrieval","unit":"GB","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0200000000"}}}}},"S3-GIR-REQUEST":{"S3-GIR-REQUEST.T1":{"sku":"S3-GIR-REQUEST","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-GIR-REQUEST.T1.Requests":{"rateCode":"S3-GIR-REQUEST.T1.Requests","description":"S3 Glacier Instant Retrieval transition requests","unit":"Requests","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000100000"}}}}},"S3-STANDARD":{"S3-STANDARD.T1":{"sku":"S3-STANDARD","offerTermCode":"T1","effectiveDate":"2026-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3-STANDARD.T1.GBMonth":{"rateCode":"S3-STANDARD.T1.GBMonth","description":"S3 standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0230000000"}}}}}}}}"#;

const STANDARD_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("storageClass", "Standard"),
];
const IA_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("storageClass", "Standard-IA"),
];
const REQUEST_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("operation", "S3-SIATransition"),
    ("usagetype", "Requests-Tier4"),
];
const RETRIEVAL_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("operation", ""),
    ("usagetype", "Retrieval-SIA"),
];
const GLACIER_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("storageClass", "Glacier Flexible Retrieval"),
];
const GLACIER_REQUEST_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("operation", "S3-GlacierTransition"),
    ("usagetype", "Requests-Tier3"),
];
const GLACIER_RETRIEVAL_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("operation", "RestoreObject"),
    ("usagetype", "Standard-Retrieval-Bytes"),
];
const GIR_REQUEST_DIMENSIONS: &[(&str, &str)] = &[
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonS3"),
    ("operation", "S3-GIRTransition"),
    ("usagetype", "Requests-Tier4"),
];

fn price_index() -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        PRICE_SOURCE,
    )?)
}

fn query<'a>(
    region: &'a Region,
    dimensions: &'a [(&'a str, &'a str)],
    sku: &'a str,
    dimension_code: &'a str,
    at: PriceInstant,
) -> RateQuery<'a> {
    RateQuery {
        region,
        sku,
        dimensions,
        term_type: "OnDemand",
        dimension_code,
        currency: Currency::USD,
        at,
        tier: 0,
    }
}

fn fixture_transition_quote<'a>(region: &'a Region, at: PriceInstant) -> TransitionPriceQuote<'a> {
    TransitionPriceQuote {
        source_storage: Some(query(
            region,
            STANDARD_DIMENSIONS,
            "S3-STANDARD",
            "S3-STANDARD.T1.GBMonth",
            at,
        )),
        destination_storage: Some(query(
            region,
            IA_DIMENSIONS,
            "S3-IA",
            "S3-IA.T1.GBMonth",
            at,
        )),
        transition_requests: Some(query(
            region,
            REQUEST_DIMENSIONS,
            "S3-REQUEST",
            "S3-REQUEST.T1.Requests",
            at,
        )),
        retrieval: Some(query(
            region,
            RETRIEVAL_DIMENSIONS,
            "S3-RETRIEVAL",
            "S3-RETRIEVAL.T1.GB",
            at,
        )),
    }
}

fn measurement_for(check: CheckId) -> TransitionMeasurement {
    match check {
        CheckId::SmallObjectTransitionOverhead => TransitionMeasurement {
            observation_days: Some(30),
            request_count: Some(1_000_000),
            retrieval_gib: Some(100),
        },
        CheckId::UnusedReplicationDestination => TransitionMeasurement::default(),
    }
}

fn measured_transition(
    days: u32,
    request_count: u64,
    retrieval_gib: i128,
) -> TransitionMeasurement {
    TransitionMeasurement {
        observation_days: Some(days),
        request_count: Some(request_count),
        retrieval_gib: Some(retrieval_gib),
    }
}

fn source_for(check: CheckId) -> BucketEvidenceSource {
    match check {
        CheckId::SmallObjectTransitionOverhead => BucketEvidenceSource::LifecycleAndInventory,
        CheckId::UnusedReplicationDestination => {
            BucketEvidenceSource::ReplicationMetricsAndDependencies
        }
    }
}

fn fixture_record<'a>(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
    observed_at_ms: u64,
) -> Result<BucketEvidenceRecord<'a>, BucketIntakeError> {
    BucketEvidenceRecord::new(
        source_for(check),
        resource,
        period,
        observed_at_ms,
        evidence,
        measurement_for(check),
        1,
        1,
        format!("fixture-source-record-{check:?}-{period}").as_bytes(),
    )
}

fn resolve_fixture_quote<'a>(
    index: &PriceIndex,
    check: CheckId,
    record: &BucketEvidenceRecord<'a>,
) -> Result<RateProvenance<'a>, BucketIntakeError> {
    let region = Region::parse("us-east-1").map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")
        .map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
    let quote = match check {
        CheckId::SmallObjectTransitionOverhead => {
            BucketPriceQuote::Transition(fixture_transition_quote(&region, at))
        }
        CheckId::UnusedReplicationDestination => BucketPriceQuote::DestinationStorage(query(
            &region,
            STANDARD_DIMENSIONS,
            "S3-STANDARD",
            "S3-STANDARD.T1.GBMonth",
            at,
        )),
    };
    RateProvenance::resolve(index, check, record, quote)
}

fn try_fixture_provenance<'a>(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
    observed_at_ms: u64,
) -> Result<(BucketEvidenceRecord<'a>, RateProvenance<'a>), BucketIntakeError> {
    let record = fixture_record(check, evidence, resource, period, observed_at_ms)?;
    let index = price_index().map_err(|_| BucketIntakeError::InvalidPriceQuote)?;
    let rate = resolve_fixture_quote(&index, check, &record)?;
    Ok((record, rate))
}

fn try_price_provenance<'a>(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
    observed_at_ms: u64,
) -> Result<RateProvenance<'a>, BucketIntakeError> {
    try_fixture_provenance(check, evidence, resource, period, observed_at_ms).map(|(_, rate)| rate)
}

fn price_provenance<'a>(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
    observed_at_ms: u64,
) -> Result<RateProvenance<'a>, BucketIntakeError> {
    try_price_provenance(check, evidence, resource, period, observed_at_ms)
}

fn rates() -> RateTable {
    RateTable {
        transition_overhead_per_gib_month: Some(1),
        destination_per_gib_month: Some(1),
    }
}

fn scaled_interval_consumer_case(months: u32) -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "scaled-interval",
    )?;
    let observed_at_ms = 1_772_323_200_000;
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(100), Some(45)),
            TransitionMeasurement {
                observation_days: Some(30 * months),
                request_count: Some(1_000_000 * u64::from(months)),
                retrieval_gib: Some(100 * i128::from(months)),
            },
            "ws305.scaled.transition",
            Classification::Priced { monthly_cents: 995 },
            "9.95",
        ),
        (
            CheckId::UnusedReplicationDestination,
            replication(Some(50), Some(120)),
            TransitionMeasurement::default(),
            "ws305.scaled.replication",
            Classification::Priced { monthly_cents: 123 },
            "1.23",
        ),
    ];
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    for (check, evidence, measurement, section_id, expected_classification, expected_amount) in
        cases
    {
        let record = BucketEvidenceRecord::new(
            source_for(check),
            &resource,
            1,
            observed_at_ms,
            evidence,
            measurement,
            1,
            1,
            format!("scaled-fixture-{check:?}-{months}").as_bytes(),
        )?;
        let quote = resolve_fixture_quote(&price_index()?, check, &record)?;
        let evidence_provenance = record.provenance(&quote)?;
        let outcome = classify_and_record_bucket(
            &mut log,
            &mut builder,
            check,
            evidence,
            Some(evidence_provenance),
            Some(quote),
            &resource,
            1,
            observed_at_ms,
            section_id,
        )?;
        assert_eq!(outcome.classification, expected_classification);
        let view_builder = builder.view(&log)?;
        let mut actual_amount = String::new();
        let recommendation = current_savings_recommendation(
            &view_builder,
            &BucketFindingIdentity {
                rule_id: rule_for(check),
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            section_id,
            &mut actual_amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(
            recommendation.amount().map(|amount| amount.as_str()),
            Some(expected_amount)
        );
        assert_eq!(actual_amount, expected_amount);
        assert_eq!(
            view_builder
                .section(section_id)
                .map(|section| section.findings().len()),
            Some(1)
        );
    }
    assert_eq!(log.entries().len(), 2);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 12,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_05_0305),
        ..ProptestConfig::default()
    })]

    #[test]
    fn scaled_observation_windows_preserve_both_public_policy_results(months in 1_u32..=12) {
        let result = scaled_interval_consumer_case(months);
        prop_assert!(result.is_ok(), "scaled consumer case failed: {result:?}");
    }
}

#[test]
fn protection_and_retention_block_each_check_at_the_consumer() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "protected-consumer",
    )?;
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(100), Some(45)),
            "ws305.protected.transition",
            TRANSITION_RULE_ID,
        ),
        (
            CheckId::UnusedReplicationDestination,
            replication(Some(50), Some(120)),
            "ws305.protected.replication",
            REPLICATION_RULE_ID,
        ),
    ];

    for (check, valid, section_id, rule_id) in cases {
        for protected in [true, false] {
            let mut adverse = valid;
            if protected {
                adverse.cleanup_protected = true;
            } else {
                adverse.retention_active = true;
            }
            let classified = classify(check, adverse, rates());
            assert_eq!(classified, Classification::NotEligible);
            assert_eq!(cleanup_guidance(classified, check), None);

            let mut log = FindingLog::new();
            let mut builder = BucketSections::new();
            let (accepted, amount) = publish_and_project(
                &mut log,
                &mut builder,
                check,
                valid,
                &resource,
                section_id,
                1,
            )?;
            assert!(matches!(accepted, Classification::Priced { .. }));
            assert!(!amount.is_empty());
            let mut accepted_amount = String::new();
            let accepted_csv = {
                let view_builder = builder.view(&log)?;
                let accepted_recommendation = current_savings_recommendation(
                    &view_builder,
                    &BucketFindingIdentity {
                        rule_id,
                        rule_version: RULE_VERSION,
                        resource: &resource,
                        period: 1,
                    },
                    section_id,
                    &mut accepted_amount,
                    "USD",
                    BillingPeriod::Monthly,
                )?;
                let view = view_builder.finish();
                let accounts: [inventory_core::inventory::AccountId; 0] = [];
                let resources: [inventory_core::inventory::ResourceId; 0] = [];
                let contacts: [&str; 0] = [];
                let policy = inventory_assessment::report::redaction::RedactionPolicy::new(
                    &accounts, &resources, &contacts,
                )
                .with_cost_consent();
                let safe = inventory_assessment::report::redaction::share_view(&view, &policy)?;
                let recommendations = [accepted_recommendation];
                inventory_assessment::report::csv::savings::encode_savings_csv(
                    &view,
                    &safe,
                    &recommendations,
                )?
            };
            assert!(!accepted_amount.is_empty());
            assert_ne!(
                accepted_csv,
                inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER
            );
            assert_eq!(log.entries().len(), 1);

            let observed_at_ms = 1_772_323_200_000;
            let (record, quote) =
                try_fixture_provenance(check, adverse, &resource, 2, observed_at_ms)?;
            let evidence = Some(record.provenance(&quote)?);
            let result = classify_and_record_bucket(
                &mut log,
                &mut builder,
                check,
                adverse,
                evidence,
                Some(quote),
                &resource,
                2,
                observed_at_ms,
                section_id,
            );

            assert!(matches!(
                result,
                Err(BucketIntakeError::UnpricedObservation)
            ));

            let view_builder = builder.view(&log)?;
            let mut stale_amount = String::new();
            let current = view_builder.section(section_id).ok_or("section missing")?;
            assert_eq!(
                current.status(),
                inventory_assessment::evidence::status::SectionStatus::Unavailable
            );
            assert!(current.findings().is_empty());
            assert_eq!(log.entries().len(), 1);
            assert_eq!(
                log.entries()
                    .first()
                    .ok_or("valid finding missing")?
                    .rule_id(),
                rule_id
            );
            assert!(
                current_savings_recommendation(
                    &view_builder,
                    &BucketFindingIdentity {
                        rule_id,
                        rule_version: RULE_VERSION,
                        resource: &resource,
                        period: 1,
                    },
                    section_id,
                    &mut stale_amount,
                    "USD",
                    BillingPeriod::Monthly,
                )
                .is_err()
            );
            assert!(stale_amount.is_empty());
            let view = view_builder.finish();
            let accounts: [inventory_core::inventory::AccountId; 0] = [];
            let resources: [inventory_core::inventory::ResourceId; 0] = [];
            let contacts: [&str; 0] = [];
            let policy = inventory_assessment::report::redaction::RedactionPolicy::new(
                &accounts, &resources, &contacts,
            )
            .with_cost_consent();
            let safe = inventory_assessment::report::redaction::share_view(&view, &policy)?;
            let public_output =
                inventory_assessment::report::csv::savings::encode_savings_csv(&view, &safe, &[])?;
            assert_eq!(
                public_output,
                inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER
            );
        }
    }
    Ok(())
}

#[test]
fn transition_rejects_storage_only_and_incomplete_component_quotes() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "component-quote",
    )?;
    let evidence = transition(Some(100), Some(45));
    let index = price_index()?;
    let region = Region::parse("us-east-1")?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").map_err(|_| "fixture instant invalid")?;
    let dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("storageClass", "Standard"),
    ];
    let storage = query(
        &region,
        &dimensions,
        "S3-STANDARD",
        "S3-STANDARD.T1.GBMonth",
        at,
    );
    let record = fixture_record(
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &resource,
        1,
        1_772_323_200_000,
    )?;
    let storage_only = RateProvenance::resolve(
        &index,
        CheckId::SmallObjectTransitionOverhead,
        &record,
        storage,
    );
    assert!(matches!(
        storage_only,
        Err(BucketIntakeError::IncompletePriceComponents)
    ));
    let incomplete = RateProvenance::resolve(
        &index,
        CheckId::SmallObjectTransitionOverhead,
        &record,
        BucketPriceQuote::Transition(TransitionPriceQuote {
            source_storage: Some(storage),
            destination_storage: None,
            transition_requests: None,
            retrieval: None,
        }),
    );
    assert!(matches!(
        incomplete,
        Err(BucketIntakeError::IncompletePriceComponents)
    ));
    Ok(())
}

fn transition(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::from_option(gib),
        oldest_small_object_age_days: age,
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None,
        object_billing: ObjectBillingEvidence {
            minimum_billable_size_bytes: Some(131_072),
            access_log_coverage: AccessLogCoverage::Missing,
            small_object_count: Some(1_000),
            small_object_bytes: Some(1_000 * 32_768),
            consumer_count: None,
            reads_90d: None,
        },
    }
}

fn replication(gib: Option<i128>, days: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::from_option(gib),
        days_unused: days,
        object_billing: ObjectBillingEvidence {
            minimum_billable_size_bytes: None,
            access_log_coverage: AccessLogCoverage::Complete,
            small_object_count: None,
            small_object_bytes: None,
            consumer_count: Some(0),
            reads_90d: Some(0),
        },
    }
}

fn rule_for(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::SmallObjectTransitionOverhead => TRANSITION_RULE_ID,
        CheckId::UnusedReplicationDestination => REPLICATION_RULE_ID,
    }
}

fn publish_and_project(
    log: &mut FindingLog,
    builder: &mut BucketSections,
    check: CheckId,
    evidence: BucketEvidence,
    resource: &inventory_core::inventory::ResourceKey,
    section_id: &str,
    period: u64,
) -> Result<(Classification, String), Box<dyn Error>> {
    let rule_id = rule_for(check);
    let observed_at_ms = 1_772_323_200_000;
    let (record, rate_provenance) =
        match try_fixture_provenance(check, evidence, resource, period, observed_at_ms) {
            Ok(pair) => pair,
            Err(error) => {
                let failure = classify_and_record_bucket(
                    log,
                    builder,
                    check,
                    evidence,
                    None,
                    None,
                    resource,
                    period,
                    observed_at_ms,
                    section_id,
                );
                return match failure {
                    Err(invalidation_error) => Err(invalidation_error.into()),
                    Ok(_) => Err(error.into()),
                };
            }
        };
    let evidence_provenance = Some(record.provenance(&rate_provenance)?);
    let result = classify_and_record_bucket(
        log,
        builder,
        check,
        evidence,
        evidence_provenance,
        Some(rate_provenance),
        resource,
        period,
        observed_at_ms,
        section_id,
    )?;
    let identity = BucketFindingIdentity {
        rule_id,
        rule_version: RULE_VERSION,
        resource,
        period,
    };
    let view_builder = builder.view(log)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view_builder,
        &identity,
        section_id,
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    );
    match result.classification {
        Classification::Priced { .. } => {
            let recommendation = recommendation?;
            let amount = recommendation
                .amount()
                .ok_or("priced current recommendation lacks amount")?
                .as_str()
                .to_owned();
            Ok((result.classification, amount))
        }
        _ => {
            assert!(recommendation.is_err());
            assert!(amount.is_empty());
            Ok((result.classification, String::new()))
        }
    }
}

#[test]
fn each_check_isolated_through_the_consuming_boundary() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "lifecycle-waste",
    )?;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    let (transition_class, transition_amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        &resource,
        "ws305.transition",
        1,
    )?;
    let (replication_class, replication_amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
        &resource,
        "ws305.replication",
        1,
    )?;
    assert_eq!(
        transition_class,
        Classification::Priced { monthly_cents: 995 }
    );
    assert_eq!(
        replication_class,
        Classification::Priced { monthly_cents: 123 }
    );
    assert_eq!(transition_amount, "9.95");
    assert_eq!(replication_amount, "1.23");
    assert_eq!(
        cleanup_guidance(transition_class, CheckId::SmallObjectTransitionOverhead),
        Some(Remediation::RemoveSmallObjectTransitionRule)
    );
    assert_eq!(
        cleanup_guidance(replication_class, CheckId::UnusedReplicationDestination),
        Some(Remediation::RemoveUnusedReplicationDestination)
    );
    let view_builder = builder.view(&log)?;
    let transition_section = view_builder
        .section("ws305.transition")
        .ok_or("transition section missing")?;
    let replication_section = view_builder
        .section("ws305.replication")
        .ok_or("replication section missing")?;
    assert_eq!(transition_section.findings().len(), 1);
    assert_eq!(replication_section.findings().len(), 1);
    assert_eq!(
        transition_section
            .findings()
            .first()
            .ok_or("transition finding missing")?
            .finding()
            .rule_id(),
        TRANSITION_RULE_ID
    );
    assert_eq!(
        replication_section
            .findings()
            .first()
            .ok_or("replication finding missing")?
            .finding()
            .rule_id(),
        REPLICATION_RULE_ID
    );
    let missing_record = classify_and_record_bucket(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        None,
        None,
        &resource,
        1,
        1_772_323_200_000,
        "ws305.transition",
    );
    assert!(missing_record.is_err());
    assert!(builder.view(&log)?.section("ws305.transition").is_some());
    let mut stale_amount = String::new();
    assert!(
        current_savings_recommendation(
            &builder.view(&log)?,
            &BucketFindingIdentity {
                rule_id: TRANSITION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.transition",
            &mut stale_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_amount.is_empty());
    assert_eq!(log.entries().len(), 2);
    Ok(())
}

#[test]
fn source_and_price_receipts_must_bind_to_same_bucket_period_and_timestamp()
-> Result<(), Box<dyn Error>> {
    let first = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "bucket-one")?;
    let other = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "bucket-two")?;
    let evidence = transition(Some(100), Some(45));
    let quote = price_provenance(
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first,
        1,
        1_772_323_200_000,
    )?;
    assert!(
        fixture_record(
            CheckId::SmallObjectTransitionOverhead,
            evidence,
            &other,
            1,
            1_772_323_200_000,
        )?
        .provenance(&quote)
        .is_err()
    );
    assert!(
        fixture_record(
            CheckId::SmallObjectTransitionOverhead,
            evidence,
            &first,
            2,
            1_772_323_200_000,
        )?
        .provenance(&quote)
        .is_err()
    );
    Ok(())
}

#[test]
fn price_provenance_rejects_a_different_captured_record_or_measurement()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "measurement-binding",
    )?;
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let original = fixture_record(check, evidence, &resource, 1, observed_at_ms)?;
    let index = price_index()?;
    let quote = resolve_fixture_quote(&index, check, &original)?;
    let source_id = format!("fixture-source-record-{check:?}-1");
    let changed_measurement = BucketEvidenceRecord::new(
        source_for(check),
        &resource,
        1,
        observed_at_ms,
        evidence,
        measured_transition(30, 2_000_000, 100),
        1,
        1,
        source_id.as_bytes(),
    )?;
    assert!(matches!(
        changed_measurement.provenance(&quote),
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
    let changed_source = BucketEvidenceRecord::new(
        source_for(check),
        &resource,
        1,
        observed_at_ms,
        evidence,
        measurement_for(check),
        1,
        1,
        b"a-different-captured-source-record",
    )?;
    assert!(matches!(
        changed_source.provenance(&quote),
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
    Ok(())
}

#[test]
fn transition_rejects_non_colder_unknown_storage_and_mismatched_class_components()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "component-roles",
    )?;
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let record = fixture_record(check, evidence, &resource, 1, observed_at_ms)?;
    let index = price_index()?;
    let region = Region::parse("us-east-1")?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").map_err(|_| "fixture instant invalid")?;
    let unknown_dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("storageClass", "Unknown"),
    ];
    let valid = fixture_transition_quote(&region, at);
    let standard = valid
        .source_storage
        .ok_or("fixture source storage missing")?;
    let ia = valid
        .destination_storage
        .ok_or("fixture destination storage missing")?;

    let mut warmer = valid;
    warmer.source_storage = Some(ia);
    warmer.destination_storage = Some(standard);
    assert!(matches!(
        RateProvenance::resolve(&index, check, &record, BucketPriceQuote::Transition(warmer)),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let mut equal = valid;
    equal.destination_storage = Some(standard);
    assert!(matches!(
        RateProvenance::resolve(&index, check, &record, BucketPriceQuote::Transition(equal)),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let mut unknown = valid;
    unknown.destination_storage = Some(query(
        &region,
        &unknown_dimensions,
        "S3-IA",
        "S3-IA.T1.GBMonth",
        at,
    ));
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(unknown)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));

    let glacier_storage = query(
        &region,
        GLACIER_DIMENSIONS,
        "S3-GLACIER",
        "S3-GLACIER.T1.GBMonth",
        at,
    );
    let glacier_requests = query(
        &region,
        GLACIER_REQUEST_DIMENSIONS,
        "S3-GLACIER-REQUEST",
        "S3-GLACIER-REQUEST.T1.Requests",
        at,
    );
    let glacier_retrieval = query(
        &region,
        GLACIER_RETRIEVAL_DIMENSIONS,
        "S3-GLACIER-RETRIEVAL",
        "S3-GLACIER-RETRIEVAL.T1.GB",
        at,
    );
    let mut glacier = valid;
    glacier.destination_storage = Some(glacier_storage);
    glacier.transition_requests = Some(glacier_requests);
    glacier.retrieval = Some(glacier_retrieval);
    assert!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(glacier),
        )
        .is_ok()
    );

    let mut ia_with_glacier_request = valid;
    ia_with_glacier_request.transition_requests = Some(glacier_requests);
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(ia_with_glacier_request)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let mut ia_with_glacier_retrieval = valid;
    ia_with_glacier_retrieval.retrieval = Some(glacier_retrieval);
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(ia_with_glacier_retrieval)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let mut glacier_with_ia_request = glacier;
    glacier_with_ia_request.transition_requests = valid.transition_requests;
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(glacier_with_ia_request)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let mut glacier_with_ia_retrieval = glacier;
    glacier_with_ia_retrieval.retrieval = valid.retrieval;
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(glacier_with_ia_retrieval)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));

    let gir_requests = query(
        &region,
        GIR_REQUEST_DIMENSIONS,
        "S3-GIR-REQUEST",
        "S3-GIR-REQUEST.T1.Requests",
        at,
    );
    let mut wrong_request_operation = valid;
    wrong_request_operation.transition_requests = Some(gir_requests);
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(wrong_request_operation)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let wrong_request_usage_dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("operation", "S3-SIATransition"),
        ("usagetype", "Requests-Tier3"),
    ];
    let mut wrong_request_usage = valid;
    wrong_request_usage.transition_requests = Some(query(
        &region,
        &wrong_request_usage_dimensions,
        "S3-REQUEST",
        "S3-REQUEST.T1.Requests",
        at,
    ));
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(wrong_request_usage)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let wrong_retrieval_operation_dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("operation", "RestoreObject"),
        ("usagetype", "Retrieval-SIA"),
    ];
    let mut wrong_retrieval_operation = valid;
    wrong_retrieval_operation.retrieval = Some(query(
        &region,
        &wrong_retrieval_operation_dimensions,
        "S3-RETRIEVAL",
        "S3-RETRIEVAL.T1.GB",
        at,
    ));
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(wrong_retrieval_operation)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    let wrong_retrieval_usage_dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("operation", ""),
        ("usagetype", "Standard-Retrieval-Bytes"),
    ];
    let mut wrong_retrieval_usage = valid;
    wrong_retrieval_usage.retrieval = Some(query(
        &region,
        &wrong_retrieval_usage_dimensions,
        "S3-RETRIEVAL",
        "S3-RETRIEVAL.T1.GB",
        at,
    ));
    assert!(matches!(
        RateProvenance::resolve(
            &index,
            check,
            &record,
            BucketPriceQuote::Transition(wrong_retrieval_usage)
        ),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    Ok(())
}

#[test]
fn normalized_offline_request_rate_prices_one_and_one_thousand_requests()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "request-scale",
    )?;
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let resolve_count = |request_count| -> Result<i128, Box<dyn Error>> {
        let record = BucketEvidenceRecord::new(
            BucketEvidenceSource::LifecycleAndInventory,
            &resource,
            1,
            observed_at_ms,
            transition(Some(0), Some(45)),
            measured_transition(30, request_count, 0),
            1,
            1,
            b"offline-request-scale",
        )?;
        Ok(resolve_fixture_quote(&price_index()?, check, &record)?.monthly_cents())
    };

    // Thirty-day observation: monthly normalization preserves the measured total.
    assert_eq!(resolve_count(1)?, 0);
    assert_eq!(resolve_count(1_000)?, 1);
    Ok(())
}

#[test]
fn conflicting_structured_request_unit_is_rejected() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "request-unit",
    )?;
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let record = fixture_record(check, evidence, &resource, 1, observed_at_ms)?;
    let wrong_unit_source = String::from_utf8(PRICE_SOURCE.to_vec())?
        .replace("\"unit\":\"Requests\"", "\"unit\":\"KRequests\"");
    assert_ne!(wrong_unit_source.as_bytes(), PRICE_SOURCE);
    let wrong_unit_index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        wrong_unit_source.as_bytes(),
    )?;
    assert!(matches!(
        resolve_fixture_quote(&wrong_unit_index, check, &record),
        Err(BucketIntakeError::InvalidPriceQuote)
    ));
    Ok(())
}

#[test]
fn transition_rejects_a_colder_destination_with_a_higher_rate() -> Result<(), Box<dyn Error>> {
    let expensive_source = String::from_utf8(PRICE_SOURCE.to_vec())?
        .replace("\"USD\":\"0.0125000000\"", "\"USD\":\"0.0300000000\"");
    assert_ne!(expensive_source.as_bytes(), PRICE_SOURCE);
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        expensive_source.as_bytes(),
    )?;
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "expensive-destination",
    )?;
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let record = fixture_record(check, evidence, &resource, 1, observed_at_ms)?;
    assert!(matches!(
        resolve_fixture_quote(&index, check, &record),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    Ok(())
}

#[test]
fn captured_record_rejects_partial_scope_and_invalid_observation_window()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "source-record",
    )?;
    let evidence = transition(Some(100), Some(45));
    let partial_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        1,
        1_772_323_200_000,
        evidence,
        measurement_for(CheckId::SmallObjectTransitionOverhead),
        2,
        1,
        b"partial-source-record",
    )?;
    let quote = resolve_fixture_quote(
        &price_index()?,
        CheckId::SmallObjectTransitionOverhead,
        &partial_record,
    )?;
    let evidence_receipt = partial_record.provenance(&quote)?;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    let partial = classify_and_record_bucket(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        Some(evidence_receipt),
        Some(quote),
        &resource,
        1,
        1_772_323_200_000,
        "ws305.partial",
    );
    assert!(partial.is_err());
    assert!(log.entries().is_empty());
    let partial_view = builder.view(&log)?;
    assert_eq!(
        partial_view
            .section("ws305.partial")
            .ok_or("partial tombstone missing")?
            .status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(
        BucketEvidenceRecord::new(
            BucketEvidenceSource::LifecycleAndInventory,
            &resource,
            1,
            1_772_323_200_000,
            evidence,
            measurement_for(CheckId::SmallObjectTransitionOverhead),
            0,
            0,
            b"empty-scope-source-record",
        )
        .is_err()
    );
    assert!(
        BucketEvidenceRecord::new(
            BucketEvidenceSource::LifecycleAndInventory,
            &resource,
            1,
            0,
            evidence,
            measurement_for(CheckId::SmallObjectTransitionOverhead),
            1,
            1,
            b"invalid-time-source-record",
        )
        .is_err()
    );
    BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        1,
        1_772_323_200_000,
        evidence,
        measurement_for(CheckId::SmallObjectTransitionOverhead),
        1,
        1,
        b"captured-source-record",
    )?;
    Ok(())
}

#[test]
fn missing_fields_and_dependency_scope_are_unknown_without_guidance() {
    let transition_unknown = classify(
        CheckId::SmallObjectTransitionOverhead,
        transition(None, Some(45)),
        rates(),
    );
    assert_eq!(
        transition_unknown,
        Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib)
    );
    assert_eq!(
        cleanup_guidance(transition_unknown, CheckId::SmallObjectTransitionOverhead),
        None
    );

    let missing_days = classify(
        CheckId::UnusedReplicationDestination,
        replication(Some(50), None),
        rates(),
    );
    assert_eq!(
        missing_days,
        Classification::NotAssessed(NotAssessedReason::MissingUnusedDays)
    );
    let mut missing_scope = replication(Some(50), Some(120));
    missing_scope.replication_scope = None;
    let scope_unknown = classify(
        CheckId::UnusedReplicationDestination,
        missing_scope,
        rates(),
    );
    assert_eq!(
        scope_unknown,
        Classification::NotAssessed(NotAssessedReason::MissingReplicationScope)
    );
    assert_eq!(
        cleanup_guidance(scope_unknown, CheckId::UnusedReplicationDestination),
        None
    );
}

#[test]
fn unknown_bucket_observations_never_publish_priced_findings() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "unknown-consumer",
    )?;
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(None, Some(45)),
            NotAssessedReason::MissingSmallObjectGib,
            "ws305.unknown.transition",
        ),
        (
            CheckId::UnusedReplicationDestination,
            {
                let mut evidence = replication(Some(50), Some(120));
                evidence.replication_scope = None;
                evidence
            },
            NotAssessedReason::MissingReplicationScope,
            "ws305.unknown.replication",
        ),
    ];
    let log = FindingLog::new();
    let builder = BucketSections::new();
    for (check, evidence, reason, section_id) in cases {
        let classified = classify(check, evidence, rates());
        assert_eq!(classified, Classification::NotAssessed(reason));
        assert_eq!(cleanup_guidance(classified, check), None);
        assert!(matches!(
            try_fixture_provenance(check, evidence, &resource, 1, 1_772_323_200_000),
            Err(BucketIntakeError::IncompleteEvidenceScope)
        ));
        assert!(log.entries().is_empty());
        let view_builder = builder.view(&log)?;
        assert!(view_builder.section(section_id).is_none());
        let view = view_builder.finish();
        let accounts: [inventory_core::inventory::AccountId; 0] = [];
        let resources: [inventory_core::inventory::ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = inventory_assessment::report::redaction::RedactionPolicy::new(
            &accounts, &resources, &contacts,
        )
        .with_cost_consent();
        let safe = inventory_assessment::report::redaction::share_view(&view, &policy)?;
        assert_eq!(
            inventory_assessment::report::csv::savings::encode_savings_csv(&view, &safe, &[],)?,
            inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER
        );
    }
    Ok(())
}

#[test]
fn transition_totals_are_normalized_to_monthly_rate_before_thresholding()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "interval-normalization",
    )?;
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let resolve_for_days = |days, requests, retrieval| -> Result<i128, Box<dyn Error>> {
        let record = BucketEvidenceRecord::new(
            BucketEvidenceSource::LifecycleAndInventory,
            &resource,
            1,
            observed_at_ms,
            evidence,
            measured_transition(days, requests, retrieval),
            1,
            1,
            format!("interval-fixture-{days}").as_bytes(),
        )?;
        Ok(resolve_fixture_quote(
            &price_index()?,
            CheckId::SmallObjectTransitionOverhead,
            &record,
        )?
        .monthly_cents())
    };
    assert_eq!(resolve_for_days(30, 1_000_000, 100)?, 995);
    assert_eq!(resolve_for_days(365, 12_166_667, 1_217)?, 995);
    assert_eq!(resolve_for_days(365, 1_000_000, 100)?, -22);
    assert_eq!(resolve_for_days(15, 1_000_000, 100)?, 2_102);
    let annual_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        2,
        observed_at_ms,
        evidence,
        measured_transition(365, 12_166_667, 1_217),
        1,
        1,
        b"annual-transition-evidence",
    )?;
    let annual_quote = resolve_fixture_quote(
        &price_index()?,
        CheckId::SmallObjectTransitionOverhead,
        &annual_record,
    )?;
    let annual_evidence = annual_record.provenance(&annual_quote)?;
    let mut annual_log = FindingLog::new();
    let mut annual_builder = BucketSections::new();
    let annual_outcome = classify_and_record_bucket(
        &mut annual_log,
        &mut annual_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        Some(annual_evidence),
        Some(annual_quote),
        &resource,
        2,
        observed_at_ms,
        "ws305.interval-normalization",
    )?;
    assert_eq!(
        annual_outcome.classification,
        Classification::Priced { monthly_cents: 995 }
    );
    let mut published_amount = String::new();
    current_savings_recommendation(
        &annual_builder.view(&annual_log)?,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 2,
        },
        "ws305.interval-normalization",
        &mut published_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(published_amount, "9.95");

    let missing_interval = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        2,
        observed_at_ms,
        evidence,
        TransitionMeasurement {
            observation_days: None,
            request_count: Some(12_166_667),
            retrieval_gib: Some(1_217),
        },
        1,
        1,
        b"annual-missing-interval",
    );
    assert!(missing_interval.is_err());
    assert!(matches!(
        classify_and_record_bucket(
            &mut annual_log,
            &mut annual_builder,
            CheckId::SmallObjectTransitionOverhead,
            evidence,
            None,
            None,
            &resource,
            2,
            observed_at_ms,
            "ws305.interval-normalization",
        ),
        Err(BucketIntakeError::InvalidProvenance)
    ));
    let annual_view = annual_builder.view(&annual_log)?;
    let unavailable = annual_view
        .section("ws305.interval-normalization")
        .ok_or("missing-interval unavailable section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());
    let mut stale_amount = String::new();
    assert!(
        current_savings_recommendation(
            &annual_builder.view(&annual_log)?,
            &BucketFindingIdentity {
                rule_id: TRANSITION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 2,
            },
            "ws305.interval-normalization",
            &mut stale_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_amount.is_empty());

    let recovered_quote = resolve_fixture_quote(
        &price_index()?,
        CheckId::SmallObjectTransitionOverhead,
        &annual_record,
    )?;
    let recovered = classify_and_record_bucket(
        &mut annual_log,
        &mut annual_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        Some(annual_evidence),
        Some(recovered_quote),
        &resource,
        2,
        observed_at_ms,
        "ws305.interval-normalization",
    )?;
    assert_eq!(
        recovered.classification,
        Classification::Priced { monthly_cents: 995 }
    );
    let mut recovered_amount = String::new();
    current_savings_recommendation(
        &annual_builder.view(&annual_log)?,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 2,
        },
        "ws305.interval-normalization",
        &mut recovered_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recovered_amount, "9.95");

    let annual_unfavorable_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        3,
        observed_at_ms,
        evidence,
        measured_transition(365, 1_000_000, 100),
        1,
        1,
        b"annual-unfavorable-transition-evidence",
    )?;
    let annual_unfavorable_quote = resolve_fixture_quote(
        &price_index()?,
        CheckId::SmallObjectTransitionOverhead,
        &annual_unfavorable_record,
    )?;
    assert_eq!(annual_unfavorable_quote.monthly_cents(), -22);
    let annual_unfavorable_evidence =
        annual_unfavorable_record.provenance(&annual_unfavorable_quote)?;
    let mut unfavorable_log = FindingLog::new();
    let mut unfavorable_builder = BucketSections::new();
    assert!(matches!(
        classify_and_record_bucket(
            &mut unfavorable_log,
            &mut unfavorable_builder,
            CheckId::SmallObjectTransitionOverhead,
            evidence,
            Some(annual_unfavorable_evidence),
            Some(annual_unfavorable_quote),
            &resource,
            3,
            observed_at_ms,
            "ws305.annual-unfavorable",
        ),
        Err(BucketIntakeError::UnpricedObservation)
    ));
    let unfavorable_view = unfavorable_builder.view(&unfavorable_log)?;
    let unavailable = unfavorable_view
        .section("ws305.annual-unfavorable")
        .ok_or("unfavorable annual result section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());
    assert!(unfavorable_log.entries().is_empty());

    assert!(
        BucketEvidenceRecord::new(
            BucketEvidenceSource::LifecycleAndInventory,
            &resource,
            1,
            observed_at_ms,
            evidence,
            TransitionMeasurement {
                observation_days: None,
                request_count: Some(1_000_000),
                retrieval_gib: Some(100),
            },
            1,
            1,
            b"missing-observation-interval",
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn missing_replication_scope_is_unknown_before_valid_result() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "missing-scope-first",
    )?;
    let mut missing_scope = replication(Some(50), Some(120));
    missing_scope.replication_scope = None;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    assert!(matches!(
        publish_and_project(
            &mut log,
            &mut builder,
            CheckId::UnusedReplicationDestination,
            missing_scope,
            &resource,
            "ws305.missing-scope-first",
            1,
        ),
        Err(error) if matches!(
            error.downcast_ref::<BucketIntakeError>(),
            Some(BucketIntakeError::InvalidProvenance)
        )
    ));
    let view_builder = builder.view(&log)?;
    let unavailable = view_builder
        .section("ws305.missing-scope-first")
        .ok_or("unknown result section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());
    assert!(log.entries().is_empty());
    let mut amount = String::new();
    assert!(
        current_savings_recommendation(
            &view_builder,
            &BucketFindingIdentity {
                rule_id: REPLICATION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.missing-scope-first",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(amount.is_empty());
    Ok(())
}

#[test]
fn missing_replication_scope_after_valid_result_is_rejected_by_consumer()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "missing-scope",
    )?;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    let (priced, amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
        &resource,
        "ws305.missing-scope",
        1,
    )?;
    assert_eq!(priced, Classification::Priced { monthly_cents: 123 });
    assert_eq!(amount, "1.23");

    let mut missing_scope = replication(Some(50), Some(120));
    missing_scope.replication_scope = None;
    let (valid_record, valid_quote) = try_fixture_provenance(
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
        &resource,
        2,
        1_772_323_200_000,
    )?;
    let invalidation = classify_and_record_bucket(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        missing_scope,
        Some(valid_record.provenance(&valid_quote)?),
        Some(valid_quote),
        &resource,
        2,
        1_772_323_200_000,
        "ws305.missing-scope",
    );
    assert!(matches!(
        invalidation,
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
    let view_builder = builder.view(&log)?;
    let unavailable = view_builder
        .section("ws305.missing-scope")
        .ok_or("invalidated section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());
    assert_eq!(log.entries().len(), 1);
    let mut stale_amount = String::new();
    assert!(
        current_savings_recommendation(
            &view_builder,
            &BucketFindingIdentity {
                rule_id: REPLICATION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.missing-scope",
            &mut stale_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_amount.is_empty());

    let (recovered, recovered_amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
        &resource,
        "ws305.missing-scope",
        3,
    )?;
    assert_eq!(recovered, Classification::Priced { monthly_cents: 123 });
    assert_eq!(recovered_amount, "1.23");
    let recovered_view = builder.view(&log)?;
    let recovered_section = recovered_view
        .section("ws305.missing-scope")
        .ok_or("recovered section missing")?;
    assert_eq!(
        recovered_section.status(),
        inventory_assessment::evidence::status::SectionStatus::Complete
    );
    assert_eq!(recovered_section.findings().len(), 1);
    assert_eq!(log.entries().len(), 2);
    Ok(())
}

#[test]
fn exact_threshold_and_adjacent_cases_reach_consumer() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "consumer-threshold",
    )?;
    let index = price_index()?;
    let at_ms = 1_772_323_200_000;
    let region = Region::parse("us-east-1")?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z").map_err(|_| "fixture instant invalid")?;

    // Measured 30-day request/retrieval overhead makes 893 GiB round to $1.01
    // and 894 GiB fall to $0.99.
    let transition_exact = transition(Some(893), Some(45));
    let transition_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        1,
        at_ms,
        transition_exact,
        measured_transition(30, 1_000_000, 100),
        1,
        1,
        b"threshold-transition-exact",
    )?;
    let transition_quote = RateProvenance::resolve(
        &index,
        CheckId::SmallObjectTransitionOverhead,
        &transition_record,
        BucketPriceQuote::Transition(fixture_transition_quote(&region, at)),
    )?;
    assert_eq!(transition_quote.monthly_cents(), 101);
    let transition_provenance = transition_record.provenance(&transition_quote)?;
    let mut transition_log = FindingLog::new();
    let mut transition_builder = BucketSections::new();
    for _ in 0..2 {
        let published = classify_and_record_bucket(
            &mut transition_log,
            &mut transition_builder,
            CheckId::SmallObjectTransitionOverhead,
            transition_exact,
            Some(transition_provenance),
            Some(transition_quote.clone()),
            &resource,
            1,
            at_ms,
            "ws305.threshold.transition",
        )?;
        assert_eq!(
            published.classification,
            Classification::Priced { monthly_cents: 101 }
        );
    }
    assert_eq!(transition_log.entries().len(), 1);
    let mut transition_amount = String::new();
    current_savings_recommendation(
        &transition_builder.view(&transition_log)?,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 1,
        },
        "ws305.threshold.transition",
        &mut transition_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(transition_amount, "1.01");

    let transition_below = transition(Some(894), Some(45));
    let below_transition_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::LifecycleAndInventory,
        &resource,
        2,
        at_ms,
        transition_below,
        measured_transition(30, 1_000_000, 100),
        1,
        1,
        b"threshold-transition-below",
    )?;
    let below_transition_quote = RateProvenance::resolve(
        &index,
        CheckId::SmallObjectTransitionOverhead,
        &below_transition_record,
        BucketPriceQuote::Transition(fixture_transition_quote(&region, at)),
    )?;
    assert_eq!(below_transition_quote.monthly_cents(), 99);
    assert!(matches!(
        classify_and_record_bucket(
            &mut transition_log,
            &mut transition_builder,
            CheckId::SmallObjectTransitionOverhead,
            transition_below,
            Some(below_transition_record.provenance(&below_transition_quote)?),
            Some(below_transition_quote),
            &resource,
            2,
            at_ms,
            "ws305.threshold.transition",
        ),
        Err(BucketIntakeError::UnpricedObservation)
    ));
    assert!(
        transition_builder
            .view(&transition_log)?
            .section("ws305.threshold.transition")
            .ok_or("transition section missing")?
            .findings()
            .is_empty()
    );
    let mut stale_transition_amount = String::new();
    assert!(
        current_savings_recommendation(
            &transition_builder.view(&transition_log)?,
            &BucketFindingIdentity {
                rule_id: TRANSITION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.threshold.transition",
            &mut stale_transition_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_transition_amount.is_empty());

    // The deployed storage SKU is 2.46 cents/GiB: 41 GiB is $1.01 and
    // 40 GiB is $0.98, bracketing the policy threshold at the real consumer.
    let replication_exact = replication(Some(41), Some(120));
    let replication_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::ReplicationMetricsAndDependencies,
        &resource,
        3,
        at_ms,
        replication_exact,
        TransitionMeasurement::default(),
        1,
        1,
        b"threshold-replication-above",
    )?;
    let replication_quote = RateProvenance::resolve(
        &index,
        CheckId::UnusedReplicationDestination,
        &replication_record,
        query(
            &region,
            STANDARD_DIMENSIONS,
            "S3-STANDARD",
            "S3-STANDARD.T1.GBMonth",
            at,
        ),
    )?;
    assert_eq!(replication_quote.monthly_cents(), 101);
    let replication_provenance = replication_record.provenance(&replication_quote)?;
    let mut replication_log = FindingLog::new();
    let mut replication_builder = BucketSections::new();
    for _ in 0..2 {
        let published = classify_and_record_bucket(
            &mut replication_log,
            &mut replication_builder,
            CheckId::UnusedReplicationDestination,
            replication_exact,
            Some(replication_provenance),
            Some(replication_quote.clone()),
            &resource,
            3,
            at_ms,
            "ws305.threshold.replication",
        )?;
        assert_eq!(
            published.classification,
            Classification::Priced { monthly_cents: 101 }
        );
    }
    assert_eq!(replication_log.entries().len(), 1);
    let mut replication_amount = String::new();
    current_savings_recommendation(
        &replication_builder.view(&replication_log)?,
        &BucketFindingIdentity {
            rule_id: REPLICATION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 3,
        },
        "ws305.threshold.replication",
        &mut replication_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(replication_amount, "1.01");

    let replication_below = replication(Some(40), Some(120));
    let below_replication_record = BucketEvidenceRecord::new(
        BucketEvidenceSource::ReplicationMetricsAndDependencies,
        &resource,
        4,
        at_ms,
        replication_below,
        TransitionMeasurement::default(),
        1,
        1,
        b"threshold-replication-below",
    )?;
    let below_replication_quote = RateProvenance::resolve(
        &index,
        CheckId::UnusedReplicationDestination,
        &below_replication_record,
        query(
            &region,
            STANDARD_DIMENSIONS,
            "S3-STANDARD",
            "S3-STANDARD.T1.GBMonth",
            at,
        ),
    )?;
    assert_eq!(below_replication_quote.monthly_cents(), 99);
    assert!(matches!(
        classify_and_record_bucket(
            &mut replication_log,
            &mut replication_builder,
            CheckId::UnusedReplicationDestination,
            replication_below,
            Some(below_replication_record.provenance(&below_replication_quote)?),
            Some(below_replication_quote),
            &resource,
            4,
            at_ms,
            "ws305.threshold.replication",
        ),
        Err(BucketIntakeError::UnpricedObservation)
    ));
    assert!(
        replication_builder
            .view(&replication_log)?
            .section("ws305.threshold.replication")
            .ok_or("replication section missing")?
            .findings()
            .is_empty()
    );
    let mut stale_replication_amount = String::new();
    assert!(
        current_savings_recommendation(
            &replication_builder.view(&replication_log)?,
            &BucketFindingIdentity {
                rule_id: REPLICATION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 3,
            },
            "ws305.threshold.replication",
            &mut stale_replication_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_replication_amount.is_empty());
    Ok(())
}

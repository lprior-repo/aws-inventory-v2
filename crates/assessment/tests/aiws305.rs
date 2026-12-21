//! End-to-end ws305 from deterministic S3 evidence through the production
//! intake adapter and current savings recommendation boundary.
mod recovery;

use std::error::Error;

use inventory_assessment::evidence::fact::FindingLog;
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::RateQuery;
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::ws305::intake::{
    BucketEvidenceRecord, BucketEvidenceSource, BucketFindingIdentity, BucketIntakeError,
    BucketPriceQuote, REPLICATION_RULE_ID, RULE_VERSION, RateProvenance, TRANSITION_RULE_ID,
    TransitionMeasurement, TransitionPriceQuote, classify_and_record_bucket,
    current_savings_recommendation, resource_key,
};
use inventory_assessment::waste::ws305::{
    BucketEvidence, CheckId, Classification, NotAssessedReason, RateTable, Remediation,
    ReplicationConfig, ReplicationScope, TransitionRule, classify, cleanup_guidance,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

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

fn price_index() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").expect("fixture region is valid"),
        PRICE_SOURCE,
    )
    .expect("fixture quote is indexed")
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
            request_count: Some(1_000_000),
            retrieval_gib: Some(100),
        },
        CheckId::UnusedReplicationDestination => TransitionMeasurement::default(),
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
    resource: &'a inventory_core::inventory::ResourceKey,
    observed_at_ms: u64,
) -> Result<RateProvenance<'a>, BucketIntakeError> {
    let region = Region::parse("us-east-1").expect("fixture region is valid");
    let at =
        PriceInstant::from_unix_millis(observed_at_ms).expect("fixture instant is representable");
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
    let rate = resolve_fixture_quote(&price_index(), check, &record, resource, observed_at_ms)?;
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
) -> RateProvenance<'a> {
    try_price_provenance(check, evidence, resource, period, observed_at_ms)
        .expect("fixture S3 components are resolved through PriceIndex")
}

fn rates() -> RateTable {
    RateTable {
        transition_overhead_per_gib_month: Some(1),
        destination_per_gib_month: Some(1),
    }
}

#[test]
fn transition_rejects_storage_only_and_incomplete_component_quotes() {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "component-quote",
    )
    .expect("valid bucket key");
    let evidence = transition(Some(100), Some(45));
    let index = price_index();
    let region = Region::parse("us-east-1").expect("fixture region is valid");
    let at = PriceInstant::from_unix_millis(1_772_323_200_000)
        .expect("fixture instant is representable");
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
    )
    .expect("valid captured transition record");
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
}

fn transition(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: gib,
        oldest_small_object_age_days: age,
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    }
}

fn replication(gib: Option<i128>, days: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: None,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: gib,
        days_unused: days,
    }
}

fn rule_for(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::SmallObjectTransitionOverhead => TRANSITION_RULE_ID,
        CheckId::UnusedReplicationDestination => REPLICATION_RULE_ID,
    }
}

fn publish_and_project<'a>(
    log: &'a mut FindingLog,
    builder: &mut ViewBuilder<'a>,
    check: CheckId,
    evidence: BucketEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    section_id: &'a str,
    period: u64,
) -> Result<(Classification, String), Box<dyn Error>> {
    let rule_id = rule_for(check);
    let observed_at_ms = 1_772_323_200_000;
    let (record, rate_provenance) =
        match try_fixture_provenance(check, evidence, resource, period, observed_at_ms) {
            Ok(pair) => pair,
            Err(error) => {
                let _ = classify_and_record_bucket(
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
                return Err(error.into());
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
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        builder,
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
    let mut transition_log = FindingLog::new();
    let mut replication_log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let (transition_class, transition_amount) = publish_and_project(
        &mut transition_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        &resource,
        "ws305.transition",
        1,
    )?;
    let (replication_class, replication_amount) = publish_and_project(
        &mut replication_log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(60)),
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
    assert_eq!(transition_amount, "9950000");
    assert_eq!(replication_amount, "1230000");
    assert_eq!(
        cleanup_guidance(transition_class, CheckId::SmallObjectTransitionOverhead),
        Some(Remediation::RemoveSmallObjectTransitionRule)
    );
    assert_eq!(
        cleanup_guidance(replication_class, CheckId::UnusedReplicationDestination),
        Some(Remediation::RemoveUnusedReplicationDestination)
    );
    let transition_section = builder
        .section("ws305.transition")
        .ok_or("transition section missing")?;
    let replication_section = builder
        .section("ws305.replication")
        .ok_or("replication section missing")?;
    assert_eq!(transition_section.findings().len(), 1);
    assert_eq!(replication_section.findings().len(), 1);
    assert_eq!(
        transition_section.findings()[0].finding().rule_id(),
        TRANSITION_RULE_ID
    );
    assert_eq!(
        replication_section.findings()[0].finding().rule_id(),
        REPLICATION_RULE_ID
    );
    let missing_record = classify_and_record_bucket(
        &mut transition_log,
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
    assert!(builder.section("ws305.transition").is_some());
    let mut stale_amount = String::new();
    assert!(
        current_savings_recommendation(
            &builder,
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
    assert_eq!(transition_log.entries().len(), 1);
    Ok(())
}

#[test]
fn source_and_price_receipts_must_bind_to_same_bucket_period_and_timestamp() {
    let first = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "bucket-one")
        .expect("valid resource");
    let other = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "bucket-two")
        .expect("valid resource");
    let evidence = transition(Some(100), Some(45));
    let quote = price_provenance(
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first,
        1,
        1_772_323_200_000,
    );
    assert!(
        fixture_record(
            CheckId::SmallObjectTransitionOverhead,
            evidence,
            &other,
            1,
            1_772_323_200_000,
        )
        .expect("valid source record")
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
        )
        .expect("valid source record")
        .provenance(&quote)
        .is_err()
    );
}

#[test]
fn price_provenance_rejects_a_different_captured_record_or_measurement() {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "measurement-binding",
    )
    .expect("valid resource");
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let original = fixture_record(check, evidence, &resource, 1, observed_at_ms)
        .expect("valid original record");
    let quote = resolve_fixture_quote(&price_index(), check, &original, &resource, observed_at_ms)
        .expect("original record resolves");
    let source_id = format!("fixture-source-record-{check:?}-1");
    let changed_measurement = BucketEvidenceRecord::new(
        source_for(check),
        &resource,
        1,
        observed_at_ms,
        evidence,
        TransitionMeasurement {
            request_count: Some(2_000_000),
            retrieval_gib: Some(100),
        },
        1,
        1,
        source_id.as_bytes(),
    )
    .expect("changed measurement is a valid captured record");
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
    )
    .expect("changed source ID is a valid captured record");
    assert!(matches!(
        changed_source.provenance(&quote),
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
}

#[test]
fn transition_rejects_non_colder_unknown_storage_and_mismatched_class_components() {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "component-roles",
    )
    .expect("valid resource");
    let evidence = transition(Some(100), Some(45));
    let observed_at_ms = 1_772_323_200_000;
    let check = CheckId::SmallObjectTransitionOverhead;
    let record = fixture_record(check, evidence, &resource, 1, observed_at_ms)
        .expect("valid captured record");
    let index = price_index();
    let region = Region::parse("us-east-1").expect("fixture region is valid");
    let at =
        PriceInstant::from_unix_millis(observed_at_ms).expect("fixture instant is representable");
    let unknown_dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonS3"),
        ("storageClass", "Unknown"),
    ];
    let valid = fixture_transition_quote(&region, at);
    let standard = valid.source_storage.expect("fixture source storage");
    let ia = valid
        .destination_storage
        .expect("fixture destination storage");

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
            TransitionMeasurement {
                request_count: Some(request_count),
                retrieval_gib: Some(0),
            },
            1,
            1,
            b"offline-request-scale",
        )?;
        Ok(
            resolve_fixture_quote(&price_index(), check, &record, &resource, observed_at_ms)?
                .monthly_cents(),
        )
    };

    // Offline AWS Price List dimension: unit=Requests, pricePerUnit USD=0.0000100000.
    // 1 request: 1 × $0.00001 = $0.00001 = 0.001¢, rounded to 0¢.
    assert_eq!(resolve_count(1)?, 0);
    // 1,000 requests: 1,000 × $0.00001 = $0.01 = 1¢; no batch divisor.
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
        resolve_fixture_quote(&wrong_unit_index, check, &record, &resource, observed_at_ms),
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
        resolve_fixture_quote(&index, check, &record, &resource, observed_at_ms),
        Err(BucketIntakeError::PriceComponentMismatch)
    ));
    Ok(())
}

#[test]
fn captured_record_rejects_partial_scope_and_invalid_observation_window() {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "source-record",
    )
    .expect("valid bucket key");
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
    )
    .expect("partial measurement is a valid adverse record");
    let quote = resolve_fixture_quote(
        &price_index(),
        CheckId::SmallObjectTransitionOverhead,
        &partial_record,
        &resource,
        1_772_323_200_000,
    )
    .expect("partial scope still resolves against the same captured record");
    let evidence_receipt = partial_record
        .provenance(&quote)
        .expect("partial scope binds to quote");
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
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
    assert!(builder.section("ws305.partial").is_none());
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
    assert!(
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
        )
        .is_ok()
    );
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
    let mut missing_scope = replication(Some(50), Some(60));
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
fn exact_threshold_either_side_and_protection_boundaries() {
    let boundary_rates = RateTable {
        transition_overhead_per_gib_month: Some(2),
        destination_per_gib_month: Some(5),
    };
    assert_eq!(
        classify(
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(50), Some(45)),
            boundary_rates
        ),
        Classification::Priced { monthly_cents: 100 }
    );
    assert_eq!(
        classify(
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(49), Some(45)),
            boundary_rates
        ),
        Classification::BelowThreshold { delta_cents: 98 }
    );
    assert_eq!(
        classify(
            CheckId::UnusedReplicationDestination,
            replication(Some(20), Some(30)),
            boundary_rates
        ),
        Classification::Priced { monthly_cents: 100 }
    );
    assert_eq!(
        classify(
            CheckId::UnusedReplicationDestination,
            replication(Some(19), Some(30)),
            boundary_rates
        ),
        Classification::BelowThreshold { delta_cents: 95 }
    );

    let mut protected = replication(Some(50), Some(60));
    protected.cleanup_protected = true;
    assert_eq!(
        classify(CheckId::UnusedReplicationDestination, protected, rates()),
        Classification::NotEligible
    );
    let mut retained = replication(Some(50), Some(60));
    retained.retention_active = true;
    assert_eq!(
        classify(CheckId::UnusedReplicationDestination, retained, rates()),
        Classification::NotEligible
    );
}

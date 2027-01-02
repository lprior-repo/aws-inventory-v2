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

#[path = "aiws305/public_report.rs"]
mod public_report;

use std::error::Error;

use inventory_assessment::evidence::fact::{AmountBasis, FactError, FindingLog};
use inventory_assessment::evidence::status::SectionStatus;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::RateQuery;
use inventory_assessment::waste::ws305::intake::{
    BucketClassificationInput, BucketEvidenceInput, BucketEvidenceRecord, BucketEvidenceSource,
    BucketIntakeError, BucketIntakeOutcome, BucketPriceQuote, BucketSections,
    ClassifiedBucketOutcome, REPLICATION_RULE_ID, RateProvenance, TRANSITION_RULE_ID,
    TransitionMeasurement, TransitionPriceQuote, classify_and_record_bucket, resource_key,
};
use inventory_assessment::waste::ws305::{
    AccessLogCoverage, BucketEvidence, CheckId, Classification, NoFindingReason,
    ObjectBillingEvidence, Remediation, ReplicationConfig, ReplicationScope, TransitionRule,
    cleanup_guidance,
};
use inventory_core::inventory::{Region, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const SMALL_OBJECTS: CheckId = CheckId::SmallObjectTransitionOverhead;
const REPLICA: CheckId = CheckId::UnusedReplicationDestination;
const OBSERVED_AT_MS: u64 = 1_772_323_200_000;
const KIB_32: i128 = 32_768;
const KIB_128: i128 = 131_072;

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

fn price_index(rates: &[(&str, &str)]) -> Result<PriceIndex, Box<dyn Error>> {
    let mut source = String::from_utf8(PRICE_SOURCE.to_vec())?;
    for (from, to) in rates {
        let replaced = source.replace(from, to);
        assert_ne!(replaced, source, "the fixture does not contain {from}");
        source = replaced;
    }
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        source.as_bytes(),
    )?)
}

fn query_instant() -> Result<PriceInstant, Box<dyn Error>> {
    PriceInstant::parse("2026-03-01T00:00:00Z").map_err(|_| "fixture instant invalid".into())
}

fn bucket(name: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        name,
    )?)
}

fn small_objects(bytes_per_object: i128) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::Observed,
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
        object_billing: ObjectBillingEvidence {
            minimum_billable_size_bytes: Some(KIB_128),
            access_log_coverage: AccessLogCoverage::Missing,
            small_object_count: Some(1_000),
            small_object_bytes: Some(1_000 * bytes_per_object),
            consumer_count: None,
            reads_90d: None,
        },
    }
}

fn unused_replica(gib: i128) -> BucketEvidence {
    BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: Some(gib),
        days_unused: Some(90),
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

fn usage(days: u32, requests: u64, retrieved_gib: i128) -> TransitionMeasurement {
    TransitionMeasurement {
        observation_days: Some(days),
        request_count: Some(requests),
        retrieval_gib: Some(retrieved_gib),
    }
}

#[derive(Clone)]
struct Observation<'a> {
    check: CheckId,
    evidence: BucketEvidence,
    measurement: TransitionMeasurement,
    bucket: &'a ResourceKey,
    period: u64,
    observed_at_ms: u64,
    scopes: (u32, u32),
    source_record: &'a str,
    section: &'a str,
}

fn observe<'a>(
    check: CheckId,
    evidence: BucketEvidence,
    bucket: &'a ResourceKey,
    period: u64,
) -> Observation<'a> {
    Observation {
        check,
        evidence,
        measurement: match check {
            CheckId::SmallObjectTransitionOverhead => usage(30, 0, 0),
            CheckId::UnusedReplicationDestination => TransitionMeasurement::default(),
        },
        bucket,
        period,
        observed_at_ms: OBSERVED_AT_MS,
        scopes: (1, 1),
        source_record: "captured-record",
        section: match check {
            CheckId::SmallObjectTransitionOverhead => "ws305.transition",
            CheckId::UnusedReplicationDestination => "ws305.replication",
        },
    }
}

impl<'a> Observation<'a> {
    fn record(&self) -> Result<BucketEvidenceRecord<'a>, BucketIntakeError> {
        BucketEvidenceRecord::new(&BucketEvidenceInput {
            source: match self.check {
                CheckId::SmallObjectTransitionOverhead => {
                    BucketEvidenceSource::LifecycleAndInventory
                }
                CheckId::UnusedReplicationDestination => {
                    BucketEvidenceSource::ReplicationMetricsAndDependencies
                }
            },
            resource: self.bucket,
            period: self.period,
            observed_at_ms: self.observed_at_ms,
            evidence: self.evidence,
            measurement: self.measurement,
            expected_scopes: self.scopes.0,
            observed_scopes: self.scopes.1,
            source_record_id: self.source_record.as_bytes(),
        })
    }

    fn quote(&self, index: &PriceIndex) -> Result<RateProvenance<'a>, Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let at = query_instant()?;
        let quote = match self.check {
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
        Ok(RateProvenance::resolve(
            index,
            self.check,
            &self.record()?,
            quote,
        )?)
    }
}

#[derive(Default)]
struct Ledger {
    log: FindingLog,
    sections: BucketSections,
}

impl Ledger {
    fn publish(
        &mut self,
        observation: &Observation<'_>,
        index: &PriceIndex,
    ) -> Result<ClassifiedBucketOutcome, Box<dyn Error>> {
        let quote = observation.quote(index)?;
        let evidence = observation.record()?.provenance(&quote)?;
        Ok(classify_and_record_bucket(
            &mut self.log,
            &mut self.sections,
            &BucketClassificationInput {
                check: observation.check,
                evidence: observation.evidence,
                evidence_provenance: Some(evidence),
                rate_provenance: Some(quote),
                resource: observation.bucket,
                period: observation.period,
                observed_at_ms: observation.observed_at_ms,
                section_id: observation.section,
            },
        )?)
    }

    fn publish_without_receipts(
        &mut self,
        observation: &Observation<'_>,
    ) -> Result<ClassifiedBucketOutcome, BucketIntakeError> {
        classify_and_record_bucket(
            &mut self.log,
            &mut self.sections,
            &BucketClassificationInput {
                check: observation.check,
                evidence: observation.evidence,
                evidence_provenance: None,
                rate_provenance: None,
                resource: observation.bucket,
                period: observation.period,
                observed_at_ms: observation.observed_at_ms,
                section_id: observation.section,
            },
        )
    }

    fn section(&self, id: &str) -> Result<(SectionStatus, Vec<AmountBasis>), Box<dyn Error>> {
        let view = self.sections.view(&self.log)?;
        let section = view.section(id).ok_or("section missing")?;
        Ok((
            section.status(),
            section
                .findings()
                .iter()
                .map(|finding| finding.finding().envelope().amount_basis())
                .collect(),
        ))
    }
}

fn classified(
    observation: &Observation<'_>,
    index: &PriceIndex,
) -> Result<Classification, Box<dyn Error>> {
    Ok(Ledger::default()
        .publish(observation, index)?
        .classification)
}

fn no_savings() -> (SectionStatus, Vec<AmountBasis>) {
    (
        SectionStatus::Partial,
        vec![AmountBasis::Uncertain { usd_micros: 0 }],
    )
}

fn savings(usd_micros: u64) -> (SectionStatus, Vec<AmountBasis>) {
    (
        SectionStatus::Complete,
        vec![AmountBasis::Gross { usd_micros }],
    )
}

fn no_finding() -> (SectionStatus, Vec<AmountBasis>) {
    (SectionStatus::Complete, Vec::new())
}

fn unavailable() -> (SectionStatus, Vec<AmountBasis>) {
    (SectionStatus::Unavailable, Vec::new())
}

const CONTRACT_QUOTE: &[(&str, &str)] = &[
    ("0.0230000000", "0.6553600000"),
    ("0.0125000000", "0.2457600000"),
];

#[test]
fn small_objects_that_cost_more_are_waste_without_savings() -> Result<(), Box<dyn Error>> {
    let index = price_index(CONTRACT_QUOTE)?;
    let bucket = bucket("small-objects")?;
    let mut ledger = Ledger::default();
    let outcome = ledger.publish(
        &observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1),
        &index,
    )?;
    assert_eq!(
        outcome.classification,
        Classification::WasteWithoutSavings { delta_cents: 1 }
    );
    assert_eq!(
        cleanup_guidance(outcome.classification, SMALL_OBJECTS),
        Some(Remediation::RemoveSmallObjectTransitionRule)
    );
    assert_eq!(ledger.section("ws305.transition")?, no_savings());
    Ok(())
}

#[test]
fn objects_at_the_minimum_billable_size_have_no_finding() -> Result<(), Box<dyn Error>> {
    let index = price_index(CONTRACT_QUOTE)?;
    let bucket = bucket("full-size-objects")?;
    let mut ledger = Ledger::default();
    let outcome = ledger.publish(
        &observe(SMALL_OBJECTS, small_objects(KIB_128), &bucket, 1),
        &index,
    )?;
    assert_eq!(
        outcome,
        ClassifiedBucketOutcome {
            classification: Classification::NoFinding(
                NoFindingReason::NoSmallObjectPenaltyAtThreshold
            ),
            publication: BucketIntakeOutcome::NoFinding,
        }
    );
    assert_eq!(ledger.section("ws305.transition")?, no_finding());
    assert!(ledger.log.entries().is_empty());
    Ok(())
}

#[test]
fn missing_small_object_evidence_is_unavailable() -> Result<(), Box<dyn Error>> {
    let bucket = bucket("unknown-objects")?;
    let changes: [fn(&mut BucketEvidence); 4] = [
        |evidence| evidence.object_billing.small_object_bytes = None,
        |evidence| evidence.object_billing.small_object_count = None,
        |evidence| evidence.object_billing.minimum_billable_size_bytes = None,
        |evidence| evidence.oldest_small_object_age_days = None,
    ];
    for change in changes {
        let mut observation = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
        change(&mut observation.evidence);
        assert!(matches!(
            observation.record(),
            Err(BucketIntakeError::IncompleteEvidenceScope)
        ));
        let mut ledger = Ledger::default();
        assert!(matches!(
            ledger.publish_without_receipts(&observation),
            Err(BucketIntakeError::InvalidProvenance)
        ));
        assert_eq!(ledger.section("ws305.transition")?, unavailable());
        assert!(ledger.log.entries().is_empty());
    }
    Ok(())
}

#[test]
fn an_unused_replica_saves_its_monthly_storage() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("replica")?;
    let mut ledger = Ledger::default();
    let outcome = ledger.publish(&observe(REPLICA, unused_replica(50), &bucket, 1), &index)?;
    assert_eq!(
        outcome.classification,
        Classification::Priced { monthly_cents: 115 }
    );
    assert_eq!(
        cleanup_guidance(outcome.classification, REPLICA),
        Some(Remediation::RemoveUnusedReplicationDestination)
    );
    assert_eq!(ledger.section("ws305.replication")?, savings(1_150_000));
    Ok(())
}

#[test]
fn a_replica_with_one_reference_or_one_read_has_no_finding() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("used-replica")?;
    let changes: [fn(&mut BucketEvidence); 2] = [
        |evidence| evidence.object_billing.consumer_count = Some(1),
        |evidence| evidence.object_billing.reads_90d = Some(1),
    ];
    for change in changes {
        let mut observation = observe(REPLICA, unused_replica(50), &bucket, 1);
        change(&mut observation.evidence);
        let mut ledger = Ledger::default();
        assert_eq!(
            ledger.publish(&observation, &index)?.classification,
            Classification::NoFinding(NoFindingReason::ConsumerExists)
        );
        assert_eq!(ledger.section("ws305.replication")?, no_finding());
    }
    Ok(())
}

#[test]
fn a_replica_without_complete_evidence_is_unavailable() -> Result<(), Box<dyn Error>> {
    let bucket = bucket("unknown-replica")?;
    let changes: [fn(&mut BucketEvidence); 5] = [
        |evidence| evidence.object_billing.access_log_coverage = AccessLogCoverage::Incomplete,
        |evidence| evidence.object_billing.access_log_coverage = AccessLogCoverage::Missing,
        |evidence| evidence.object_billing.reads_90d = None,
        |evidence| evidence.replication_scope = None,
        |evidence| evidence.destination_gib = None,
    ];
    for change in changes {
        let mut observation = observe(REPLICA, unused_replica(50), &bucket, 1);
        change(&mut observation.evidence);
        assert!(matches!(
            observation.record(),
            Err(BucketIntakeError::IncompleteEvidenceScope)
        ));
        let mut ledger = Ledger::default();
        assert!(ledger.publish_without_receipts(&observation).is_err());
        assert_eq!(ledger.section("ws305.replication")?, unavailable());
    }
    Ok(())
}

#[test]
fn logs_missing_one_reader_account_are_unavailable() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("cross-account-readers")?;
    let mut observation = observe(REPLICA, unused_replica(50), &bucket, 1);
    observation.scopes = (2, 1);
    let mut ledger = Ledger::default();
    let error = ledger
        .publish(&observation, &index)
        .err()
        .ok_or("partial logs were accepted")?;
    assert!(matches!(
        error.downcast_ref(),
        Some(BucketIntakeError::IncompleteEvidenceScope)
    ));
    assert_eq!(ledger.section("ws305.replication")?, unavailable());
    assert!(ledger.log.entries().is_empty());
    Ok(())
}

#[test]
fn excluded_buckets_retire_an_earlier_finding() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("excluded")?;
    let protect: fn(&mut BucketEvidence) = |evidence| evidence.cleanup_protected = true;
    let retain: fn(&mut BucketEvidence) = |evidence| evidence.retention_active = true;
    let recovery: fn(&mut BucketEvidence) =
        |evidence| evidence.replication_scope = Some(ReplicationScope::RequiredForRecovery);
    let shared: fn(&mut BucketEvidence) =
        |evidence| evidence.replication_scope = Some(ReplicationScope::OtherDependencies);
    for (check, evidence, exclude) in [
        (SMALL_OBJECTS, small_objects(KIB_32), protect),
        (SMALL_OBJECTS, small_objects(KIB_32), retain),
        (REPLICA, unused_replica(50), protect),
        (REPLICA, unused_replica(50), retain),
        (REPLICA, unused_replica(50), recovery),
        (REPLICA, unused_replica(50), shared),
    ] {
        let mut ledger = Ledger::default();
        let first = observe(check, evidence, &bucket, 1);
        ledger.publish(&first, &index)?;
        assert_eq!(ledger.section(first.section)?.1.len(), 1);

        let mut excluded = observe(check, evidence, &bucket, 2);
        exclude(&mut excluded.evidence);
        let error = ledger
            .publish(&excluded, &index)
            .err()
            .ok_or("excluded bucket was published")?;
        assert!(matches!(
            error.downcast_ref(),
            Some(BucketIntakeError::UnpricedObservation)
        ));
        assert_eq!(ledger.section(first.section)?, unavailable());
        assert_eq!(ledger.log.entries().len(), 1);
    }
    Ok(())
}

#[test]
fn a_finding_is_cleared_and_can_come_back() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("recovering")?;
    let mut young = small_objects(KIB_32);
    young.oldest_small_object_age_days = Some(29);
    let mut recent = unused_replica(50);
    recent.days_unused = Some(89);
    for (check, waste, inside_lookback) in [
        (SMALL_OBJECTS, small_objects(KIB_32), young),
        (REPLICA, unused_replica(50), recent),
    ] {
        let mut ledger = Ledger::default();
        let first = observe(check, waste, &bucket, 1);
        ledger.publish(&first, &index)?;
        let shown = ledger.section(first.section)?;
        assert_eq!(shown.1.len(), 1);

        let cleared = ledger.publish(&observe(check, inside_lookback, &bucket, 2), &index)?;
        assert_eq!(
            cleared.classification,
            Classification::NoFinding(NoFindingReason::InsideLookback)
        );
        assert_eq!(ledger.section(first.section)?, no_finding());

        assert!(ledger.publish_without_receipts(&first).is_err());
        assert_eq!(ledger.section(first.section)?, unavailable());

        ledger.publish(&observe(check, waste, &bucket, 3), &index)?;
        assert_eq!(ledger.section(first.section)?, shown);
        assert_eq!(ledger.log.entries().len(), 2);
    }
    Ok(())
}

#[test]
fn both_checks_share_a_bucket_without_mixing_findings() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("both")?;
    let mut ledger = Ledger::default();
    let small = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
    let replica = observe(REPLICA, unused_replica(50), &bucket, 1);
    for expected in [
        BucketIntakeOutcome::Published,
        BucketIntakeOutcome::Duplicate,
    ] {
        assert_eq!(ledger.publish(&small, &index)?.publication, expected);
        assert_eq!(ledger.publish(&replica, &index)?.publication, expected);
    }
    assert_eq!(ledger.section(small.section)?, no_savings());
    assert_eq!(ledger.section(replica.section)?, savings(1_150_000));
    let rules: Vec<&[u8]> = ledger
        .log
        .entries()
        .iter()
        .map(|finding| finding.rule_id())
        .collect();
    assert_eq!(rules, [TRANSITION_RULE_ID, REPLICATION_RULE_ID]);

    assert!(ledger.publish_without_receipts(&small).is_err());
    assert_eq!(ledger.section(small.section)?, unavailable());
    assert_eq!(ledger.section(replica.section)?, savings(1_150_000));
    Ok(())
}

#[test]
fn changed_evidence_for_a_published_period_conflicts() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("conflict")?;
    let mut ledger = Ledger::default();
    ledger.publish(&observe(REPLICA, unused_replica(50), &bucket, 1), &index)?;
    let error = ledger
        .publish(&observe(REPLICA, unused_replica(51), &bucket, 1), &index)
        .err()
        .ok_or("conflicting evidence was accepted")?;
    assert!(matches!(
        error.downcast_ref(),
        Some(BucketIntakeError::Fact(
            FactError::ConflictingObservation { .. }
        ))
    ));
    assert_eq!(ledger.section("ws305.replication")?, unavailable());
    Ok(())
}

#[test]
fn an_amount_beyond_usd_micros_is_rejected() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("huge")?;
    let mut ledger = Ledger::default();
    let error = ledger
        .publish(
            &observe(REPLICA, unused_replica(1_000_000_000_000_000), &bucket, 1),
            &index,
        )
        .err()
        .ok_or("unrepresentable amount was published")?;
    assert!(matches!(
        error.downcast_ref(),
        Some(BucketIntakeError::InvalidPricedAmount)
    ));
    assert_eq!(ledger.section("ws305.replication")?, unavailable());
    assert!(ledger.log.entries().is_empty());
    Ok(())
}

#[test]
fn small_object_cost_counts_storage_requests_and_retrieval() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("cost")?;
    let monthly_cents = |measurement| -> Result<i128, Box<dyn Error>> {
        let mut observation = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
        observation.measurement = measurement;
        Ok(observation.quote(&index)?.monthly_cents())
    };
    assert_eq!(monthly_cents(usage(30, 0, 0))?, 0);
    assert_eq!(monthly_cents(usage(30, 1, 0))?, 0);
    assert_eq!(monthly_cents(usage(30, 1_000, 0))?, 1);
    assert_eq!(monthly_cents(usage(30, 1_000_000, 0))?, 1_000);
    assert_eq!(monthly_cents(usage(30, 0, 100))?, 100);
    assert_eq!(monthly_cents(usage(30, 1_000_000, 100))?, 1_100);
    assert_eq!(monthly_cents(usage(15, 1_000_000, 100))?, 2_200);
    assert_eq!(monthly_cents(usage(365, 1_000_000, 100))?, 90);
    Ok(())
}

#[test]
fn a_candidate_tier_is_judged_by_its_total_cost() -> Result<(), Box<dyn Error>> {
    let bucket = bucket("rates")?;
    let observation = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
    let dearer = price_index(&[("0.0125000000", "0.6553600000")])?;
    assert_eq!(
        classified(&observation, &dearer)?,
        Classification::WasteWithoutSavings { delta_cents: 7 }
    );
    let cheaper = price_index(&[("0.0230000000", "0.6553600000")])?;
    assert_eq!(observation.quote(&cheaper)?.monthly_cents(), -2);
    assert_eq!(
        classified(&observation, &cheaper)?,
        Classification::NoFinding(NoFindingReason::TransitionLowersCost)
    );
    Ok(())
}

#[test]
fn an_unmeasured_interval_is_rejected() -> Result<(), Box<dyn Error>> {
    let bucket = bucket("interval")?;
    let mut observation = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
    for observation_days in [None, Some(0)] {
        observation.measurement = TransitionMeasurement {
            observation_days,
            ..usage(30, 1_000, 1)
        };
        assert!(matches!(
            observation.record(),
            Err(BucketIntakeError::IncompleteEvidenceScope)
        ));
    }
    Ok(())
}

#[test]
fn a_record_needs_scopes_and_an_observation_time() -> Result<(), Box<dyn Error>> {
    let bucket = bucket("record")?;
    let valid = observe(REPLICA, unused_replica(50), &bucket, 1);
    for scopes in [(0, 0), (1, 2)] {
        let mut observation = valid.clone();
        observation.scopes = scopes;
        assert!(matches!(
            observation.record(),
            Err(BucketIntakeError::IncompleteEvidenceScope)
        ));
    }
    for (period, observed_at_ms) in [(0, OBSERVED_AT_MS), (1, 0), (1, u64::MAX)] {
        let mut observation = valid.clone();
        observation.period = period;
        observation.observed_at_ms = observed_at_ms;
        assert!(matches!(
            observation.record(),
            Err(BucketIntakeError::InvalidObservationWindow)
        ));
    }
    Ok(())
}

#[test]
fn a_price_only_fits_the_record_it_was_resolved_for() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let first = bucket("bucket-one")?;
    let second = bucket("bucket-two")?;
    let original = observe(SMALL_OBJECTS, small_objects(KIB_32), &first, 1);
    let quote = original.quote(&index)?;
    assert!(original.record()?.provenance(&quote).is_ok());
    let mut others = vec![original.clone(); 5];
    others[0].bucket = &second;
    others[1].period = 2;
    others[2].measurement = usage(30, 1, 0);
    others[3].source_record = "another-captured-record";
    others[4].observed_at_ms += 1;
    for other in others {
        assert!(matches!(
            other.record()?.provenance(&quote),
            Err(BucketIntakeError::ProvenanceBindingMismatch)
        ));
    }
    Ok(())
}

#[test]
fn receipts_for_other_evidence_retire_the_section() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("swapped-evidence")?;
    let observation = observe(REPLICA, unused_replica(50), &bucket, 1);
    let mut ledger = Ledger::default();
    ledger.publish(&observation, &index)?;
    let quote = observation.quote(&index)?;
    let result = classify_and_record_bucket(
        &mut ledger.log,
        &mut ledger.sections,
        &BucketClassificationInput {
            check: REPLICA,
            evidence: unused_replica(5_000),
            evidence_provenance: Some(observation.record()?.provenance(&quote)?),
            rate_provenance: Some(quote),
            resource: &bucket,
            period: 1,
            observed_at_ms: OBSERVED_AT_MS,
            section_id: observation.section,
        },
    );
    assert!(matches!(
        result,
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
    assert_eq!(ledger.section(observation.section)?, unavailable());
    Ok(())
}

#[test]
fn an_invalid_time_retires_the_section() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("invalid-time")?;
    let mut observation = observe(REPLICA, unused_replica(50), &bucket, 1);
    let mut ledger = Ledger::default();
    ledger.publish(&observation, &index)?;
    observation.period = 0;
    assert!(matches!(
        ledger.publish_without_receipts(&observation),
        Err(BucketIntakeError::InvalidObservationWindow)
    ));
    assert_eq!(ledger.section(observation.section)?, unavailable());
    Ok(())
}

#[test]
fn a_transition_quote_needs_every_component() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("components")?;
    let record = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1).record()?;
    let region = Region::parse("us-east-1")?;
    let complete = fixture_transition_quote(&region, query_instant()?);
    let storage = complete.source_storage.ok_or("source storage missing")?;
    let quotes = [
        BucketPriceQuote::DestinationStorage(storage),
        BucketPriceQuote::Transition(TransitionPriceQuote {
            source_storage: None,
            ..complete
        }),
        BucketPriceQuote::Transition(TransitionPriceQuote {
            destination_storage: None,
            ..complete
        }),
        BucketPriceQuote::Transition(TransitionPriceQuote {
            transition_requests: None,
            ..complete
        }),
        BucketPriceQuote::Transition(TransitionPriceQuote {
            retrieval: None,
            ..complete
        }),
    ];
    for quote in quotes {
        assert!(matches!(
            RateProvenance::resolve(&index, SMALL_OBJECTS, &record, quote),
            Err(BucketIntakeError::IncompletePriceComponents)
        ));
    }
    Ok(())
}

#[test]
fn transition_components_must_belong_to_one_colder_tier() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("component-roles")?;
    let record = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1).record()?;
    let region = Region::parse("us-east-1")?;
    let at = query_instant()?;
    let ia = fixture_transition_quote(&region, at);
    let resolve = |quote| {
        RateProvenance::resolve(
            &index,
            SMALL_OBJECTS,
            &record,
            BucketPriceQuote::Transition(quote),
        )
        .map(|quote| quote.monthly_cents())
    };
    let glacier = TransitionPriceQuote {
        source_storage: ia.source_storage,
        destination_storage: Some(query(
            &region,
            GLACIER_DIMENSIONS,
            "S3-GLACIER",
            "S3-GLACIER.T1.GBMonth",
            at,
        )),
        transition_requests: Some(query(
            &region,
            GLACIER_REQUEST_DIMENSIONS,
            "S3-GLACIER-REQUEST",
            "S3-GLACIER-REQUEST.T1.Requests",
            at,
        )),
        retrieval: Some(query(
            &region,
            GLACIER_RETRIEVAL_DIMENSIONS,
            "S3-GLACIER-RETRIEVAL",
            "S3-GLACIER-RETRIEVAL.T1.GB",
            at,
        )),
    };
    assert!(resolve(ia).is_ok());
    assert!(resolve(glacier).is_ok());

    let unknown_class = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonS3"),
        ("storageClass", "Unknown"),
    ];
    let ia_requests = |dimensions| {
        Some(query(
            &region,
            dimensions,
            "S3-REQUEST",
            "S3-REQUEST.T1.Requests",
            at,
        ))
    };
    let ia_retrieval = |dimensions| {
        Some(query(
            &region,
            dimensions,
            "S3-RETRIEVAL",
            "S3-RETRIEVAL.T1.GB",
            at,
        ))
    };
    let wrong_request_usage = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonS3"),
        ("operation", "S3-SIATransition"),
        ("usagetype", "Requests-Tier3"),
    ];
    let wrong_retrieval_operation = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonS3"),
        ("operation", "RestoreObject"),
        ("usagetype", "Retrieval-SIA"),
    ];
    let mismatched = [
        TransitionPriceQuote {
            source_storage: ia.destination_storage,
            destination_storage: ia.source_storage,
            ..ia
        },
        TransitionPriceQuote {
            destination_storage: ia.source_storage,
            ..ia
        },
        TransitionPriceQuote {
            destination_storage: Some(query(
                &region,
                &unknown_class,
                "S3-IA",
                "S3-IA.T1.GBMonth",
                at,
            )),
            ..ia
        },
        TransitionPriceQuote {
            transition_requests: glacier.transition_requests,
            ..ia
        },
        TransitionPriceQuote {
            retrieval: glacier.retrieval,
            ..ia
        },
        TransitionPriceQuote {
            transition_requests: ia.transition_requests,
            ..glacier
        },
        TransitionPriceQuote {
            retrieval: ia.retrieval,
            ..glacier
        },
        TransitionPriceQuote {
            transition_requests: Some(query(
                &region,
                GIR_REQUEST_DIMENSIONS,
                "S3-GIR-REQUEST",
                "S3-GIR-REQUEST.T1.Requests",
                at,
            )),
            ..ia
        },
        TransitionPriceQuote {
            transition_requests: ia_requests(&wrong_request_usage),
            ..ia
        },
        TransitionPriceQuote {
            retrieval: ia_retrieval(&wrong_retrieval_operation),
            ..ia
        },
    ];
    for (case, quote) in mismatched.into_iter().enumerate() {
        assert!(
            matches!(
                resolve(quote),
                Err(BucketIntakeError::PriceComponentMismatch)
            ),
            "case {case}"
        );
    }
    Ok(())
}

#[test]
fn a_request_price_in_another_unit_is_rejected() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[("\"unit\":\"Requests\"", "\"unit\":\"KRequests\"")])?;
    let bucket = bucket("request-unit")?;
    let error = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1)
        .quote(&index)
        .err()
        .ok_or("another unit was accepted")?;
    assert!(matches!(
        error.downcast_ref(),
        Some(BucketIntakeError::InvalidPriceQuote)
    ));
    Ok(())
}

fn monthly_cents_over(months: u32) -> Result<i128, Box<dyn Error>> {
    let bucket = bucket("scaled-window")?;
    let mut observation = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
    observation.measurement = usage(
        30 * months,
        1_000_000 * u64::from(months),
        100 * i128::from(months),
    );
    Ok(observation.quote(&price_index(&[])?)?.monthly_cents())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 12,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_05_0305),
        ..ProptestConfig::default()
    })]

    #[test]
    fn the_same_usage_rate_costs_the_same_over_any_window(months in 1_u32..=24) {
        let cents = monthly_cents_over(months)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(cents, 1_100);
    }
}

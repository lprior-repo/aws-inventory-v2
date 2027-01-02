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

use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::evidence::fact::Finding;
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::cur_line::{CurLine, RawCurLine, parse_cur_line};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::finance::gpu_sagemaker_spend::{
    ComputeProduct, ComputeService, ComputeSpendAttribution, ComputeSpendError,
    ComputeSpendObservation, aggregate_gpu_sagemaker, aggregate_reconciled_gpu_sagemaker,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::prices::p01::{Currency, PriceError};
use inventory_assessment::report::json::{
    AssessmentJsonPublication, decode as decode_assessment_json, encode as encode_assessment_json,
};
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};
use std::error::Error;

#[path = "../test_support/census.rs"]
mod census;
#[path = "aib24/consumer.rs"]
mod consumer;

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const RESOURCE_ID: &str = "i-0123456789abcdef0";
const EVIDENCE_KEYS: &[&str] = &["coverage-aib24"];
fn section_bit(kind: SectionKind) -> Result<u8, Box<dyn Error>> {
    let shift = match kind {
        SectionKind::Identity => 0,
        SectionKind::Sweep => 1,
        SectionKind::History => 2,
        SectionKind::Tags => 3,
        SectionKind::Edges => 4,
        SectionKind::Authority => 5,
        SectionKind::Records => 6,
        SectionKind::Reserved => 7,
    };
    1_u8.checked_shl(shift)
        .ok_or_else(|| format!("section kind {kind:?} exceeds the directory bitmap").into())
}

fn required_sections_bitmap() -> Result<u8, Box<dyn Error>> {
    Ok(section_bit(SectionKind::Records)? | section_bit(SectionKind::Authority)?)
}

#[derive(Debug)]
struct TestContextError<E> {
    context: &'static str,
    source: E,
}

impl<E: std::fmt::Display> std::fmt::Display for TestContextError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.context, self.source)
    }
}

impl<E: Error + 'static> Error for TestContextError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

fn contextual_error<E: Error + 'static>(context: &'static str, source: E) -> Box<dyn Error> {
    Box::new(TestContextError { context, source })
}

fn require(condition: bool, context: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(context.into())
    }
}

fn require_eq<A, B>(actual: A, expected: B, context: &'static str) -> Result<(), Box<dyn Error>>
where
    A: PartialEq<B> + std::fmt::Debug,
    B: std::fmt::Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{context}: actual {actual:?}, expected {expected:?}").into())
    }
}

fn line(
    service: &'static str,
    usage: &'static str,
    resource_id: Option<&'static str>,
    amount: &'static str,
) -> Result<CurLine<'static>, Box<dyn Error>> {
    let raw = RawCurLine {
        payer_account: "123456789012",
        usage_account: Some("123456789012"),
        region: "us-east-1",
        service,
        usage,
        period: "2026-01",
        currency: "USD",
        amount: Some(amount),
        resource_id,
    };
    Ok(parse_cur_line(&raw)?)
}

fn cur2_row<'a>(
    row_number: usize,
    usage: &'a str,
    resource_id: Option<&'a str>,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        bedrock_model: None,
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("Amazon SageMaker"),
        usage: Some(usage),
        usage_start: Some("2026-01-05T12:30:00Z"),
        usage_end: Some("2026-01-05T13:30:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
    }
}

fn ec2_cur2_row<'a>(row_number: usize, usage: &'a str, amount: &'a str) -> Cur2ExportRow<'a> {
    let mut row = cur2_row(row_number, usage, Some(RESOURCE_ID), amount);
    row.service = Some("AmazonEC2");
    row
}

fn reference_target<'a>(endpoint: Endpoint<'a>) -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(endpoint.account(), endpoint.region(), endpoint.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "billing-target",
        &[endpoint.kind()],
    )
}

fn endpoint_observation(endpoint: Endpoint<'_>) -> Result<Observation, Box<dyn Error>> {
    let record = billing_target_record()?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

fn billing_target_record() -> Result<Record, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text("billing-target"),
    )?;
    record.end()?;
    Ok(record.finish()?)
}

fn evidence_frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn native_census_file(
    entries: &[EndpointEvidence<'_>],
    authority: &AuthoritySnapshot<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = evidence_frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = evidence_frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        required_sections_bitmap()?,
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot header exceeds its reserved prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn with_complete_graph<T>(
    check: impl FnOnce(
        &RuntimeCatalog<'_>,
        &CanonicalGraph<'_>,
        &inventory_assessment::maps::graph::NeighborhoodAssessmentIndex<'_, '_, '_>,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let endpoint = Endpoint::new(ACCOUNT, REGION, KIND, RESOURCE_ID)?;
    let observation = endpoint_observation(endpoint)?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let authority = census::complete(1, 1);
    let (directory, file) = native_census_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        endpoint,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference_target(endpoint)?,
        endpoint,
        &(&census, EVIDENCE_KEYS),
    )?;
    let nodes = [endpoint.resource_key()?];
    let edges = [outcome];
    let no_findings = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &no_findings,
    })?;
    let outcomes = [ScopeOutcome::Complete];
    let edge = edges.first().ok_or("coverage graph edge is missing")?;
    let scope =
        ScopeEvidence::new(endpoint, 1, &outcomes, edge)?.with_native_authority(&native, 0)?;
    let index = graph.neighborhood_index(std::slice::from_ref(&scope))?;
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    check(&catalog, &graph, &index)
}

#[test]
fn service_totals_preserve_gpu_unclassified_and_missing_resource_charges()
-> Result<(), Box<dyn Error>> {
    let rows = [
        line(
            "Amazon SageMaker",
            "ml.p3.2xlarge",
            Some("resource-a"),
            "0.0000000010",
        )?,
        line(
            "Amazon SageMaker",
            "USE1-TrainingInstance:ml.p4d.24xlarge",
            Some("resource-b"),
            "0.0000000004",
        )?,
        line("Amazon SageMaker", "ml.g5.2xlarge", None, "0.0000000003")?,
        line(
            "Amazon SageMaker",
            "ml.p3.2xlarge",
            Some("resource-a"),
            "0.0000000015",
        )?,
        line(
            "Amazon SageMaker",
            "ml.unknown.large",
            Some("resource-c"),
            "0.0000000004",
        )?,
        line(
            "AmazonEC2",
            "BoxUsage:p6-b200.48xlarge",
            Some("i-gpu"),
            "-0.0000000002",
        )?,
        line("AmazonS3", "TimedStorage-ByteHrs", None, "8.0000000000")?,
    ];
    let report = aggregate_gpu_sagemaker(&rows)
        .map_err(|error| contextual_error("compute spend aggregates", error))?;
    require_eq(
        report.observation(),
        ComputeSpendObservation::ComputeServiceLines,
        "compute service observation",
    )?;
    require_eq(report.line_count(), 6, "compute service line count")?;
    let recognized = report
        .totals()
        .iter()
        .filter(|total| total.product() != ComputeProduct::Unclassified)
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    let sagemaker = report
        .totals()
        .iter()
        .filter(|total| {
            total.key().service() == ComputeService::SageMaker
                && total.product() != ComputeProduct::Unclassified
        })
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    let ec2 = report
        .totals()
        .iter()
        .filter(|total| {
            total.key().service() == ComputeService::Ec2
                && total.product() != ComputeProduct::Unclassified
        })
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    let unclassified = report
        .unclassified_totals()
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    require_eq(recognized, 30, "recognized compute spend")?;
    require_eq(sagemaker, 32, "SageMaker compute spend")?;
    require_eq(ec2, -2, "EC2 compute spend")?;
    require_eq(unclassified, 4, "unclassified compute spend")?;
    require_eq(
        recognized + unclassified,
        34,
        "recognized and unclassified compute spend",
    )?;
    require(
        report.totals().iter().any(|total| {
            total.key().service() == ComputeService::SageMaker
                && total.key().resource_id().is_none()
                && total.key().usage() == "ml.g5.2xlarge"
                && total.spend().scaled_units() == 3
        }),
        "missing-resource SageMaker charge must be retained",
    )?;
    require(
        report.totals().iter().any(|total| {
            total.key().service() == ComputeService::Ec2 && total.spend().scaled_units() == -2
        }),
        "negative EC2 charge must be retained",
    )?;
    let p3_total = report
        .totals()
        .iter()
        .find(|total| {
            total.key().service() == ComputeService::SageMaker
                && total.key().resource_id() == Some("resource-a")
                && total.key().usage() == "ml.p3.2xlarge"
        })
        .ok_or("expected SageMaker p3 service bucket")?;
    require_eq(
        p3_total.spend().scaled_units(),
        25,
        "SageMaker p3 service spend",
    )?;
    require_eq(p3_total.sources().len(), 2, "SageMaker p3 source count")?;
    require(
        p3_total
            .sources()
            .iter()
            .any(|source| source.input_index() == 0),
        "first SageMaker p3 source must be retained",
    )?;
    require(
        p3_total
            .sources()
            .iter()
            .any(|source| source.input_index() == 3),
        "second SageMaker p3 source must be retained",
    )?;
    require(
        report
            .totals()
            .iter()
            .all(|total| total.spend().currency() == Currency::USD),
        "all compute totals must use USD",
    )?;
    Ok(())
}

#[test]
fn ec2_documented_gpu_sizes_preserve_classified_signed_spend() -> Result<(), Box<dyn Error>> {
    let rows = [
        line(
            "AmazonEC2",
            "USE1-BoxUsage:g4dn.metal",
            None,
            "1.0000000000",
        )?,
        line(
            "AmazonEC2",
            "USE1-BoxUsage:g5g.16xlarge",
            None,
            "2.0000000000",
        )?,
        line(
            "AmazonEC2",
            "USE1-BoxUsage:g5g.metal",
            None,
            "-0.5000000000",
        )?,
        line(
            "AmazonEC2",
            "USE1-BoxUsage:g5g.metal.extra",
            None,
            "3.0000000000",
        )?,
    ];
    let report = aggregate_gpu_sagemaker(&rows)
        .map_err(|error| contextual_error("compute spend aggregates", error))?;
    require_eq(report.line_count(), 4, "all EC2 rows retained")?;
    require_eq(report.totals().len(), 4, "distinct compute buckets")?;
    let recognized = report
        .totals()
        .iter()
        .filter(|total| total.product() == ComputeProduct::Ec2Gpu)
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    let unclassified = report
        .unclassified_totals()
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    require_eq(recognized, 25_000_000_000, "signed GPU spend")?;
    require_eq(unclassified, 30_000_000_000, "unsupported near-miss spend")?;
    require_eq(
        recognized + unclassified,
        55_000_000_000,
        "grand spend conservation",
    )
}

#[test]
fn reconciled_cur2_caller_preserves_unresolved_rows_and_provisional_source_scope()
-> Result<(), Box<dyn Error>> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)
        .map_err(|error| contextual_error("parse AWS service catalog", error))?;
    let edges: [ReferenceOutcome<'_>; 0] = [];
    let findings: [Finding; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &edges,
        evidence: &findings,
    })
    .map_err(|error| contextual_error("build canonical graph", error))?;
    let index = graph
        .neighborhood_index(&[])
        .map_err(|error| contextual_error("build neighborhood index", error))?;
    let mut non_compute = cur2_row(53, "TimedStorage-ByteHrs", None, "8.0000000000");
    non_compute.service = Some("AmazonS3");
    let rows = [
        cur2_row(51, "ml.p3.2xlarge", None, "0.0000000010"),
        cur2_row(52, "ml.unknown.large", Some("endpoint-a"), "0.0000000004"),
        non_compute,
    ];
    let report = aggregate_reconciled_gpu_sagemaker("gpu-january", &rows, &catalog, &graph, &index)
        .map_err(|error| contextual_error("aggregate reconciled compute spend", error))?;
    require_eq(
        report.observation(),
        ComputeSpendObservation::ComputeServiceLines,
        "reconciled compute observation",
    )?;
    require_eq(report.line_count(), 2, "reconciled compute line count")?;
    let recognized = report
        .totals()
        .iter()
        .find(|total| total.product() == ComputeProduct::SageMakerGpu)
        .ok_or("expected recognized SageMaker GPU total")?;
    require_eq(
        recognized.spend().scaled_units(),
        10,
        "recognized reconciled spend",
    )?;
    require_eq(recognized.sources().len(), 1, "recognized source count")?;
    let source = recognized.sources().first().ok_or("expected source row")?;
    require(
        matches!(source.attribution(), ComputeSpendAttribution::Unresolved(_)),
        "recognized source must retain unresolved attribution",
    )?;
    require_eq(
        source.source_row_number(),
        Some(51),
        "recognized source row",
    )?;
    require_eq(
        source.source_file_index(),
        Some(0),
        "recognized source file",
    )?;
    require_eq(
        source.source_line_index(),
        Some(0),
        "recognized source line",
    )?;
    require(
        source.source_checksum().is_some(),
        "recognized source checksum must be present",
    )?;
    let unknown = report
        .unclassified_totals()
        .next()
        .ok_or("expected unknown SageMaker product")?;
    require_eq(unknown.spend().scaled_units(), 4, "unknown product spend")?;
    let unknown_source = unknown
        .sources()
        .first()
        .ok_or("expected unknown source row")?;
    require_eq(
        unknown_source.source_row_number(),
        Some(52),
        "unknown source row",
    )?;
    require_eq(
        unknown_source.source_file_index(),
        Some(0),
        "unknown source file",
    )?;
    require_eq(
        unknown_source.source_line_index(),
        Some(1),
        "unknown source line",
    )?;
    require(
        matches!(
            unknown_source.attribution(),
            ComputeSpendAttribution::Unresolved(_)
        ),
        "unknown source must retain unresolved attribution",
    )?;
    let coverage = report
        .attribution()
        .ok_or("expected attribution coverage")?;
    require_eq(coverage.observed_lines(), 2, "coverage observed lines")?;
    require_eq(coverage.matched_lines(), 0, "coverage matched lines")?;
    require_eq(coverage.unresolved_lines(), 2, "coverage unresolved lines")?;
    require(
        coverage.is_provisional(),
        "unresolved attribution coverage must be provisional",
    )?;

    let mut builder = ViewBuilder::new();
    builder
        .publish_compute_finance_attribution(&report)
        .map_err(|error| contextual_error("publish compute finance attribution", error))?;
    let view = builder.finish();
    let mut publication = AssessmentJsonPublication::new();
    let published = publication
        .publish_view(&view)
        .map_err(|error| contextual_error("encode compute finance attribution", error))?;
    let compute = published
        .compute_finance_attribution()
        .ok_or("compute finance attribution is present")?
        .clone();
    require(
        published.finance_attribution().is_none(),
        "compute publication must not populate generic finance attribution",
    )?;
    require_eq(
        json_str(&compute, &["state"])?,
        "partial",
        "published state",
    )?;
    require_eq(
        json_u64(&compute, &["evidence", "observed_lines"])?,
        2,
        "published observed lines",
    )?;
    require_eq(
        json_u64(&compute, &["evidence", "matched_lines"])?,
        0,
        "published matched lines",
    )?;
    require_eq(
        json_u64(&compute, &["evidence", "unresolved_lines"])?,
        2,
        "published unresolved lines",
    )?;
    require(
        !json_bool(&compute, &["complete_attribution"])?,
        "complete attribution must be false for provisional coverage",
    )?;
    let canonical = publication
        .published_json()
        .ok_or("canonical assessment JSON missing")?
        .to_owned();
    let mut reparsed = AssessmentJsonPublication::new();
    let decoded = reparsed
        .republish(&canonical)
        .map_err(|error| contextual_error("decode compute finance attribution", error))?;
    require_eq(
        decoded.compute_finance_attribution(),
        Some(&compute),
        "decoded compute publication",
    )?;
    Ok(())
}

fn assert_compute_mutation_rejected(
    canonical: &str,
    mutate: impl FnOnce(&mut serde_json::Value) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut publication: serde_json::Value = serde_json::from_str(canonical)?;
    mutate(&mut publication)?;
    if decode_assessment_json(&publication.to_string()).is_ok() {
        return Err("mutated publication must be rejected".into());
    }
    Ok(())
}

fn json_compute_product(report: &serde_json::Value) -> Result<&str, Box<dyn Error>> {
    report
        .get("keys")
        .and_then(serde_json::Value::as_array)
        .ok_or("compute keys must be an array")?
        .first()
        .ok_or("compute key is missing")?
        .get("product")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "compute product must be a string".into())
}

fn json_pointer<'a>(
    value: &'a serde_json::Value,
    path: &[&str],
) -> Result<&'a serde_json::Value, Box<dyn Error>> {
    let mut current = value;
    for key in path {
        current = current
            .get(*key)
            .ok_or_else(|| format!("missing key '{key}' in publication json"))?;
    }
    Ok(current)
}

fn json_str<'a>(value: &'a serde_json::Value, path: &[&str]) -> Result<&'a str, Box<dyn Error>> {
    json_pointer(value, path)?
        .as_str()
        .ok_or_else(|| format!("expected string at {path:?} in publication json").into())
}

fn json_u64(value: &serde_json::Value, path: &[&str]) -> Result<u64, Box<dyn Error>> {
    json_pointer(value, path)?
        .as_u64()
        .ok_or_else(|| format!("expected unsigned integer at {path:?} in publication json").into())
}

fn json_bool(value: &serde_json::Value, path: &[&str]) -> Result<bool, Box<dyn Error>> {
    json_pointer(value, path)?
        .as_bool()
        .ok_or_else(|| format!("expected boolean at {path:?} in publication json").into())
}

fn json_pointer_mut<'a>(
    value: &'a mut serde_json::Value,
    path: &[&str],
) -> Result<&'a mut serde_json::Value, Box<dyn Error>> {
    let mut current = value;
    for key in path {
        let object = current
            .as_object_mut()
            .ok_or_else(|| format!("expected object at '{key}' in publication json"))?;
        current = object
            .get_mut(*key)
            .ok_or_else(|| format!("missing key '{key}' in publication json"))?;
    }
    Ok(current)
}

fn json_key_mut<'a>(
    value: &'a mut serde_json::Value,
    path: &[&str],
    index: usize,
) -> Result<&'a mut serde_json::Value, Box<dyn Error>> {
    json_pointer_mut(value, path)?
        .as_array_mut()
        .ok_or("expected array in publication json")?
        .get_mut(index)
        .ok_or_else(|| format!("key index {index} out of bounds").into())
}

#[test]
fn recognized_partial_zero_matched_amount_mutation_is_rejected() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let mut row = ec2_cur2_row(4, "BoxUsage:p3.2xlarge", "3.0000000000");
        row.resource_id = None;
        let rows = [row];
        let spend = aggregate_reconciled_gpu_sagemaker(
            "gpu-recognized-partial",
            &rows,
            catalog,
            graph,
            index,
        )?;
        let partial_total = spend
            .totals()
            .first()
            .ok_or("recognized partial report must have one total")?;
        require_eq(
            partial_total.product(),
            ComputeProduct::Ec2Gpu,
            "recognized partial product",
        )?;
        require_eq(
            spend.attribution().map(|coverage| coverage.matched_lines()),
            Some(0),
            "recognized partial matched lines",
        )?;
        require_eq(
            spend
                .attribution()
                .map(|coverage| coverage.unresolved_lines()),
            Some(1),
            "recognized partial unresolved lines",
        )?;
        let mut builder = ViewBuilder::new();
        builder.publish_compute_finance_attribution(&spend)?;
        let published_view = builder.finish();
        let empty_view = ViewBuilder::new().finish();
        let canonical = encode_assessment_json(&published_view)?;
        assert_ne!(canonical, encode_assessment_json(&empty_view)?);
        assert_ne!(published_view, empty_view);
        let decoded = decode_assessment_json(&canonical)?;
        let report = decoded
            .compute_finance_attribution()
            .ok_or("recognized partial compute report missing")?;
        let partial_keys = json_pointer(report, &["keys"])?
            .as_array()
            .ok_or("recognized partial keys must be an array")?;
        let partial_key = partial_keys
            .first()
            .ok_or("recognized partial key missing")?;
        require_eq(
            json_str(report, &["state"])?,
            "partial",
            "recognized partial publication state",
        )?;
        require_eq(
            json_str(partial_key, &["product"])?,
            "ec2_gpu",
            "recognized partial key product",
        )?;
        require_eq(
            json_u64(partial_key, &["matched_lines"])?,
            0,
            "recognized partial key matched lines",
        )?;
        require_eq(
            json_u64(partial_key, &["unresolved_lines"])?,
            1,
            "recognized partial key unresolved lines",
        )?;
        require_eq(
            json_str(partial_key, &["matched_scaled_units"])?,
            "0",
            "recognized partial key matched units",
        )?;
        require_eq(
            json_str(partial_key, &["unresolved_scaled_units"])?,
            "30000000000",
            "recognized partial key unresolved units",
        )?;

        assert_compute_mutation_rejected(&canonical, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["matched_scaled_units"])? = serde_json::json!("1");
            *json_pointer_mut(key, &["unresolved_scaled_units"])? =
                serde_json::json!("29999999999");
            let total = json_key_mut(publication, &["compute_finance_attribution", "totals"], 0)?;
            *json_pointer_mut(total, &["matched_scaled_units"])? = serde_json::json!("1");
            *json_pointer_mut(total, &["unresolved_scaled_units"])? =
                serde_json::json!("29999999999");
            Ok(())
        })?;
        Ok(())
    })
}

#[test]
fn unrecognized_product_after_success_retains_only_unclassified_spend() -> Result<(), Box<dyn Error>>
{
    let accepted = [line(
        "Amazon SageMaker",
        "ml.p3.2xlarge",
        None,
        "1.0000000000",
    )?];
    let accepted_report = aggregate_gpu_sagemaker(&accepted)
        .map_err(|error| contextual_error("recognized compute spend aggregates", error))?;
    require_eq(
        accepted_report.totals().len(),
        1,
        "accepted report total count",
    )?;

    let unrecognized = [line(
        "Amazon SageMaker",
        "ml.unknown.large",
        None,
        "5.0000000000",
    )?];
    let next_report = aggregate_gpu_sagemaker(&unrecognized)
        .map_err(|error| contextual_error("unrecognized compute spend is retained", error))?;
    require_eq(
        next_report.observation(),
        ComputeSpendObservation::ComputeServiceLines,
        "unrecognized report observation",
    )?;
    require_eq(
        next_report.line_count(),
        1,
        "unrecognized report line count",
    )?;
    require_eq(
        next_report.totals().len(),
        1,
        "unrecognized report total count",
    )?;
    require_eq(
        next_report
            .totals()
            .iter()
            .filter(|total| total.product() != ComputeProduct::Unclassified)
            .count(),
        0,
        "unrecognized report recognized total count",
    )?;
    let unclassified = next_report
        .unclassified_totals()
        .next()
        .ok_or("expected unclassified total after recognized call")?;
    require_eq(
        unclassified.key().service(),
        ComputeService::SageMaker,
        "unclassified service",
    )?;
    require_eq(
        unclassified.spend().scaled_units(),
        50_000_000_000,
        "unclassified spend",
    )?;
    Ok(())
}

#[test]
fn input_batch_above_domain_limit_is_rejected_before_aggregation() -> Result<(), Box<dyn Error>> {
    let parsed = line("Amazon SageMaker", "ml.p3.2xlarge", None, "0.0000000010")?;
    let rows = std::iter::repeat_n(
        parsed,
        inventory_assessment::finance::cur_line::MAX_CUR_BATCH_ROWS + 1,
    )
    .collect::<Vec<_>>();
    require_eq(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::TooManyLines),
        "oversized input batch error",
    )?;
    Ok(())
}

#[test]
fn signed_money_overflow_is_a_typed_error_and_never_a_saturated_total() -> Result<(), Box<dyn Error>>
{
    let rows = [
        line(
            "AmazonEC2",
            "BoxUsage:p3.2xlarge",
            Some("i-overflow"),
            "17014118346046923173168730371.5884105727",
        )?,
        line(
            "AmazonEC2",
            "BoxUsage:p3.2xlarge",
            Some("i-overflow"),
            "0.0000000001",
        )?,
    ];
    require_eq(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::Spend {
            input_index: 1,
            source: PriceError::Overflow,
        }),
        "signed money overflow error",
    )?;
    Ok(())
}

#[test]
fn same_compute_bucket_preserves_representable_signed_final_spend() -> Result<(), Box<dyn Error>> {
    for (amounts, expected) in [
        (
            [
                "17014118346046923173168730371.5884105727",
                "0.0000000001",
                "-17014118346046923173168730371.5884105727",
            ],
            1,
        ),
        (
            [
                "-17014118346046923173168730371.5884105728",
                "-0.0000000001",
                "0.0000000001",
            ],
            i128::MIN,
        ),
    ] {
        for [a, b, c] in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let rows = [
                line(
                    "AmazonEC2",
                    "BoxUsage:p3.2xlarge",
                    Some("i-overflow"),
                    amounts[a],
                )?,
                line(
                    "AmazonEC2",
                    "BoxUsage:p3.2xlarge",
                    Some("i-overflow"),
                    amounts[b],
                )?,
                line(
                    "AmazonEC2",
                    "BoxUsage:p3.2xlarge",
                    Some("i-overflow"),
                    amounts[c],
                )?,
            ];
            let report = aggregate_gpu_sagemaker(&rows)
                .map_err(|error| contextual_error("signed final total", error))?;
            require_eq(report.line_count(), 3, "source line count")?;
            require_eq(report.totals().len(), 1, "single compute bucket")?;
            let total = report.totals().first().ok_or("missing compute total")?;
            require_eq(total.spend().scaled_units(), expected, "exact final spend")?;
            require_eq(total.spend().currency(), Currency::USD, "currency retained")?;
            require_eq(total.sources().len(), 3, "source evidence preserved")?;
        }
    }
    Ok(())
}

#[test]
fn finance_compute_report_preserves_signed_net_across_compute_keys() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::finance::FinanceAttributionReport;

    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let edges: [ReferenceOutcome<'_>; 0] = [];
    let findings: [Finding; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &edges,
        evidence: &findings,
    })?;
    let index = graph.neighborhood_index(&[])?;
    let max = "17014118346046923173168730371.5884105727";
    let negative_max = "-17014118346046923173168730371.5884105727";
    let one = "0.0000000001";
    for [a, b, c] in [
        [max, one, negative_max],
        [max, negative_max, one],
        [one, max, negative_max],
        [one, negative_max, max],
        [negative_max, max, one],
        [negative_max, one, max],
    ] {
        let rows = [
            cur2_row(1, "BoxUsage:p3.16xlarge", None, a),
            cur2_row(2, "BoxUsage:p3.2xlarge", None, b),
            cur2_row(3, "BoxUsage:p3.8xlarge", None, c),
        ];
        let spend = aggregate_reconciled_gpu_sagemaker(
            "compute-key-prefix",
            &rows,
            &catalog,
            &graph,
            &index,
        )?;
        require_eq(spend.totals().len(), 3, "three distinct compute keys")?;
        let report = FinanceAttributionReport::from_compute_spend(&spend)?;
        require_eq(report.observed_lines(), 3, "observed lines retained")?;
        require_eq(report.unresolved_lines(), 3, "unresolved lines retained")?;

        let mut builder = ViewBuilder::new();
        builder.publish_compute_finance_attribution(&spend)?;
        let decoded = decode_assessment_json(&encode_assessment_json(&builder.finish())?)?;
        let published = decoded
            .compute_finance_attribution()
            .ok_or("signed compute attribution missing")?;
        let total = json_pointer(published, &["totals"])?
            .as_array()
            .and_then(|totals| totals.first())
            .ok_or("signed compute total missing")?;
        require_eq(json_str(total, &["state"])?, "partial", "unresolved state")?;
        require_eq(
            json_str(total, &["observed_scaled_units"])?,
            "1",
            "published observed net",
        )?;
        require_eq(
            json_str(total, &["unresolved_scaled_units"])?,
            "1",
            "published unresolved net",
        )?;
    }
    Ok(())
}

#[test]
fn finance_compute_report_preserves_signed_net_after_service_alias_coalescing()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::finance::gpu_sagemaker_spend::ReconciledComputeSpendError;
    use inventory_assessment::report::finance::FinanceAttributionReport;

    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let edges: [ReferenceOutcome<'_>; 0] = [];
    let findings: [Finding; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &edges,
        evidence: &findings,
    })?;
    let index = graph.neighborhood_index(&[])?;

    let usage = "BoxUsage:p3.2xlarge";
    let mut rows = [
        cur2_row(1, usage, None, "17014118346046923173168730371.5884105727"),
        cur2_row(2, usage, None, "0.0000000001"),
        cur2_row(3, usage, None, "-17014118346046923173168730371.5884105727"),
    ];
    rows[0].service = Some("Amazon Elastic Compute Cloud");
    rows[1].service = Some("Amazon Elastic Compute Cloud - Compute");
    rows[2].service = Some("AmazonEC2");

    let spend = aggregate_reconciled_gpu_sagemaker(
        "compute-alias-prefix",
        &rows,
        &catalog,
        &graph,
        &index,
    )?;
    require_eq(spend.line_count(), 3, "all three alias rows retained")?;
    require_eq(
        spend.totals().len(),
        1,
        "aliases coalesce to one compute bucket",
    )?;
    let total = spend.totals().first().ok_or("missing compute total")?;
    require_eq(
        total.key().service(),
        ComputeService::Ec2,
        "normalized EC2 service",
    )?;
    require_eq(
        total.product(),
        ComputeProduct::Ec2Gpu,
        "recognized GPU usage",
    )?;
    require_eq(
        total.spend().scaled_units(),
        1,
        "exact normalized compute spend",
    )?;
    let source_amounts = total
        .sources()
        .iter()
        .map(|source| source.amount().scaled_units())
        .collect::<Vec<_>>();
    require_eq(
        source_amounts,
        vec![i128::MAX, 1, -i128::MAX],
        "source order reproduces false intermediate overflow",
    )?;
    require(
        total
            .sources()
            .iter()
            .all(|source| matches!(source.attribution(), ComputeSpendAttribution::Unresolved(_))),
        "resource-less aliases remain unresolved",
    )?;

    let report = FinanceAttributionReport::from_compute_spend(&spend)?;
    require_eq(report.observed_lines(), 3, "report retains observed count")?;
    require_eq(report.matched_lines(), 0, "report does not invent matches")?;
    require_eq(
        report.unresolved_lines(),
        3,
        "report retains unresolved count",
    )?;

    require(
        matches!(
            aggregate_reconciled_gpu_sagemaker(
                "compute-alias-overflow",
                &rows[..2],
                &catalog,
                &graph,
                &index
            ),
            Err(ReconciledComputeSpendError::Spend(
                ComputeSpendError::Spend {
                    source: PriceError::Overflow,
                    ..
                }
            ))
        ),
        "actual final overflow must fail",
    )?;
    Ok(())
}

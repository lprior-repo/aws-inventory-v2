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
use inventory_assessment::snapshot::s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{EdgeSource, Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};
use std::error::Error;

#[path = "../test_support/census.rs"]
mod census;

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const RESOURCE_ID: &str = "i-0123456789abcdef0";
const EVIDENCE_KEYS: &[&str] = &["coverage-aib24"];

fn line(
    service: &'static str,
    usage: &'static str,
    resource_id: Option<&'static str>,
    amount: &'static str,
) -> CurLine<'static> {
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
    parse_cur_line(&raw).expect("valid CUR fixture")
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

fn ec2_cur2_row<'a>(
    row_number: usize,
    usage: &'a str,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    let mut row = cur2_row(row_number, usage, Some(RESOURCE_ID), amount);
    row.service = Some("AmazonEC2");
    row
}

fn reference_target<'a>(endpoint: Endpoint<'a>) -> Result<Reference<'a>, CodecError> {
    Reference::new(
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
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
        (1_u8 << (SectionKind::Records as u8)) | (1_u8 << (SectionKind::Authority as u8)),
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
        "attached-to",
        EdgeSource::ReviewedRule,
        reference_target(endpoint)?,
        endpoint,
        &census,
        EVIDENCE_KEYS,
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
fn service_totals_preserve_gpu_unclassified_and_missing_resource_charges() {
    let rows = [
        line(
            "Amazon SageMaker",
            "ml.p3.2xlarge",
            Some("resource-a"),
            "0.0000000010",
        ),
        line(
            "Amazon SageMaker",
            "USE1-TrainingInstance:ml.p4d.24xlarge",
            Some("resource-b"),
            "0.0000000004",
        ),
        line("Amazon SageMaker", "ml.g5.2xlarge", None, "0.0000000003"),
        line(
            "Amazon SageMaker",
            "ml.p3.2xlarge",
            Some("resource-a"),
            "0.0000000015",
        ),
        line(
            "Amazon SageMaker",
            "ml.unknown.large",
            Some("resource-c"),
            "0.0000000004",
        ),
        line(
            "AmazonEC2",
            "BoxUsage:p6-b200.48xlarge",
            Some("i-gpu"),
            "-0.0000000002",
        ),
        line("AmazonS3", "TimedStorage-ByteHrs", None, "8.0000000000"),
    ];
    let report = aggregate_gpu_sagemaker(&rows).expect("compute spend aggregates");
    assert_eq!(
        report.observation(),
        ComputeSpendObservation::ComputeServiceLines
    );
    assert_eq!(report.line_count(), 6);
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
    assert_eq!(recognized, 30);
    assert_eq!(sagemaker, 32);
    assert_eq!(ec2, -2);
    assert_eq!(unclassified, 4);
    assert_eq!(recognized + unclassified, 34);
    assert!(report.totals().iter().any(|total| {
        total.key().service() == ComputeService::SageMaker
            && total.key().resource_id().is_none()
            && total.key().usage() == "ml.g5.2xlarge"
            && total.spend().scaled_units() == 3
    }));
    assert!(report.totals().iter().any(|total| {
        total.key().service() == ComputeService::Ec2 && total.spend().scaled_units() == -2
    }));
    let p3_total = report
        .totals()
        .iter()
        .find(|total| {
            total.key().service() == ComputeService::SageMaker
                && total.key().resource_id() == Some("resource-a")
                && total.key().usage() == "ml.p3.2xlarge"
        })
        .expect("expected SageMaker p3 service bucket");
    assert_eq!(p3_total.spend().scaled_units(), 25);
    assert_eq!(p3_total.sources().len(), 2);
    assert!(
        p3_total
            .sources()
            .iter()
            .any(|source| source.input_index() == 0)
    );
    assert!(
        p3_total
            .sources()
            .iter()
            .any(|source| source.input_index() == 3)
    );
    assert!(
        report
            .totals()
            .iter()
            .all(|total| total.spend().currency() == Currency::USD)
    );
}

#[test]
fn reconciled_cur2_caller_preserves_unresolved_rows_and_provisional_source_scope() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))
    .expect("read AWS service catalog");
    let catalog = RuntimeCatalog::from_bytes(&bytes).expect("parse AWS service catalog");
    let edges: [ReferenceOutcome<'_>; 0] = [];
    let findings: [Finding; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &edges,
        evidence: &findings,
    })
    .expect("build canonical graph");
    let index = graph
        .neighborhood_index(&[])
        .expect("build neighborhood index");
    let mut non_compute = cur2_row(53, "TimedStorage-ByteHrs", None, "8.0000000000");
    non_compute.service = Some("AmazonS3");
    let rows = [
        cur2_row(51, "ml.p3.2xlarge", None, "0.0000000010"),
        cur2_row(52, "ml.unknown.large", Some("endpoint-a"), "0.0000000004"),
        non_compute,
    ];
    let report = aggregate_reconciled_gpu_sagemaker("gpu-january", &rows, &catalog, &graph, &index)
        .expect("aggregate reconciled compute spend");
    assert_eq!(
        report.observation(),
        ComputeSpendObservation::ComputeServiceLines
    );
    assert_eq!(report.line_count(), 2);
    let recognized = report
        .totals()
        .iter()
        .find(|total| total.product() == ComputeProduct::SageMakerGpu)
        .expect("expected recognized SageMaker GPU total");
    assert_eq!(recognized.spend().scaled_units(), 10);
    assert_eq!(recognized.sources().len(), 1);
    let source = recognized
        .sources()
        .first()
        .expect("expected source row");
    assert!(matches!(
        source.attribution(),
        ComputeSpendAttribution::Unresolved(_)
    ));
    assert_eq!(source.source_row_number(), Some(51));
    assert_eq!(source.source_file_index(), Some(0));
    assert_eq!(source.source_line_index(), Some(0));
    assert!(source.source_checksum().is_some());
    let unknown = report
        .unclassified_totals()
        .next()
        .expect("expected unknown SageMaker product");
    assert_eq!(unknown.spend().scaled_units(), 4);
    let unknown_source = unknown
        .sources()
        .first()
        .expect("expected unknown source row");
    assert_eq!(unknown_source.source_row_number(), Some(52));
    assert_eq!(unknown_source.source_file_index(), Some(0));
    assert_eq!(unknown_source.source_line_index(), Some(1));
    assert!(matches!(
        unknown_source.attribution(),
        ComputeSpendAttribution::Unresolved(_)
    ));
    let coverage = report
        .attribution()
        .expect("expected attribution coverage");
    assert_eq!(coverage.observed_lines(), 2);
    assert_eq!(coverage.matched_lines(), 0);
    assert_eq!(coverage.unresolved_lines(), 2);
    assert!(coverage.is_provisional());

    let mut builder = ViewBuilder::new();
    builder
        .publish_compute_finance_attribution(&report)
        .expect("publish compute finance attribution");
    let view = builder.finish();
    let mut publication = AssessmentJsonPublication::new();
    let published = publication
        .publish_view(&view)
        .expect("encode compute finance attribution");
    let compute = published
        .compute_finance_attribution()
        .expect("compute finance attribution is present")
        .clone();
    assert!(published.finance_attribution().is_none());
    assert_eq!(compute["state"], "partial");
    assert_eq!(compute["evidence"]["observed_lines"], 2);
    assert_eq!(compute["evidence"]["matched_lines"], 0);
    assert_eq!(compute["evidence"]["unresolved_lines"], 2);
    assert_eq!(compute["complete_attribution"], false);
    let canonical = publication
        .published_json()
        .expect("canonical assessment JSON")
        .to_owned();
    let mut reparsed = AssessmentJsonPublication::new();
    let decoded = reparsed
        .republish(&canonical)
        .expect("decode compute finance attribution");
    assert_eq!(decoded.compute_finance_attribution(), Some(&compute));
}

fn assert_compute_mutation_rejected(
    canonical: &str,
    mutate: impl FnOnce(&mut serde_json::Value),
) -> Result<(), Box<dyn Error>> {
    let mut publication: serde_json::Value = serde_json::from_str(canonical)?;
    mutate(&mut publication);
    assert!(decode_assessment_json(&publication.to_string()).is_err());
    Ok(())
}

#[test]
fn recognized_then_unrecognized_product_replaces_consumer_publication() -> Result<(), Box<dyn Error>> {
    with_complete_graph(|catalog, graph, index| {
        let accepted = [ec2_cur2_row(1, "BoxUsage:p3.2xlarge", "1.0000000000")];
        let accepted_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-accepted", &accepted, catalog, graph, index)?;
        assert_eq!(accepted_spend.totals().len(), 1);
        assert_eq!(accepted_spend.totals()[0].product(), ComputeProduct::Ec2Gpu);
        assert_eq!(
            accepted_spend.totals()[0].spend().scaled_units(),
            10_000_000_000
        );
        assert_eq!(accepted_spend.attribution().map(|coverage| coverage.matched_lines()), Some(1));

        let mut accepted_builder = ViewBuilder::new();
        accepted_builder.publish_compute_finance_attribution(&accepted_spend)?;
        let accepted_json = encode_assessment_json(&accepted_builder.finish())?;
        let accepted_publication = decode_assessment_json(&accepted_json)?;
        let accepted_report = accepted_publication
            .compute_finance_attribution()
            .ok_or("accepted compute report missing")?;
        assert_eq!(accepted_report["state"], "complete");
        assert_eq!(accepted_report["evidence"]["matched_lines"], 1);
        assert_eq!(accepted_report["evidence"]["unresolved_lines"], 0);
        assert_eq!(accepted_report["keys"][0]["service"], "AmazonEC2");
        assert_eq!(accepted_report["keys"][0]["product"], "ec2_gpu");
        assert_eq!(
            accepted_report["keys"][0]["observed_scaled_units"].as_str(),
            Some("10000000000")
        );
        assert_eq!(
            accepted_report["keys"][0]["matched_scaled_units"].as_str(),
            Some("10000000000")
        );

        let adverse = [ec2_cur2_row(2, "XX-BoxUsage:p3.2xlarge", "5.0000000000")];
        let adverse_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-adverse", &adverse, catalog, graph, index)?;
        assert_eq!(adverse_spend.totals().len(), 1);
        assert_eq!(
            adverse_spend.totals()[0].product(),
            ComputeProduct::Unclassified
        );
        assert_eq!(
            adverse_spend.totals()[0].spend().scaled_units(),
            50_000_000_000
        );
        assert!(matches!(
            adverse_spend.totals()[0].sources()[0].attribution(),
            ComputeSpendAttribution::Matched(_)
        ));
        let adverse_coverage = adverse_spend
            .attribution()
            .ok_or("adverse attribution coverage missing")?;
        assert_eq!(adverse_coverage.matched_lines(), 0);
        assert_eq!(adverse_coverage.unresolved_lines(), 1);

        let mut builder = ViewBuilder::new();
        builder.publish_compute_finance_attribution(&accepted_spend)?;
        builder.publish_compute_finance_attribution(&adverse_spend)?;
        let adverse_json = encode_assessment_json(&builder.finish())?;
        let adverse_publication = decode_assessment_json(&adverse_json)?;
        let adverse_report = adverse_publication
            .compute_finance_attribution()
            .ok_or("adverse compute report missing")?;
        assert_eq!(adverse_report["state"], "partial");
        assert_eq!(adverse_report["complete_attribution"], false);
        assert_eq!(adverse_report["evidence"]["observed_lines"], 1);
        assert_eq!(adverse_report["evidence"]["matched_lines"], 0);
        assert_eq!(adverse_report["evidence"]["unresolved_lines"], 1);
        assert_eq!(adverse_report["keys"].as_array().map(Vec::len), Some(1));
        assert_eq!(adverse_report["keys"][0]["usage"], "XX-BoxUsage:p3.2xlarge");
        assert_eq!(adverse_report["keys"][0]["product"], "unclassified");
        assert_eq!(
            adverse_report["keys"][0]["observed_scaled_units"].as_str(),
            Some("50000000000")
        );
        assert_eq!(
            adverse_report["keys"][0]["matched_scaled_units"].as_str(),
            Some("0")
        );
        assert_eq!(
            adverse_report["keys"][0]["unresolved_scaled_units"].as_str(),
            Some("50000000000")
        );
        assert_eq!(
            adverse_report["source"]["files"][0]["source_rows"],
            serde_json::json!([2])
        );

        let mut missing_product: serde_json::Value = serde_json::from_str(&accepted_json)?;
        missing_product["compute_finance_attribution"]["keys"][0]
            .as_object_mut()
            .ok_or("accepted compute key missing")?
            .remove("product");
        assert!(decode_assessment_json(&missing_product.to_string()).is_err());

        let mut empty_publication: serde_json::Value = serde_json::from_str(&accepted_json)?;
        empty_publication["compute_finance_attribution"] = serde_json::json!({
            "state": "unknown",
            "evidence": {
                "observed_lines": 0,
                "matched_lines": 0,
                "unresolved_lines": 0
            },
            "graph_coverage": null,
            "complete_attribution": null,
            "keys": [],
            "source": {
                "kind": "observed_empty",
                "file_id": "gpu-accepted",
                "checksum": vec![0; 32]
            }
        });
        assert!(decode_assessment_json(&empty_publication.to_string()).is_err());

        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let key = &mut publication["compute_finance_attribution"]["keys"][0];
            key["service"] = serde_json::json!("Amazon SageMaker");
            key["usage"] = serde_json::json!("ml.p3.2xlarge");
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            publication["compute_finance_attribution"]["keys"][0]["product"] =
                serde_json::json!("ec2_gpu");
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            publication["compute_finance_attribution"]["keys"][0]["usage"] =
                serde_json::json!("BoxUsage:p3.2xlarge");
        })?;
        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let key = &mut publication["compute_finance_attribution"]["keys"][0];
            key["matched_scaled_units"] = serde_json::json!("9999999999");
            key["unresolved_scaled_units"] = serde_json::json!("1");
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let key = &mut publication["compute_finance_attribution"]["keys"][0];
            key["matched_scaled_units"] = serde_json::json!("1");
            key["unresolved_scaled_units"] = serde_json::json!("49999999999");
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let report = &mut publication["compute_finance_attribution"];
            report["state"] = serde_json::json!("complete");
            report["complete_attribution"] = serde_json::json!(true);
            report["evidence"]["matched_lines"] = serde_json::json!(1);
            report["evidence"]["unresolved_lines"] = serde_json::json!(0);
            let key = &mut report["keys"][0];
            key["state"] = serde_json::json!("complete");
            key["matched_lines"] = serde_json::json!(1);
            key["unresolved_lines"] = serde_json::json!(0);
        })?;

        let sagemaker = [cur2_row(3, "ml.p3.2xlarge", None, "2.0000000000")];
        let sagemaker_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-sagemaker", &sagemaker, catalog, graph, index)?;
        assert_eq!(
            sagemaker_spend.totals()[0].product(),
            ComputeProduct::SageMakerGpu
        );
        let mut sagemaker_builder = ViewBuilder::new();
        sagemaker_builder.publish_compute_finance_attribution(&sagemaker_spend)?;
        let sagemaker_json = encode_assessment_json(&sagemaker_builder.finish())?;

        let mut recovery = AssessmentJsonPublication::new();
        assert_eq!(
            recovery.republish(&accepted_json)?.compute_finance_attribution()
                .ok_or("accepted compute report missing")?["keys"][0]["product"],
            "ec2_gpu"
        );
        assert_eq!(
            recovery.republish(&adverse_json)?.compute_finance_attribution()
                .ok_or("adverse compute report missing")?["keys"][0]["product"],
            "unclassified"
        );
        assert_eq!(
            recovery.republish(&accepted_json)?.compute_finance_attribution()
                .ok_or("recovered compute report missing")?["keys"][0]["product"],
            "ec2_gpu"
        );
        let mut invalid_product: serde_json::Value = serde_json::from_str(&accepted_json)?;
        invalid_product["compute_finance_attribution"]["keys"][0]["product"] =
            serde_json::json!("sagemaker_gpu");
        assert!(recovery.republish(&invalid_product.to_string()).is_err());
        assert!(recovery.published().is_none());
        assert!(recovery.published_json().is_none());
        let recovered = recovery
            .republish(&sagemaker_json)?
            .compute_finance_attribution()
            .ok_or("SageMaker compute report missing")?;
        assert_eq!(recovered["keys"][0]["service"], "Amazon SageMaker");
        assert_eq!(recovered["keys"][0]["product"], "sagemaker_gpu");
        Ok(())
    })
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
        assert_eq!(spend.totals()[0].product(), ComputeProduct::Ec2Gpu);
        assert_eq!(spend.attribution().map(|coverage| coverage.matched_lines()), Some(0));
        assert_eq!(
            spend.attribution().map(|coverage| coverage.unresolved_lines()),
            Some(1)
        );
        let mut builder = ViewBuilder::new();
        builder.publish_compute_finance_attribution(&spend)?;
        let canonical = encode_assessment_json(&builder.finish())?;
        let decoded = decode_assessment_json(&canonical)?;
        let report = decoded
            .compute_finance_attribution()
            .ok_or("recognized partial compute report missing")?;
        assert_eq!(report["state"], "partial");
        assert_eq!(report["keys"][0]["product"], "ec2_gpu");
        assert_eq!(report["keys"][0]["matched_lines"], 0);
        assert_eq!(report["keys"][0]["unresolved_lines"], 1);
        assert_eq!(report["keys"][0]["matched_scaled_units"].as_str(), Some("0"));
        assert_eq!(
            report["keys"][0]["unresolved_scaled_units"].as_str(),
            Some("30000000000")
        );

        assert_compute_mutation_rejected(&canonical, |publication| {
            let key = &mut publication["compute_finance_attribution"]["keys"][0];
            key["matched_scaled_units"] = serde_json::json!("1");
            key["unresolved_scaled_units"] = serde_json::json!("29999999999");
        })?;
        Ok(())
    })
}

#[test]
fn unrecognized_product_after_success_retains_only_unclassified_spend() {
    let accepted = [line(
        "Amazon SageMaker",
        "ml.p3.2xlarge",
        None,
        "1.0000000000",
    )];
    let accepted_report =
        aggregate_gpu_sagemaker(&accepted).expect("recognized compute spend aggregates");
    assert_eq!(accepted_report.totals().len(), 1);

    let unrecognized = [line(
        "Amazon SageMaker",
        "ml.unknown.large",
        None,
        "5.0000000000",
    )];
    let next_report =
        aggregate_gpu_sagemaker(&unrecognized).expect("unrecognized compute spend is retained");
    assert_eq!(
        next_report.observation(),
        ComputeSpendObservation::ComputeServiceLines
    );
    assert_eq!(next_report.line_count(), 1);
    assert_eq!(next_report.totals().len(), 1);
    assert_eq!(
        next_report
            .totals()
            .iter()
            .filter(|total| total.product() != ComputeProduct::Unclassified)
            .count(),
        0
    );
    let unclassified = next_report
        .unclassified_totals()
        .next()
        .expect("expected unclassified total after recognized call");
    assert_eq!(unclassified.key().service(), ComputeService::SageMaker);
    assert_eq!(unclassified.spend().scaled_units(), 50_000_000_000);
}

#[test]
fn input_batch_above_domain_limit_is_rejected_before_aggregation() {
    let parsed = line("Amazon SageMaker", "ml.p3.2xlarge", None, "0.0000000010");
    let rows = std::iter::repeat_n(
        parsed,
        inventory_assessment::finance::cur_line::MAX_CUR_BATCH_ROWS + 1,
    )
    .collect::<Vec<_>>();
    assert_eq!(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::TooManyLines)
    );
}

#[test]
fn signed_money_overflow_is_a_typed_error_and_never_a_saturated_total() {
    let rows = [
        line(
            "AmazonEC2",
            "BoxUsage:p3.2xlarge",
            Some("i-overflow"),
            "17014118346046923173168730371.5884105727",
        ),
        line(
            "AmazonEC2",
            "BoxUsage:p3.2xlarge",
            Some("i-overflow"),
            "0.0000000001",
        ),
    ];
    assert_eq!(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::Spend {
            input_index: 1,
            source: PriceError::Overflow,
        })
    );
}

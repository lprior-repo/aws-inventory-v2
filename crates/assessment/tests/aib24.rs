use inventory_assessment::evidence::fact::Finding;
use inventory_assessment::finance::cur_line::{CurLine, CurParseError, RawCurLine, parse_cur_line};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::finance::gpu_sagemaker_spend::{
    ComputeProduct, ComputeService, ComputeSpendAttribution, ComputeSpendError,
    ComputeSpendObservation, aggregate_gpu_sagemaker, aggregate_reconciled_gpu_sagemaker,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::prices::p01::{Currency, PriceError};
use inventory_assessment::snapshot::s05::ReferenceOutcome;
use inventory_core::catalog::runtime::RuntimeCatalog;
use std::error::Error;

fn line(
    service: &'static str,
    usage: &'static str,
    resource_id: Option<&'static str>,
    amount: &'static str,
) -> Result<CurLine<'static>, CurParseError> {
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
    parse_cur_line(&raw)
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
            "BoxUsage:p5.48xlarge",
            Some("i-gpu"),
            "-0.0000000002",
        )?,
        line("AmazonS3", "TimedStorage-ByteHrs", None, "8.0000000000")?,
    ];
    let report = aggregate_gpu_sagemaker(&rows)?;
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
    let unclassified = report
        .unclassified_totals()
        .fold(0i128, |sum, total| sum + total.spend().scaled_units());
    assert_eq!(recognized, 30);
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
        .ok_or("expected SageMaker p3 service bucket")?;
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
    Ok(())
}

#[test]
fn reconciled_cur2_caller_preserves_unresolved_rows_and_provisional_source_scope()
-> Result<(), Box<dyn Error>> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let edges: [ReferenceOutcome<'_>; 0] = [];
    let findings: [Finding; 0] = [];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &edges,
        evidence: &findings,
    })?;
    let index = graph.neighborhood_index(&[])?;
    let rows = [
        cur2_row(51, "ml.p3.2xlarge", None, "0.0000000010"),
        cur2_row(52, "ml.unknown.large", Some("endpoint-a"), "0.0000000004"),
    ];
    let report =
        aggregate_reconciled_gpu_sagemaker("gpu-january", &rows, &catalog, &graph, &index)?;
    assert_eq!(
        report.observation(),
        ComputeSpendObservation::ComputeServiceLines
    );
    assert_eq!(report.line_count(), 2);
    let recognized = report
        .totals()
        .iter()
        .find(|total| total.product() == ComputeProduct::SageMakerGpu)
        .ok_or("expected recognized SageMaker GPU total")?;
    assert_eq!(recognized.spend().scaled_units(), 10);
    assert_eq!(recognized.sources().len(), 1);
    let source = recognized.sources().first().ok_or("expected source row")?;
    assert!(matches!(
        source.attribution(),
        ComputeSpendAttribution::Unresolved(_)
    ));
    assert_eq!(source.source_row_number(), Some(51));
    assert_eq!(source.source_file_index(), Some(0));
    assert_eq!(source.source_line_index(), Some(0));
    let unknown = report
        .unclassified_totals()
        .next()
        .ok_or("expected unknown SageMaker product")?;
    assert_eq!(unknown.spend().scaled_units(), 4);
    let unknown_source = unknown
        .sources()
        .first()
        .ok_or("expected unknown source row")?;
    assert_eq!(unknown_source.source_row_number(), Some(52));
    assert_eq!(unknown_source.source_file_index(), Some(0));
    assert_eq!(unknown_source.source_line_index(), Some(1));
    assert!(matches!(
        unknown_source.attribution(),
        ComputeSpendAttribution::Unresolved(_)
    ));
    let coverage = report
        .attribution()
        .ok_or("expected attribution coverage")?;
    assert_eq!(coverage.matched_lines(), 0);
    assert_eq!(coverage.unresolved_lines(), 2);
    assert!(coverage.is_provisional());
    Ok(())
}

#[test]
fn a_non_compute_call_after_success_returns_empty_observation_not_stale_totals()
-> Result<(), Box<dyn Error>> {
    let accepted = [line(
        "Amazon SageMaker",
        "ml.p3.2xlarge",
        None,
        "1.0000000000",
    )?];
    let accepted_report = aggregate_gpu_sagemaker(&accepted)?;
    assert_eq!(accepted_report.totals().len(), 1);

    let unrelated = [line(
        "AmazonS3",
        "TimedStorage-ByteHrs",
        None,
        "5.0000000000",
    )?];
    let next_report = aggregate_gpu_sagemaker(&unrelated)?;
    assert_eq!(
        next_report.observation(),
        ComputeSpendObservation::NoComputeServiceLines
    );
    assert!(next_report.totals().is_empty());
    assert_eq!(next_report.line_count(), 0);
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
    assert_eq!(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::TooManyLines)
    );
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
    assert_eq!(
        aggregate_gpu_sagemaker(&rows),
        Err(ComputeSpendError::Spend {
            input_index: 1,
            source: PriceError::Overflow,
        })
    );
    Ok(())
}

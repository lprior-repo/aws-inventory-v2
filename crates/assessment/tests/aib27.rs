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

use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::attribution_coverage::{
    AttributionCoverageInput, AttributionCoverageState, assess_attribution_coverage,
};
use inventory_assessment::finance::b27::{
    Cur2Coverage, Cur2EvidenceStatus, CurManifest, ReadBounds, ReadPlanError,
    read_cur2_from_local_manifest, read_cur2_from_local_manifest_with,
};
use inventory_assessment::finance::bill::BillSourceIdentity;
use inventory_assessment::finance::cur_attribution::attribute_reconciliation;
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2CostColumn;
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::report::json::{
    decode as decode_assessment_json, encode as encode_assessment_json,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use parquet::basic::Compression;
use parquet::data_type::{ByteArray, ByteArrayType};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::convert::Infallible;
use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

type TestResult<T> = Result<T, Box<dyn Error>>;

const COLUMNS: &[&str] = &[
    "bill_billing_period_start_date",
    "bill_payer_account_id",
    "line_item_line_item_type",
    "line_item_usage_account_id",
    "line_item_usage_start_date",
    "line_item_usage_end_date",
    "line_item_usage_amount",
    "line_item_currency_code",
    "line_item_usage_type",
    "product_servicecode",
    "product_region",
    "line_item_availability_zone",
    "line_item_resource_id",
    "line_item_unblended_cost",
];

fn write_shard(root: &Path, name: &str, amount: &str) -> TestResult<(String, u64)> {
    write_shard_with_columns(root, name, amount, COLUMNS)
}

fn write_empty_shard(root: &Path, name: &str) -> TestResult<(String, u64)> {
    let fields = COLUMNS
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for _ in COLUMNS {
        let column_writer = row_group
            .next_column()?
            .ok_or_else(|| io::Error::other("Parquet writer ended before its schema"))?;
        column_writer.close()?;
    }
    row_group.close()?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let checksum = shard_checksum(&bytes, length);
    fs::write(root.join(name), &bytes)?;
    Ok((hex(&checksum)?, length))
}

fn write_header_only_shard(root: &Path, name: &str) -> TestResult<(String, u64)> {
    write_header_only_shard_with_columns(root, name, COLUMNS)
}

fn write_header_only_shard_with_columns(
    root: &Path,
    name: &str,
    columns: &[&str],
) -> TestResult<(String, u64)> {
    let fields = columns
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let checksum = shard_checksum(&bytes, length);
    fs::write(root.join(name), &bytes)?;
    Ok((hex(&checksum)?, length))
}

fn write_credit_shard(root: &Path, name: &str, amount: &str) -> TestResult<(String, u64)> {
    write_shard_with_kind(root, name, amount, COLUMNS, "Credit")
}

fn write_shard_with_columns(
    root: &Path,
    name: &str,
    amount: &str,
    columns: &[&str],
) -> TestResult<(String, u64)> {
    write_shard_with_kind(root, name, amount, columns, "Usage")
}

fn write_mixed_cost_shard(root: &Path, name: &str, columns: &[&str]) -> TestResult<(String, u64)> {
    let fields = columns
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for column in columns {
        let mut column_writer = row_group
            .next_column()?
            .ok_or_else(|| io::Error::other("Parquet writer ended before its schema"))?;
        let values = match *column {
            "line_item_net_unblended_cost" => vec![Some("0.5000000000"), None],
            "line_item_unblended_cost" => vec![Some("8.0000000000"), Some("2.0000000000")],
            _ => vec![Some(fixture_value(column, "2.0000000000", "Usage")); 2],
        };
        let encoded = values
            .iter()
            .filter_map(|value| value.map(ByteArray::from))
            .collect::<Vec<_>>();
        let validity = values
            .iter()
            .map(|value| if value.is_some() { 1_i16 } else { 0_i16 })
            .collect::<Vec<_>>();
        column_writer
            .typed::<ByteArrayType>()
            .write_batch(&encoded, Some(&validity), None)?;
        column_writer.close()?;
    }
    row_group.close()?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let checksum = shard_checksum(&bytes, length);
    fs::write(root.join(name), &bytes)?;
    Ok((hex(&checksum)?, length))
}

fn write_model_shard(root: &Path, name: &str, model: Option<&str>) -> TestResult<(String, u64)> {
    let columns = [
        "bill_billing_period_start_date",
        "bill_payer_account_id",
        "line_item_line_item_type",
        "line_item_usage_account_id",
        "line_item_usage_start_date",
        "line_item_usage_end_date",
        "line_item_usage_amount",
        "line_item_currency_code",
        "line_item_usage_type",
        "product_servicecode",
        "product_region",
        "line_item_unblended_cost",
        "product_model",
    ];
    let fields = columns
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for column in columns {
        let mut column_writer = row_group
            .next_column()?
            .ok_or_else(|| io::Error::other("Parquet writer ended before its schema"))?;
        let field_value = if column == "product_model" {
            model
        } else {
            Some(fixture_value(column, "1.0000000000", "Usage"))
        };
        let encoded = field_value
            .map(ByteArray::from)
            .into_iter()
            .collect::<Vec<_>>();
        let validity = [i16::from(field_value.is_some())];
        column_writer
            .typed::<ByteArrayType>()
            .write_batch(&encoded, Some(&validity), None)?;
        column_writer.close()?;
    }
    row_group.close()?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let checksum = shard_checksum(&bytes, length);
    fs::write(root.join(name), &bytes)?;
    Ok((hex(&checksum)?, length))
}

fn write_shard_with_kind(
    root: &Path,
    name: &str,
    amount: &str,
    columns: &[&str],
    line_type: &str,
) -> TestResult<(String, u64)> {
    let fields = columns
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for column in columns {
        let mut column_writer = row_group
            .next_column()?
            .ok_or_else(|| io::Error::other("Parquet writer ended before its schema"))?;
        let value = fixture_value(column, amount, line_type);
        column_writer.typed::<ByteArrayType>().write_batch(
            &[ByteArray::from(value)],
            Some(&[1]),
            None,
        )?;
        column_writer.close()?;
    }
    row_group.close()?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let checksum = shard_checksum(&bytes, length);
    fs::write(root.join(name), &bytes)?;
    Ok((hex(&checksum)?, length))
}

fn fixture_value<'a>(column: &str, amount: &'a str, line_type: &'a str) -> &'a str {
    let value = match column {
        "bill_billing_period_start_date" => "2026-01-01T00:00:00Z",
        "bill_payer_account_id" => "123456789012",
        "line_item_line_item_type" => line_type,
        "line_item_usage_account_id" => "210987654321",
        "line_item_usage_start_date" => "2026-01-05T12:00:00Z",
        "line_item_usage_end_date" => "2026-01-05T13:00:00Z",
        "line_item_usage_amount" => "1",
        "line_item_currency_code" => "USD",
        "line_item_usage_type" => "Compute",
        "product_servicecode" => "AmazonEC2",
        "product_region" => "us-east-1",
        "line_item_availability_zone" => "us-east-1a",
        "line_item_resource_id" => "i-00000000000000001",
        "line_item_unblended_cost" => amount,
        "product_model" => "anthropic.claude-3",
        _ => "unsupported-extension",
    };
    value
}

fn shard_checksum(bytes: &[u8], length: u64) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"inventory-assessment-cur2-shard-v1");
    hasher.update(length.to_le_bytes());
    hasher.update(bytes);
    hasher.finalize().into()
}

fn hex(bytes: &[u8]) -> TestResult<String> {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

fn manifest_shard(partition: &str, path: &str, digest: &str, bytes: u64, version: u32) -> String {
    format!(
        "{{\"partition\":\"{partition}\",\"path\":\"{path}\",\"sha256\":\"{digest}\",\"bytes\":{bytes},\"version\":{version}}}"
    )
}

fn write_manifest(root: &Path, expected_shards: usize, shards: &[String]) -> TestResult<()> {
    let document = format!(
        "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":1,\"expected_shards\":{expected_shards},\"shards\":[{}]}}",
        shards.join(",")
    );
    fs::write(root.join("manifest.json"), document)?;
    Ok(())
}

fn two_shard_fixture() -> TestResult<TempDir> {
    let root = tempfile::tempdir()?;
    let (first_digest, first_bytes) = write_shard(root.path(), "first.parquet", "1.2500000000")?;
    let (second_digest, second_bytes) = write_shard(root.path(), "second.parquet", "2.7500000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard(
                "partition-a",
                "first.parquet",
                &first_digest,
                first_bytes,
                1,
            ),
            manifest_shard(
                "partition-b",
                "second.parquet",
                &second_digest,
                second_bytes,
                1,
            ),
        ],
    )?;
    Ok(root)
}

#[test]
fn local_manifest_reads_both_pinned_parquet_shards_once_and_reconciles_their_rows() -> TestResult<()>
{
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    assert!(
        result
            .loaded_shards()
            .iter()
            .any(|shard| shard.partition() == "partition-a")
    );
    assert!(
        result
            .loaded_shards()
            .iter()
            .any(|shard| shard.partition() == "partition-b")
    );
    assert_eq!(
        result,
        read_cur2_from_local_manifest(
            root.path(),
            Path::new("manifest.json"),
            &period,
            &ReadBounds::standard(),
        )?
    );
    let first_loaded = result
        .loaded_shards()
        .first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "first shard was not loaded"))?;
    let second_loaded = result
        .loaded_shards()
        .get(1)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "second shard was not loaded"))?;
    assert_eq!(first_loaded.row_count(), 1);
    assert_eq!(second_loaded.row_count(), 1);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(
        ledger.status(),
        Cur2EvidenceStatus::ProvisionalManifestMatched
    );
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 2);
    assert_eq!(ledger.source_checksums().len(), 2);
    assert!(
        result
            .loaded_shards()
            .iter()
            .all(|shard| ledger.source_checksums().contains(&shard.sha256()))
    );
    let cost_evidence = result
        .cost_evidence()
        .ok_or_else(|| io::Error::other("complete read omitted cost evidence"))?;
    assert_eq!(cost_evidence.shards().len(), 2);
    assert_eq!(cost_evidence.rows().len(), 2);
    assert_eq!(cost_evidence.metric(), Some(Cur2CostColumn::UnblendedCost));
    assert!(ledger.source_checksums().iter().all(|checksum| {
        result
            .loaded_shards()
            .iter()
            .any(|shard| shard.sha256() == *checksum)
    }));
    let total = ledger
        .totals()
        .first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ledger omitted total"))?;
    assert_eq!(total.payer_account(), "123456789012");
    assert_eq!(total.usage_account(), Some("210987654321"));
    assert_eq!(total.region(), "us-east-1");
    assert_eq!(total.service(), "AmazonEC2");
    assert_eq!(total.usage(), "Compute");
    assert_eq!(total.period(), "2026-01");
    assert_eq!(total.currency(), *b"USD");
    assert_eq!(total.resource_id(), Some("i-00000000000000001"));
    assert_eq!(total.charges(), 40_000_000_000);
    assert_eq!(total.credits(), 0);
    assert_eq!(total.net(), 40_000_000_000);
    Ok(())
}

#[test]
fn selected_cost_evidence_records_schema_preference_and_per_row_fallback() -> TestResult<()> {
    use inventory_assessment::finance::b27::read_cur2_from_local_manifest;
    use inventory_assessment::finance::cur2_adapter::Cur2CostColumn;

    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let columns = [
        "bill_billing_period_start_date",
        "bill_payer_account_id",
        "line_item_line_item_type",
        "line_item_usage_account_id",
        "line_item_usage_start_date",
        "line_item_usage_end_date",
        "line_item_usage_amount",
        "line_item_currency_code",
        "line_item_usage_type",
        "product_servicecode",
        "product_region",
        "line_item_unblended_cost",
        "line_item_net_unblended_cost",
    ];
    let (digest, bytes) = write_mixed_cost_shard(root.path(), "mixed.parquet", &columns)?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard("p1", "mixed.parquet", &digest, bytes, 1)],
    )?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    let evidence = result
        .cost_evidence()
        .ok_or_else(|| io::Error::other("missing cost evidence"))?;
    assert_eq!(
        evidence.selected_cost_column(),
        Some(Cur2CostColumn::NetUnblendedCost)
    );
    assert_eq!(evidence.metric(), None);
    assert_eq!(result.coverage(), Cur2Coverage::MixedCostBasis);
    assert!(result.ledger().is_none());
    let mut called = false;
    let (_, projection) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| {
            called = true;
            Ok::<_, std::convert::Infallible>(())
        },
    )?;
    assert!(!called);
    assert!(projection.is_none());
    let first = evidence
        .rows()
        .first()
        .ok_or_else(|| io::Error::other("missing net row evidence"))?;
    let second = evidence
        .rows()
        .get(1)
        .ok_or_else(|| io::Error::other("missing fallback row evidence"))?;
    assert_eq!(first.source_row_number(), 1);
    assert_eq!(
        first.selected_cost_column(),
        Cur2CostColumn::NetUnblendedCost
    );
    assert_eq!(first.amount().scaled_units(), 5_000_000_000);
    assert_eq!(second.source_row_number(), 2);
    assert_eq!(second.selected_cost_column(), Cur2CostColumn::UnblendedCost);
    assert_eq!(second.amount().scaled_units(), 20_000_000_000);
    assert_eq!(
        evidence.shards().first().map(|shard| shard.partition()),
        Some("p1")
    );
    Ok(())
}

#[test]
fn optional_product_model_is_read_from_real_parquet_and_not_inferred() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (model_digest, model_bytes) =
        write_model_shard(root.path(), "model.parquet", Some("anthropic.claude-3"))?;
    let (absent_digest, absent_bytes) = write_shard(root.path(), "absent.parquet", "2.0000000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard("model", "model.parquet", &model_digest, model_bytes, 1),
            manifest_shard("absent", "absent.parquet", &absent_digest, absent_bytes, 1),
        ],
    )?;
    let (result, projected) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |reconciliation, _| {
            Ok::<_, &'static str>(
                reconciliation
                    .contributions()
                    .iter()
                    .map(|entry| {
                        (
                            entry.source_file_id().to_owned(),
                            entry.source_line().bedrock_model().map(str::to_owned),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        },
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(
        projected,
        Some(Ok(vec![
            ("model".to_owned(), Some("anthropic.claude-3".to_owned())),
            ("absent".to_owned(), None),
        ]))
    );
    Ok(())
}

#[test]
fn optional_product_model_preserves_null_and_empty_as_absent() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (null_digest, null_bytes) = write_model_shard(root.path(), "null.parquet", None)?;
    let (empty_digest, empty_bytes) = write_model_shard(root.path(), "empty.parquet", Some(""))?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard("null", "null.parquet", &null_digest, null_bytes, 1),
            manifest_shard("empty", "empty.parquet", &empty_digest, empty_bytes, 1),
        ],
    )?;
    let (result, projected) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |reconciliation, _| {
            Ok::<_, &'static str>(
                reconciliation
                    .contributions()
                    .iter()
                    .map(|entry| {
                        (
                            entry.source_file_id().to_owned(),
                            entry.source_line().bedrock_model().map(str::to_owned),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        },
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(
        projected,
        Some(Ok(vec![
            ("empty".to_owned(), None),
            ("null".to_owned(), None),
        ]))
    );
    Ok(())
}

#[test]
fn empty_cost_evidence_retains_schema_selection_and_missing_shard_has_none() -> TestResult<()> {
    use inventory_assessment::finance::b27::read_cur2_from_local_manifest;
    use inventory_assessment::finance::cur2_adapter::Cur2CostColumn;

    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (digest, bytes) = write_header_only_shard(root.path(), "empty.parquet")?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard("p1", "empty.parquet", &digest, bytes, 1)],
    )?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    let evidence = result
        .cost_evidence()
        .ok_or_else(|| io::Error::other("missing empty evidence"))?;
    assert!(evidence.rows().is_empty());
    assert_eq!(evidence.metric(), Some(Cur2CostColumn::UnblendedCost));
    assert_eq!(
        evidence.selected_cost_column(),
        Some(Cur2CostColumn::UnblendedCost)
    );
    assert_eq!(
        evidence.shards().first().map(|shard| shard.row_count()),
        Some(0)
    );
    fs::remove_file(root.path().join("empty.parquet"))?;
    let incomplete = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert!(incomplete.cost_evidence().is_none());
    Ok(())
}

#[test]
fn verified_callback_receives_borrowed_source_preserving_contributions_after_complete_read()
-> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (usage_digest, usage_bytes) = write_shard(root.path(), "usage.parquet", "1.2500000000")?;
    let (credit_digest, credit_bytes) =
        write_credit_shard(root.path(), "credit.parquet", "-0.5000000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard(
                "partition-a",
                "usage.parquet",
                &usage_digest,
                usage_bytes,
                1,
            ),
            manifest_shard(
                "partition-b",
                "credit.parquet",
                &credit_digest,
                credit_bytes,
                1,
            ),
        ],
    )?;
    let (result, allocated) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |reconciliation, cost_evidence| {
            let mut contributions = reconciliation
                .contributions()
                .iter()
                .map(|entry| {
                    (
                        entry.source_file_id().to_owned(),
                        entry.source_file_index(),
                        entry.source_line().row_number(),
                        entry.source_line_index(),
                        entry.source_line().line_item_type().to_owned(),
                        entry
                            .source_line()
                            .normalized()
                            .usage_account()
                            .map(str::to_owned),
                        entry.amount().scaled_units(),
                    )
                })
                .collect::<Vec<_>>();
            let cost_rows = cost_evidence
                .rows()
                .iter()
                .map(|row| {
                    (
                        row.shard_index(),
                        row.source_row_number(),
                        row.selected_cost_column(),
                        row.amount().scaled_units(),
                    )
                })
                .collect::<Vec<_>>();
            let metric = cost_evidence.metric();
            let source_rows = cost_evidence
                .shards()
                .iter()
                .enumerate()
                .map(|(index, shard)| {
                    reconciliation
                        .source_rows(index)
                        .map(|(source, row_numbers)| {
                            (
                                shard.partition().to_owned(),
                                source.source_identity()
                                    == BillSourceIdentity::ManifestContentChecksum(
                                        shard.source_checksum(),
                                    ),
                                row_numbers.to_vec(),
                            )
                        })
                })
                .collect::<Option<Vec<_>>>();
            contributions.sort_unstable_by(|left, right| left.0.cmp(&right.0));
            let rows_match_contributions = contributions.iter().all(|contribution| {
                cost_rows.iter().any(|row| {
                    row.0 == contribution.1 && row.1 == contribution.2 && row.3 == contribution.6
                })
            });
            Ok::<_, &'static str>((
                metric,
                cost_rows,
                contributions,
                source_rows,
                rows_match_contributions,
            ))
        },
    )?;

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    assert_eq!(
        allocated,
        Some(Ok((
            Some(Cur2CostColumn::UnblendedCost),
            vec![
                (0, 1, Cur2CostColumn::UnblendedCost, 12_500_000_000),
                (1, 1, Cur2CostColumn::UnblendedCost, -5_000_000_000),
            ],
            vec![
                (
                    "partition-a".to_owned(),
                    0,
                    1,
                    0,
                    "Usage".to_owned(),
                    Some("210987654321".to_owned()),
                    12_500_000_000
                ),
                (
                    "partition-b".to_owned(),
                    1,
                    1,
                    0,
                    "Credit".to_owned(),
                    Some("210987654321".to_owned()),
                    -5_000_000_000
                ),
            ],
            Some(vec![
                ("partition-a".to_owned(), true, vec![1]),
                ("partition-b".to_owned(), true, vec![1]),
            ]),
            true,
        )))
    );
    Ok(())
}

#[test]
fn verified_callback_error_is_separate_from_read_error_and_missing_never_invokes_it()
-> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (complete, allocation_error) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| Err::<(), _>("allocation overflow"),
    )?;
    assert_eq!(complete.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(allocation_error, Some(Err("allocation overflow")));

    let first_path = root.path().join("first.parquet");
    let first_bytes = fs::read(&first_path)?;
    let mut corrupted = first_bytes.clone();
    let first_byte = corrupted
        .first_mut()
        .ok_or_else(|| io::Error::other("shard has no bytes"))?;
    *first_byte ^= 1;
    fs::write(&first_path, corrupted)?;
    let checksum_callback_called = std::cell::Cell::new(false);
    let checksum_failure = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| {
            checksum_callback_called.set(true);
            Ok::<_, &'static str>(())
        },
    );
    assert!(matches!(
        checksum_failure,
        Err(ReadPlanError::ChecksumMismatch)
    ));
    assert!(!checksum_callback_called.get());
    fs::write(&first_path, first_bytes)?;

    fs::remove_file(root.path().join("second.parquet"))?;
    let callback_called = std::cell::Cell::new(false);
    let (incomplete, allocation) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| {
            callback_called.set(true);
            Ok::<_, &'static str>(())
        },
    )?;
    assert_eq!(incomplete.coverage(), Cur2Coverage::IncompleteMissingShard);
    assert!(incomplete.ledger().is_none());
    assert_eq!(allocation, None);
    assert!(!callback_called.get());
    Ok(())
}

#[test]
fn verified_empty_parquet_shard_is_loaded_and_keeps_manifest_provenance() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (empty_digest, empty_bytes) = write_empty_shard(root.path(), "empty.parquet")?;
    let (row_digest, row_bytes) = write_shard(root.path(), "row.parquet", "1.2500000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard(
                "empty-partition",
                "empty.parquet",
                &empty_digest,
                empty_bytes,
                1,
            ),
            manifest_shard("row-partition", "row.parquet", &row_digest, row_bytes, 1),
        ],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    let empty = result
        .loaded_shards()
        .iter()
        .find(|shard| shard.partition() == "empty-partition")
        .ok_or_else(|| io::Error::other("verified empty shard was not loaded"))?;
    assert_eq!(empty.row_count(), 0);
    let row = result
        .loaded_shards()
        .iter()
        .find(|shard| shard.partition() == "row-partition")
        .ok_or_else(|| io::Error::other("non-empty shard was not loaded"))?;
    assert_eq!(row.row_count(), 1);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 1);
    assert!(ledger.source_checksums().contains(&empty.sha256()));
    assert!(ledger.source_checksums().contains(&row.sha256()));
    let cost_evidence = result
        .cost_evidence()
        .ok_or_else(|| io::Error::other("complete read omitted cost evidence"))?;
    assert_eq!(cost_evidence.shards().len(), 2);
    assert_eq!(cost_evidence.rows().len(), 1);
    assert_eq!(
        cost_evidence.selected_cost_column(),
        Some(Cur2CostColumn::UnblendedCost)
    );
    assert_eq!(cost_evidence.metric(), Some(Cur2CostColumn::UnblendedCost));
    let total = ledger
        .totals()
        .first()
        .ok_or_else(|| io::Error::other("ledger omitted the non-empty shard total"))?;
    assert_eq!(total.net(), 12_500_000_000);
    Ok(())
}

fn check_equal<T>(actual: T, expected: T, context: &'static str) -> TestResult<()>
where
    T: PartialEq + std::fmt::Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{context}: expected {expected:?}, got {actual:?}").into())
    }
}

#[test]
fn verified_header_only_shard_publishes_unknown_empty_finance_attribution() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (digest, bytes) = write_header_only_shard(root.path(), "header-only.parquet")?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard(
            "empty-partition",
            "header-only.parquet",
            &digest,
            bytes,
            1,
        )],
    )?;
    let catalog_bytes = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })?;
    let index = graph.neighborhood_index(&[])?;
    let (result, published) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |reconciliation, _| {
            check_equal(
                reconciliation.line_count(),
                0,
                "unexpected header-only rows",
            )?;
            let attribution = attribute_reconciliation(reconciliation, &catalog, &graph, &index)?;
            let coverage =
                assess_attribution_coverage(AttributionCoverageInput::Reconciled(&attribution))?;
            check_equal(
                coverage.state(),
                AttributionCoverageState::Unknown,
                "header-only coverage state",
            )?;
            check_equal(
                coverage.is_complete_attribution(),
                None,
                "header-only complete attribution",
            )?;
            let mut builder = ViewBuilder::new();
            builder.publish_finance_attribution(&coverage)?;
            let encoded = encode_assessment_json(&builder.finish())?;
            decode_assessment_json(&encoded)?;
            Ok::<_, Box<dyn Error>>(encoded)
        },
    )?;
    check_equal(
        result.coverage(),
        Cur2Coverage::CompleteProvisional,
        "header-only read coverage",
    )?;
    let encoded = published
        .ok_or_else(|| io::Error::other("verified empty reconciliation was not consumed"))??;
    let decoded = decode_assessment_json(&encoded)?;
    let finance = decoded
        .finance_attribution()
        .ok_or_else(|| io::Error::other("empty finance attribution was not published"))?;
    check_equal(
        finance.get("state").and_then(Value::as_str),
        Some("unknown"),
        "header-only publication state",
    )?;
    check_equal(
        finance.get("complete_attribution"),
        Some(&Value::Null),
        "header-only complete attribution JSON",
    )?;
    check_equal(
        finance
            .get("totals")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0),
        "header-only currency totals",
    )?;
    check_equal(
        finance
            .get("source")
            .and_then(|source| source.get("kind"))
            .and_then(Value::as_str),
        Some("reconciled"),
        "header-only source kind",
    )?;
    check_equal(
        finance
            .get("source")
            .and_then(|source| source.get("files"))
            .and_then(Value::as_array)
            .and_then(|files| files.first())
            .and_then(|file| file.get("source_rows"))
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0),
        "header-only source rows",
    )?;
    Ok(())
}

#[test]
fn verified_header_only_parquet_shard_is_authoritative_without_rows() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (digest, bytes) = write_header_only_shard(root.path(), "header-only.parquet")?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard(
            "empty-partition",
            "header-only.parquet",
            &digest,
            bytes,
            1,
        )],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    let shard = result
        .loaded_shards()
        .first()
        .ok_or_else(|| io::Error::other("header-only shard was not loaded"))?;
    assert_eq!(shard.partition(), "empty-partition");
    assert_eq!(shard.row_count(), 0);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("verified shard has no ledger"))?;
    assert_eq!(ledger.file_count(), 1);
    assert_eq!(ledger.line_count(), 0);
    assert!(ledger.totals().is_empty());
    assert_eq!(ledger.source_checksums(), &[shard.sha256()]);

    let shard_path = root.path().join("header-only.parquet");
    let mut shard_bytes = fs::read(&shard_path)?;
    let first_byte = shard_bytes
        .first_mut()
        .ok_or_else(|| io::Error::other("header-only shard has no bytes"))?;
    *first_byte ^= 1;
    fs::write(&shard_path, &shard_bytes)?;
    assert!(matches!(
        read_cur2_from_local_manifest(
            root.path(),
            Path::new("manifest.json"),
            &period,
            &ReadBounds::standard(),
        ),
        Err(ReadPlanError::ChecksumMismatch),
    ));
    let next_first_byte = shard_bytes
        .first_mut()
        .ok_or_else(|| io::Error::other("header-only shard has no bytes"))?;
    *next_first_byte ^= 1;
    fs::write(&shard_path, &shard_bytes)?;
    fs::remove_file(&shard_path)?;
    let missing = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(missing.coverage(), Cur2Coverage::IncompleteMissingShard);
    assert!(missing.loaded_shards().is_empty());
    assert!(missing.ledger().is_none());
    fs::write(&shard_path, shard_bytes)?;
    let recovered = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(recovered, result);
    Ok(())
}

#[test]
fn header_only_shard_still_requires_the_supported_cur2_schema() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let mut unsupported_columns = COLUMNS.to_vec();
    unsupported_columns.push("line_item_untrusted_extension");
    let (digest, bytes) = write_header_only_shard_with_columns(
        root.path(),
        "unsupported-header-only.parquet",
        &unsupported_columns,
    )?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard(
            "partition-a",
            "unsupported-header-only.parquet",
            &digest,
            bytes,
            1,
        )],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(result, Err(ReadPlanError::SchemaMismatch)));
    Ok(())
}

#[test]
fn verified_zero_record_row_group_is_loaded_and_keeps_ledger_provenance() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (empty_digest, empty_bytes) = write_empty_shard(root.path(), "empty.parquet")?;
    let (row_digest, row_bytes) = write_shard(root.path(), "row.parquet", "1.2500000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard(
                "empty-partition",
                "empty.parquet",
                &empty_digest,
                empty_bytes,
                1,
            ),
            manifest_shard("row-partition", "row.parquet", &row_digest, row_bytes, 1),
        ],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    let empty = result
        .loaded_shards()
        .iter()
        .find(|shard| shard.partition() == "empty-partition")
        .ok_or_else(|| io::Error::other("verified empty shard was not loaded"))?;
    assert_eq!(empty.row_count(), 0);
    let row = result
        .loaded_shards()
        .iter()
        .find(|shard| shard.partition() == "row-partition")
        .ok_or_else(|| io::Error::other("non-empty shard was not loaded"))?;
    assert_eq!(row.row_count(), 1);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 1);
    assert!(ledger.source_checksums().contains(&empty.sha256()));
    assert!(ledger.source_checksums().contains(&row.sha256()));
    assert_eq!(
        ledger.totals().first().map(|total| total.net()),
        Some(12_500_000_000)
    );
    Ok(())
}

#[test]
fn first_shard_checksum_mismatch_is_rejected_and_recovers() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;

    let first_path = root.path().join("first.parquet");
    let first_bytes = fs::read(&first_path)?;
    let recovered =
        assert_checksum_rejected_then_restored(root.path(), &period, &first_path, &first_bytes)?;
    assert_eq!(recovered, successful);
    Ok(())
}

#[test]
fn second_shard_checksum_failure_after_valid_first_never_publishes_partial_ledger() -> TestResult<()>
{
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;

    let first_path = root.path().join("first.parquet");
    let first_bytes = fs::read(&first_path)?;
    let second_path = root.path().join("second.parquet");
    let second_bytes = fs::read(&second_path)?;
    let recovered =
        assert_checksum_rejected_then_restored(root.path(), &period, &second_path, &second_bytes)?;
    assert_eq!(fs::read(&first_path)?, first_bytes);
    assert_eq!(recovered, successful);
    Ok(())
}

#[test]
fn missing_second_shard_never_returns_partial_ledger_and_recovers() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;
    let second_path = root.path().join("second.parquet");
    let second_bytes = fs::read(&second_path)?;
    fs::remove_file(&second_path)?;
    let incomplete = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(incomplete.coverage(), Cur2Coverage::IncompleteMissingShard);
    assert_eq!(incomplete.loaded_shards().len(), 1);
    assert!(incomplete.ledger().is_none());
    assert_ne!(incomplete.coverage(), successful.coverage());
    fs::write(&second_path, &second_bytes)?;
    let recovered = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&recovered)?;
    assert_eq!(recovered, successful);
    Ok(())
}

fn assert_checksum_rejected_then_restored(
    root: &Path,
    period: &BillingPeriod<'_>,
    path: &Path,
    original_bytes: &[u8],
) -> TestResult<inventory_assessment::finance::b27::Cur2ReadResult> {
    let mut corrupted = original_bytes.to_vec();
    let first = corrupted
        .first_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "empty shard fixture"))?;
    *first ^= 1;
    fs::write(path, corrupted)?;
    let rejected = read_cur2_from_local_manifest(
        root,
        Path::new("manifest.json"),
        period,
        &ReadBounds::standard(),
    );
    assert!(matches!(rejected, Err(ReadPlanError::ChecksumMismatch)));
    fs::write(path, original_bytes)?;
    let recovered = read_cur2_from_local_manifest(
        root,
        Path::new("manifest.json"),
        period,
        &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&recovered)?;
    Ok(recovered)
}

fn assert_complete_aggregate(
    result: &inventory_assessment::finance::b27::Cur2ReadResult,
) -> TestResult<()> {
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(
        ledger.status(),
        Cur2EvidenceStatus::ProvisionalManifestMatched
    );
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 2);
    assert_eq!(ledger.source_checksums().len(), 2);
    assert!(
        result
            .loaded_shards()
            .iter()
            .all(|shard| ledger.source_checksums().contains(&shard.sha256()))
    );
    assert!(ledger.source_checksums().iter().all(|checksum| {
        result
            .loaded_shards()
            .iter()
            .any(|shard| shard.sha256() == *checksum)
    }));
    let total = ledger
        .totals()
        .first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ledger omitted total"))?;
    assert_eq!(total.payer_account(), "123456789012");
    assert_eq!(total.usage_account(), Some("210987654321"));
    assert_eq!(total.region(), "us-east-1");
    assert_eq!(total.service(), "AmazonEC2");
    assert_eq!(total.usage(), "Compute");
    assert_eq!(total.period(), "2026-01");
    assert_eq!(total.currency(), *b"USD");
    assert_eq!(total.resource_id(), Some("i-00000000000000001"));
    assert_eq!(total.charges(), 40_000_000_000);
    assert_eq!(total.credits(), 0);
    assert_eq!(total.net(), 40_000_000_000);
    Ok(())
}

#[test]
fn superseded_manifest_partition_is_not_opened_or_counted() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let (digest, bytes) = write_shard(root.path(), "current.parquet", "3.0000000000")?;
    let current = manifest_shard("current", "current.parquet", &digest, bytes, 2);
    let old = manifest_shard("old", "absent-old.parquet", &"0".repeat(64), 1, 1);
    let document = format!(
        "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":2,\"expected_shards\":1,\"shards\":[{current},{old}]}}"
    );
    fs::write(root.path().join("manifest.json"), document)?;
    let manifest = CurManifest::parse(&fs::read(root.path().join("manifest.json"))?)?;
    assert_eq!(manifest.shard_count(), 2);
    let period = BillingPeriod::parse("2026-01")?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 1);
    let selected = result.loaded_shards().first().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "current shard was not loaded")
    })?;
    assert_eq!(selected.partition(), "current");
    Ok(())
}

#[test]
fn mixed_current_and_old_shards_publish_only_the_current_partitions() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let (first_digest, first_bytes) =
        write_shard(root.path(), "current-a.parquet", "1.2500000000")?;
    let (second_digest, second_bytes) =
        write_shard(root.path(), "current-b.parquet", "2.7500000000")?;
    let shards = [
        manifest_shard(
            "current-a",
            "current-a.parquet",
            &first_digest,
            first_bytes,
            2,
        ),
        manifest_shard(
            "current-b",
            "current-b.parquet",
            &second_digest,
            second_bytes,
            2,
        ),
        manifest_shard("stale", "absent-stale.parquet", &"0".repeat(64), 1, 1),
    ];
    fs::write(
        root.path().join("manifest.json"),
        format!(
            "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":2,\"expected_shards\":2,\"shards\":[{}]}}",
            shards.join(",")
        ),
    )?;
    let period = BillingPeriod::parse("2026-01")?;
    let (result, consumed) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| Ok::<(), Infallible>(()),
    )?;
    if result.coverage() != Cur2Coverage::CompleteProvisional {
        return Err(Box::new(io::Error::other(
            "mixed shards must produce complete provisional coverage",
        )));
    }
    if result.loaded_shards().len() != 2 {
        return Err(Box::new(io::Error::other(
            "mixed shards must load exactly the two current shards",
        )));
    }
    let loaded = result.loaded_shards().first().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "first current shard was not loaded",
        )
    })?;
    if loaded.partition() != "current-a" {
        return Err(Box::new(io::Error::other(
            "first loaded shard must be the current-a partition",
        )));
    }
    let next_loaded = result.loaded_shards().get(1).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "second current shard was not loaded",
        )
    })?;
    if next_loaded.partition() != "current-b" {
        return Err(Box::new(io::Error::other(
            "second loaded shard must be the current-b partition",
        )));
    }
    if result.ledger().map(|ledger| ledger.file_count()) != Some(2) {
        return Err(Box::new(io::Error::other(
            "published ledger must count exactly two shard files",
        )));
    }
    if result.cost_evidence().is_none() {
        return Err(Box::new(io::Error::other(
            "complete coverage must publish cost evidence",
        )));
    }
    if consumed != Some(Ok(())) {
        return Err(Box::new(io::Error::other(
            "complete coverage must invoke the ledger consumer",
        )));
    }
    Ok(())
}

#[test]
fn stale_shard_does_not_fill_current_coverage_after_current_shard_loads() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let (digest, bytes) = write_shard(root.path(), "current.parquet", "3.0000000000")?;
    let shards = [
        manifest_shard("current", "current.parquet", &digest, bytes, 2),
        manifest_shard("stale", "absent-stale.parquet", &"0".repeat(64), 1, 1),
    ];
    fs::write(
        root.path().join("manifest.json"),
        format!(
            "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":2,\"expected_shards\":2,\"shards\":[{}]}}",
            shards.join(",")
        ),
    )?;
    let period = BillingPeriod::parse("2026-01")?;
    let callback_called = Cell::new(false);
    let (result, consumed) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| {
            callback_called.set(true);
            Ok::<(), Infallible>(())
        },
    )?;
    if result.coverage() != Cur2Coverage::IncompleteMissingShard {
        return Err(Box::new(io::Error::other(
            "one loaded current shard with one stale shard must stay incomplete",
        )));
    }
    if result.loaded_shards().len() != 1 {
        return Err(Box::new(io::Error::other(
            "incomplete coverage must load exactly the one current shard",
        )));
    }
    let loaded = result.loaded_shards().first().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "current shard was not loaded")
    })?;
    if loaded.partition() != "current" {
        return Err(Box::new(io::Error::other(
            "the loaded shard must be the current partition",
        )));
    }
    if result.ledger().is_some() {
        return Err(Box::new(io::Error::other(
            "incomplete coverage must not publish a ledger",
        )));
    }
    if result.cost_evidence().is_some() {
        return Err(Box::new(io::Error::other(
            "incomplete coverage must not publish cost evidence",
        )));
    }
    if consumed.is_some() {
        return Err(Box::new(io::Error::other(
            "incomplete coverage must not invoke the ledger consumer",
        )));
    }
    if callback_called.get() {
        return Err(Box::new(io::Error::other(
            "incomplete coverage must not reach the ledger consumer callback",
        )));
    }
    Ok(())
}

#[test]
fn more_current_partitions_than_declared_coverage_are_rejected_before_shard_access()
-> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let shards = [
        manifest_shard("one", "absent-one.parquet", &"0".repeat(64), 1, 2),
        manifest_shard("two", "absent-two.parquet", &"1".repeat(64), 1, 2),
        manifest_shard("three", "absent-three.parquet", &"2".repeat(64), 1, 2),
    ];
    fs::write(
        root.path().join("manifest.json"),
        format!(
            "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":2,\"expected_shards\":2,\"shards\":[{}]}}",
            shards.join(",")
        ),
    )?;
    let callback_called = Cell::new(false);
    let result = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |_, _| {
            callback_called.set(true);
            Ok::<(), Infallible>(())
        },
    );
    if !matches!(result, Err(ReadPlanError::InvalidPartitions)) {
        return Err(Box::new(io::Error::other(
            "oversubscribed coverage must be rejected with InvalidPartitions",
        )));
    }
    if callback_called.get() {
        return Err(Box::new(io::Error::other(
            "oversubscribed coverage must be rejected before shard access",
        )));
    }
    Ok(())
}

#[test]
fn duplicate_parquet_product_model_key_is_rejected_before_row_decode() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let columns = [
        "bill_billing_period_start_date",
        "bill_payer_account_id",
        "line_item_line_item_type",
        "line_item_usage_account_id",
        "line_item_usage_start_date",
        "line_item_usage_end_date",
        "line_item_usage_amount",
        "line_item_currency_code",
        "line_item_usage_type",
        "product_servicecode",
        "product_region",
        "line_item_unblended_cost",
        "product_model",
        "product_model",
    ];
    let (digest, bytes) =
        write_header_only_shard_with_columns(root.path(), "duplicate.parquet", &columns)?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard(
            "duplicate",
            "duplicate.parquet",
            &digest,
            bytes,
            1,
        )],
    )?;
    let rejected = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(rejected, Err(ReadPlanError::SchemaMismatch)));
    Ok(())
}

#[test]
fn unsupported_parquet_column_is_rejected_by_schema_admission() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let mut columns = COLUMNS.to_vec();
    columns.push("line_item_untrusted_extension");
    let (digest, bytes) =
        write_shard_with_columns(root.path(), "unsupported.parquet", "1.0000000000", &columns)?;
    let shard = manifest_shard("partition-a", "unsupported.parquet", &digest, bytes, 1);
    write_manifest(root.path(), 1, &[shard])?;
    let period = BillingPeriod::parse("2026-01")?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(result, Err(ReadPlanError::SchemaMismatch)));
    Ok(())
}

#[test]
fn sha256_manifest_digest_rejects_invalid_nibbles_at_each_boundary_and_wrong_length()
-> TestResult<()> {
    let invalid_positions = [0_usize, 31, 63];
    for position in invalid_positions {
        let digest = (0..64)
            .map(|index| if index == position { 'g' } else { 'a' })
            .collect::<String>();
        let shard = manifest_shard("partition-a", "first.parquet", &digest, 1, 1);
        let root = tempfile::tempdir()?;
        write_manifest(root.path(), 1, &[shard])?;
        let manifest_bytes = fs::read(root.path().join("manifest.json"))?;
        assert!(matches!(
            CurManifest::parse(&manifest_bytes),
            Err(ReadPlanError::InvalidManifest)
        ));
    }

    let short_digest = "a".repeat(63);
    let shard = manifest_shard("partition-a", "first.parquet", &short_digest, 1, 1);
    let root = tempfile::tempdir()?;
    write_manifest(root.path(), 1, &[shard])?;
    let manifest_bytes = fs::read(root.path().join("manifest.json"))?;
    assert!(matches!(
        CurManifest::parse(&manifest_bytes),
        Err(ReadPlanError::InvalidManifest)
    ));
    Ok(())
}

#[test]
fn signed_credit_row_remains_in_the_provisional_ledger() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (digest, bytes) = write_credit_shard(root.path(), "credit.parquet", "-0.5000000000")?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard(
            "credit",
            "credit.parquet",
            &digest,
            bytes,
            1,
        )],
    )?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    let ledger = result
        .ledger()
        .ok_or_else(|| io::Error::other("credit ledger missing"))?;
    assert_eq!(
        ledger.status(),
        Cur2EvidenceStatus::ProvisionalManifestMatched
    );
    assert_eq!(ledger.file_count(), 1);
    assert_eq!(ledger.line_count(), 1);
    let total = ledger
        .totals()
        .first()
        .ok_or_else(|| io::Error::other("credit total missing"))?;
    assert_eq!(total.charges(), 0);
    assert_eq!(total.credits(), -5_000_000_000);
    assert_eq!(total.net(), -5_000_000_000);
    Ok(())
}

#[test]
fn manifest_matching_updated_row_bytes_publishes_the_new_provisional_ledger() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (first_digest, first_bytes) = write_shard(root.path(), "first.parquet", "1.2500000000")?;
    let (second_digest, second_bytes) = write_shard(root.path(), "second.parquet", "2.7500000000")?;
    let initial = [
        manifest_shard(
            "partition-a",
            "first.parquet",
            &first_digest,
            first_bytes,
            1,
        ),
        manifest_shard(
            "partition-b",
            "second.parquet",
            &second_digest,
            second_bytes,
            1,
        ),
    ];
    write_manifest(root.path(), 2, &initial)?;
    let original = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    let original_ledger = original
        .ledger()
        .ok_or_else(|| io::Error::other("initial ledger missing"))?;
    let original_checksum = original
        .loaded_shards()
        .first()
        .ok_or_else(|| io::Error::other("initial shard missing"))?
        .sha256();
    let (changed_digest, changed_bytes) =
        write_shard(root.path(), "first.parquet", "4.2500000000")?;
    let changed = [
        manifest_shard(
            "partition-a",
            "first.parquet",
            &changed_digest,
            changed_bytes,
            1,
        ),
        manifest_shard(
            "partition-b",
            "second.parquet",
            &second_digest,
            second_bytes,
            1,
        ),
    ];
    write_manifest(root.path(), 2, &changed)?;
    let updated = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    let updated_ledger = updated
        .ledger()
        .ok_or_else(|| io::Error::other("updated ledger missing"))?;
    assert_ne!(original, updated);
    assert!(
        !updated_ledger
            .source_checksums()
            .contains(&original_checksum)
    );
    assert!(updated_ledger.source_checksums().contains(&shard_checksum(
        &fs::read(root.path().join("first.parquet"))?,
        changed_bytes,
    )));
    assert_ne!(
        original_ledger.totals().first().map(|total| total.net()),
        updated_ledger.totals().first().map(|total| total.net())
    );
    assert_eq!(
        updated_ledger
            .totals()
            .first()
            .ok_or_else(|| io::Error::other("updated total missing"))?
            .net(),
        70_000_000_000
    );
    Ok(())
}

#[test]
fn duplicate_conflicting_manifest_content_is_rejected_and_recovery_reads_the_original()
-> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let manifest_path = root.path().join("manifest.json");
    let accepted_manifest = fs::read(&manifest_path)?;
    let accepted = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(accepted.coverage(), Cur2Coverage::CompleteProvisional);
    let accepted_ledger = accepted
        .ledger()
        .ok_or_else(|| io::Error::other("accepted manifest has no ledger"))?;
    assert_eq!(
        accepted_ledger.status(),
        Cur2EvidenceStatus::ProvisionalManifestMatched
    );
    assert_eq!(
        accepted,
        read_cur2_from_local_manifest(
            root.path(),
            Path::new("manifest.json"),
            &period,
            &ReadBounds::standard(),
        )?
    );
    let first_loaded = accepted
        .loaded_shards()
        .first()
        .ok_or_else(|| io::Error::other("accepted manifest loaded no shards"))?;
    let first_digest = hex(&first_loaded.sha256())?;
    let first_len = fs::metadata(root.path().join("first.parquet"))?.len();
    let conflicting_partition = [
        manifest_shard("same", "first.parquet", &first_digest, first_len, 1),
        manifest_shard("same", "second.parquet", &first_digest, first_len, 1),
    ];
    write_manifest(root.path(), 2, &conflicting_partition)?;
    let rejected_partition = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(
        rejected_partition,
        Err(ReadPlanError::InvalidPartitions)
    ));

    fs::copy(
        root.path().join("first.parquet"),
        root.path().join("duplicate.parquet"),
    )?;
    let duplicate_content = [
        manifest_shard("first", "first.parquet", &first_digest, first_len, 1),
        manifest_shard(
            "duplicate",
            "duplicate.parquet",
            &first_digest,
            first_len,
            1,
        ),
    ];
    write_manifest(root.path(), 2, &duplicate_content)?;
    let rejected_content = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(
        rejected_content,
        Err(ReadPlanError::LedgerValidation)
    ));
    fs::write(&manifest_path, accepted_manifest)?;
    let recovered = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    )?;
    assert_eq!(recovered, accepted);
    assert_eq!(recovered.coverage(), Cur2Coverage::CompleteProvisional);
    let ledger = recovered
        .ledger()
        .ok_or_else(|| io::Error::other("recovery omitted its ledger"))?;
    assert_eq!(
        ledger.status(),
        Cur2EvidenceStatus::ProvisionalManifestMatched
    );
    assert_eq!(ledger.file_count(), 2);
    Ok(())
}

#[test]
fn requested_billing_period_must_match_authoritative_manifest_period() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-02")?;
    let result = read_cur2_from_local_manifest(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
    );
    assert!(matches!(result, Err(ReadPlanError::PeriodMismatch)));
    Ok(())
}

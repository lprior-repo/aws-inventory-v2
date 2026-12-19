use inventory_assessment::finance::account_allocation::{
    AccountAggregationObservation, allocate_accounts_snapshot,
};
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::b27::{
    Cur2Coverage, Cur2EvidenceStatus, CurManifest, ReadBounds, ReadPlanError,
    read_cur2_from_local_manifest, read_cur2_from_local_manifest_with,
};
use parquet::basic::Compression;
use parquet::data_type::{ByteArray, ByteArrayType};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use sha2::{Digest, Sha256};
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

fn write_shard_missing_account(root: &Path, name: &str, amount: &str) -> TestResult<(String, u64)> {
    write_shard_with_account(root, name, amount, COLUMNS, "Usage", None)
}

fn write_empty_shard(root: &Path, name: &str) -> TestResult<(String, u64)> {
    let fields = COLUMNS.iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED).build());
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for _ in COLUMNS {
        let column_writer = row_group.next_column()?.ok_or_else(|| {
            io::Error::other("Parquet writer ended before its schema")
        })?;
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
    let fields = COLUMNS.iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED).build());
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

fn write_shard_with_account_and_kind(
    root: &Path,
    name: &str,
    amount: &str,
    line_type: &str,
    usage_account: &str,
) -> TestResult<(String, u64)> {
    write_shard_with_account(
        root, name, amount, COLUMNS, line_type, Some(usage_account),
    )
}

fn write_shard_with_columns(
    root: &Path,
    name: &str,
    amount: &str,
    columns: &[&str],
) -> TestResult<(String, u64)> {
    write_shard_with_kind(root, name, amount, columns, "Usage")
}

fn write_shard_with_kind(
    root: &Path,
    name: &str,
    amount: &str,
    columns: &[&str],
    line_type: &str,
) -> TestResult<(String, u64)> {
    write_shard_with_account(root, name, amount, columns, line_type, Some("210987654321"))
}

fn write_shard_with_account(
    root: &Path,
    name: &str,
    amount: &str,
    columns: &[&str],
    line_type: &str,
    usage_account: Option<&str>,
) -> TestResult<(String, u64)> {
    let fields = columns.iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!("message cur {{ {fields} }}"))?);
    let properties = Arc::new(WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED).build());
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for column in columns {
        let mut column_writer = row_group.next_column()?.ok_or_else(|| {
            io::Error::other("Parquet writer ended before its schema")
        })?;
        let value = if *column == "line_item_usage_account_id" {
            usage_account
        } else {
            Some(fixture_value(column, amount, line_type))
        };
        match value {
            Some(value) => {
                column_writer.typed::<ByteArrayType>()
                    .write_batch(&[ByteArray::from(value)], Some(&[1]), None)?;
            }
            None => {
                column_writer.typed::<ByteArrayType>()
                    .write_batch(&[], Some(&[0]), None)?;
            }
        }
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
            manifest_shard("partition-a", "first.parquet", &first_digest, first_bytes, 1),
            manifest_shard("partition-b", "second.parquet", &second_digest, second_bytes, 1),
        ],
    )?;
    Ok(root)
}

#[test]
fn local_manifest_reads_both_pinned_parquet_shards_once_and_reconciles_their_rows() -> TestResult<()> {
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
    assert!(result.loaded_shards().iter().any(|shard| shard.partition() == "partition-a"));
    assert!(result.loaded_shards().iter().any(|shard| shard.partition() == "partition-b"));
    assert_eq!(result, read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?);
    let first_loaded = result.loaded_shards().first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "first shard was not loaded"))?;
    let second_loaded = result.loaded_shards().get(1)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "second shard was not loaded"))?;
    assert_eq!(first_loaded.row_count(), 1);
    assert_eq!(second_loaded.row_count(), 1);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.status(), Cur2EvidenceStatus::ProvisionalManifestMatched);
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 2);
    assert_eq!(ledger.source_checksums().len(), 2);
    assert!(result.loaded_shards().iter().all(|shard| ledger.source_checksums().contains(&shard.sha256())));
    assert!(ledger.source_checksums().iter().all(|checksum| result.loaded_shards().iter().any(|shard| shard.sha256() == *checksum)));
    let total = ledger.totals().first()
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
fn verified_empty_parquet_shard_is_loaded_and_keeps_manifest_provenance() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (empty_digest, empty_bytes) = write_empty_shard(root.path(), "empty.parquet")?;
    let (row_digest, row_bytes) = write_shard(root.path(), "row.parquet", "1.2500000000")?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard("empty-partition", "empty.parquet", &empty_digest, empty_bytes, 1),
            manifest_shard("row-partition", "row.parquet", &row_digest, row_bytes, 1),
        ],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    let empty = result.loaded_shards().iter()
        .find(|shard| shard.partition() == "empty-partition")
        .ok_or_else(|| io::Error::other("verified empty shard was not loaded"))?;
    assert_eq!(empty.row_count(), 0);
    let row = result.loaded_shards().iter()
        .find(|shard| shard.partition() == "row-partition")
        .ok_or_else(|| io::Error::other("non-empty shard was not loaded"))?;
    assert_eq!(row.row_count(), 1);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 1);
    assert!(ledger.source_checksums().contains(&empty.sha256()));
    assert!(ledger.source_checksums().contains(&row.sha256()));
    let total = ledger.totals().first()
        .ok_or_else(|| io::Error::other("ledger omitted the non-empty shard total"))?;
    assert_eq!(total.net(), 12_500_000_000);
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
        &[manifest_shard("empty-partition", "header-only.parquet", &digest, bytes, 1)],
    )?;

    let mut callback_count = 0usize;
    let (result, allocation) = read_cur2_from_local_manifest_with(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
        |reconciliation| {
            callback_count += 1;
            allocate_accounts_snapshot(reconciliation)
        },
    )?;
    let snapshot = allocation.ok_or_else(|| io::Error::other("complete read skipped its allocator callback"))??;
    assert_eq!(callback_count, 1);

    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(snapshot.observation(), AccountAggregationObservation::ObservedEmpty);
    assert!(snapshot.categories().is_empty());
    assert!(snapshot.accounts().is_empty());
    assert!(snapshot.scopes().is_empty());
    let shard = result.loaded_shards().first()
        .ok_or_else(|| io::Error::other("header-only shard was not loaded"))?;
    assert_eq!(shard.partition(), "empty-partition");
    assert_eq!(shard.row_count(), 0);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("verified shard has no ledger"))?;
    assert_eq!(ledger.file_count(), 1);
    assert_eq!(ledger.line_count(), 0);
    assert!(ledger.totals().is_empty());
    assert_eq!(ledger.source_checksums(), &[shard.sha256()]);

    assert_header_checksum_and_missing_recovery(root.path(), &period, &result, &snapshot)
}

fn assert_header_checksum_and_missing_recovery(
    root: &Path,
    period: &BillingPeriod<'_>,
    expected_result: &inventory_assessment::finance::b27::Cur2ReadResult,
    expected_snapshot: &inventory_assessment::finance::account_allocation::AccountAllocationSnapshot,
) -> TestResult<()> {
    let shard_path = root.join("header-only.parquet");
    let shard_bytes = fs::read(&shard_path)?;
    let mut corrupted_bytes = shard_bytes.clone();
    let first_byte = corrupted_bytes.first_mut()
        .ok_or_else(|| io::Error::other("header-only shard has no bytes"))?;
    *first_byte ^= 1;
    fs::write(&shard_path, corrupted_bytes)?;
    let mut callback_count = 0usize;
    assert!(matches!(
        read_cur2_from_local_manifest_with(
            root, Path::new("manifest.json"), period, &ReadBounds::standard(),
            |reconciliation| {
                callback_count += 1;
                allocate_accounts_snapshot(reconciliation)
            },
        ),
        Err(ReadPlanError::ChecksumMismatch),
    ));
    assert_eq!(callback_count, 0);
    fs::write(&shard_path, &shard_bytes)?;
    fs::remove_file(&shard_path)?;
    let (missing, missing_allocation) = read_cur2_from_local_manifest_with(
        root, Path::new("manifest.json"), period, &ReadBounds::standard(),
        |reconciliation| {
            callback_count += 1;
            allocate_accounts_snapshot(reconciliation)
        },
    )?;
    assert_eq!(missing.coverage(), Cur2Coverage::IncompleteMissingShard);
    assert!(missing_allocation.is_none());
    assert_eq!(callback_count, 0);
    assert!(missing.loaded_shards().is_empty());
    assert!(missing.ledger().is_none());
    fs::write(&shard_path, shard_bytes)?;
    let (recovered, recovered_allocation) = read_cur2_from_local_manifest_with(
        root, Path::new("manifest.json"), period, &ReadBounds::standard(),
        |reconciliation| {
            callback_count += 1;
            allocate_accounts_snapshot(reconciliation)
        },
    )?;
    let recovered_snapshot = recovered_allocation
        .ok_or_else(|| io::Error::other("recovered complete read skipped its callback"))??;
    assert_eq!(callback_count, 1);
    assert_eq!(&recovered, expected_result);
    assert_eq!(&recovered_snapshot, expected_snapshot);
    Ok(())
}

#[test]
fn verified_manifest_callback_allocates_across_shards_with_source_multiplicity() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (first_digest, first_bytes) = write_shard_with_account_and_kind(
        root.path(), "first.parquet", "0.0000000010", "Usage", "210987654321",
    )?;
    let (second_digest, second_bytes) = write_shard_with_account_and_kind(
        root.path(), "second.parquet", "-0.0000000002", "Credit", "210987654321",
    )?;
    write_manifest(
        root.path(),
        2,
        &[
            manifest_shard("first-partition", "first.parquet", &first_digest, first_bytes, 1),
            manifest_shard("second-partition", "second.parquet", &second_digest, second_bytes, 1),
        ],
    )?;

    let (result, allocation) = read_cur2_from_local_manifest_with(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
        allocate_accounts_snapshot,
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("verified read has no ledger"))?;
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 2);
    assert_eq!(ledger.source_checksums().len(), 2);

    let snapshot = allocation.ok_or_else(|| io::Error::other("complete read skipped allocator callback"))??;
    assert_eq!(snapshot.observation(), AccountAggregationObservation::ObservedLines);
    assert_eq!(snapshot.categories().len(), 2);
    let usage = snapshot.categories().iter()
        .find(|item| item.category() == inventory_assessment::finance::charge_category::ChargeCategory::Usage)
        .ok_or_else(|| io::Error::other("usage category missing"))?;
    let credit = snapshot.categories().iter()
        .find(|item| item.category() == inventory_assessment::finance::charge_category::ChargeCategory::Credit)
        .ok_or_else(|| io::Error::other("credit category missing"))?;
    assert_eq!(usage.account().account_id(), Some("210987654321"));
    assert_eq!(usage.amount().scaled_units(), 10);
    assert_eq!(usage.source_ids().len(), 1);
    assert_eq!(credit.amount().scaled_units(), -2);
    assert_eq!(credit.source_ids().len(), 1);
    let usage_source = usage.source_ids().first()
        .ok_or_else(|| io::Error::other("usage source reference missing"))?;
    let credit_source = credit.source_ids().first()
        .ok_or_else(|| io::Error::other("credit source reference missing"))?;
    assert_eq!(usage_source.source_file_id(), Some("first-partition"));
    assert_eq!(usage_source.source_line_index(), Some(0));
    assert_eq!(credit_source.source_file_id(), Some("second-partition"));
    assert_eq!(credit_source.source_line_index(), Some(0));
    let scope = snapshot.scopes().first().ok_or_else(|| io::Error::other("allocation scope missing"))?;
    assert_eq!(scope.source_total().scaled_units(), 8);
    assert_eq!(scope.attributed_total().scaled_units(), 8);
    assert_eq!(scope.unallocated_total().scaled_units(), 0);
    assert_eq!(scope.source_line_count(), 2);
    assert_eq!(scope.attributed_line_count(), 2);
    assert_eq!(scope.unallocated_line_count(), 0);
    Ok(())
}

#[test]
fn verified_missing_account_is_unallocated_and_fresh_manifest_recovers() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (missing_digest, missing_bytes) = write_shard_missing_account(
        root.path(), "account.parquet", "0.0000000004",
    )?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard("missing-account", "account.parquet", &missing_digest, missing_bytes, 1)],
    )?;

    let (missing_result, missing_allocation) = read_cur2_from_local_manifest_with(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
        allocate_accounts_snapshot,
    )?;
    assert_eq!(missing_result.coverage(), Cur2Coverage::CompleteProvisional);
    let missing_snapshot = missing_allocation
        .ok_or_else(|| io::Error::other("complete missing-account read skipped allocation"))??;
    assert_eq!(missing_snapshot.observation(), AccountAggregationObservation::ObservedLines);
    assert_eq!(missing_snapshot.categories().len(), 1);
    let category = missing_snapshot.categories().first()
        .ok_or_else(|| io::Error::other("missing-account category absent"))?;
    assert!(category.account().is_unallocated());
    assert_eq!(category.amount().scaled_units(), 4);
    assert_eq!(missing_snapshot.scopes().first().map(|scope| scope.unallocated_total().scaled_units()), Some(4));

    let (valid_digest, valid_bytes) = write_shard(root.path(), "account.parquet", "0.0000000010")?;
    write_manifest(
        root.path(),
        1,
        &[manifest_shard("valid-account", "account.parquet", &valid_digest, valid_bytes, 1)],
    )?;
    let (valid_result, valid_allocation) = read_cur2_from_local_manifest_with(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
        allocate_accounts_snapshot,
    )?;
    assert_eq!(valid_result.coverage(), Cur2Coverage::CompleteProvisional);
    let valid_snapshot = valid_allocation
        .ok_or_else(|| io::Error::other("recovered valid read skipped allocation"))??;
    assert_eq!(valid_snapshot.observation(), AccountAggregationObservation::ObservedLines);
    let recovered = valid_snapshot.categories().first()
        .ok_or_else(|| io::Error::other("recovered account category absent"))?;
    assert!(!recovered.account().is_unallocated());
    assert_eq!(recovered.account().account_id(), Some("210987654321"));
    assert_eq!(recovered.amount().scaled_units(), 10);
    assert_eq!(valid_snapshot.scopes().first().map(|scope| scope.attributed_total().scaled_units()), Some(10));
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
            manifest_shard("empty-partition", "empty.parquet", &empty_digest, empty_bytes, 1),
            manifest_shard("row-partition", "row.parquet", &row_digest, row_bytes, 1),
        ],
    )?;

    let result = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    let empty = result.loaded_shards().iter()
        .find(|shard| shard.partition() == "empty-partition")
        .ok_or_else(|| io::Error::other("verified empty shard was not loaded"))?;
    assert_eq!(empty.row_count(), 0);
    let row = result.loaded_shards().iter()
        .find(|shard| shard.partition() == "row-partition")
        .ok_or_else(|| io::Error::other("non-empty shard was not loaded"))?;
    assert_eq!(row.row_count(), 1);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 1);
    assert!(ledger.source_checksums().contains(&empty.sha256()));
    assert!(ledger.source_checksums().contains(&row.sha256()));
    assert_eq!(ledger.totals().first().map(|total| total.net()), Some(12_500_000_000));
    Ok(())
}

#[test]
fn first_shard_checksum_mismatch_is_rejected_and_recovers() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;

    let first_path = root.path().join("first.parquet");
    let first_bytes = fs::read(&first_path)?;
    let recovered = assert_checksum_rejected_then_restored(
        root.path(), &period, &first_path, &first_bytes,
    )?;
    assert_eq!(recovered, successful);
    Ok(())
}

#[test]
fn second_shard_checksum_failure_after_valid_first_never_publishes_partial_ledger() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;

    let first_path = root.path().join("first.parquet");
    let first_bytes = fs::read(&first_path)?;
    let second_path = root.path().join("second.parquet");
    let second_bytes = fs::read(&second_path)?;
    let recovered = assert_checksum_rejected_then_restored(
        root.path(), &period, &second_path, &second_bytes,
    )?;
    assert_eq!(fs::read(&first_path)?, first_bytes);
    assert_eq!(recovered, successful);
    Ok(())
}

#[test]
fn missing_second_shard_never_returns_partial_ledger_and_recovers() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let successful = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&successful)?;
    let second_path = root.path().join("second.parquet");
    let second_bytes = fs::read(&second_path)?;
    fs::remove_file(&second_path)?;
    let incomplete = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_eq!(incomplete.coverage(), Cur2Coverage::IncompleteMissingShard);
    assert_eq!(incomplete.loaded_shards().len(), 1);
    assert!(incomplete.ledger().is_none());
    assert_ne!(incomplete.coverage(), successful.coverage());
    fs::write(&second_path, &second_bytes)?;
    let recovered = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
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
    let first = corrupted.first_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "empty shard fixture"))?;
    *first ^= 1;
    fs::write(path, corrupted)?;
    let rejected = read_cur2_from_local_manifest(
        root, Path::new("manifest.json"), period, &ReadBounds::standard(),
    );
    assert!(matches!(rejected, Err(ReadPlanError::ChecksumMismatch)));
    fs::write(path, original_bytes)?;
    let recovered = read_cur2_from_local_manifest(
        root, Path::new("manifest.json"), period, &ReadBounds::standard(),
    )?;
    assert_complete_aggregate(&recovered)?;
    Ok(recovered)
}

fn assert_complete_aggregate(result: &inventory_assessment::finance::b27::Cur2ReadResult) -> TestResult<()> {
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    assert_eq!(result.loaded_shards().len(), 2);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("complete read has no ledger"))?;
    assert_eq!(ledger.status(), Cur2EvidenceStatus::ProvisionalManifestMatched);
    assert_eq!(ledger.file_count(), 2);
    assert_eq!(ledger.line_count(), 2);
    assert_eq!(ledger.source_checksums().len(), 2);
    assert!(result.loaded_shards().iter().all(|shard| ledger.source_checksums().contains(&shard.sha256())));
    assert!(ledger.source_checksums().iter().all(|checksum| result.loaded_shards().iter().any(|shard| shard.sha256() == *checksum)));
    let total = ledger.totals().first()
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
    let selected = result.loaded_shards().first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "current shard was not loaded"))?;
    assert_eq!(selected.partition(), "current");
    Ok(())
}

#[test]
fn unsupported_parquet_column_is_rejected_by_schema_admission() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let mut columns = COLUMNS.to_vec();
    columns.push("line_item_untrusted_extension");
    let (digest, bytes) = write_shard_with_columns(
        root.path(), "unsupported.parquet", "1.0000000000", &columns,
    )?;
    let shard = manifest_shard("partition-a", "unsupported.parquet", &digest, bytes, 1);
    write_manifest(root.path(), 1, &[shard])?;
    let period = BillingPeriod::parse("2026-01")?;
    let result = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    );
    assert!(matches!(result, Err(ReadPlanError::SchemaMismatch)));
    Ok(())
}

#[test]
fn sha256_manifest_digest_rejects_invalid_nibbles_at_each_boundary_and_wrong_length() -> TestResult<()> {
    let invalid_positions = [0_usize, 31, 63];
    for position in invalid_positions {
        let digest = (0..64).map(|index| {
            if index == position { 'g' } else { 'a' }
        }).collect::<String>();
        let shard = manifest_shard("partition-a", "first.parquet", &digest, 1, 1);
        let root = tempfile::tempdir()?;
        write_manifest(root.path(), 1, &[shard])?;
        let manifest_bytes = fs::read(root.path().join("manifest.json"))?;
        assert!(matches!(CurManifest::parse(&manifest_bytes), Err(ReadPlanError::InvalidManifest)));
    }

    let short_digest = "a".repeat(63);
    let shard = manifest_shard("partition-a", "first.parquet", &short_digest, 1, 1);
    let root = tempfile::tempdir()?;
    write_manifest(root.path(), 1, &[shard])?;
    let manifest_bytes = fs::read(root.path().join("manifest.json"))?;
    assert!(matches!(CurManifest::parse(&manifest_bytes), Err(ReadPlanError::InvalidManifest)));
    Ok(())
}

#[test]
fn signed_credit_row_remains_in_the_provisional_ledger() -> TestResult<()> {
    let root = tempfile::tempdir()?;
    let period = BillingPeriod::parse("2026-01")?;
    let (digest, bytes) = write_credit_shard(root.path(), "credit.parquet", "-0.5000000000")?;
    write_manifest(root.path(), 1, &[manifest_shard("credit", "credit.parquet", &digest, bytes, 1)])?;
    let result = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_eq!(result.coverage(), Cur2Coverage::CompleteProvisional);
    let ledger = result.ledger().ok_or_else(|| io::Error::other("credit ledger missing"))?;
    assert_eq!(ledger.status(), Cur2EvidenceStatus::ProvisionalManifestMatched);
    assert_eq!(ledger.file_count(), 1);
    assert_eq!(ledger.line_count(), 1);
    let total = ledger.totals().first().ok_or_else(|| io::Error::other("credit total missing"))?;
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
        manifest_shard("partition-a", "first.parquet", &first_digest, first_bytes, 1),
        manifest_shard("partition-b", "second.parquet", &second_digest, second_bytes, 1),
    ];
    write_manifest(root.path(), 2, &initial)?;
    let original = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    let original_ledger = original.ledger().ok_or_else(|| io::Error::other("initial ledger missing"))?;
    let original_checksum = original.loaded_shards().first()
        .ok_or_else(|| io::Error::other("initial shard missing"))?.sha256();
    let (changed_digest, changed_bytes) = write_shard(root.path(), "first.parquet", "4.2500000000")?;
    let changed = [
        manifest_shard("partition-a", "first.parquet", &changed_digest, changed_bytes, 1),
        manifest_shard("partition-b", "second.parquet", &second_digest, second_bytes, 1),
    ];
    write_manifest(root.path(), 2, &changed)?;
    let updated = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    let updated_ledger = updated.ledger().ok_or_else(|| io::Error::other("updated ledger missing"))?;
    assert_ne!(original, updated);
    assert!(!updated_ledger.source_checksums().contains(&original_checksum));
    assert!(updated_ledger.source_checksums().contains(&shard_checksum(
        &fs::read(root.path().join("first.parquet"))?, changed_bytes,
    )));
    assert_ne!(original_ledger.totals().first().map(|total| total.net()),
        updated_ledger.totals().first().map(|total| total.net()));
    assert_eq!(updated_ledger.totals().first()
        .ok_or_else(|| io::Error::other("updated total missing"))?.net(), 70_000_000_000);
    Ok(())
}

#[test]
fn duplicate_conflicting_manifest_content_is_rejected_and_recovery_reads_the_original() -> TestResult<()> {
    let root = two_shard_fixture()?;
    let period = BillingPeriod::parse("2026-01")?;
    let manifest_path = root.path().join("manifest.json");
    let accepted_manifest = fs::read(&manifest_path)?;
    let accepted = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_eq!(accepted.coverage(), Cur2Coverage::CompleteProvisional);
    let accepted_ledger = accepted.ledger().ok_or_else(|| io::Error::other("accepted manifest has no ledger"))?;
    assert_eq!(accepted_ledger.status(), Cur2EvidenceStatus::ProvisionalManifestMatched);
    assert_eq!(accepted, read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?);
    let first_loaded = accepted.loaded_shards().first()
        .ok_or_else(|| io::Error::other("accepted manifest loaded no shards"))?;
    let first_digest = hex(&first_loaded.sha256())?;
    let first_len = fs::metadata(root.path().join("first.parquet"))?.len();
    let conflicting_partition = [
        manifest_shard("same", "first.parquet", &first_digest, first_len, 1),
        manifest_shard("same", "second.parquet", &first_digest, first_len, 1),
    ];
    write_manifest(root.path(), 2, &conflicting_partition)?;
    let rejected_partition = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    );
    assert!(matches!(rejected_partition, Err(ReadPlanError::InvalidPartitions)));

    fs::copy(root.path().join("first.parquet"), root.path().join("duplicate.parquet"))?;
    let duplicate_content = [
        manifest_shard("first", "first.parquet", &first_digest, first_len, 1),
        manifest_shard("duplicate", "duplicate.parquet", &first_digest, first_len, 1),
    ];
    write_manifest(root.path(), 2, &duplicate_content)?;
    let rejected_content = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    );
    assert!(matches!(rejected_content, Err(ReadPlanError::LedgerValidation)));
    fs::write(&manifest_path, accepted_manifest)?;
    let recovered = read_cur2_from_local_manifest(
        root.path(), Path::new("manifest.json"), &period, &ReadBounds::standard(),
    )?;
    assert_eq!(recovered, accepted);
    assert_eq!(recovered.coverage(), Cur2Coverage::CompleteProvisional);
    let ledger = recovered.ledger().ok_or_else(|| io::Error::other("recovery omitted its ledger"))?;
    assert_eq!(ledger.status(), Cur2EvidenceStatus::ProvisionalManifestMatched);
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

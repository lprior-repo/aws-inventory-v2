use super::*;
use crate::QuerySpec;
use crate::export::{checkpoint::Checkpoint, files::Paths, writer::Writer};
use crate::native::NativeReadError;
use sha2::{Digest, Sha256};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
use crate::postgres_support as support;

const LIVE_ROWS: [(&str, usize); 16] = [
    ("a-small", 0),
    ("b-small", 0),
    ("c-small", 0),
    ("d-small", 0),
    ("e-small", 0),
    ("f-small", 0),
    ("g-small", 0),
    ("h-small", 0),
    ("i-large", 280_000),
    ("j-large", 280_000),
    ("k-large", 280_000),
    ("l-large", 280_000),
    ("m-large", 280_000),
    ("n-large", 280_000),
    ("o-large", 280_000),
    ("p-large", 280_000),
];

#[test]
fn summary_preserves_observed_counts_and_export_metadata() -> TestResult {
    for (mode, projection, resume, rows, bytes, mode_label, projection_label) in [
        (
            ExportMode::Snapshot,
            ExportProjection::Headers,
            false,
            0,
            97,
            "snapshot",
            "headers",
        ),
        (
            ExportMode::Live,
            ExportProjection::Records,
            true,
            7,
            4096,
            "live",
            "records",
        ),
    ] {
        let summary = ExportSummary::from_observed(
            ExportOptions {
                mode,
                projection,
                resume,
                ..ExportOptions::default()
            },
            rows,
            bytes,
            "hash".to_owned(),
            "contract".to_owned(),
            "catalog".to_owned(),
        );
        assert_eq!(
            serde_json::to_value(summary)?,
            serde_json::json!({
                "rows": rows,
                "bytes": bytes,
                "sha256": "hash",
                "mode": mode_label,
                "projection": projection_label,
                "resumed": resume,
                "contract": "contract",
                "catalog_digest": "catalog",
            })
        );
    }
    Ok(())
}

#[tokio::test]
async fn writer_bounds_cbor_items_and_hashes_exact_published_bytes() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let lock = paths.lock().await?;
    let mut writer = Writer::create(&mut paths, ExportOptions::default()).await?;
    writer
        .item(
            &serde_json::json!({"text":"snow 雪\nquote\""}),
            true,
            &CancellationToken::new(),
        )
        .await?;
    writer.synchronize().await?;
    let expected_bytes = writer.bytes;
    let expected_hash = writer.sha256();
    drop(writer);
    let (output, staging, checkpoint) = (
        paths.output.clone(),
        paths.partial().to_owned(),
        paths.checkpoint.clone(),
    );
    paths.publish(lock).await?;
    let actual = tokio::fs::read(output).await?;
    assert_eq!(u64::try_from(actual.len())?, expected_bytes);
    assert_eq!(
        base16ct::lower::encode_string(&Sha256::digest(&actual)),
        expected_hash
    );
    assert!(!staging.exists());
    assert!(!checkpoint.exists());
    Ok(())
}

#[tokio::test]
async fn cancelled_item_preserves_writer_accounting_and_digest() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("cancel.cborseq")).await?;
    let mut writer = Writer::create(&mut paths, ExportOptions::default()).await?;
    let cancel = CancellationToken::new();
    writer
        .item(&serde_json::json!({"row": 1}), true, &cancel)
        .await?;
    let state = (writer.bytes, writer.rows, writer.sha256());
    cancel.cancel();
    assert!(matches!(
        writer
            .item(&serde_json::json!({"row": 2}), true, &cancel)
            .await,
        Err(ReadError::Cancelled)
    ));
    assert_eq!((writer.bytes, writer.rows, writer.sha256()), state);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_records_split_over_budget_pages_and_reader_reuses_after_cancel() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    fixture
        .commit_with_padding(
            "padded",
            "111111111111",
            "us-east-1",
            0,
            &["record-a", "record-b", "record-c"],
            10,
            3_500,
        )
        .await?;
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let query = reader.prepare(crate::QuerySpec::default())?;
    let directory = tempfile::tempdir()?;
    let cancelled_output = directory.path().join("cancelled.cborseq");
    let cancel = CancellationToken::new();
    let mut chunks = 0_usize;
    let options = ExportOptions {
        projection: ExportProjection::Records,
        page: crate::PageBudget {
            max_rows: 10,
            max_bytes: 4_096,
            ..crate::PageBudget::default()
        },
        max_record_bytes: 4_096,
        ..ExportOptions::default()
    };
    let result = super::run::export_with_detail_hook(
        &super::run::ExportSource::new(&reader, &query, &options, &cancel),
        &cancelled_output,
        || {
            chunks = chunks.saturating_add(1);
            cancel.cancel();
        },
    )
    .await;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert_eq!(chunks, 1);
    assert!(!cancelled_output.exists());
    assert!(!cancelled_output.with_extension("cborseq.partial").exists());

    let output = directory.path().join("records.cborseq");
    let summary = reader
        .export(&query, &output, options, &CancellationToken::new())
        .await?;
    assert_split_records(&output, &summary).await?;
    reader.close().await;
    fixture.finish().await
}

async fn assert_split_records(output: &std::path::Path, summary: &ExportSummary) -> TestResult {
    assert_export_rows(
        output,
        summary,
        &[
            ("record-a", 3_500),
            ("record-b", 3_500),
            ("record-c", 3_500),
        ],
        10,
    )
    .await
}

async fn assert_export_rows(
    output: &std::path::Path,
    summary: &ExportSummary,
    expected_rows: &[(&str, usize)],
    at: i64,
) -> TestResult {
    assert_eq!(summary.rows, u64::try_from(expected_rows.len())?);
    let raw = tokio::fs::read(output).await?;
    assert_eq!(summary.bytes, u64::try_from(raw.len())?);
    assert_eq!(
        summary.sha256,
        base16ct::lower::encode_string(&Sha256::digest(&raw))
    );
    let values = decode_sequence(&raw)?;
    assert_eq!(values.len(), expected_rows.len().saturating_add(1));
    for (value, (id, padding)) in values.iter().skip(1).zip(expected_rows) {
        assert_eq!(
            value.get("id").and_then(serde_json::Value::as_str),
            Some(*id)
        );
        let record = support::record_with_padding(id, at, *padding)?;
        let expected = base16ct::lower::encode_string(record.as_bytes());
        assert_eq!(
            value
                .get("record_cbor_hex")
                .and_then(serde_json::Value::as_str),
            Some(expected.as_str())
        );
    }
    Ok(())
}

fn decode_sequence(bytes: &[u8]) -> TestResult<Vec<serde_json::Value>> {
    let mut input = std::io::Cursor::new(bytes);
    let mut values = Vec::<serde_json::Value>::new();
    let mut pending = (input.position() < u64::try_from(bytes.len())?).then_some(());
    while let Some(()) = pending {
        values.push(ciborium::de::from_reader(&mut input)?);
        pending = (input.position() < u64::try_from(bytes.len())?).then_some(());
    }
    Ok(values)
}

fn padding_for_retained_bytes(id: &str, target: usize) -> TestResult<usize> {
    let key = support::key("111111111111", "us-east-1", 0, id)?;
    let header_bytes = key.account.as_str().len()
        + key.region.as_str().len()
        + key.kind.as_str().len()
        + key.id.as_str().len()
        + 256;
    let record_target = target
        .checked_sub(header_bytes)
        .ok_or("header exceeds target")?;
    let mut low = 0_usize;
    let mut high = record_target;
    let mut pending = (low < high).then_some(());
    while let Some(()) = pending {
        let width = high.checked_sub(low).ok_or("padding range")?;
        let middle = low.checked_add(width / 2).ok_or("padding midpoint")?;
        let record = support::record_with_padding(id, 10, middle)?;
        if record.as_bytes().len() < record_target {
            low = middle.checked_add(1).ok_or("padding lower bound")?;
        } else {
            high = middle;
        }
        pending = (low < high).then_some(());
    }
    if support::record_with_padding(id, 10, low)?.as_bytes().len() != record_target {
        return Err("no exact record size for retained-byte target".into());
    }
    Ok(low)
}

async fn retained_bytes(fixture: &support::Fixture, id: &str) -> TestResult<usize> {
    let bytes: i64 = sqlx::query_scalar(
        r#"SELECT octet_length(k.record)::bigint+coalesce(octet_length(r.name),0)::bigint+octet_length(r.account)+octet_length(r.region)+octet_length(r.kind)+octet_length(r.id)+256 FROM inventory."kind_0" k JOIN inventory.resources r USING(account,region,id) WHERE r.account='111111111111' AND r.region='us-east-1' AND r.id=$1"#,
    )
    .bind(id)
    .fetch_one(&fixture.pool)
    .await?;
    Ok(usize::try_from(bytes)?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_record_budget_accepts_equality_and_rejects_plus_one() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    let equal_padding = padding_for_retained_bytes("resource-equal", 4_096)?;
    let plus_padding = padding_for_retained_bytes("resource-plus", 4_097)?;
    fixture
        .commit_with_records(
            "resource-equal",
            "111111111111",
            "us-east-1",
            0,
            &[("resource-equal", equal_padding)],
            10,
        )
        .await?;
    fixture
        .commit_with_records(
            "resource-plus",
            "111111111111",
            "us-east-1",
            0,
            &[("resource-plus", plus_padding)],
            10,
        )
        .await?;
    assert_eq!(retained_bytes(&fixture, "resource-equal").await?, 4_096);
    assert_eq!(retained_bytes(&fixture, "resource-plus").await?, 4_097);
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let equal_query = reader.prepare(crate::QuerySpec {
        text: Some("resource-equal".to_owned()),
        ..crate::QuerySpec::default()
    })?;
    let plus_query = reader.prepare(crate::QuerySpec {
        text: Some("resource-plus".to_owned()),
        ..crate::QuerySpec::default()
    })?;
    let directory = tempfile::tempdir()?;
    let options = ExportOptions {
        projection: ExportProjection::Records,
        max_record_bytes: 4_096,
        ..ExportOptions::default()
    };
    let accepted = reader
        .export(
            &equal_query,
            &directory.path().join("equal.cborseq"),
            options,
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(accepted.rows, 1);
    assert!(matches!(
        reader
            .export(
                &plus_query,
                &directory.path().join("plus.cborseq"),
                options,
                &CancellationToken::new(),
            )
            .await,
        Err(ReadError::Native(NativeReadError::ResourceBudget))
    ));
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn aggregate_record_budget_accepts_exact_page_and_splits_plus_one() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    seed_aggregate_budget_records(&fixture).await?;
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let exact_query = reader.prepare(crate::QuerySpec {
        text: Some("page-eq".to_owned()),
        ..crate::QuerySpec::default()
    })?;
    let plus_query = reader.prepare(crate::QuerySpec {
        text: Some("page-plus".to_owned()),
        ..crate::QuerySpec::default()
    })?;
    let directory = tempfile::tempdir()?;
    let options = ExportOptions {
        projection: ExportProjection::Records,
        max_record_bytes: 4_096,
        ..ExportOptions::default()
    };
    let mut exact_chunks = 0_usize;
    let exact_summary = super::run::export_with_detail_hook(
        &super::run::ExportSource::new(&reader, &exact_query, &options, &CancellationToken::new()),
        &directory.path().join("page-equal.cborseq"),
        || exact_chunks = exact_chunks.saturating_add(1),
    )
    .await?;
    assert_eq!(exact_summary.rows, 2);
    assert_eq!(exact_chunks, 1);
    let mut plus_chunks = 0_usize;
    let plus_summary = super::run::export_with_detail_hook(
        &super::run::ExportSource::new(&reader, &plus_query, &options, &CancellationToken::new()),
        &directory.path().join("page-plus.cborseq"),
        || plus_chunks = plus_chunks.saturating_add(1),
    )
    .await?;
    assert_eq!(plus_summary.rows, 3);
    assert_eq!(plus_chunks, 2);
    reader.close().await;
    fixture.finish().await
}

async fn seed_aggregate_budget_records(fixture: &support::Fixture) -> TestResult {
    let exact_records = [
        ("page-eq-a", padding_for_retained_bytes("page-eq-a", 4_096)?),
        ("page-eq-b", padding_for_retained_bytes("page-eq-b", 4_096)?),
    ];
    let plus_records = [
        (
            "page-plus-a",
            padding_for_retained_bytes("page-plus-a", 2_731)?,
        ),
        (
            "page-plus-b",
            padding_for_retained_bytes("page-plus-b", 2_731)?,
        ),
        (
            "page-plus-c",
            padding_for_retained_bytes("page-plus-c", 2_731)?,
        ),
    ];
    fixture
        .commit_with_records(
            "page-equal",
            "111111111111",
            "us-east-1",
            0,
            &exact_records,
            10,
        )
        .await?;
    fixture
        .commit_with_records(
            "page-plus",
            "111111111111",
            "us-east-1",
            0,
            &plus_records,
            10,
        )
        .await?;
    for (id, _) in exact_records {
        assert_eq!(retained_bytes(fixture, id).await?, 4_096);
    }
    for (id, _) in plus_records {
        assert_eq!(retained_bytes(fixture, id).await?, 2_731);
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_records_reject_an_oversized_singleton() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    fixture
        .commit_with_padding(
            "oversized",
            "111111111111",
            "us-east-1",
            0,
            &["too-large"],
            10,
            5_000,
        )
        .await?;
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let query = reader.prepare(crate::QuerySpec::default())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("oversized.cborseq");
    let result = reader
        .export(
            &query,
            &output,
            ExportOptions {
                projection: ExportProjection::Records,
                max_record_bytes: 4_096,
                ..ExportOptions::default()
            },
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        result,
        Err(ReadError::Native(NativeReadError::ResourceBudget))
    ));
    assert!(!output.exists());
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn live_detail_cancel_preserves_checkpoint_and_resume_discards_tail() -> TestResult {
    let fixture = support::Fixture::empty().await?;
    fixture
        .commit_with_records("mixed", "111111111111", "us-east-1", 0, &LIVE_ROWS, 10)
        .await?;
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let query = reader.prepare(crate::QuerySpec::default())?;
    let page = crate::PageBudget {
        max_rows: 8,
        max_bytes: 4_096,
    };
    let first_page = reader
        .live_page(&query, None, page, &CancellationToken::new())
        .await?;
    assert_eq!(first_page.rows.len(), 8);
    let expected_next = first_page
        .next
        .as_ref()
        .ok_or("expected another live page")?
        .as_str()
        .to_owned();
    let options = ExportOptions {
        mode: ExportMode::Live,
        projection: ExportProjection::Records,
        page,
        max_record_bytes: 1_048_576,
        ..ExportOptions::default()
    };
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("live-records.cborseq");
    assert_live_detail_cancel_resume(&reader, &query, &output, options, &expected_next).await?;
    reader.close().await;
    fixture.finish().await
}

async fn assert_live_detail_cancel_resume(
    reader: &crate::Reader,
    query: &crate::Query,
    output: &std::path::Path,
    options: ExportOptions,
    expected_next: &str,
) -> TestResult {
    cancel_live_after_first_page(reader, query, output, options).await?;
    let paths = Paths::new(output).await?;
    let before = Checkpoint::read(&paths).await?;
    assert_eq!(before.rows, 8);
    assert_eq!(before.next.as_deref(), Some(expected_next));
    let cancel = CancellationToken::new();
    let mut chunks = 0_usize;
    let result = super::run::export_with_detail_hook(
        &super::run::ExportSource::new(
            reader,
            query,
            &ExportOptions {
                resume: true,
                ..options
            },
            &cancel,
        ),
        output,
        || {
            chunks = chunks.saturating_add(1);
            cancel.cancel();
        },
    )
    .await;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert_eq!(chunks, 1);
    let after = Checkpoint::read(&paths).await?;
    assert_checkpoint_equal(&before, &after);
    assert_partial_tail(&paths, &before).await?;
    resume_live_export(reader, query, output, options).await
}

async fn resume_live_export(
    reader: &crate::Reader,
    query: &crate::Query,
    output: &std::path::Path,
    options: ExportOptions,
) -> TestResult {
    let summary = reader
        .export(
            query,
            output,
            ExportOptions {
                resume: true,
                ..options
            },
            &CancellationToken::new(),
        )
        .await?;
    assert_export_rows(output, &summary, &LIVE_ROWS, 10).await
}

async fn cancel_live_after_first_page(
    reader: &crate::Reader,
    query: &crate::Query,
    output: &std::path::Path,
    options: ExportOptions,
) -> TestResult {
    let cancel = CancellationToken::new();
    let mut pages = 0_usize;
    let result = super::run::export_with_page_hook(
        &super::run::ExportSource::new(reader, query, &options, &cancel),
        output,
        || {
            pages = pages.saturating_add(1);
            cancel.cancel();
        },
    )
    .await;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert_eq!(pages, 1);
    Ok(())
}

fn assert_checkpoint_equal(before: &Checkpoint, after: &Checkpoint) {
    assert_eq!(before.version, after.version);
    assert_eq!(before.output, after.output);
    assert_eq!(before.query, after.query);
    assert_eq!(before.contract, after.contract);
    assert_eq!(before.catalog_digest, after.catalog_digest);
    assert_eq!(before.projection, after.projection);
    assert_eq!(before.bytes, after.bytes);
    assert_eq!(before.rows, after.rows);
    assert_eq!(before.sha256, after.sha256);
    assert_eq!(before.next, after.next);
    assert_eq!(before.complete, after.complete);
}

async fn assert_partial_tail(paths: &Paths, checkpoint: &Checkpoint) -> TestResult {
    let bytes = tokio::fs::read(paths.partial()).await?;
    assert!(u64::try_from(bytes.len())? > checkpoint.bytes);
    let prefix_len = usize::try_from(checkpoint.bytes)?;
    let prefix = bytes.get(..prefix_len).ok_or("checkpoint prefix")?;
    assert_eq!(
        base16ct::lower::encode_string(&Sha256::digest(prefix)),
        checkpoint.sha256
    );
    let committed = decode_sequence(prefix)?;
    assert_eq!(committed.len(), 9);
    let partial = decode_sequence(&bytes)?;
    assert_eq!(partial.len(), 13);
    let tail_ids = ["i-large", "j-large", "k-large", "l-large"];
    for (value, id) in partial.iter().skip(9).zip(tail_ids) {
        assert_eq!(
            value.get("id").and_then(serde_json::Value::as_str),
            Some(id)
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn cancellation_after_a_page_cleans_snapshot_and_keeps_live_checkpoint() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = crate::Reader::open(fixture.url(), crate::ReaderOptions::default()).await?;
    let query = reader.prepare(crate::QuerySpec::default())?;
    let directory = tempfile::tempdir()?;
    for mode in [ExportMode::Snapshot, ExportMode::Live] {
        let output = directory.path().join(format!("{mode:?}.cborseq"));
        cancel_after_first_page(&reader, &query, &output, mode).await?;
    }
    reader.close().await;
    fixture.finish().await
}

async fn cancel_after_first_page(
    reader: &crate::Reader,
    query: &crate::Query,
    output: &std::path::Path,
    mode: ExportMode,
) -> TestResult {
    let cancel = CancellationToken::new();
    let mut pages = 0_u32;
    let result = super::run::export_with_page_hook(
        &super::run::ExportSource::new(
            reader,
            query,
            &ExportOptions {
                mode,
                page: crate::PageBudget {
                    max_rows: 2,
                    ..crate::PageBudget::default()
                },
                ..ExportOptions::default()
            },
            &cancel,
        ),
        output,
        || {
            pages = pages.saturating_add(1);
            cancel.cancel();
        },
    )
    .await;
    assert!(matches!(result, Err(ReadError::Cancelled)));
    assert_eq!(pages, 1);
    if mode == ExportMode::Snapshot {
        assert!(!output.exists());
        assert!(!output.with_extension("cborseq.partial").exists());
        for entry in std::fs::read_dir(output.parent().ok_or("output parent")?)? {
            assert!(
                !entry?
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".inventory-snapshot-")
            );
        }
        return Ok(());
    }
    assert_live_checkpoint_resumes(reader, query, output).await
}

async fn assert_live_checkpoint_resumes(
    reader: &crate::Reader,
    query: &crate::Query,
    output: &std::path::Path,
) -> TestResult {
    let paths = Paths::new(output).await?;
    assert!(!paths.output.exists());
    assert!(paths.partial().exists());
    let checkpoint = Checkpoint::read(&paths).await?;
    assert_eq!(checkpoint.rows, 2);
    assert!(!checkpoint.complete);
    let summary = reader
        .export(
            query,
            output,
            ExportOptions {
                mode: ExportMode::Live,
                resume: true,
                page: crate::PageBudget {
                    max_rows: 2,
                    ..crate::PageBudget::default()
                },
                ..ExportOptions::default()
            },
            &CancellationToken::new(),
        )
        .await?;
    let raw = tokio::fs::read(output).await?;
    assert_eq!(summary.rows, 4);
    assert_eq!(summary.bytes, u64::try_from(raw.len())?);
    assert_eq!(
        summary.sha256,
        base16ct::lower::encode_string(&Sha256::digest(&raw))
    );
    Ok(())
}

#[tokio::test]
async fn publication_never_overwrites_an_existing_destination() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let lock = paths.lock().await?;
    let mut writer = Writer::create(&mut paths, ExportOptions::default()).await?;
    writer.item(&true, true, &CancellationToken::new()).await?;
    writer.synchronize().await?;
    drop(writer);
    tokio::fs::write(&paths.output, b"user data").await?;
    let output = paths.output.clone();
    let staging = paths.partial().to_owned();
    assert!(matches!(
        paths.publish(lock).await,
        Err(ReadError::OutputExists)
    ));
    assert_eq!(tokio::fs::read(output).await?, b"user data");
    assert!(!staging.exists());
    Ok(())
}

#[tokio::test]
async fn output_lock_rejects_simultaneous_owners_and_reopens_after_drop() -> TestResult {
    let directory = tempfile::tempdir()?;
    let paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let owner = paths.lock().await?;
    assert!(matches!(paths.lock().await, Err(ReadError::OutputExists)));
    drop(owner);
    let _next_owner = paths.lock().await?;
    Ok(())
}

#[tokio::test]
async fn existing_output_is_checked_under_the_output_lock() -> TestResult {
    let directory = tempfile::tempdir()?;
    let paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let lock_path = super::files::suffix(&paths.output, ".lock");
    tokio::fs::write(&paths.output, b"existing artifact").await?;
    assert!(!lock_path.exists());

    assert!(matches!(
        paths.lock_unpublished().await,
        Err(ReadError::OutputExists)
    ));
    assert!(
        lock_path.is_file(),
        "export must acquire before checking output"
    );
    let _fresh_lock = paths.lock().await?;
    assert_eq!(tokio::fs::read(&paths.output).await?, b"existing artifact");
    assert!(!paths.partial().exists() && !paths.checkpoint.exists());
    Ok(())
}

#[tokio::test]
async fn dropping_a_snapshot_discards_only_its_own_staging_file() -> TestResult {
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("export.cborseq");
    let unrelated = output.with_extension("cborseq.partial");
    tokio::fs::write(&unrelated, b"unrelated data").await?;
    let abandoned = {
        let mut paths = Paths::new(&output).await?;
        let _lock = paths.lock().await?;
        let mut writer = Writer::create(&mut paths, ExportOptions::default()).await?;
        writer.item(&true, true, &CancellationToken::new()).await?;
        assert!(paths.partial().exists());
        paths.partial().to_owned()
    };

    assert!(!abandoned.exists());
    assert!(!output.exists());
    assert_eq!(tokio::fs::read(&unrelated).await?, b"unrelated data");
    let mut paths = Paths::new(&output).await?;
    let lock = paths.lock().await?;
    let mut writer = Writer::create(&mut paths, ExportOptions::default()).await?;
    writer.item(&false, true, &CancellationToken::new()).await?;
    writer.synchronize().await?;
    drop(writer);
    paths.publish(lock).await?;
    assert_eq!(tokio::fs::read(&output).await?, &[0xf4]);
    assert_eq!(tokio::fs::read(&unrelated).await?, b"unrelated data");
    Ok(())
}

#[tokio::test]
async fn live_checkpoint_verifies_prefix_and_discards_uncommitted_tail() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let options = ExportOptions {
        mode: ExportMode::Live,
        ..ExportOptions::default()
    };
    let mut writer = Writer::create(&mut paths, options).await?;
    writer
        .item(
            &serde_json::json!({"row":1}),
            true,
            &CancellationToken::new(),
        )
        .await?;
    writer.synchronize().await?;
    let checkpoint = Checkpoint {
        version: 2,
        output: paths.identity.clone(),
        query: Query::new(QuerySpec::default())?.fingerprint().into(),
        contract: "a".repeat(64),
        catalog_digest: "b".repeat(64),
        projection: ExportProjection::Headers,
        bytes: writer.bytes,
        rows: writer.rows,
        sha256: writer.sha256(),
        next: None,
        complete: true,
    };
    checkpoint.persist(&paths).await?;
    writer
        .item(
            &serde_json::json!({"uncommitted":2}),
            true,
            &CancellationToken::new(),
        )
        .await?;
    writer.synchronize().await?;
    drop(writer);
    assert!(tokio::fs::metadata(paths.partial()).await?.len() > checkpoint.bytes);
    let resumed = Writer::resume(
        &paths,
        &Checkpoint::read(&paths).await?,
        options,
        &CancellationToken::new(),
    )
    .await?;
    assert_eq!(resumed.bytes, checkpoint.bytes);
    assert_eq!(resumed.rows, 1);
    assert_eq!(resumed.sha256(), checkpoint.sha256);
    assert_eq!(
        tokio::fs::metadata(paths.partial()).await?.len(),
        checkpoint.bytes
    );
    drop(resumed);
    tokio::fs::write(paths.partial(), b"corrupted bytes with sufficient length").await?;
    assert!(matches!(
        Writer::resume(&paths, &checkpoint, options, &CancellationToken::new()).await,
        Err(ReadError::Checkpoint)
    ));
    Ok(())
}

#[tokio::test]
async fn writer_rejects_rows_and_bytes_before_accepting_an_extra_line() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let options = ExportOptions {
        max_rows: 1,
        max_bytes: 1024,
        ..ExportOptions::default()
    };
    let mut writer = Writer::create(&mut paths, options).await?;
    let cancel = CancellationToken::new();
    assert!(matches!(
        writer.item(&"\\0".repeat(2000), true, &cancel).await,
        Err(ReadError::ExportBudget("byte"))
    ));
    assert_eq!(writer.rows, 0);
    assert_eq!(writer.bytes, 0);
    writer.item(&true, true, &cancel).await?;
    assert!(matches!(
        writer.item(&false, true, &cancel).await,
        Err(ReadError::ExportBudget("row"))
    ));
    assert_eq!(writer.rows, 1);
    Ok(())
}

#[tokio::test]
async fn exact_export_byte_budget_accepts_exact_sequence_boundary() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    let lock = paths.lock().await?;
    let options = ExportOptions {
        max_bytes: 1024,
        ..ExportOptions::default()
    }
    .validate()?;
    let mut writer = Writer::create(&mut paths, options).await?;
    let cancel = CancellationToken::new();
    let exact = "a".repeat(1022);
    let mut encoded = Vec::new();
    ciborium::ser::into_writer(&exact, &mut encoded)?;
    let exact_limit = u64::try_from(encoded.len())?;
    let empty_hash = writer.sha256();
    assert!(matches!(
        writer.item(&exact, true, &cancel).await,
        Err(ReadError::ExportBudget("byte"))
    ));
    assert_eq!((writer.bytes, writer.rows), (0, 0));
    assert_eq!(writer.sha256(), empty_hash);
    drop(writer);
    let inner_options = ExportOptions {
        max_bytes: exact_limit,
        ..options
    };
    let mut resolved_writer = Writer::create(&mut paths, inner_options).await?;
    resolved_writer.item(&exact, true, &cancel).await?;
    assert_eq!(
        (resolved_writer.bytes, resolved_writer.rows),
        (exact_limit, 1)
    );
    let exact_hash = resolved_writer.sha256();
    assert!(matches!(
        resolved_writer.item(&false, false, &cancel).await,
        Err(ReadError::ExportBudget("byte"))
    ));
    assert_eq!(
        (resolved_writer.bytes, resolved_writer.rows),
        (exact_limit, 1)
    );
    assert_eq!(resolved_writer.sha256(), exact_hash);
    resolved_writer.synchronize().await?;
    drop(resolved_writer);
    let output = paths.output.clone();
    paths.publish(lock).await?;
    let actual = tokio::fs::read(output).await?;
    assert_eq!(actual, encoded);
    assert_eq!(
        base16ct::lower::encode_string(&Sha256::digest(&actual)),
        exact_hash
    );
    Ok(())
}

#[tokio::test]
async fn checkpoint_size_and_unknown_fields_are_rejected() -> TestResult {
    let directory = tempfile::tempdir()?;
    let paths = Paths::new(&directory.path().join("export.cborseq")).await?;
    tokio::fs::write(&paths.checkpoint, vec![b'x'; 65_537]).await?;
    assert!(matches!(
        Checkpoint::read(&paths).await,
        Err(ReadError::Checkpoint)
    ));
    let mut malformed = Vec::new();
    ciborium::ser::into_writer(&serde_json::json!({"unexpected": true}), &mut malformed)?;
    tokio::fs::write(&paths.checkpoint, malformed).await?;
    assert!(matches!(
        Checkpoint::read(&paths).await,
        Err(ReadError::Checkpoint)
    ));
    let checkpoint = Checkpoint {
        version: 2,
        output: paths.identity.clone(),
        query: Query::new(QuerySpec::default())?.fingerprint().into(),
        contract: "a".repeat(64),
        catalog_digest: "b".repeat(64),
        projection: ExportProjection::Headers,
        bytes: 1,
        rows: 1,
        sha256: "c".repeat(64),
        next: None,
        complete: true,
    };
    let mut checkpoint_bytes = Vec::new();
    ciborium::ser::into_writer(&checkpoint, &mut checkpoint_bytes)?;
    let mut repeated_bytes = Vec::new();
    ciborium::ser::into_writer(&checkpoint, &mut repeated_bytes)?;
    assert_eq!(checkpoint_bytes, repeated_bytes);
    tokio::fs::write(&paths.checkpoint, &checkpoint_bytes).await?;
    assert_eq!(Checkpoint::read(&paths).await?.rows, 1);
    let mut indefinite = vec![0xbf];
    indefinite.extend_from_slice(checkpoint_bytes.get(1..).ok_or("checkpoint header")?);
    indefinite.push(0xff);
    tokio::fs::write(&paths.checkpoint, indefinite).await?;
    assert!(matches!(
        Checkpoint::read(&paths).await,
        Err(ReadError::Checkpoint)
    ));
    let truncated_len = checkpoint_bytes
        .len()
        .checked_sub(1)
        .ok_or("empty checkpoint")?;
    let truncated = checkpoint_bytes
        .get(..truncated_len)
        .ok_or("truncated checkpoint")?
        .to_vec();
    tokio::fs::write(&paths.checkpoint, truncated).await?;
    assert!(matches!(
        Checkpoint::read(&paths).await,
        Err(ReadError::Checkpoint)
    ));
    let mut with_trailing = checkpoint_bytes;
    with_trailing.push(0);
    tokio::fs::write(&paths.checkpoint, with_trailing).await?;
    assert!(matches!(
        Checkpoint::read(&paths).await,
        Err(ReadError::Checkpoint)
    ));
    Ok(())
}

use super::*;
use crate::QuerySpec;
use crate::native::NativeReadError;
use crate::export::{checkpoint::Checkpoint, files::Paths, writer::Writer};
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn std::error::Error>>;
use crate::postgres_support as support;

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
        &reader,
        &query,
        &cancelled_output,
        options,
        &cancel,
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

async fn assert_split_records(
    output: &std::path::Path,
    summary: &ExportSummary,
) -> TestResult {
    assert_eq!(summary.rows, 3);
    let raw = tokio::fs::read(output).await?;
    assert_eq!(summary.bytes, u64::try_from(raw.len())?);
    assert_eq!(
        summary.sha256,
        base16ct::lower::encode_string(&Sha256::digest(&raw))
    );
    let mut input = std::io::Cursor::new(raw.as_slice());
    let mut values = Vec::<serde_json::Value>::new();
    while input.position() < u64::try_from(raw.len())? {
        values.push(ciborium::de::from_reader(&mut input)?);
    }
    assert_eq!(values.len(), 4);
    for (value, id) in values.iter().skip(1).zip(["record-a", "record-b", "record-c"]) {
        assert_eq!(value.get("id").and_then(serde_json::Value::as_str), Some(id));
        let record = support::record_with_padding(id, 10, 3_500)?;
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
        reader,
        query,
        output,
        ExportOptions {
            mode,
            page: crate::PageBudget {
                max_rows: 2,
                ..crate::PageBudget::default()
            },
            ..ExportOptions::default()
        },
        &cancel,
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
    let options = ExportOptions {
        max_bytes: exact_limit,
        ..options
    };
    let mut writer = Writer::create(&mut paths, options).await?;
    writer.item(&exact, true, &cancel).await?;
    assert_eq!((writer.bytes, writer.rows), (exact_limit, 1));
    let exact_hash = writer.sha256();
    assert!(matches!(
        writer.item(&false, false, &cancel).await,
        Err(ReadError::ExportBudget("byte"))
    ));
    assert_eq!((writer.bytes, writer.rows), (exact_limit, 1));
    assert_eq!(writer.sha256(), exact_hash);
    writer.synchronize().await?;
    drop(writer);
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

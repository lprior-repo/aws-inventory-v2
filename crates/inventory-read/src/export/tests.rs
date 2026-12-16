use super::*;
use crate::QuerySpec;
use crate::export::{checkpoint::Checkpoint, files::Paths, writer::Writer};
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn std::error::Error>>;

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
    assert!(lock_path.is_file(), "export must acquire before checking output");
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
    let mut checkpoint_bytes = Vec::new();
    ciborium::ser::into_writer(
        &Checkpoint {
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
        },
        &mut checkpoint_bytes,
    )?;
    checkpoint_bytes.push(0);
    tokio::fs::write(&paths.checkpoint, checkpoint_bytes).await?;
    assert!(matches!(Checkpoint::read(&paths).await, Err(ReadError::Checkpoint)));
    Ok(())
}

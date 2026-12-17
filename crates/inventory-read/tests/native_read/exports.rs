use crate::*;
use inventory_read::{ExportMode, ExportOptions, ExportProjection, ReadError};
use sha2::{Digest, Sha256};

async fn sequence(path: &std::path::Path) -> TestResult<Vec<serde_json::Value>> {
    let bytes = tokio::fs::read(path).await?;
    let mut input = std::io::Cursor::new(bytes.as_slice());
    let mut values = Vec::new();
    while input.position() < u64::try_from(bytes.len())? {
        values.push(ciborium::de::from_reader(&mut input)?);
    }
    Ok(values)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_snapshot_export_is_atomic_sorted_and_content_verified() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("headers.cborseq");
    // Fleet account exports run on a multithreaded executor.
    fn require_send<F: Send>(future: F) -> F {
        future
    }
    let summary = require_send(reader.export(
        &query,
        &output,
        ExportOptions {
            page: page_size(2),
            ..ExportOptions::default()
        },
        &CancellationToken::new(),
    ))
    .await?;
    assert_eq!(summary.rows, 4);
    assert_eq!(summary.mode, ExportMode::Snapshot);
    assert!(!summary.resumed);
    let raw = tokio::fs::read(&output).await?;
    assert_eq!(summary.bytes, u64::try_from(raw.len())?);
    assert_eq!(
        summary.sha256,
        base16ct::lower::encode_string(&Sha256::digest(&raw))
    );
    let values = sequence(&output).await?;
    assert_eq!(values.len(), 5);
    assert_eq!(
        values
            .first()
            .and_then(|value| value.get("version"))
            .and_then(serde_json::Value::as_u64),
        Some(2)
    );
    assert_eq!(
        values
            .first()
            .and_then(|value| value.get("mode"))
            .and_then(serde_json::Value::as_str),
        Some("snapshot")
    );
    let expected_rows = [
        ("111111111111", "global", "AWS::Example::Kind0", 10_i64),
        ("111111111111", "us-east-1", "AWS::Example::Kind0", 20),
        ("222222222222", "eu-west-1", "AWS::Example::Kind0", 30),
        ("222222222222", "us-west-2", "AWS::Example::Kind1", 40),
    ];
    for (row, (account, region, kind, observed_at)) in values.iter().skip(1).zip(expected_rows) {
        assert_eq!(
            row.get("account").and_then(serde_json::Value::as_str),
            Some(account)
        );
        assert_eq!(
            row.get("region").and_then(serde_json::Value::as_str),
            Some(region)
        );
        assert_eq!(
            row.get("kind").and_then(serde_json::Value::as_str),
            Some(kind)
        );
        assert_eq!(
            row.get("id").and_then(serde_json::Value::as_str),
            Some("shared")
        );
        assert_eq!(row.get("name"), Some(&serde_json::Value::Null));
        assert_eq!(
            row.get("first_seen_ms").and_then(serde_json::Value::as_i64),
            Some(observed_at)
        );
        assert_eq!(
            row.get("last_changed_ms")
                .and_then(serde_json::Value::as_i64),
            Some(observed_at)
        );
        let record = support::record("shared", observed_at)?;
        let expected_hash = record.content_hash(&inventory_core::record::Exclusions::none())?;
        let expected_hash = base16ct::lower::encode_string(expected_hash.as_bytes());
        assert_eq!(
            row.get("content_hash").and_then(serde_json::Value::as_str),
            Some(expected_hash.as_str())
        );
    }
    assert!(
        values
            .iter()
            .skip(1)
            .all(|row| row.get("record_cbor_hex").is_none() && row.get("tags").is_none())
    );
    assert!(!output.with_extension("cborseq.partial").exists());
    assert!(matches!(
        reader
            .export(
                &query,
                &output,
                ExportOptions::default(),
                &CancellationToken::new()
            )
            .await,
        Err(ReadError::OutputExists)
    ));
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_record_export_batches_kinds_and_preserves_exact_record_bytes() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("records.cborseq");
    let summary = reader
        .export(
            &query,
            &output,
            ExportOptions {
                projection: ExportProjection::Records,
                ..ExportOptions::default()
            },
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(summary.rows, 4);
    let values = sequence(&output).await?;
    for row in values.iter().skip(1) {
        let encoded = row
            .get("record_cbor_hex")
            .and_then(serde_json::Value::as_str)
            .ok_or("record")?;
        let record =
            inventory_core::record::Record::from_bytes(base16ct::lower::decode_vec(encoded)?)?;
        let at = row
            .get("last_changed_ms")
            .and_then(serde_json::Value::as_i64)
            .ok_or("time")?;
        assert_eq!(record, support::record("shared", at)?);
        assert_eq!(
            row.get("tags_truncated")
                .and_then(serde_json::Value::as_bool),
            Some(false)
        );
    }
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_live_export_resumes_a_durable_checkpoint_and_observes_later_changes() -> TestResult
{
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("live.cborseq");
    let options = ExportOptions {
        mode: ExportMode::Live,
        page: page_size(2),
        max_rows: 2,
        ..ExportOptions::default()
    };
    assert!(matches!(
        reader
            .export(&query, &output, options, &CancellationToken::new())
            .await,
        Err(ReadError::ExportBudget("row"))
    ));
    assert!(!output.exists());
    let checkpoint = output.with_extension("cborseq.checkpoint.cbor");
    let checkpoint_bytes = tokio::fs::read(&checkpoint).await?;
    let saved: serde_json::Value = ciborium::de::from_reader(checkpoint_bytes.as_slice())?;
    assert_eq!(
        saved.get("rows").and_then(serde_json::Value::as_u64),
        Some(2)
    );
    fixture
        .commit("later", "333333333333", "global", 0, &["later"], 50)
        .await?;
    sqlx::query(
        "UPDATE inventory.resources SET name='after checkpoint' WHERE account='222222222222'",
    )
    .execute(&fixture.pool)
    .await?;
    let summary = reader
        .export(
            &query,
            &output,
            ExportOptions {
                max_rows: 10,
                resume: true,
                ..options
            },
            &CancellationToken::new(),
        )
        .await?;
    assert!(summary.resumed);
    assert_eq!(summary.rows, 5);
    let raw = tokio::fs::read(&output).await?;
    assert_eq!(summary.bytes, u64::try_from(raw.len())?);
    assert_eq!(
        summary.sha256,
        base16ct::lower::encode_string(&Sha256::digest(&raw))
    );
    let records = sequence(&output).await?;
    assert_eq!(records.len(), 6);
    assert_eq!(
        records
            .iter()
            .filter(|row| row.get("name").and_then(serde_json::Value::as_str)
                == Some("after checkpoint"))
            .count(),
        2
    );
    assert!(!checkpoint.exists());
    assert!(!output.with_extension("cborseq.partial").exists());
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_resume_rejects_changed_query_projection_and_corrupted_prefix() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("live.cborseq");
    let options = ExportOptions {
        mode: ExportMode::Live,
        page: page_size(2),
        max_rows: 2,
        ..ExportOptions::default()
    };
    assert!(
        reader
            .export(&query, &output, options, &CancellationToken::new())
            .await
            .is_err()
    );
    let resume = ExportOptions {
        max_rows: 10,
        resume: true,
        ..options
    };
    let checkpoint = output.with_extension("cborseq.checkpoint.cbor");
    let original = tokio::fs::read(&checkpoint).await?;
    let mut decoded: ciborium::Value = ciborium::de::from_reader(original.as_slice())?;
    let Some(fields) = decoded.as_map_mut() else {
        return Err(std::io::Error::other("checkpoint is not a CBOR map").into());
    };
    fields.reverse();
    let mut reordered = Vec::new();
    ciborium::ser::into_writer(&decoded, &mut reordered)?;
    assert_ne!(original, reordered);
    let mut trailing = original.clone();
    trailing.push(0xf6);
    for tampered in [&reordered, &trailing] {
        tokio::fs::write(&checkpoint, tampered).await?;
        assert!(matches!(
            reader
                .export(&query, &output, resume, &CancellationToken::new())
                .await,
            Err(ReadError::Checkpoint)
        ));
        assert_eq!(tokio::fs::read(&checkpoint).await?.as_slice(), tampered);
        assert!(!output.exists());
    }
    tokio::fs::write(&checkpoint, original).await?;
    let changed = reader.prepare(QuerySpec {
        account: Some("222222222222".into()),
        ..all()
    })?;
    assert!(matches!(
        reader
            .export(&changed, &output, resume, &CancellationToken::new())
            .await,
        Err(ReadError::Checkpoint)
    ));
    assert!(matches!(
        reader
            .export(
                &query,
                &output,
                ExportOptions {
                    projection: ExportProjection::Records,
                    ..resume
                },
                &CancellationToken::new()
            )
            .await,
        Err(ReadError::Checkpoint)
    ));
    let partial = output.with_extension("cborseq.partial");
    let bytes = tokio::fs::read(&partial).await?;
    let corrupted = vec![b'x'; bytes.len()];
    tokio::fs::write(&partial, &corrupted).await?;
    assert!(matches!(
        reader
            .export(&query, &output, resume, &CancellationToken::new())
            .await,
        Err(ReadError::Checkpoint)
    ));
    assert_eq!(tokio::fs::read(&partial).await?, corrupted);
    assert!(!output.exists());
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_failed_snapshot_discards_only_its_owned_partial() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("snapshot.cborseq");
    let options = ExportOptions {
        page: page_size(2),
        max_rows: 2,
        ..ExportOptions::default()
    };
    assert!(matches!(
        reader
            .export(&query, &output, options, &CancellationToken::new())
            .await,
        Err(ReadError::ExportBudget("row"))
    ));
    let partial = output.with_extension("cborseq.partial");
    assert!(!output.exists());
    assert!(!partial.exists());
    tokio::fs::write(&partial, b"unrelated existing data").await?;
    assert!(matches!(
        reader
            .export(&query, &output, options, &CancellationToken::new())
            .await,
        Err(ReadError::ExportBudget("row"))
    ));
    assert_eq!(tokio::fs::read(&partial).await?, b"unrelated existing data");
    assert!(!output.exists());
    let mut files = tokio::fs::read_dir(directory.path()).await?;
    while let Some(file) = files.next_entry().await? {
        assert!(
            !file
                .file_name()
                .to_string_lossy()
                .starts_with(".inventory-snapshot-")
        );
    }
    reader.close().await;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; run through tooling/with-postgres.sh"]
async fn native_export_precancel_and_snapshot_resume_create_no_artifacts() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let reader = reader(&fixture).await?;
    let query = reader.prepare(all())?;
    let directory = tempfile::tempdir()?;
    let output = directory.path().join("cancelled.cborseq");
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        reader
            .export(&query, &output, ExportOptions::default(), &cancel)
            .await,
        Err(ReadError::Cancelled)
    ));
    assert!(matches!(
        reader
            .export(
                &query,
                &output,
                ExportOptions {
                    resume: true,
                    ..ExportOptions::default()
                },
                &CancellationToken::new()
            )
            .await,
        Err(ReadError::ExportOptions(_))
    ));
    assert_eq!(std::fs::read_dir(directory.path())?.count(), 0);
    reader.close().await;
    fixture.finish().await
}

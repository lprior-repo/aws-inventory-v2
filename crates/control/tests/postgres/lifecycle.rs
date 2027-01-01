#![allow(clippy::panic_in_result_fn)]

use super::support::{Fixture, IsolatedDatabase, TestResult};
use inventory_control::{
    Contract, ControlStore, Error, Id, JobState, Options, OptionsSpec, Report, ReportFormat,
    ServiceName,
};
use sha2::Digest;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn queued_cancellation_is_terminal_without_ever_being_claimed() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let cancelled = fixture.store.cancel(&lease, &job.id).await?;
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert_eq!(cancelled.attempt, 0);
    assert!(fixture.store.claim(&lease).await?.is_none());
    let again = fixture.store.cancel(&lease, &job.id).await?;
    assert_eq!(again.finished_ms, cancelled.finished_ms);
    assert_eq!(fixture.store.events(0, 64).await?.0.len(), 2);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn released_owner_still_reports_running_until_recovery_requeues() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim missing")?;
    assert_eq!(claim.job.id, job.id);
    let running = fixture.store.status().await?;
    assert_eq!(
        (running.queued, running.running, running.retained),
        (0, 1, 1)
    );
    fixture.store.release(&lease).await?;
    let after_release = fixture.store.status().await?;
    assert_eq!(
        (
            after_release.queued,
            after_release.running,
            after_release.retained
        ),
        (0, 1, 1)
    );
    let replacement = fixture.store.acquire().await?;
    let recovered = fixture.store.status().await?;
    assert_eq!(
        (recovered.queued, recovered.running, recovered.retained),
        (1, 0, 1)
    );
    let next_claim = fixture
        .store
        .claim(&replacement)
        .await?
        .ok_or("requeued claim missing")?;
    assert_eq!(next_claim.job.id, job.id);
    assert_eq!(next_claim.job.attempt, 2);
    fixture
        .store
        .finish(&replacement, &next_claim, JobState::Complete, None, None)
        .await?;
    let finished = fixture.store.status().await?;
    assert_eq!(
        (finished.queued, finished.running, finished.retained),
        (0, 0, 1)
    );
    fixture.store.release(&replacement).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancel_before_completion_wins_and_completion_before_cancel_is_preserved() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    let report = Report::encode(&vec!["cancelled report payload".to_owned(); 32], 4096)?;
    fixture.store.cancel(&lease, &job.id).await?;
    assert!(fixture.store.cancellation_requested(&claim).await?);
    assert_eq!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, Some(&report))
            .await?
            .state,
        JobState::Cancelled
    );
    assert_eq!(fixture.store.status().await?.report_bytes, 0);
    assert!(matches!(
        fixture.store.report_header(&job.id).await,
        Err(Error::ReportUnavailable)
    ));
    let (resolved_job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let resolved_claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture
        .store
        .finish(&lease, &resolved_claim, JobState::Complete, None, None)
        .await?;
    assert_eq!(
        fixture.store.cancel(&lease, &resolved_job.id).await?.state,
        JobState::Complete
    );
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn oversized_cancelled_report_is_rejected_without_persisting_report_bytes() -> TestResult {
    let mut spec = OptionsSpec::default();
    spec.report_bytes = 1024;
    let fixture = Fixture::new(spec).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    let report = Report::encode(&"oversized".repeat(2048), 32_768)?;
    fixture.store.cancel(&lease, &job.id).await?;
    assert!(matches!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, Some(&report))
            .await,
        Err(Error::ReportLimit)
    ));
    assert_eq!(fixture.store.status().await?.report_bytes, 0);
    assert!(fixture.store.cancellation_requested(&claim).await?);
    assert_eq!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, None)
            .await?
            .state,
        JobState::Cancelled
    );
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reports_publish_with_completion_and_support_bounded_chunks() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    assert!(matches!(
        fixture.store.report_header(&job.id).await,
        Err(Error::ReportUnavailable)
    ));
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    let report = Report::encode(&vec!["abcdefgh".repeat(64); 1024], 1_048_576)?;
    let finished = fixture
        .store
        .finish(
            &lease,
            &claim,
            JobState::Partial,
            Some("partial_scopes"),
            Some(&report),
        )
        .await?;
    assert_eq!(
        usize::try_from(finished.report_bytes)?,
        report.bytes().len()
    );
    let header = fixture.store.report_header(&job.id).await?;
    assert_eq!(header.format, ReportFormat::Cbor);
    assert_eq!(header.bytes, finished.report_bytes);
    assert_eq!(header.sha256.len(), 64);
    let digest: String = sha2::Sha256::digest(report.bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(header.sha256, digest);
    let mut restored = Vec::new();
    let mut offset = 0_u32;
    while offset < header.bytes {
        let chunk = fixture.store.report_chunk(&job.id, offset, 4096).await?;
        assert!(!chunk.is_empty() && chunk.len() <= 4096);
        offset = offset
            .checked_add(u32::try_from(chunk.len())?)
            .ok_or("offset")?;
        restored.extend_from_slice(&chunk);
    }
    assert_eq!(restored, report.bytes());
    let decoded: Vec<String> = ciborium::from_reader(restored.as_slice())?;
    assert_eq!(decoded, vec!["abcdefgh".repeat(64); 1024]);
    assert!(
        fixture
            .store
            .report_chunk(&job.id, 0, 65_537)
            .await
            .is_err()
    );
    assert!(matches!(
        fixture
            .store
            .finish(&lease, &claim, JobState::Complete, None, None)
            .await,
        Err(Error::LeaseLost)
    ));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn legacy_json_report_converts_to_cbor_without_touching_stored_row() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let value = serde_json::json!({"account": "eu-1", "resources": 7, "complete": true});
    let legacy = serde_json::to_vec(&value)?;
    let hash: [u8; 32] = sha2::Sha256::digest(&legacy).into();
    sqlx::query("UPDATE inventory.fleet_control_jobs SET state=2,report=$3,report_hash=$4,report_bytes=$5,report_format=1,finished_ms=(extract(epoch FROM clock_timestamp())*1000)::bigint WHERE service=$1 AND id=$2")
        .bind(fixture.name.as_str())
        .bind(job.id.as_str())
        .bind(&legacy)
        .bind(hash.as_slice())
        .bind(i32::try_from(legacy.len())?)
        .execute(&fixture.pool)
        .await?;
    let header = fixture.store.report_header(&job.id).await?;
    assert_eq!(header.format, ReportFormat::Json);
    let converted = fixture
        .store
        .convert_legacy_report(&job.id, &header)
        .await?
        .ok_or("legacy row missing")?;
    assert_eq!(converted.header.format, ReportFormat::Cbor);
    let expected: String = sha2::Sha256::digest(&converted.bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(converted.header.sha256, expected);
    let decoded: serde_json::Value = ciborium::from_reader(converted.bytes.as_slice())?;
    assert_eq!(decoded, value);
    let stored: Vec<u8> = sqlx::query_scalar(
        "SELECT report FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2",
    )
    .bind(fixture.name.as_str())
    .bind(job.id.as_str())
    .fetch_one(&fixture.pool)
    .await?;
    assert_eq!(stored, legacy);
    let (stored_format, stored_hash, stored_bytes): (i16, Vec<u8>, i32) = sqlx::query_as("SELECT report_format, report_hash, report_bytes FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2")
        .bind(fixture.name.as_str())
        .bind(job.id.as_str())
        .fetch_one(&fixture.pool)
        .await?;
    assert_eq!(stored_format, 1);
    assert_eq!(stored_hash.as_slice(), hash.as_slice());
    assert_eq!(usize::try_from(stored_bytes)?, legacy.len());
    let again = fixture
        .store
        .convert_legacy_report(&job.id, &header)
        .await?
        .ok_or("legacy row missing")?;
    assert_eq!(again.bytes, converted.bytes);
    assert_eq!(again.header, converted.header);
    sqlx::query(
        "UPDATE inventory.fleet_control_jobs SET report_hash=$3 WHERE service=$1 AND id=$2",
    )
    .bind(fixture.name.as_str())
    .bind(job.id.as_str())
    .bind([9_u8; 32].as_slice())
    .execute(&fixture.pool)
    .await?;
    assert!(matches!(
        fixture.store.convert_legacy_report(&job.id, &header).await,
        Err(Error::Protocol(_))
    ));

    let cleared = sqlx::query(
        "UPDATE inventory.fleet_control_jobs SET report=NULL, report_hash=NULL, report_bytes=0 WHERE service=$1 AND id=$2",
    )
    .bind(fixture.name.as_str())
    .bind(job.id.as_str())
    .execute(&fixture.pool)
    .await?;
    assert_eq!(cleared.rows_affected(), 1);
    assert!(matches!(
        fixture.store.convert_legacy_report(&job.id, &header).await,
        Err(Error::ReportUnavailable)
    ));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn oversized_legacy_report_fails_closed() -> TestResult {
    let spec = OptionsSpec {
        report_bytes: 4096,
        ..OptionsSpec::default()
    };
    let fixture = Fixture::new(spec).await?;
    let lease = fixture.store.acquire().await?;
    let (job, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let value = serde_json::json!({"padding": "x".repeat(5000)});
    let legacy = serde_json::to_vec(&value)?;
    assert!(legacy.len() > 4096);
    let hash: [u8; 32] = sha2::Sha256::digest(&legacy).into();
    sqlx::query("UPDATE inventory.fleet_control_jobs SET state=2,report=$3,report_hash=$4,report_bytes=$5,report_format=1,finished_ms=(extract(epoch FROM clock_timestamp())*1000)::bigint WHERE service=$1 AND id=$2")
        .bind(fixture.name.as_str())
        .bind(job.id.as_str())
        .bind(&legacy)
        .bind(hash.as_slice())
        .bind(i32::try_from(legacy.len())?)
        .execute(&fixture.pool)
        .await?;
    let header = fixture.store.report_header(&job.id).await?;
    assert!(matches!(
        fixture.store.convert_legacy_report(&job.id, &header).await,
        Err(Error::ReportLimit)
    ));
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn initialize_migrates_pre_column_schema_additively() -> TestResult {
    let database = IsolatedDatabase::new().await?;
    let result = migrate_report_format(&database).await;
    database.finish().await?;
    result
}

async fn migrate_report_format(fixture: &IsolatedDatabase) -> TestResult {
    let name = ServiceName::parse("report-format-migration")?;
    let contract = Contract::new(&[1; 32], &[2; 32], 0, 1)?;
    let options = Options::new(OptionsSpec::default())?;
    let installed = ControlStore::open(&fixture.url, name.clone(), contract, options).await?;
    let lease = installed.acquire().await?;
    let (job, _) = installed.submit(&lease, &Id::new(), "").await?;
    installed.release(&lease).await?;
    installed.close().await;
    sqlx::query("ALTER TABLE inventory.fleet_control_jobs DROP CONSTRAINT IF EXISTS fleet_control_jobs_report_format")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("ALTER TABLE inventory.fleet_control_jobs DROP COLUMN IF EXISTS report_format")
        .execute(&fixture.pool)
        .await?;
    let store = ControlStore::open(&fixture.url, name.clone(), contract, options).await?;
    let format: i16 = sqlx::query_scalar(
        "SELECT report_format FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2",
    )
    .bind(name.as_str())
    .bind(job.id.as_str())
    .fetch_one(&fixture.pool)
    .await?;
    assert_eq!(format, 1);
    let resolved_lease = store.acquire().await?;
    let claim = store.claim(&resolved_lease).await?.ok_or("claim")?;
    let report = Report::encode(&["migrated"], 1024)?;
    store
        .finish(
            &resolved_lease,
            &claim,
            JobState::Complete,
            None,
            Some(&report),
        )
        .await?;
    let header = store.report_header(&job.id).await?;
    assert_eq!(header.format, ReportFormat::Cbor);
    assert_eq!(usize::try_from(header.bytes)?, report.bytes().len());
    store.release(&resolved_lease).await?;
    store.close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn prune_never_removes_pending_jobs_and_cascades_only_terminal_history() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let (first, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    fixture
        .store
        .finish(&lease, &claim, JobState::Complete, None, None)
        .await?;
    let (queued, _) = fixture.store.submit(&lease, &Id::new(), "").await?;
    assert_eq!(fixture.store.prune(&lease, i64::MAX, 64).await?, 1);
    assert!(matches!(
        fixture.store.job(&first.id).await,
        Err(Error::NotFound)
    ));
    assert_eq!(fixture.store.job(&queued.id).await?.state, JobState::Queued);
    assert_eq!(fixture.store.events(0, 64).await?.0.len(), 1);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn keyset_job_pages_have_no_duplicates_or_missing_tail() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let mut expected = Vec::new();
    for _ in 0..7 {
        expected.push(fixture.store.submit(&lease, &Id::new(), "").await?.0.id);
    }
    let mut ids = Vec::new();
    let mut cursor = 0;
    for _ in 0..4 {
        let (jobs, next) = fixture.store.jobs(cursor, 2).await?;
        for job in jobs {
            ids.push(job.id);
        }
        match next {
            Some(present_next) => cursor = present_next,
            None => break,
        }
    }
    assert_eq!(ids, expected);
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

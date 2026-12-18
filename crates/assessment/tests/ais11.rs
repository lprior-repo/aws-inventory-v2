use inventory_assessment::snapshot::s09::ScopeExportError;
use inventory_assessment::snapshot::s11::{
    AssessmentEvidenceError, EdgeFrame, FrameError, SnapshotReadError, StreamError,
    read_assessment_evidence,
};
use inventory_core::inventory::EdgeSource;
use inventory_read::pg::Database;
use std::error::Error;
use std::time::Duration;

#[path = "ais10/fixture.rs"]
mod fixture;

async fn persist_completed_sweep(
    fixture: &fixture::Fixture,
    sweep_id: &str,
) -> Result<(), Box<dyn Error>> {
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at,ended_at,completed) \
         VALUES($1,'111111111111','aws',1,1,1) \
         ON CONFLICT(sweep_id) DO UPDATE SET account=EXCLUDED.account,partition=EXCLUDED.partition, \
         started_at=EXCLUDED.started_at,ended_at=EXCLUDED.ended_at,completed=EXCLUDED.completed",
    )
    .bind(sweep_id)
    .execute(&fixture.pool)
    .await?;
    Ok(())
}

async fn insert_cycle(fixture: &fixture::Fixture) -> Result<(), Box<dyn Error>> {
    fixture
        .commit(
            "ais11-cycle",
            "111111111111",
            "us-east-1",
            0,
            &[
                fixture::plain("node-a", 0),
                fixture::plain("node-b", 0),
                fixture::plain("node-c", 0),
            ],
            1,
        )
        .await?;
    persist_completed_sweep(fixture, "ais11-cycle").await?;
    sqlx::query(
        r#"INSERT INTO inventory.edges VALUES
         ('111111111111','us-east-1','AWS::Example::Kind0','node-a',
          '111111111111','us-east-1','AWS::Example::Kind0','node-b','depends-on','model'),
         ('111111111111','us-east-1','AWS::Example::Kind0','node-b',
          '111111111111','us-east-1','AWS::Example::Kind0','node-c','contains','reviewed-rule'),
         ('111111111111','us-east-1','AWS::Example::Kind0','node-c',
          '111111111111','us-east-1','AWS::Example::Kind0','node-a','protects','inferred-exact'),
         ('111111111111','us-east-1','AWS::Example::Kind0','node-c',
          '111111111111','us-east-1','AWS::Example::Kind0','node-c','self-link','model')"#,
    )
    .execute(&fixture.pool)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail) VALUES ('ais11-cycle',$1,'complete',1,NULL)",
    )
    .bind(b"requested-scope".to_vec())
    .execute(&fixture.pool)
    .await?;
    fixture.pool.close().await;
    Ok(())
}

async fn wait_for_scope_read(pool: &sqlx::PgPool) -> Result<(), Box<dyn Error>> {
    for _ in 0..4096 {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE relation='inventory.scope_outcomes'::regclass AND mode='AccessShareLock' AND NOT granted AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))",
        )
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
    Err("scope outcome read never reached the locked relation".into())
}

fn assert_complete_statuses(frame: &EdgeFrame) -> Result<(), Box<dyn Error>> {
    let encoded = frame.encode_to_vec()?;
    assert_eq!(encoded.get(..4), Some(b"S11E".as_slice()));
    assert_eq!(encoded.get(21), Some(&0));
    assert_eq!(encoded.get(30), Some(&0));
    assert_eq!(encoded.get(5..13), encoded.get(13..21));
    assert_eq!(encoded.get(5..13), encoded.get(22..30));
    let decoded = EdgeFrame::decode(&encoded)?;
    assert_eq!(decoded.snapshot_id(), frame.snapshot_id());
    assert_eq!(decoded, *frame);
    Ok(())
}

fn assert_complete_empty_frame(frame: &EdgeFrame) -> Result<(), Box<dyn Error>> {
    assert!(frame.rows().is_empty());
    let encoded = frame.encode_to_vec()?;
    assert_eq!(encoded.get(31..35), Some(&[0, 0, 0, 0][..]));
    assert_complete_statuses(frame)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn empty_postgres_snapshot_publishes_complete_empty_frame_before_seeding(
) -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    let reader = Database::open_configured(fixture.url(), 1, Duration::from_secs(5)).await?;
    let frame = EdgeFrame::from_postgres_database(&reader).await?;
    assert_ne!(frame.snapshot_id(), 0);
    assert_complete_empty_frame(&frame)?;
    drop(reader);
    fixture.finish().await?;
    Ok(())
}

async fn insert_page_boundary_edges(pool: &sqlx::PgPool) -> Result<(), Box<dyn Error>> {
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "INSERT INTO inventory.edges(from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source) ",
    );
    query.push_values(0..257, |mut row, index| {
        let relation = format!("edge-{index:03}");
        let source = if index == 256 { "invalid" } else { "model" };
        row.push_bind("111111111111")
            .push_bind("us-east-1")
            .push_bind("AWS::Example::Kind0")
            .push_bind("node-a")
            .push_bind("111111111111")
            .push_bind("us-east-1")
            .push_bind("AWS::Example::Kind0")
            .push_bind("node-b")
            .push_bind(relation)
            .push_bind(source);
    });
    query.build().execute(pool).await?;
    Ok(())
}

fn assert_page_boundary_order(frame: &EdgeFrame) -> Result<(), Box<dyn Error>> {
    let actual = frame
        .edges()
        .map(|edge| edge.relation.as_str().to_owned())
        .collect::<Vec<_>>();
    let expected = (0..257)
        .map(|index| format!("edge-{index:03}"))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(EdgeFrame::decode(&frame.encode_to_vec()?)?, *frame);
    Ok(())
}

async fn cancel_during_edge_read(
    reader: &Database,
    writer: &sqlx::PgPool,
) -> Result<(), Box<dyn Error>> {
    let mut blocker = writer.begin().await?;
    sqlx::query("LOCK TABLE inventory.edges IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    {
        let read = read_assessment_evidence(reader, "ais11-cycle", &requested, &cancel);
        tokio::pin!(read);
        tokio::time::timeout(Duration::from_secs(4), async {
            tokio::select! {
                biased;
                result = &mut read => return Err(format!("blocked snapshot unexpectedly completed: {}", match &result { Ok(_) => "Ok".to_owned(), Err(error) => error.to_string() }).into()),
                result = wait_for_edge_read(writer) => result?,
            }
            cancel.cancel();
            let result = tokio::time::timeout(Duration::from_secs(1), &mut read).await?;
            assert!(matches!(result, Err(AssessmentEvidenceError::Scope(ScopeExportError::Cancelled))));
            Ok::<(), Box<dyn Error>>(())
        }).await??;
    }
    blocker.rollback().await?;
    let recovery_cancel = tokio_util::sync::CancellationToken::new();
    let recovered = read_assessment_evidence(
        reader,
        "ais11-cycle",
        &requested,
        &recovery_cancel,
    )
    .await?;
    assert_eq!(recovered.edges.edges().count(), 4);
    Ok(())
}

async fn wait_for_edge_read(pool: &sqlx::PgPool) -> Result<(), Box<dyn Error>> {
    for _ in 0..4096 {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE relation='inventory.edges'::regclass AND mode='AccessShareLock' AND NOT granted AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))",
        )
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
    Err("edge read never reached the locked relation".into())
}

async fn assert_source_failure_then_recovery(
    reader: &Database,
    writer: &sqlx::PgPool,
    original: &EdgeFrame,
) -> Result<(), Box<dyn Error>> {
    sqlx::query("ALTER TABLE inventory.edges ENABLE ROW LEVEL SECURITY")
        .execute(writer)
        .await?;
    assert_incomplete_evidence_rejected(reader).await?;
    sqlx::query("ALTER TABLE inventory.edges DISABLE ROW LEVEL SECURITY")
        .execute(writer)
        .await?;
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    let recovered = read_assessment_evidence(
        reader,
        "ais11-cycle",
        &requested,
        &cancel,
    )
    .await?;
    assert!(recovered.edges.edges().eq(original.edges()));
    Ok(())
}

async fn assert_incomplete_evidence_rejected(reader: &Database) -> Result<(), Box<dyn Error>> {
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    let evidence = read_assessment_evidence(
        reader,
        "ais11-cycle",
        &requested,
        &cancel,
    )
    .await;
    assert!(matches!(
        evidence,
        Err(inventory_assessment::snapshot::s11::AssessmentEvidenceError::Edges(
            SnapshotReadError::Stream(StreamError::IncompleteEvidence)
        ))
    ), "unexpected edge visibility result: {}", match &evidence { Ok(_) => "Ok".to_owned(), Err(error) => error.to_string() });
    assert!(matches!(
        EdgeFrame::from_postgres_database(reader).await,
        Err(SnapshotReadError::Stream(StreamError::IncompleteEvidence))
    ));
    Ok(())
}

async fn assert_recovery_after_reference_removal(
    reader: &Database,
    writer: &sqlx::PgPool,
    original: &EdgeFrame,
) -> Result<(), Box<dyn Error>> {
    sqlx::query(
        "DELETE FROM inventory.unresolved_refs WHERE from_account='111111111111' AND from_region='us-east-1' AND from_kind='AWS::Example::Kind0' AND from_id='node-a' AND target_scope=$1 AND target_kind='AWS::Example::Kind0' AND target_path=$2 AND target_value='missing-node' AND relation='depends-on' AND source='model'",
    )
    .bind(vec![0_u8])
    .bind(vec![1_u8])
    .execute(writer)
    .await?;
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    let updated = read_assessment_evidence(
        reader,
        "ais11-cycle",
        &requested,
        &cancel,
    )
    .await?;
    let first = updated.edges.edges().next().ok_or("updated frame has no edges")?;
    assert_eq!(first.relation.as_str(), "attached-to");
    assert_eq!(updated.edges.edges().count(), original.edges().count());
    Ok(())
}

async fn assert_shared_snapshot_visibility(
    reader: &Database,
    writer: &sqlx::PgPool,
    original: &EdgeFrame,
) -> Result<(), Box<dyn Error>> {
    let mut blocker = writer.begin().await?;
    sqlx::query("LOCK TABLE inventory.scope_outcomes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    let read = read_assessment_evidence(
        reader,
        "ais11-cycle",
        &requested,
        &cancel,
    );
    let mutate = async {
        wait_for_scope_read(writer).await?;
        sqlx::query(
            "UPDATE inventory.edges SET relation='attached-to' WHERE from_id='node-a' AND to_id='node-b' AND source='model'",
        )
        .execute(&mut *blocker)
        .await?;
        sqlx::query(
            "INSERT INTO inventory.unresolved_refs(from_account,from_region,from_kind,from_id,target_scope,target_kind,target_path,target_value,relation,source) VALUES ('111111111111','us-east-1','AWS::Example::Kind0','node-a',$1,'AWS::Example::Kind0',$2,'missing-node','depends-on','model')",
        )
        .bind(vec![0_u8])
        .bind(vec![1_u8])
        .execute(&mut *blocker)
        .await?;
        blocker.commit().await?;
        Ok::<(), Box<dyn Error>>(())
    };
    let (frame, mutation) = tokio::time::timeout(
        Duration::from_secs(10),
        async { tokio::join!(read, mutate) },
    )
    .await?;
    mutation?;
    let evidence = frame?;
    assert_eq!(evidence.scopes.metadata.sweep_id, "ais11-cycle");
    let scope = evidence.scopes.rows.first().ok_or("scope evidence is empty")?;
    assert_eq!(scope.key, b"requested-scope");
    assert_eq!(
        scope.observation.as_ref().map(|row| row.outcome),
        Some(inventory_core::inventory::ScopeOutcome::Complete),
    );
    assert!(evidence.edges.edges().eq(original.edges()));
    assert_incomplete_evidence_rejected(reader).await?;
    assert_recovery_after_reference_removal(reader, writer, original).await?;
    Ok(())
}

fn assert_cycle_edges(frame: &EdgeFrame) {
    assert_eq!(
        frame
            .edges()
            .map(|edge| (
                edge.from.account.as_str(),
                edge.from.region.as_str(),
                edge.from.kind.as_str(),
                edge.from.id.as_str(),
                edge.to.account.as_str(),
                edge.to.region.as_str(),
                edge.to.kind.as_str(),
                edge.to.id.as_str(),
                edge.relation.as_str(),
                edge.source,
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-a",
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-b",
                "depends-on", EdgeSource::Model,
            ),
            (
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-b",
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-c",
                "contains", EdgeSource::ReviewedRule,
            ),
            (
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-c",
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-a",
                "protects", EdgeSource::InferredExact,
            ),
            (
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-c",
                "111111111111", "us-east-1", "AWS::Example::Kind0", "node-c",
                "self-link", EdgeSource::Model,
            ),
        ],
    );
}

fn assert_descending_wire_rejected(encoded: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut descending = encoded.to_vec();
    let first_edge_length = 53usize
        + [
            "111111111111",
            "us-east-1",
            "AWS::Example::Kind0",
            "node-a",
            "111111111111",
            "us-east-1",
            "AWS::Example::Kind0",
            "node-b",
            "depends-on",
        ]
        .into_iter()
        .map(str::len)
        .sum::<usize>();
    let second_source_start = 35usize
        .checked_add(first_edge_length)
        .ok_or("wire offset overflow")?;
    let second_source_end = second_source_start
        .checked_add(8)
        .ok_or("wire offset overflow")?;
    descending
        .get_mut(35..43)
        .ok_or("cursor outside wire frame")?
        .copy_from_slice(&3u64.to_be_bytes());
    descending
        .get_mut(second_source_start..second_source_end)
        .ok_or("cursor outside wire frame")?
        .copy_from_slice(&2u64.to_be_bytes());
    assert_eq!(EdgeFrame::decode(&descending), Err(FrameError::CursorOrder));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_edge_pages_reject_late_invalid_row_then_publish_repaired_frame(
) -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    fixture
        .commit(
            "ais11-pages",
            "111111111111",
            "us-east-1",
            0,
            &[
                fixture::plain("node-a", 0),
                fixture::plain("node-b", 0),
            ],
            1,
        )
        .await?;
    persist_completed_sweep(&fixture, "ais11-pages").await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail) VALUES ('ais11-pages',$1,'complete',1,NULL)",
    )
    .bind(b"requested-scope".to_vec())
    .execute(&fixture.pool)
    .await?;
    insert_page_boundary_edges(&fixture.pool).await?;
    let reader = Database::open_configured(fixture.url(), 1, Duration::from_secs(5)).await?;
    let requested = [b"requested-scope".to_vec()];
    let cancel = tokio_util::sync::CancellationToken::new();
    let failure = read_assessment_evidence(
        &reader,
        "ais11-pages",
        &requested,
        &cancel,
    )
    .await;
    assert!(matches!(
        failure,
        Err(AssessmentEvidenceError::Edges(SnapshotReadError::Store(_)))
    ), "unexpected invalid-edge result: {}", match &failure { Ok(_) => "Ok".to_owned(), Err(error) => error.to_string() });
    let repaired = sqlx::query(
        "UPDATE inventory.edges SET source='model' WHERE relation='edge-256' AND source='invalid' AND from_id='node-a' AND to_id='node-b'",
    )
    .execute(&fixture.pool)
    .await?;
    assert_eq!(repaired.rows_affected(), 1);
    let cancel = tokio_util::sync::CancellationToken::new();
    let evidence = read_assessment_evidence(
        &reader,
        "ais11-pages",
        &requested,
        &cancel,
    )
    .await?;
    assert_eq!(evidence.edges.edges().count(), 257);
    assert_complete_statuses(&evidence.edges)?;
    assert_page_boundary_order(&evidence.edges)?;
    drop(reader);
    fixture.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_snapshot_pool_acquisition_returns_before_a_connection_is_released() -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    let reader = Database::open_configured(fixture.url(), 1, Duration::from_secs(5)).await?;
    let held = reader.snapshot().await?;
    {
        let cancel = tokio_util::sync::CancellationToken::new();
        let read = read_assessment_evidence(&reader, "ais11-cycle", &[], &cancel);
        tokio::pin!(read);
        tokio::select! {
            biased;
            _ = &mut read => return Err("snapshot acquisition unexpectedly completed".into()),
            () = tokio::task::yield_now() => {}
        }
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(1), &mut read).await?;
        assert!(matches!(result, Err(AssessmentEvidenceError::Scope(ScopeExportError::Cancelled))));
    }
    drop(held);
    drop(reader);
    fixture.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn already_cancelled_read_does_not_wait_for_a_snapshot_connection() -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    let reader = Database::open_configured(fixture.url(), 1, Duration::from_secs(5)).await?;
    let cancel = tokio_util::sync::CancellationToken::new();
    cancel.cancel();
    let error = read_assessment_evidence(
        &reader,
        "ais11-cycle",
        &[],
        &cancel,
    )
    .await
    .err()
    .ok_or("expected already-cancelled read to fail")?;
    assert!(matches!(error, AssessmentEvidenceError::Scope(ScopeExportError::Cancelled)));
    drop(reader);
    fixture.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_blocked_edge_read_discards_snapshot_and_allows_recovery() -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    insert_cycle(&fixture).await?;
    let writer = sqlx::PgPool::connect(fixture.url()).await?;
    let reader = Database::open_topology(fixture.url(), Duration::from_secs(5)).await?;
    cancel_during_edge_read(&reader, &writer).await?;
    drop(reader);
    writer.close().await;
    fixture.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_snapshot_streams_cycle_edges_into_frame_consumer() -> Result<(), Box<dyn Error>> {
    let fixture = fixture::Fixture::empty().await?;
    insert_cycle(&fixture).await?;
    let writer = sqlx::PgPool::connect(fixture.url()).await?;
    let reader = Database::open_configured(fixture.url(), 1, Duration::from_secs(5)).await?;
    let frame = EdgeFrame::from_postgres_database(&reader).await?;
    assert_ne!(frame.snapshot_id(), 0);
    assert_cycle_edges(&frame);
    assert_cycle_edges(&EdgeFrame::from_postgres_database(&reader).await?);
    let encoded = frame.encode_to_vec()?;
    assert_eq!(EdgeFrame::decode(&encoded)?, frame);
    assert_descending_wire_rejected(&encoded)?;
    assert_source_failure_then_recovery(&reader, &writer, &frame).await?;
    assert_shared_snapshot_visibility(&reader, &writer, &frame).await?;
    drop(reader);
    writer.close().await;
    fixture.finish().await?;
    Ok(())
}

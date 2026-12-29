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

use inventory_assessment::snapshot::s11::{
    Cursor, CursorError, EdgeFrame, FrameError, ReadStatus, SnapshotReadError, StreamError,
    read_assessment_evidence,
};
use inventory_core::inventory::EdgeSource;
use inventory_core::inventory::{
    AccountId, Edge, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_read::pg::Database;
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};
use std::time::Duration;

const SNAPSHOT_ID: u64 = 41;

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn complete_status() -> ReadStatus {
    ReadStatus::new(SNAPSHOT_ID, ScopeOutcome::Complete)
}

fn stream(
    rows: impl IntoIterator<Item = Result<(Cursor, Edge), IoError>>,
) -> Result<EdgeFrame, StreamError<IoError>> {
    EdgeFrame::from_stream(SNAPSHOT_ID, complete_status(), complete_status(), rows)
}

#[path = "ais10/fixture.rs"]
mod fixture;

#[cfg(test)]
mod previous_stream_contract {
    use inventory_assessment::snapshot::s11::{
        Cursor, CursorError, EdgeFrame, FrameError, ReadStatus, StreamError,
    };
    use inventory_core::inventory::{
        AccountId, Edge, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome,
    };
    use std::error::Error;
    use std::io::{Error as IoError, ErrorKind};

    const SNAPSHOT_ID: u64 = 41;

    fn key_with_metadata(
        account: &str,
        region: &str,
        kind: &str,
        id: &str,
    ) -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(id)?,
        })
    }

    fn cycle_rows() -> Result<[(Cursor, Edge); 3], Box<dyn Error>> {
        let a = key_with_metadata("123456789012", "us-east-1", "aws::s3::bucket", "node-a")?;
        let b = key_with_metadata("210987654321", "eu-west-1", "aws::ec2::instance", "node-b")?;
        let c = key_with_metadata(
            "111122223333",
            "ap-southeast-2",
            "AWS::RDS::DBInstance",
            "node-c",
        )?;
        Ok([
            (
                Cursor::new(10, 2)?,
                Edge {
                    from: a.clone(),
                    to: b.clone(),
                    relation: Relation::parse("depends-on")?,
                    source: EdgeSource::Model,
                },
            ),
            (
                Cursor::new(11, 0)?,
                Edge {
                    from: b,
                    to: c.clone(),
                    relation: Relation::parse("contains")?,
                    source: EdgeSource::ReviewedRule,
                },
            ),
            (
                Cursor::new(12, 0)?,
                Edge {
                    from: c,
                    to: a,
                    relation: Relation::parse("protects")?,
                    source: EdgeSource::InferredExact,
                },
            ),
        ])
    }

    fn status() -> ReadStatus {
        ReadStatus::new(SNAPSHOT_ID, ScopeOutcome::Complete)
    }

    fn frame(
        rows: impl IntoIterator<Item = Result<(Cursor, Edge), IoError>>,
    ) -> Result<EdgeFrame, StreamError<IoError>> {
        EdgeFrame::from_stream(SNAPSHOT_ID, status(), status(), rows)
    }

    #[test]
    fn cyclic_edges_roundtrip_through_stream_and_frame_consumer() -> Result<(), Box<dyn Error>> {
        let rows = cycle_rows()?;
        let frame = frame(rows.clone().into_iter().map(Ok::<_, IoError>))?;
        assert_eq!(frame.rows(), rows.as_slice());
        let encoded = frame.encode_to_vec()?;
        let decoded = EdgeFrame::decode(&encoded)?;
        assert_eq!(decoded, frame);
        assert_eq!(
            decoded
                .edges()
                .map(|edge| (edge.from.id.as_str(), edge.to.id.as_str(), edge.source))
                .collect::<Vec<_>>(),
            vec![
                ("node-a", "node-b", EdgeSource::Model),
                ("node-b", "node-c", EdgeSource::ReviewedRule),
                ("node-c", "node-a", EdgeSource::InferredExact),
            ],
        );
        let mut trailing = encoded;
        trailing.push(0);
        assert_eq!(EdgeFrame::decode(&trailing), Err(FrameError::Malformed));
        Ok(())
    }

    #[test]
    fn same_source_cursor_order_accepts_increasing_and_rejects_ties_or_descents()
    -> Result<(), Box<dyn Error>> {
        let rows = cycle_rows()?;
        let first = Cursor::new(10, 1)?;
        let next = Cursor::new(10, 2)?;
        assert!(first.same_source(&next));
        assert!(next.is_after(&first));
        let accepted = [(first, rows[0].1.clone()), (next, rows[1].1.clone())];
        let decoded = EdgeFrame::decode(
            &frame(accepted.clone().into_iter().map(Ok::<_, IoError>))?.encode_to_vec()?,
        )?;
        assert_eq!(decoded.rows(), accepted.as_slice());
        assert!(matches!(
            frame(
                [(first, rows[0].1.clone()), (first, rows[1].1.clone())]
                    .into_iter()
                    .map(Ok::<_, IoError>)
            ),
            Err(StreamError::CursorOrder)
        ));
        assert!(matches!(
            frame(
                [(next, rows[0].1.clone()), (first, rows[1].1.clone())]
                    .into_iter()
                    .map(Ok::<_, IoError>)
            ),
            Err(StreamError::CursorOrder)
        ));
        Ok(())
    }

    #[test]
    fn frame_bounds_and_long_resource_ids_roundtrip_without_truncation()
    -> Result<(), Box<dyn Error>> {
        let minimum = key_with_metadata("123456789012", "a-0", "a::b::c", "x")?;
        let minimum_edge = Edge {
            from: minimum.clone(),
            to: minimum,
            relation: Relation::parse("x")?,
            source: EdgeSource::Model,
        };
        let minimum_frame = frame(
            [(Cursor::new(1, 1)?, minimum_edge)]
                .into_iter()
                .map(Ok::<_, IoError>),
        )?;
        let minimum_bytes = minimum_frame.encode_to_vec()?;
        assert_eq!(minimum_bytes.len(), 135);
        assert_eq!(EdgeFrame::decode(&minimum_bytes)?, minimum_frame);

        let resource_id = "r".repeat(100);
        let long_edge = Edge {
            from: key_with_metadata("123456789012", "us-east-1", "aws::s3::bucket", &resource_id)?,
            to: key_with_metadata("123456789012", "us-east-1", "aws::s3::bucket", "target")?,
            relation: Relation::parse("depends-on")?,
            source: EdgeSource::Model,
        };
        let long_frame = frame(
            [(Cursor::new(13, 1)?, long_edge)]
                .into_iter()
                .map(Ok::<_, IoError>),
        )?;
        let encoded = long_frame.encode_to_vec()?;
        let decoded = EdgeFrame::decode(&encoded)?;
        assert_eq!(decoded, long_frame);
        assert_eq!(
            decoded.edges().next().map(|edge| edge.from.id.as_str()),
            Some(resource_id.as_str())
        );
        assert_eq!(
            EdgeFrame::decode(&encoded[..encoded.len() - 1]),
            Err(FrameError::Malformed)
        );
        Ok(())
    }

    #[test]
    fn interrupted_stream_rejects_partial_frame_and_recovers() -> Result<(), Box<dyn Error>> {
        let rows = cycle_rows()?;
        let accepted = frame(rows.clone().into_iter().map(Ok::<_, IoError>))?;
        let interrupted = std::iter::once(Ok(rows[0].clone())).chain(std::iter::once(Err(
            IoError::new(ErrorKind::Other, "broken edge stream"),
        )));
        assert!(matches!(frame(interrupted), Err(StreamError::Stream(_))));
        let recovered = frame(rows.into_iter().map(Ok::<_, IoError>))?;
        assert_eq!(recovered, accepted);
        assert_eq!(EdgeFrame::decode(&recovered.encode_to_vec()?)?, accepted);
        Ok(())
    }

    #[test]
    fn rejects_invalid_cursor_order_and_unverified_status() -> Result<(), Box<dyn Error>> {
        assert_eq!(Cursor::new(0, 0).err(), Some(CursorError::InvalidSource));
        let rows = cycle_rows()?;
        assert!(matches!(
            frame(rows.iter().rev().cloned().map(Ok::<_, IoError>)),
            Err(StreamError::CursorOrder)
        ));
        let mismatch = EdgeFrame::from_stream(
            SNAPSHOT_ID,
            ReadStatus::new(SNAPSHOT_ID + 1, ScopeOutcome::Complete),
            status(),
            std::iter::empty::<Result<(Cursor, Edge), IoError>>(),
        );
        assert!(matches!(mismatch, Err(StreamError::SnapshotMismatch)));
        let incomplete = EdgeFrame::from_stream(
            SNAPSHOT_ID,
            ReadStatus::new(SNAPSHOT_ID, ScopeOutcome::Partial),
            status(),
            std::iter::empty::<Result<(Cursor, Edge), IoError>>(),
        );
        assert!(matches!(incomplete, Err(StreamError::IncompleteEvidence)));
        Ok(())
    }
}

#[test]
fn main_api_stream_contract_roundtrips_and_rejects_bad_status() -> Result<(), Box<dyn Error>> {
    let edge = Edge {
        from: key("from")?,
        to: key("to")?,
        relation: Relation::parse("depends-on")?,
        source: inventory_core::inventory::EdgeSource::Model,
    };
    let rows = [
        (Cursor::new(10, 1)?, edge.clone()),
        (Cursor::new(10, 2)?, edge.clone()),
    ];
    assert!(rows[1].0.same_source(&rows[0].0));
    assert!(rows[1].0.is_after(&rows[0].0));

    let frame = stream(rows.clone().into_iter().map(Ok::<_, IoError>))?;
    assert_eq!(frame.rows(), rows.as_slice());
    assert_eq!(frame.source_status(), complete_status());
    assert_eq!(frame.reference_status(), complete_status());
    assert_eq!(EdgeFrame::decode(&frame.encode_to_vec()?)?, frame);

    assert!(matches!(
        stream([Ok((rows[1].0, edge.clone())), Ok(rows[0].clone())].into_iter()),
        Err(StreamError::CursorOrder)
    ));
    assert!(matches!(
        stream(
            std::iter::once(Ok(rows[0].clone())).chain(std::iter::once(Err(IoError::new(
                ErrorKind::Other,
                "broken stream"
            ))))
        ),
        Err(StreamError::Stream(_))
    ));
    assert_eq!(Cursor::new(0, 0).err(), Some(CursorError::InvalidSource));
    assert!(matches!(
        EdgeFrame::from_stream(
            SNAPSHOT_ID,
            ReadStatus::new(SNAPSHOT_ID + 1, ScopeOutcome::Complete),
            complete_status(),
            std::iter::empty::<Result<(Cursor, Edge), IoError>>(),
        ),
        Err(StreamError::SnapshotMismatch)
    ));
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
    sqlx::query(
        "INSERT INTO inventory.edges VALUES \
         ('111111111111','us-east-1','AWS::Example::Kind0','node-a', \
          '111111111111','us-east-1','AWS::Example::Kind0','node-b','depends-on','model'), \
         ('111111111111','us-east-1','AWS::Example::Kind0','node-b', \
          '111111111111','us-east-1','AWS::Example::Kind0','node-c','contains','reviewed-rule'), \
         ('111111111111','us-east-1','AWS::Example::Kind0','node-c', \
          '111111111111','us-east-1','AWS::Example::Kind0','node-a','protects','inferred-exact'), \
         ('111111111111','us-east-1','AWS::Example::Kind0','node-c', \
          '111111111111','us-east-1','AWS::Example::Kind0','node-c','self-link','model')",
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
    let recovered = read_assessment_evidence(reader, "ais11-cycle", &requested, &cancel).await?;
    assert!(recovered.edges.edges().eq(original.edges()));
    Ok(())
}

async fn assert_incomplete_evidence_rejected(reader: &Database) -> Result<(), Box<dyn Error>> {
    assert!(matches!(
        read_assessment_evidence(
            reader,
            "ais11-cycle",
            &[b"requested-scope".to_vec()],
            &tokio_util::sync::CancellationToken::new(),
        )
        .await,
        Err(
            inventory_assessment::snapshot::s11::AssessmentEvidenceError::Edges(
                SnapshotReadError::Stream(StreamError::IncompleteEvidence)
            )
        )
    ));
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
    let updated = read_assessment_evidence(reader, "ais11-cycle", &requested, &cancel).await?;
    let first = updated
        .edges
        .edges()
        .next()
        .ok_or("updated frame has no edges")?;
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
    let read = read_assessment_evidence(reader, "ais11-cycle", &requested, &cancel);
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
    let (frame, mutation) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(read, mutate)
    })
    .await?;
    mutation?;
    let evidence = frame?;
    assert_eq!(evidence.scopes.metadata.sweep_id, "ais11-cycle");
    let scope = evidence
        .scopes
        .rows
        .first()
        .ok_or("scope evidence is empty")?;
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
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-a",
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-b",
                "depends-on",
                EdgeSource::Model,
            ),
            (
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-b",
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-c",
                "contains",
                EdgeSource::ReviewedRule,
            ),
            (
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-c",
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-a",
                "protects",
                EdgeSource::InferredExact,
            ),
            (
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-c",
                "111111111111",
                "us-east-1",
                "AWS::Example::Kind0",
                "node-c",
                "self-link",
                EdgeSource::Model,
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
    let edge_id_start = 35usize
        .checked_add(first_edge_length)
        .and_then(|offset| offset.checked_add(8))
        .ok_or("wire offset overflow")?;
    let edge_id_end = edge_id_start.checked_add(8).ok_or("wire offset overflow")?;
    descending
        .get_mut(edge_id_start..edge_id_end)
        .ok_or("cursor outside wire frame")?
        .copy_from_slice(&0u64.to_be_bytes());
    assert_eq!(EdgeFrame::decode(&descending), Err(FrameError::CursorOrder));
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

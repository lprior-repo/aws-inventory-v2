use inventory_assessment::snapshot::s11::{
    Cursor, CursorError, EdgeFrame, FrameError, ReadStatus, StreamError,
};
use inventory_core::inventory::{
    AccountId, Edge, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome,
};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

const SNAPSHOT_ID: u64 = 41;
const RESOURCE_ID_BYTES: usize = 100;

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    key_with_metadata("123456789012", "us-east-1", "aws::s3::bucket", id)
}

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

fn minimum_valid_edge() -> Result<Edge, Box<dyn Error>> {
    let from = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("a-0")?,
        kind: Kind::parse("a::b::c")?,
        id: ResourceId::parse("x")?,
    };
    let to = from.clone();
    Ok(Edge {
        from,
        to,
        relation: Relation::parse("x")?,
        source: EdgeSource::Model,
    })
}

fn cycle_rows() -> Result<[(Cursor, Edge); 3], Box<dyn Error>> {
    let a = key_with_metadata(
        "123456789012",
        "us-east-1",
        "aws::s3::bucket",
        "node-a",
    )?;
    let b = key_with_metadata(
        "210987654321",
        "eu-west-1",
        "aws::ec2::instance",
        "node-b",
    )?;
    let c = key_with_metadata(
        "111122223333",
        "ap-southeast-2",
        "AWS::RDS::DBInstance",
        "node-c",
    )?;
    let ab_relation = Relation::parse("depends-on")?;
    let bc_relation = Relation::parse("contains")?;
    let ca_relation = Relation::parse("protects")?;

    Ok([
        (
            Cursor::new(10, 2)?,
            Edge {
                from: a.clone(),
                to: b.clone(),
                relation: ab_relation,
                source: EdgeSource::Model,
            },
        ),
        (
            Cursor::new(11, 0)?,
            Edge {
                from: b,
                to: c.clone(),
                relation: bc_relation,
                source: EdgeSource::ReviewedRule,
            },
        ),
        (
            Cursor::new(12, 0)?,
            Edge {
                from: c,
                to: a,
                relation: ca_relation,
                source: EdgeSource::InferredExact,
            },
        ),
    ])
}

fn complete_status() -> ReadStatus {
    ReadStatus::new(SNAPSHOT_ID, ScopeOutcome::Complete)
}

fn stream(
    rows: impl IntoIterator<Item = Result<(Cursor, Edge), IoError>>,
) -> Result<EdgeFrame, StreamError<IoError>> {
    EdgeFrame::from_stream(SNAPSHOT_ID, complete_status(), complete_status(), rows)
}

#[test]
fn cyclic_edges_roundtrip_through_stream_and_frame_consumer() -> Result<(), Box<dyn Error>> {
    let rows = cycle_rows()?;
    assert!(!rows[0].0.same_source(&rows[1].0));
    assert!(rows[1].0.is_after(&rows[0].0));
    assert!(rows[2].0.is_after(&rows[1].0));

    let frame = stream(rows.clone().into_iter().map(Ok::<_, IoError>))?;
    assert_eq!(frame.snapshot_id(), SNAPSHOT_ID);
    assert_eq!(frame.source_status(), complete_status());
    assert_eq!(frame.reference_status(), complete_status());
    assert_eq!(frame.rows(), rows.as_slice());

    let encoded = frame.encode_to_vec()?;
    let decoded = EdgeFrame::decode(&encoded)?;
    assert_eq!(decoded, frame);
    assert_eq!(
        decoded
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
                "123456789012",
                "us-east-1",
                "aws::s3::bucket",
                "node-a",
                "210987654321",
                "eu-west-1",
                "aws::ec2::instance",
                "node-b",
                "depends-on",
                EdgeSource::Model,
            ),
            (
                "210987654321",
                "eu-west-1",
                "aws::ec2::instance",
                "node-b",
                "111122223333",
                "ap-southeast-2",
                "AWS::RDS::DBInstance",
                "node-c",
                "contains",
                EdgeSource::ReviewedRule,
            ),
            (
                "111122223333",
                "ap-southeast-2",
                "AWS::RDS::DBInstance",
                "node-c",
                "123456789012",
                "us-east-1",
                "aws::s3::bucket",
                "node-a",
                "protects",
                EdgeSource::InferredExact,
            ),
        ]
    );
    assert_eq!(
        decoded
            .edges()
            .map(|edge| (edge.from.id.as_str(), edge.to.id.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("node-a", "node-b"),
            ("node-b", "node-c"),
            ("node-c", "node-a"),
        ]
    );
    assert_eq!(
        decoded
            .edges()
            .map(|edge| edge.source)
            .collect::<Vec<_>>(),
        vec![
            EdgeSource::Model,
            EdgeSource::ReviewedRule,
            EdgeSource::InferredExact,
        ]
    );

    let mut trailing = encoded;
    trailing.push(0);
    assert_eq!(EdgeFrame::decode(&trailing), Err(FrameError::Malformed));
    Ok(())
}

#[test]
fn same_source_cursor_order_roundtrips_and_rejects_nonincreasing_edges()
-> Result<(), Box<dyn Error>> {
    let cycle = cycle_rows()?;
    let first_cursor = Cursor::new(10, 1)?;
    let next_cursor = Cursor::new(10, 2)?;
    assert!(first_cursor.same_source(&next_cursor));
    assert!(next_cursor.is_after(&first_cursor));

    let accepted_rows = [
        (first_cursor, cycle[0].1.clone()),
        (next_cursor, cycle[1].1.clone()),
    ];
    let accepted = stream(accepted_rows.clone().into_iter().map(Ok::<_, IoError>))?;
    assert_eq!(accepted.rows(), accepted_rows.as_slice());
    let encoded = accepted.encode_to_vec()?;
    assert_eq!(EdgeFrame::decode(&encoded)?, accepted);

    let same_cursor_rows = [
        (first_cursor, cycle[0].1.clone()),
        (first_cursor, cycle[1].1.clone()),
    ];
    assert!(matches!(
        stream(same_cursor_rows.into_iter().map(Ok::<_, IoError>)),
        Err(StreamError::CursorOrder)
    ));

    let descending_rows = [
        (next_cursor, cycle[0].1.clone()),
        (first_cursor, cycle[1].1.clone()),
    ];
    assert!(matches!(
        stream(descending_rows.into_iter().map(Ok::<_, IoError>)),
        Err(StreamError::CursorOrder)
    ));

    let recovered = stream(accepted_rows.into_iter().map(Ok::<_, IoError>))?;
    assert_eq!(recovered, accepted);
    assert_eq!(EdgeFrame::decode(&recovered.encode_to_vec()?)?, accepted);
    Ok(())
}

#[test]
fn minimum_valid_row_roundtrips_in_135_byte_frame() -> Result<(), Box<dyn Error>> {
    let frame = stream(
        [(Cursor::new(1, 1)?, minimum_valid_edge()?)].into_iter().map(Ok::<_, IoError>),
    )?;
    let encoded = frame.encode_to_vec()?;

    assert_eq!(encoded.len(), 135);
    assert_eq!(EdgeFrame::decode(&encoded)?, frame);
    Ok(())
}

#[test]
fn hundred_byte_resource_id_roundtrips_then_truncation_is_rejected()
-> Result<(), Box<dyn Error>> {
    let resource_id = "r".repeat(RESOURCE_ID_BYTES);
    let edge = Edge {
        from: key(&resource_id)?,
        to: key("target")?,
        relation: Relation::parse("depends-on")?,
        source: EdgeSource::Model,
    };
    let frame = stream([(Cursor::new(13, 1)?, edge)].into_iter().map(Ok::<_, IoError>))?;
    let encoded = frame.encode_to_vec()?;

    let decoded = EdgeFrame::decode(&encoded)?;
    assert_eq!(decoded, frame);
    let decoded_id = decoded.edges().next().map(|edge| edge.from.id.as_str());
    assert_eq!(decoded_id, Some(resource_id.as_str()));
    assert_eq!(resource_id.len(), RESOURCE_ID_BYTES);
    assert_eq!(decoded_id.map(str::len), Some(resource_id.len()));

    let (_, truncated) = encoded.split_last().ok_or(FrameError::Malformed)?;
    assert_eq!(EdgeFrame::decode(truncated), Err(FrameError::Malformed));

    let recovered_cursor = Cursor::new(14, 2)?;
    let recovered_edge = Edge {
        from: key("recovered-source")?,
        to: key("recovered-target")?,
        relation: Relation::parse("recovers")?,
        source: EdgeSource::ReviewedRule,
    };
    let recovered = stream(
        [(recovered_cursor, recovered_edge.clone())]
            .into_iter()
            .map(Ok::<_, IoError>),
    )?;
    let recovered_bytes = recovered.encode_to_vec()?;
    assert_ne!(recovered_bytes, encoded);

    let recovered_frame = EdgeFrame::decode(&recovered_bytes)?;
    assert_ne!(recovered_frame, frame);
    assert_eq!(recovered_frame.rows().len(), 1);
    assert_eq!(recovered_frame.rows()[0].0, recovered_cursor);
    assert_eq!(recovered_frame.edges().next(), Some(&recovered_edge));
    Ok(())
}

#[test]
fn interrupted_stream_after_success_rejects_partial_frame_and_recovers()
-> Result<(), Box<dyn Error>> {
    let rows = cycle_rows()?;
    let accepted = stream(rows.clone().into_iter().map(Ok::<_, IoError>))?;

    let interrupted = std::iter::once(Ok(rows[0].clone())).chain(std::iter::once(Err(
        IoError::new(ErrorKind::Other, "broken edge stream"),
    )));
    let rejected = stream(interrupted);
    assert!(matches!(
        rejected,
        Err(StreamError::Stream(ref error)) if error.to_string() == "broken edge stream"
    ));

    let recovered = stream(rows.into_iter().map(Ok::<_, IoError>))?;
    assert_eq!(recovered, accepted);
    assert_eq!(EdgeFrame::decode(&recovered.encode_to_vec()?)?, accepted);
    Ok(())
}

#[test]
fn rejects_invalid_cursor_order_and_unverified_snapshot_status() -> Result<(), Box<dyn Error>> {
    assert_eq!(Cursor::new(0, 0).err(), Some(CursorError::InvalidSource));

    let rows = cycle_rows()?;
    assert!(matches!(
        stream(rows.iter().rev().cloned().map(Ok::<_, IoError>)),
        Err(StreamError::CursorOrder)
    ));
    let repeated_cursor = [
        rows[0].clone(),
        (rows[0].0, rows[1].1.clone()),
    ];
    assert!(matches!(
        stream(repeated_cursor.into_iter().map(Ok::<_, IoError>)),
        Err(StreamError::CursorOrder)
    ));

    let empty = std::iter::empty::<Result<(Cursor, Edge), IoError>>();
    let mismatch = EdgeFrame::from_stream(
        SNAPSHOT_ID,
        ReadStatus::new(SNAPSHOT_ID + 1, ScopeOutcome::Complete),
        complete_status(),
        empty,
    );
    assert!(matches!(mismatch, Err(StreamError::SnapshotMismatch)));

    let incomplete = EdgeFrame::from_stream(
        SNAPSHOT_ID,
        ReadStatus::new(SNAPSHOT_ID, ScopeOutcome::Partial),
        complete_status(),
        std::iter::empty::<Result<(Cursor, Edge), IoError>>(),
    );
    assert!(matches!(incomplete, Err(StreamError::IncompleteEvidence)));
    Ok(())
}

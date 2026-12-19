use super::{Cursor, EdgeFrame, FrameError, ReadStatus, StreamError};
use inventory_core::inventory::{
    AccountId, Edge, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome,
};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn edge(from: &str, to: &str, source: EdgeSource) -> Result<Edge, Box<dyn Error>> {
    Ok(Edge {
        from: key(from)?,
        to: key(to)?,
        relation: Relation::parse("depends-on")?,
        source,
    })
}

fn edge_with_identity(
    from: (&str, &str, &str, &str),
    to: (&str, &str, &str, &str),
    relation: &str,
    source: EdgeSource,
) -> Result<Edge, Box<dyn Error>> {
    let (from_account, from_region, from_kind, from_id) = from;
    let (to_account, to_region, to_kind, to_id) = to;
    let key = |(account, region, kind, id)| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(id)?,
        })
    };
    Ok(Edge {
        from: key((from_account, from_region, from_kind, from_id))?,
        to: key((to_account, to_region, to_kind, to_id))?,
        relation: Relation::parse(relation)?,
        source,
    })
}

fn status(snapshot: u64, outcome: ScopeOutcome) -> ReadStatus {
    ReadStatus::new(snapshot, outcome)
}

#[test]
fn cycles_and_distinct_sources_roundtrip() -> Result<(), Box<dyn Error>> {
    let snapshot = 0x0102_0304_0506_0708;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let rows = [
        (
            Cursor::new(snapshot, 1)?,
            edge_with_identity(
                ("123456789012", "us-east-1", "aws::ec2::instance", "node-a"),
                ("234567890123", "eu-west-1", "aws::s3::bucket", "node-b"),
                "attached-to",
                EdgeSource::Model,
            )?,
        ),
        (
            Cursor::new(snapshot, 2)?,
            edge_with_identity(
                ("234567890123", "eu-west-1", "aws::s3::bucket", "node-b"),
                (
                    "345678901234",
                    "ap-southeast-2",
                    "aws::lambda::function",
                    "node-c",
                ),
                "depends-on",
                EdgeSource::ReviewedRule,
            )?,
        ),
        (
            Cursor::new(snapshot, 3)?,
            edge_with_identity(
                (
                    "345678901234",
                    "ap-southeast-2",
                    "aws::lambda::function",
                    "node-c",
                ),
                ("123456789012", "us-east-1", "aws::ec2::instance", "node-a"),
                "protects",
                EdgeSource::InferredExact,
            )?,
        ),
    ];
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        rows.clone().into_iter().map(Ok::<_, IoError>),
    )?;
    let encoded = frame.encode_to_vec()?;
    assert_eq!(EdgeFrame::decode(&encoded)?, frame);
    assert_eq!(frame.snapshot_id(), snapshot);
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
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                "node-a",
                "234567890123",
                "eu-west-1",
                "aws::s3::bucket",
                "node-b",
                "attached-to",
                EdgeSource::Model,
            ),
            (
                "234567890123",
                "eu-west-1",
                "aws::s3::bucket",
                "node-b",
                "345678901234",
                "ap-southeast-2",
                "aws::lambda::function",
                "node-c",
                "depends-on",
                EdgeSource::ReviewedRule,
            ),
            (
                "345678901234",
                "ap-southeast-2",
                "aws::lambda::function",
                "node-c",
                "123456789012",
                "us-east-1",
                "aws::ec2::instance",
                "node-a",
                "protects",
                EdgeSource::InferredExact,
            ),
        ]
    );
    Ok(())
}

#[test]
fn public_decoder_rejects_truncation_and_over_limit_input() -> Result<(), Box<dyn Error>> {
    let snapshot = 0x0102_0304_0506_0708;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        [(
            Cursor::new(0x1122_3344_5566_7788, 1)?,
            edge("from", "to", EdgeSource::Model)?,
        )]
        .into_iter()
        .map(Ok::<_, IoError>),
    )?;
    let encoded = frame.encode_to_vec()?;
    let mut truncated = encoded.clone();
    truncated.pop();
    assert_eq!(EdgeFrame::decode(&truncated), Err(FrameError::Malformed));
    assert_eq!(
        EdgeFrame::decode(&vec![0; super::MAX_FRAME_BYTES + 1]),
        Err(FrameError::Limit),
    );
    Ok(())
}

#[test]
fn high_bytes_survive_snapshot_and_cursor_roundtrip() -> Result<(), Box<dyn Error>> {
    let snapshot = 0x0102_0304_0506_0708;
    let source = 0x1122_3344_5566_7788;
    let status = status(snapshot, ScopeOutcome::Complete);
    let frame = EdgeFrame::from_stream(
        snapshot,
        status,
        status,
        [(
            Cursor::new(source, 0x8877_6655_4433_2211)?,
            edge("from", "to", EdgeSource::ReviewedRule)?,
        )]
        .into_iter()
        .map(Ok::<_, IoError>),
    )?;
    let decoded = EdgeFrame::decode(&frame.encode_to_vec()?)?;
    assert_eq!(decoded.snapshot_id(), snapshot);
    let cursor = decoded.rows().first().ok_or("decoded frame is empty")?.0;
    assert_eq!(cursor.source_id(), source);
    assert_eq!(cursor.edge_id(), 0x8877_6655_4433_2211);
    assert_eq!(decoded, frame);
    Ok(())
}

#[test]
fn minimum_valid_row_roundtrips_in_135_byte_frame() -> Result<(), Box<dyn Error>> {
    let from = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("a-0")?,
        kind: Kind::parse("a::b::c")?,
        id: ResourceId::parse("x")?,
    };
    let edge = Edge {
        from: from.clone(),
        to: from,
        relation: Relation::parse("x")?,
        source: EdgeSource::Model,
    };
    let snapshot = 41;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        [(Cursor::new(1, 1)?, edge)]
            .into_iter()
            .map(Ok::<_, IoError>),
    )?;
    let encoded = frame.encode_to_vec()?;
    assert_eq!(encoded.len(), 135);
    assert_eq!(EdgeFrame::decode(&encoded)?, frame);
    Ok(())
}

#[test]
fn hundred_byte_resource_id_roundtrips_then_truncation_is_rejected() -> Result<(), Box<dyn Error>> {
    let resource_id = "r".repeat(100);
    let edge = Edge {
        from: key(&resource_id)?,
        to: key("target")?,
        relation: Relation::parse("depends-on")?,
        source: EdgeSource::Model,
    };
    let snapshot = 41;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        [(Cursor::new(13, 1)?, edge)]
            .into_iter()
            .map(Ok::<_, IoError>),
    )?;
    let encoded = frame.encode_to_vec()?;
    let decoded = EdgeFrame::decode(&encoded)?;
    assert_eq!(decoded, frame);
    assert_eq!(
        decoded.edges().next().map(|edge| edge.from.id.as_str()),
        Some(resource_id.as_str())
    );
    let truncated = encoded
        .get(..encoded.len().saturating_sub(1))
        .ok_or(FrameError::Malformed)?;
    assert_eq!(EdgeFrame::decode(truncated), Err(FrameError::Malformed));
    Ok(())
}

#[test]
fn more_than_one_database_batch_roundtrips_without_losing_sources() -> Result<(), Box<dyn Error>> {
    let snapshot = 73;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let rows = (1..=257)
        .map(|id| {
            let source = match id % 3 {
                0 => EdgeSource::Model,
                1 => EdgeSource::ReviewedRule,
                _ => EdgeSource::InferredExact,
            };
            Ok((Cursor::new(snapshot, id)?, edge("from", "to", source)?))
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        rows.into_iter().map(Ok::<_, IoError>),
    )?;
    let decoded = EdgeFrame::decode(&frame.encode_to_vec()?)?;
    assert_eq!(decoded, frame);
    assert_eq!(
        decoded.edges().map(|edge| edge.source).collect::<Vec<_>>(),
        (1..=257)
            .map(|id| match id % 3 {
                0 => EdgeSource::Model,
                1 => EdgeSource::ReviewedRule,
                _ => EdgeSource::InferredExact,
            })
            .collect::<Vec<_>>(),
    );
    Ok(())
}

#[test]
fn incomplete_reference_status_rejects_matching_snapshot() -> Result<(), Box<dyn Error>> {
    let snapshot = 19;
    for outcome in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Failed,
    ] {
        assert!(matches!(
            EdgeFrame::from_stream(
                snapshot,
                status(snapshot, ScopeOutcome::Complete),
                status(snapshot, outcome),
                std::iter::empty::<Result<(Cursor, Edge), IoError>>(),
            ),
            Err(StreamError::IncompleteEvidence)
        ));
    }
    Ok(())
}

#[test]
fn descending_wire_cursor_sequence_is_rejected() -> Result<(), Box<dyn Error>> {
    let snapshot = 41;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let frame = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        [
            (Cursor::new(10, 1)?, edge("a", "b", EdgeSource::Model)?),
            (
                Cursor::new(11, 1)?,
                edge("b", "c", EdgeSource::ReviewedRule)?,
            ),
        ]
        .into_iter()
        .map(Ok::<_, IoError>),
    )?;
    let mut wire = frame.encode_to_vec()?;
    assert_eq!(EdgeFrame::decode(&wire)?, frame);
    let first_row = frame.rows().first().ok_or("frame is empty")?;
    let first_edge_length = super::edge_wire_len(&first_row.1).map_err(|_| FrameError::Invalid)?;
    let second_source_offset = 35usize
        .checked_add(16)
        .and_then(|offset| offset.checked_add(first_edge_length))
        .ok_or(FrameError::Limit)?;
    let source_end = second_source_offset
        .checked_add(8)
        .ok_or(FrameError::Limit)?;
    wire.get_mut(second_source_offset..source_end)
        .ok_or(FrameError::Malformed)?
        .copy_from_slice(&9u64.to_be_bytes());
    assert_eq!(EdgeFrame::decode(&wire), Err(FrameError::CursorOrder));
    Ok(())
}

#[test]
fn failed_stream_after_success_publishes_no_prefix() -> Result<(), Box<dyn Error>> {
    let snapshot = 41;
    let statuses = status(snapshot, ScopeOutcome::Complete);
    let accepted = EdgeFrame::from_stream(
        snapshot,
        statuses,
        statuses,
        [(
            Cursor::new(snapshot, 1)?,
            edge("a", "b", EdgeSource::Model)?,
        )]
        .into_iter()
        .map(Ok::<_, IoError>),
    )?;
    let interrupted = std::iter::once(Ok((
        Cursor::new(snapshot, 1)?,
        edge("a", "b", EdgeSource::Model)?,
    )))
    .chain(std::iter::once(Err(IoError::new(
        ErrorKind::Other,
        "broken stream",
    ))));
    assert!(matches!(
        EdgeFrame::from_stream(snapshot, statuses, statuses, interrupted),
        Err(StreamError::Stream(error)) if error.to_string() == "broken stream"
    ));
    assert_eq!(EdgeFrame::decode(&accepted.encode_to_vec()?)?, accepted);
    Ok(())
}

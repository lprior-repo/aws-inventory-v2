#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::s09::{ScopeExport, ScopeExportError, read_scopes_in_snapshot};
use inventory_core::inventory::{
    AccountId, Edge, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeOutcome,
};
use inventory_read::model::GraphEdge;
use inventory_read::pg::{Database as PostgresDatabase, Snapshot as PostgresSnapshot};
use inventory_read::StoreError;
use std::convert::Infallible;

mod decision;

#[cfg(test)]
#[path = "s11/tests.rs"]
mod tests;

#[cfg(kani)]
#[path = "s11/proofs.rs"]
mod kani_proofs;

#[cfg(inventory_verus)]
#[path = "s11/verus_proofs.rs"]
mod verus_proofs;

macro_rules! verus_constants {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

const MAGIC: &[u8; 4] = b"S11E";
const VERSION: u8 = 1;
const FRAME_HEADER_BYTES: usize = 35;
const MIN_ROW_BYTES: usize = 53;
verus_constants! {
    pub const MAX_EDGE_ROWS: usize = 1_000_000;
    pub const MAX_FRAME_BYTES: usize = 67_108_864;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadStatus {
    snapshot_id: u64,
    outcome: ScopeOutcome,
}

impl ReadStatus {
    pub fn new(snapshot_id: u64, outcome: ScopeOutcome) -> Self {
        Self {
            snapshot_id,
            outcome,
        }
    }

    pub fn snapshot_id(&self) -> u64 {
        self.snapshot_id
    }

    pub fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }
}

impl ReadStatus {
    pub const fn complete(snapshot_id: u64) -> Self {
        Self {
            snapshot_id,
            outcome: ScopeOutcome::Complete,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor {
    source_id: u64,
    edge_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CursorError {
    #[error("cursor source identifier must be nonzero")]
    InvalidSource,
}

impl Cursor {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(cursor => ensures
        cursor.is_ok() == (source_id != 0u64),
        cursor.is_ok() ==> match cursor {
            Ok(value) => value.source_id == source_id && value.edge_id == edge_id,
            Err(_) => true,
        },
    ))]
    pub fn new(source_id: u64, edge_id: u64) -> Result<Self, CursorError> {
        if !decision::source_id_valid(source_id) {
            return Err(CursorError::InvalidSource);
        }
        Ok(Self { source_id, edge_id })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(source => ensures source == self.source_id))]
    pub fn source_id(&self) -> u64 {
        self.source_id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(edge => ensures edge == self.edge_id))]
    pub fn edge_id(&self) -> u64 {
        self.edge_id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(equal => ensures
        equal == (self.source_id == other.source_id),
    ))]
    pub fn same_source(&self, other: &Self) -> bool {
        decision::source_ids_equal(self.source_id, other.source_id)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(advances => ensures
        advances == ((self.source_id > previous.source_id)
            || (self.source_id == previous.source_id
                && self.edge_id > previous.edge_id)),
    ))]
    pub fn is_after(&self, previous: &Self) -> bool {
        decision::cursor_advances(
            previous.source_id,
            previous.edge_id,
            self.source_id,
            self.edge_id,
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StreamError<E> {
    #[error("edge stream failed")]
    Stream(#[source] E),
    #[error("source and reference evidence do not share the requested read snapshot")]
    SnapshotMismatch,
    #[error("source or reference evidence is not complete")]
    IncompleteEvidence,
    #[error("edge stream cursor is not strictly increasing")]
    CursorOrder,
    #[error("edge stream exceeds the row limit")]
    RowLimit,
    #[error("edge stream exceeds the frame byte limit")]
    FrameLimit,
    #[error("edge stream contains an invalid edge")]
    InvalidEdge,
    #[error("unable to reserve bounded edge storage")]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("malformed edge frame")]
    Malformed,
    #[error("invalid edge frame field")]
    Invalid,
    #[error("edge frame exceeds a configured bound")]
    Limit,
    #[error("edge frame source and reference evidence do not share the requested read snapshot")]
    SnapshotMismatch,
    #[error("edge frame source or reference evidence is not complete")]
    IncompleteEvidence,
    #[error("unable to reserve bounded edge frame storage")]
    Allocation,
    #[error("edge frame cursor is not strictly increasing")]
    CursorOrder,
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotReadError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Stream(#[from] StreamError<Infallible>),
    #[error("PostgreSQL edge cursor could not advance")]
    Cursor,
}

#[derive(Debug, thiserror::Error)]
pub enum AssessmentEvidenceError {
    #[error(transparent)]
    Scope(#[from] ScopeExportError),
    #[error(transparent)]
    Edges(#[from] SnapshotReadError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub struct AssessmentEvidence<'a> {
    pub scopes: ScopeExport<'a>,
    pub edges: EdgeFrame,
}

pub async fn read_assessment_evidence<'a>(
    database: &PostgresDatabase,
    sweep_id: &str,
    requested: &'a [Vec<u8>],
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<AssessmentEvidence<'a>, AssessmentEvidenceError> {
    let mut snapshot = database.snapshot().await?;
    let draft = async {
        let scopes = read_scopes_in_snapshot(&mut snapshot, sweep_id, requested, cancel).await?;
        let edges = EdgeFrame::from_postgres_snapshot(&mut snapshot).await?;
        Ok::<_, AssessmentEvidenceError>(AssessmentEvidence { scopes, edges })
    };
    let draft = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(ScopeExportError::Cancelled.into()),
        result = draft => result,
    };
    match super::s09::settle_result(draft, cancel.is_cancelled()) {
        super::s09::Settlement::Commit(evidence) => {
            snapshot.finish().await?;
            Ok(evidence)
        }
        super::s09::Settlement::Rollback(error) => {
            snapshot.rollback().await?;
            Err(error)
        }
        super::s09::Settlement::Cancel => {
            snapshot.rollback().await?;
            Err(ScopeExportError::Cancelled.into())
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeFrame {
    snapshot_id: u64,
    source_status: ReadStatus,
    reference_status: ReadStatus,
    rows: Vec<(Cursor, Edge)>,
}

impl EdgeFrame {
    pub async fn from_postgres_database(
        database: &PostgresDatabase,
    ) -> Result<Self, SnapshotReadError> {
        let mut snapshot = database.snapshot().await?;
        let frame = Self::from_postgres_snapshot(&mut snapshot).await?;
        snapshot.finish().await?;
        Ok(frame)
    }

    pub async fn from_postgres_snapshot(
        snapshot: &mut PostgresSnapshot,
    ) -> Result<Self, SnapshotReadError> {
        Self::read_postgres_snapshot(snapshot).await
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub fn from_stream<E>(
        expected_snapshot_id: u64,
        source_status: ReadStatus,
        reference_status: ReadStatus,
        rows: impl IntoIterator<Item = Result<(Cursor, Edge), E>>,
    ) -> Result<Self, StreamError<E>> {
        validate_statuses(expected_snapshot_id, source_status, reference_status)?;
        let mut builder = EdgeFrameBuilder::new(
            expected_snapshot_id,
            source_status,
            reference_status,
        );
        for row in rows {
            builder.push(row)?;
        }
        builder.finish()
    }

    async fn read_postgres_snapshot(
        snapshot: &mut PostgresSnapshot,
    ) -> Result<Self, SnapshotReadError> {
        const EDGE_BATCH: usize = 256;
        let snapshot_id = snapshot.snapshot_id();
        let source_status = if snapshot.all_edges_visible().await? {
            ReadStatus::complete(snapshot_id)
        } else {
            ReadStatus {
                snapshot_id,
                outcome: ScopeOutcome::Partial,
            }
        };
        let reference_status = if snapshot.all_references_resolved().await? {
            ReadStatus::complete(snapshot_id)
        } else {
            ReadStatus {
                snapshot_id,
                outcome: ScopeOutcome::Partial,
            }
        };
        validate_statuses(snapshot_id, source_status, reference_status)?;
        let mut builder = EdgeFrameBuilder::new(snapshot_id, source_status, reference_status);
        let mut next_edge_id = 1u64;
        let mut failure = None;
        snapshot
            .visit_stored_edges(EDGE_BATCH, |stored| {
                let row = postgres_edge(stored).and_then(|edge| {
                    let cursor = Cursor::new(snapshot_id, next_edge_id)
                        .map_err(|_| SnapshotReadError::Cursor)?;
                    let next = next_edge_id
                        .checked_add(1)
                        .ok_or(SnapshotReadError::Cursor)?;
                    builder
                        .push(Ok::<_, Infallible>((cursor, edge)))
                        .map_err(SnapshotReadError::Stream)?;
                    next_edge_id = next;
                    Ok(())
                });
                if let Err(error) = row {
                    failure = Some(error);
                    false
                } else {
                    true
                }
            })
            .await?;
        if let Some(error) = failure {
            return Err(error);
        }
        builder.finish().map_err(SnapshotReadError::from)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(snapshot => ensures snapshot == self.snapshot_id))]
    pub fn snapshot_id(&self) -> u64 {
        self.snapshot_id
    }

    pub fn source_status(&self) -> ReadStatus {
        self.source_status
    }

    pub fn reference_status(&self) -> ReadStatus {
        self.reference_status
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(rows => ensures rows@ == self.rows@))]
    pub fn rows(&self) -> &[(Cursor, Edge)] {
        &self.rows
    }

    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.rows.iter().map(|(_, edge)| edge)
    }

    pub fn try_from_ordered_rows(
        snapshot_id: u64,
        source_status: ReadStatus,
        reference_status: ReadStatus,
        rows: Vec<(Cursor, Edge)>,
    ) -> Result<Self, FrameError> {
        match decision::snapshot_admission_code(
            snapshot_id,
            source_status.snapshot_id,
            reference_status.snapshot_id,
            source_status.outcome == ScopeOutcome::Complete,
            reference_status.outcome == ScopeOutcome::Complete,
        ) {
            0 => {}
            1 => return Err(FrameError::SnapshotMismatch),
            _ => return Err(FrameError::IncompleteEvidence),
        }
        frame_wire_len(&rows)?;
        Ok(Self {
            snapshot_id,
            source_status,
            reference_status,
            rows,
        })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub fn encode_to_vec(&self) -> Result<Vec<u8>, FrameError> {
        if self.rows.len() > MAX_EDGE_ROWS {
            return Err(FrameError::Limit);
        }
        match decision::snapshot_admission_code(
            self.snapshot_id,
            self.source_status.snapshot_id,
            self.reference_status.snapshot_id,
            self.source_status.outcome == ScopeOutcome::Complete,
            self.reference_status.outcome == ScopeOutcome::Complete,
        ) {
            0 => {}
            1 => return Err(FrameError::SnapshotMismatch),
            _ => return Err(FrameError::IncompleteEvidence),
        }
        let row_count = u32::try_from(self.rows.len()).map_err(|_| FrameError::Limit)?;
        let frame_bytes = frame_wire_len(&self.rows)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(frame_bytes)
            .map_err(|_| FrameError::Allocation)?;
        let mut writer = Writer { bytes };
        writer.put(MAGIC)?;
        writer.put(&[VERSION])?;
        let snapshot_bytes = decision::u64_wire_bytes(self.snapshot_id);
        writer.put(&snapshot_bytes)?;
        write_status(&mut writer, self.source_status)?;
        write_status(&mut writer, self.reference_status)?;
        let row_count_bytes = decision::u32_wire_bytes(row_count);
        writer.put(&row_count_bytes)?;
        for (cursor, edge) in &self.rows {
            let (source_bytes, edge_bytes) =
                decision::cursor_wire_bytes(cursor.source_id, cursor.edge_id);
            writer.put(&source_bytes)?;
            writer.put(&edge_bytes)?;
            writer.edge_identity(edge_wire_identity(edge))?;
        }
        Ok(writer.bytes)
    }

    pub fn decode(input: &[u8]) -> Result<Self, FrameError> {
        if input.len() > MAX_FRAME_BYTES {
            return Err(FrameError::Limit);
        }
        let mut reader = Reader { input, position: 0 };
        if reader.take(MAGIC.len())? != MAGIC || reader.u8()? != VERSION {
            return Err(FrameError::Malformed);
        }
        let snapshot_id = reader.u64()?;
        let source_status = read_status(&mut reader)?;
        let reference_status = read_status(&mut reader)?;
        match decision::snapshot_admission_code(
            snapshot_id,
            source_status.snapshot_id,
            reference_status.snapshot_id,
            source_status.outcome == ScopeOutcome::Complete,
            reference_status.outcome == ScopeOutcome::Complete,
        ) {
            0 => {}
            1 => return Err(FrameError::SnapshotMismatch),
            _ => return Err(FrameError::IncompleteEvidence),
        }
        let row_count = usize::try_from(reader.u32()?).map_err(|_| FrameError::Limit)?;
        if !frame_row_count_admitted(row_count, reader.remaining()) {
            return Err(FrameError::Limit);
        }
        let mut rows = Vec::new();
        let mut previous = None;
        for _ in 0..row_count {
            let (source_id, edge_id) = reader.cursor()?;
            let cursor = Cursor::new(source_id, edge_id).map_err(|_| FrameError::Invalid)?;
            if previous.is_some_and(|last: Cursor| !cursor.is_after(&last)) {
                return Err(FrameError::CursorOrder);
            }
            let identity = reader.edge_identity()?;
            let source = source_from_code(identity.source).ok_or(FrameError::Invalid)?;
            let (from_fields, to_fields, relation_field) =
                decision::edge_wire_key_fields(identity.wire_text_fields());
            let from = parse_key_parts(from_fields)?;
            let to = parse_key_parts(to_fields)?;
            let relation = Relation::parse(relation_field).map_err(|_| FrameError::Invalid)?;
            rows.try_reserve(1).map_err(|_| FrameError::Allocation)?;
            rows.push((
                cursor,
                Edge {
                    from,
                    to,
                    relation,
                    source,
                },
            ));
            previous = Some(cursor);
        }
        if !reader.is_finished() {
            return Err(FrameError::Malformed);
        }
        Ok(Self {
            snapshot_id,
            source_status,
            reference_status,
            rows,
        })
    }
}

struct EdgeFrameBuilder {
    snapshot_id: u64,
    source_status: ReadStatus,
    reference_status: ReadStatus,
    admission: decision::StreamAdmissionState,
    rows: Vec<(Cursor, Edge)>,
}

impl EdgeFrameBuilder {
    fn new(snapshot_id: u64, source_status: ReadStatus, reference_status: ReadStatus) -> Self {
        Self {
            snapshot_id,
            source_status,
            reference_status,
            admission: decision::initial_stream_admission_state(FRAME_HEADER_BYTES),
            rows: Vec::new(),
        }
    }

    fn push<E>(&mut self, row: Result<(Cursor, Edge), E>) -> Result<(), StreamError<E>> {
        let (cursor, edge) = decision::consume_stream_item(row, self.admission)?.0;
        let identity = edge_wire_identity(&edge);
        let edge_length = edge_wire_len(&edge);
        let admitted = match decision::admit_stream_row(
            self.admission,
            cursor.source_id,
            cursor.edge_id,
            identity,
            edge_length.as_ref().ok().copied(),
        ) {
            Ok(admitted) => admitted,
            Err(decision::StreamRowError::CursorOrder) => return Err(StreamError::CursorOrder),
            Err(decision::StreamRowError::RowLimit) => return Err(StreamError::RowLimit),
            Err(decision::StreamRowError::FrameLimit) => {
                return Err(match edge_length {
                    Err(EdgeWireError::Invalid) => StreamError::InvalidEdge,
                    _ => StreamError::FrameLimit,
                });
            }
        };
        self.rows.try_reserve(1).map_err(|_| StreamError::Allocation)?;
        self.admission = admitted.next_state();
        self.rows.push((cursor, edge));
        Ok(())
    }

    fn finish<E>(self) -> Result<EdgeFrame, StreamError<E>> {
        publish_stream_result(
            self.snapshot_id,
            self.source_status,
            self.reference_status,
            Ok(self.rows),
        )
    }
}

fn validate_statuses<E>(
    expected_snapshot_id: u64,
    source_status: ReadStatus,
    reference_status: ReadStatus,
) -> Result<(), StreamError<E>> {
    match decision::snapshot_admission_code(
        expected_snapshot_id,
        source_status.snapshot_id,
        reference_status.snapshot_id,
        source_status.outcome == ScopeOutcome::Complete,
        reference_status.outcome == ScopeOutcome::Complete,
    ) {
        0 => Ok(()),
        1 => Err(StreamError::SnapshotMismatch),
        _ => Err(StreamError::IncompleteEvidence),
    }
}

fn postgres_edge(stored: &GraphEdge) -> Result<Edge, SnapshotReadError> {
    let source = match stored.provenance.as_str() {
        "model" => EdgeSource::Model,
        "reviewed-rule" => EdgeSource::ReviewedRule,
        "inferred-exact" => EdgeSource::InferredExact,
        _ => return Err(StoreError::StoredRow.into()),
    };
    Ok(Edge {
        from: stored.from.resource_key()?,
        to: stored.to.resource_key()?,
        relation: Relation::parse(&stored.relation).map_err(StoreError::from)?,
        source,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(published => ensures
    published.is_err() == rows.is_err(),
    match (published, rows) {
        (Ok(frame), Ok(expected_rows)) => frame.rows@ == expected_rows@,
        (Err(_), Err(_)) => true,
        _ => false,
    },
))]
fn publish_stream_result<E>(
    snapshot_id: u64,
    source_status: ReadStatus,
    reference_status: ReadStatus,
    rows: Result<Vec<(Cursor, Edge)>, StreamError<E>>,
) -> Result<EdgeFrame, StreamError<E>> {
    match rows {
        Ok(rows) => Ok(EdgeFrame {
            snapshot_id,
            source_status,
            reference_status,
            rows,
        }),
        Err(error) => Err(error),
    }
}

fn outcome_code(outcome: ScopeOutcome) -> u8 {
    match outcome {
        ScopeOutcome::Complete => 0,
        ScopeOutcome::Partial => 1,
        ScopeOutcome::Inaccessible => 2,
        ScopeOutcome::Unsupported => 3,
        ScopeOutcome::Failed => 4,
        ScopeOutcome::Unobserved => 5,
    }
}

fn outcome_from_code(code: u8) -> Option<ScopeOutcome> {
    match code {
        0 => Some(ScopeOutcome::Complete),
        1 => Some(ScopeOutcome::Partial),
        2 => Some(ScopeOutcome::Inaccessible),
        3 => Some(ScopeOutcome::Unsupported),
        4 => Some(ScopeOutcome::Failed),
        5 => Some(ScopeOutcome::Unobserved),
        _ => None,
    }
}

fn write_status(writer: &mut Writer, status: ReadStatus) -> Result<(), FrameError> {
    let snapshot_bytes = decision::u64_wire_bytes(status.snapshot_id);
    writer.put(&snapshot_bytes)?;
    writer.put(&[outcome_code(status.outcome)])
}

fn read_status(reader: &mut Reader<'_>) -> Result<ReadStatus, FrameError> {
    let snapshot_id = reader.u64()?;
    let outcome = outcome_from_code(reader.u8()?).ok_or(FrameError::Invalid)?;
    Ok(ReadStatus {
        snapshot_id,
        outcome,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    code == match source {
        EdgeSource::Model => 1u8,
        EdgeSource::ReviewedRule => 2u8,
        EdgeSource::InferredExact => 3u8,
    },
))]
fn source_code(source: EdgeSource) -> u8 {
    match source {
        EdgeSource::Model => 1,
        EdgeSource::ReviewedRule => 2,
        EdgeSource::InferredExact => 3,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(source => ensures
    source == match code {
        1 => Some(EdgeSource::Model),
        2 => Some(EdgeSource::ReviewedRule),
        3 => Some(EdgeSource::InferredExact),
        _ => None,
    },
))]
fn source_from_code(code: u8) -> Option<EdgeSource> {
    match code {
        1 => Some(EdgeSource::Model),
        2 => Some(EdgeSource::ReviewedRule),
        3 => Some(EdgeSource::InferredExact),
        _ => None,
    }
}


#[cfg_attr(flux, flux::sig(fn(row_count: usize, remaining: usize) -> bool[row_count <= MAX_EDGE_ROWS && row_count <= remaining / MIN_ROW_BYTES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (row_count <= MAX_EDGE_ROWS && row_count <= remaining / MIN_ROW_BYTES),
))]
fn frame_row_count_admitted(row_count: usize, remaining: usize) -> bool {
    row_count <= MAX_EDGE_ROWS && row_count <= remaining / MIN_ROW_BYTES
}

#[cfg_attr(flux, flux::sig(fn(bytes: usize) -> bool[bytes <= MAX_FRAME_BYTES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (bytes <= MAX_FRAME_BYTES),
))]
fn frame_bytes_admitted(bytes: usize) -> bool {
    bytes <= MAX_FRAME_BYTES
}

fn frame_wire_len(rows: &[(Cursor, Edge)]) -> Result<usize, FrameError> {
    if rows.len() > MAX_EDGE_ROWS {
        return Err(FrameError::Limit);
    }
    let mut total_bytes = FRAME_HEADER_BYTES;
    let mut previous = None;
    for (cursor, edge) in rows {
        if Cursor::new(cursor.source_id, cursor.edge_id).is_err()
            || previous.is_some_and(|last: Cursor| !cursor.is_after(&last))
        {
            return Err(FrameError::CursorOrder);
        }
        previous = Some(*cursor);
        let edge_bytes = edge_wire_len(edge).map_err(|error| match error {
            EdgeWireError::Invalid => FrameError::Invalid,
            EdgeWireError::Limit => FrameError::Limit,
        })?;
        total_bytes = total_bytes
            .checked_add(edge_bytes)
            .filter(|length| frame_bytes_admitted(*length))
            .ok_or(FrameError::Limit)?;
    }
    Ok(total_bytes)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.from_account@ == edge.from.account.as_str()@,
    identity.from_region@ == edge.from.region.as_str()@,
    identity.from_kind@ == edge.from.kind.as_str()@,
    identity.from_id@ == edge.from.id.as_str()@,
    identity.to_account@ == edge.to.account.as_str()@,
    identity.to_region@ == edge.to.region.as_str()@,
    identity.to_kind@ == edge.to.kind.as_str()@,
    identity.to_id@ == edge.to.id.as_str()@,
    identity.relation@ == edge.relation.as_str()@,
    source_from_code(identity.source) == Some(edge.source),
))]
fn edge_wire_identity(edge: &Edge) -> decision::EdgeWireIdentity<'_> {
    decision::edge_wire_identity_from_parts(
        [
            edge.from.account.as_str(),
            edge.from.region.as_str(),
            edge.from.kind.as_str(),
            edge.from.id.as_str(),
        ],
        [
            edge.to.account.as_str(),
            edge.to.region.as_str(),
            edge.to.kind.as_str(),
            edge.to.id.as_str(),
        ],
        edge.relation.as_str(),
        source_code(edge.source),
    )
}

#[derive(Clone, Copy)]
enum EdgeWireError {
    Invalid,
    Limit,
}

fn edge_wire_len(edge: &Edge) -> Result<usize, EdgeWireError> {
    if !AccountId::is_valid(edge.from.account.as_str())
        || !Region::is_valid(edge.from.region.as_str())
        || !Kind::is_valid(edge.from.kind.as_str())
        || !ResourceId::is_valid(edge.from.id.as_str())
        || !AccountId::is_valid(edge.to.account.as_str())
        || !Region::is_valid(edge.to.region.as_str())
        || !Kind::is_valid(edge.to.kind.as_str())
        || !ResourceId::is_valid(edge.to.id.as_str())
        || !Relation::is_valid(edge.relation.as_str())
    {
        return Err(EdgeWireError::Invalid);
    }
    edge_wire_identity(edge)
        .wire_len()
        .ok_or(EdgeWireError::Limit)
}

fn parse_key_parts(parts: [&str; 4]) -> Result<ResourceKey, FrameError> {
    let [account, region, kind, id] = parts;
    Ok(ResourceKey {
        account: AccountId::parse(account).map_err(|_| FrameError::Invalid)?,
        region: Region::parse(region).map_err(|_| FrameError::Invalid)?,
        kind: Kind::parse(kind).map_err(|_| FrameError::Invalid)?,
        id: ResourceId::parse(id).map_err(|_| FrameError::Invalid)?,
    })
}

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> self.bytes@ == old(self).bytes@ + bytes@,
    ))]
    fn put(&mut self, bytes: &[u8]) -> Result<(), FrameError> {
        if bytes.len() > MAX_FRAME_BYTES.saturating_sub(self.bytes.len()) {
            return Err(FrameError::Limit);
        }
        self.bytes
            .try_reserve(bytes.len())
            .map_err(|_| FrameError::Allocation)?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> self.bytes@ == old(self).bytes@
            + field.length()@
            + decision::wire_text_bytes(field.text())@,
    ))]
    fn wire_text_field(
        &mut self,
        field: decision::WireTextField<'_>,
    ) -> Result<(), FrameError> {
        let length = field.length();
        let bytes = decision::wire_text_bytes(field.text());
        self.put(&length)?;
        self.put(bytes)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> match decision::encode_edge_frame_fields(identity) {
            Some((fields, source)) => self.bytes@ == old(self).bytes@
                + fields@[0].length()@ + decision::wire_text_bytes(fields@[0].text())@
                + fields@[1].length()@ + decision::wire_text_bytes(fields@[1].text())@
                + fields@[2].length()@ + decision::wire_text_bytes(fields@[2].text())@
                + fields@[3].length()@ + decision::wire_text_bytes(fields@[3].text())@
                + fields@[4].length()@ + decision::wire_text_bytes(fields@[4].text())@
                + fields@[5].length()@ + decision::wire_text_bytes(fields@[5].text())@
                + fields@[6].length()@ + decision::wire_text_bytes(fields@[6].text())@
                + fields@[7].length()@ + decision::wire_text_bytes(fields@[7].text())@
                + fields@[8].length()@ + decision::wire_text_bytes(fields@[8].text())@
                + [source]@,
            None => false,
        },
    ))]
    fn edge_identity(
        &mut self,
        identity: decision::EdgeWireIdentity<'_>,
    ) -> Result<(), FrameError> {
        let (fields, source) = decision::encode_edge_frame_fields(identity)
            .ok_or(FrameError::Limit)?;
        self.wire_text_field(fields[0])?;
        self.wire_text_field(fields[1])?;
        self.wire_text_field(fields[2])?;
        self.wire_text_field(fields[3])?;
        self.wire_text_field(fields[4])?;
        self.wire_text_field(fields[5])?;
        self.wire_text_field(fields[6])?;
        self.wire_text_field(fields[7])?;
        self.wire_text_field(fields[8])?;
        self.put(&[source])
    }
}

struct Reader<'a> {
    input: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_ok() ==> match result {
            Ok(bytes) => bytes@ == old(self).input@.subrange(
                old(self).position as int,
                old(self).position as int + length as int,
            ) && self.position as int == old(self).position as int + length as int,
            Err(_) => false,
        },
        result.is_err() ==> self.position == old(self).position,
    ))]
    fn take(&mut self, length: usize) -> Result<&'a [u8], FrameError> {
        let end = self
            .position
            .checked_add(length)
            .filter(|end| *end <= self.input.len())
            .ok_or(FrameError::Malformed)?;
        let bytes = self
            .input
            .get(self.position..end)
            .ok_or(FrameError::Malformed)?;
        self.position = end;
        Ok(bytes)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        match value {
            Ok(byte) => self.position as int == old(self).position as int + 1
                && old(self).input@.subrange(
                    old(self).position as int,
                    old(self).position as int + 1,
                ) == [byte]@,
            Err(_) => true,
        },
    ))]
    fn u8(&mut self) -> Result<u8, FrameError> {
        self.take(1)?
            .first()
            .copied()
            .ok_or(FrameError::Malformed)
    }

    fn u32(&mut self) -> Result<u32, FrameError> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| FrameError::Malformed)?;
        Ok(decision::u32_from_wire_bytes(bytes))
    }

    fn u64(&mut self) -> Result<u64, FrameError> {
        let bytes: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| FrameError::Malformed)?;
        Ok(decision::u64_from_wire_bytes(bytes))
    }

    fn cursor(&mut self) -> Result<(u64, u64), FrameError> {
        let source: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| FrameError::Malformed)?;
        let edge: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| FrameError::Malformed)?;
        Ok(decision::cursor_from_wire_bytes(source, edge))
    }

    fn edge_identity(&mut self) -> Result<decision::EdgeWireIdentity<'a>, FrameError> {
        let fields = [
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
            self.wire_text_field()?,
        ];
        Ok(decision::decode_edge_frame_fields(fields, self.u8()?))
    }

    fn wire_text_field(&mut self) -> Result<decision::WireTextField<'a>, FrameError> {
        let length = self.take(4)?.try_into().map_err(|_| FrameError::Malformed)?;
        let text_length = usize::try_from(decision::u32_from_wire_bytes(length))
            .map_err(|_| FrameError::Limit)?;
        let bytes = self.take(text_length)?;
        let text = std::str::from_utf8(bytes).map_err(|_| FrameError::Invalid)?;
        decision::decode_wire_text_field(length, text).ok_or(FrameError::Invalid)
    }

    fn remaining(&self) -> usize {
        self.input.len().saturating_sub(self.position)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(finished => ensures
        finished == (self.position == self.input.len()),
    ))]
    fn is_finished(&self) -> bool {
        self.position == self.input.len()
    }
}

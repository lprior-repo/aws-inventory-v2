#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "decision/wire.rs"]
pub(super) mod wire;
pub(super) use self::wire::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StreamAdmissionState {
    pub(super) previous: Option<(u64, u64)>,
    pub(super) row_count: usize,
    pub(super) frame_bytes: usize,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn stream_cursor_admitted_spec(
        previous: Option<(u64, u64)>,
        source: u64,
        edge: u64,
    ) -> bool {
        source != 0u64 && match previous {
            None => true,
            Some((previous_source, previous_edge)) =>
                cursor_advances_spec(previous_source, previous_edge, source, edge),
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    impl StreamAdmissionState {
        pub(super) closed spec fn previous_view(&self) -> Option<(u64, u64)> {
            self.previous
        }

        pub(super) closed spec fn row_count_view(&self) -> usize {
            self.row_count
        }

        pub(super) closed spec fn frame_bytes_view(&self) -> usize {
            self.frame_bytes
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state.previous_view() == None,
    state.row_count_view() == 0,
    state.frame_bytes_view() == frame_bytes,
))]
pub(super) const fn initial_stream_admission_state(frame_bytes: usize) -> StreamAdmissionState {
    StreamAdmissionState {
        previous: None,
        row_count: 0,
        frame_bytes,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AdmittedStreamRow<'a> {
    pub(super) next_state: StreamAdmissionState,
    pub(super) identity: EdgeWireIdentity<'a>,
}





#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == stream_cursor_admitted_spec(previous, source, edge),
))]
pub(super) fn stream_cursor_admitted(
    previous: Option<(u64, u64)>,
    source: u64,
    edge: u64,
) -> bool {
    if source == 0 {
        return false;
    }
    match previous {
        None => true,
        Some((previous_source, previous_edge)) => {
            cursor_advances(previous_source, previous_edge, source, edge)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == ((row_count as int) < super::MAX_EDGE_ROWS as int),
))]
pub(super) fn stream_row_count_admitted(row_count: usize) -> bool {
    row_count < super::MAX_EDGE_ROWS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next.is_some() == (frame_bytes as int + row_bytes as int <= super::MAX_FRAME_BYTES as int),
    match next {
        Some(value) => value as int == frame_bytes as int + row_bytes as int,
        None => true,
    },
))]
pub(super) fn next_frame_bytes(frame_bytes: usize, row_bytes: usize) -> Option<usize> {
    match frame_bytes.checked_add(row_bytes) {
        Some(length) if length <= super::MAX_FRAME_BYTES => Some(length),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StreamRowError {
    CursorOrder,
    RowLimit,
    FrameLimit,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted.is_ok() == (
        source != 0u64
        && match state.previous_view() {
            None => true,
            Some((previous_source, previous_edge)) =>
                (source > previous_source)
                    || (source == previous_source && edge > previous_edge),
        }
        && state.row_count_view() < super::MAX_EDGE_ROWS
        && match row_bytes {
            Some(bytes) => state.frame_bytes_view() as int + bytes as int
                <= super::MAX_FRAME_BYTES as int,
            None => false,
        }
    ),
    match admitted {
        Ok(value) => {
            value.next_state_view().previous_view() == Some((source, edge))
            && value.next_state_view().row_count_view() as int
                == state.row_count_view() as int + 1
            && match row_bytes {
                Some(bytes) => value.next_state_view().frame_bytes_view() as int
                    == state.frame_bytes_view() as int + bytes as int,
                None => false,
            }
            && value.identity_view().same_as(&identity)
        },
        Err(StreamRowError::CursorOrder) =>
            !stream_cursor_admitted_spec(state.previous_view(), source, edge),
        Err(StreamRowError::RowLimit) =>
            stream_cursor_admitted_spec(state.previous_view(), source, edge)
                && !((state.row_count_view() as int) < (super::MAX_EDGE_ROWS as int)),
        Err(StreamRowError::FrameLimit) =>
            stream_cursor_admitted_spec(state.previous_view(), source, edge)
                && ((state.row_count_view() as int) < (super::MAX_EDGE_ROWS as int))
                && match row_bytes {
                    None => true,
                    Some(bytes) => state.frame_bytes_view() as int + bytes as int
                        > super::MAX_FRAME_BYTES as int,
                },
    },
))]
pub(super) fn admit_stream_row<'a>(
    state: StreamAdmissionState,
    source: u64,
    edge: u64,
    identity: EdgeWireIdentity<'a>,
    row_bytes: Option<usize>,
) -> Result<AdmittedStreamRow<'a>, StreamRowError> {
    if !stream_cursor_admitted(state.previous, source, edge) {
        return Err(StreamRowError::CursorOrder);
    }
    if !stream_row_count_admitted(state.row_count) {
        return Err(StreamRowError::RowLimit);
    }
    let Some(row_bytes) = row_bytes else {
        return Err(StreamRowError::FrameLimit);
    };
    let Some(frame_bytes) = next_frame_bytes(state.frame_bytes, row_bytes) else {
        return Err(StreamRowError::FrameLimit);
    };
    Ok(AdmittedStreamRow {
        next_state: StreamAdmissionState {
            previous: Some((source, edge)),
            row_count: state.row_count.checked_add(1).ok_or(StreamRowError::RowLimit)?,
            frame_bytes,
        },
        identity,
    })
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(consumed => ensures
    consumed.is_err() == item.is_err(),
    consumed.is_err() ==> matches!(consumed, Err(super::StreamError::Stream(_))),
    match consumed {
        Ok((_, next_state)) => next_state == state,
        Err(_) => true,
    },
))]
pub(super) fn consume_stream_item<T, E>(
    item: Result<T, E>,
    state: StreamAdmissionState,
) -> Result<(T, StreamAdmissionState), super::StreamError<E>> {
    match item {
        Ok(value) => Ok((value, state)),
        Err(error) => Err(super::StreamError::Stream(error)),
    }
}

#[cfg_attr(flux, flux::sig(fn(source_id: u64) -> bool[source_id != 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (source_id != 0u64),
))]
pub(super) fn source_id_valid(source_id: u64) -> bool {
    source_id != 0
}

#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == (left == right),
))]
pub(super) fn source_ids_equal(left: u64, right: u64) -> bool {
    left == right
}

#[cfg_attr(flux, flux::sig(fn(expected: u64, source: u64, reference: u64, source_complete: bool, reference_complete: bool) -> u8{v: (v == 0 && expected != 0 && expected == source && expected == reference && source_complete && reference_complete) || (v == 1 && (expected == 0 || expected != source || expected != reference)) || (v == 2 && expected != 0 && expected == source && expected == reference && (!source_complete || !reference_complete))}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    code == if expected == 0 || expected != source || expected != reference {
        1u8
    } else if !source_complete || !reference_complete {
        2u8
    } else {
        0u8
    },
))]
pub(super) fn snapshot_admission_code(
    expected: u64,
    source: u64,
    reference: u64,
    source_complete: bool,
    reference_complete: bool,
) -> u8 {
    if expected == 0 || expected != source || expected != reference {
        1
    } else if !source_complete || !reference_complete {
        2
    } else {
        0
    }
}

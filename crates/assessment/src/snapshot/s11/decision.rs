#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures
    bytes@[0] == (value >> 56) as u8,
    bytes@[1] == (value >> 48) as u8,
    bytes@[2] == (value >> 40) as u8,
    bytes@[3] == (value >> 32) as u8,
    bytes@[4] == (value >> 24) as u8,
    bytes@[5] == (value >> 16) as u8,
    bytes@[6] == (value >> 8) as u8,
    bytes@[7] == value as u8,
))]
pub(super) fn u64_wire_bytes(value: u64) -> [u8; 8] {
    value.to_be_bytes()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded == ((bytes@[0] as u64) << 56)
        | ((bytes@[1] as u64) << 48)
        | ((bytes@[2] as u64) << 40)
        | ((bytes@[3] as u64) << 32)
        | ((bytes@[4] as u64) << 24)
        | ((bytes@[5] as u64) << 16)
        | ((bytes@[6] as u64) << 8)
        | bytes@[7] as u64,
))]
pub(super) fn u64_from_wire_bytes(bytes: [u8; 8]) -> u64 {
    u64::from_be_bytes(bytes)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(wire => ensures
    wire.0@[0] == (source >> 56) as u8,
    wire.0@[1] == (source >> 48) as u8,
    wire.0@[2] == (source >> 40) as u8,
    wire.0@[3] == (source >> 32) as u8,
    wire.0@[4] == (source >> 24) as u8,
    wire.0@[5] == (source >> 16) as u8,
    wire.0@[6] == (source >> 8) as u8,
    wire.0@[7] == source as u8,
    wire.1@[0] == (edge >> 56) as u8,
    wire.1@[1] == (edge >> 48) as u8,
    wire.1@[2] == (edge >> 40) as u8,
    wire.1@[3] == (edge >> 32) as u8,
    wire.1@[4] == (edge >> 24) as u8,
    wire.1@[5] == (edge >> 16) as u8,
    wire.1@[6] == (edge >> 8) as u8,
    wire.1@[7] == edge as u8,
))]
pub(super) fn cursor_wire_bytes(source: u64, edge: u64) -> ([u8; 8], [u8; 8]) {
    (u64_wire_bytes(source), u64_wire_bytes(edge))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded.0 == ((source@[0] as u64) << 56)
        | ((source@[1] as u64) << 48)
        | ((source@[2] as u64) << 40)
        | ((source@[3] as u64) << 32)
        | ((source@[4] as u64) << 24)
        | ((source@[5] as u64) << 16)
        | ((source@[6] as u64) << 8)
        | source@[7] as u64,
    decoded.1 == ((edge@[0] as u64) << 56)
        | ((edge@[1] as u64) << 48)
        | ((edge@[2] as u64) << 40)
        | ((edge@[3] as u64) << 32)
        | ((edge@[4] as u64) << 24)
        | ((edge@[5] as u64) << 16)
        | ((edge@[6] as u64) << 8)
        | edge@[7] as u64,
))]
pub(super) fn cursor_from_wire_bytes(source: [u8; 8], edge: [u8; 8]) -> (u64, u64) {
    (
        u64_from_wire_bytes(source),
        u64_from_wire_bytes(edge),
    )
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures
    bytes@[0] == (value >> 24) as u8,
    bytes@[1] == (value >> 16) as u8,
    bytes@[2] == (value >> 8) as u8,
    bytes@[3] == value as u8,
))]
pub(super) fn u32_wire_bytes(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded == ((bytes@[0] as u32) << 24)
        | ((bytes@[1] as u32) << 16)
        | ((bytes@[2] as u32) << 8)
        | bytes@[3] as u32,
))]
pub(super) fn u32_from_wire_bytes(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct WireTextField<'a> {
    length: [u8; 4],
    text: &'a str,
}

impl<'a> WireTextField<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(length => ensures length == self.length))]
    pub(super) fn length(&self) -> [u8; 4] {
        self.length
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(text => ensures text@ == self.text@))]
    pub(super) fn text(&self) -> &'a str {
        self.text
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(encoded => ensures
    encoded.is_some() == (value@.len() <= u32::MAX as int),
    match encoded {
        Some(field) => field.text@ == value@ &&
            u32_from_wire_bytes(field.length) as int == field.text@.len(),
        None => true,
    },
))]
pub(super) fn encode_wire_text_field(value: &str) -> Option<WireTextField<'_>> {
    let length = u32::try_from(value.len()).ok()?;
    Some(WireTextField {
        length: u32_wire_bytes(length),
        text: value,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(field => ensures
    field.is_some() == (u32_from_wire_bytes(length) as int == text@.len()),
    match field {
        Some(value) => value.text@ == text@ && value.length == length,
        None => true,
    },
))]
pub(super) fn decode_wire_text_field<'a>(
    length: [u8; 4],
    text: &'a str,
) -> Option<WireTextField<'a>> {
    if u32::try_from(text.len()).ok()? != u32_from_wire_bytes(length) {
        return None;
    }
    Some(WireTextField { length, text })
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(frame => ensures
    frame.is_some() == (
        identity.from_account@.len() <= u32::MAX as int &&
        identity.from_region@.len() <= u32::MAX as int &&
        identity.from_kind@.len() <= u32::MAX as int &&
        identity.from_id@.len() <= u32::MAX as int &&
        identity.to_account@.len() <= u32::MAX as int &&
        identity.to_region@.len() <= u32::MAX as int &&
        identity.to_kind@.len() <= u32::MAX as int &&
        identity.to_id@.len() <= u32::MAX as int &&
        identity.relation@.len() <= u32::MAX as int
    ),
    match frame {
        Some((fields, source)) =>
            fields@[0].text@ == identity.from_account@ &&
            u32_from_wire_bytes(fields@[0].length) as int == identity.from_account@.len() &&
            fields@[1].text@ == identity.from_region@ &&
            u32_from_wire_bytes(fields@[1].length) as int == identity.from_region@.len() &&
            fields@[2].text@ == identity.from_kind@ &&
            u32_from_wire_bytes(fields@[2].length) as int == identity.from_kind@.len() &&
            fields@[3].text@ == identity.from_id@ &&
            u32_from_wire_bytes(fields@[3].length) as int == identity.from_id@.len() &&
            fields@[4].text@ == identity.to_account@ &&
            u32_from_wire_bytes(fields@[4].length) as int == identity.to_account@.len() &&
            fields@[5].text@ == identity.to_region@ &&
            u32_from_wire_bytes(fields@[5].length) as int == identity.to_region@.len() &&
            fields@[6].text@ == identity.to_kind@ &&
            u32_from_wire_bytes(fields@[6].length) as int == identity.to_kind@.len() &&
            fields@[7].text@ == identity.to_id@ &&
            u32_from_wire_bytes(fields@[7].length) as int == identity.to_id@.len() &&
            fields@[8].text@ == identity.relation@ &&
            u32_from_wire_bytes(fields@[8].length) as int == identity.relation@.len() &&
            source == identity.source,
        None => true,
    },
))]
pub(super) fn encode_edge_frame_fields<'a>(
    identity: EdgeWireIdentity<'a>,
) -> Option<([WireTextField<'a>; 9], u8)> {
    let fields = identity.wire_text_fields();
    Some((
        [
            encode_wire_text_field(fields[0])?,
            encode_wire_text_field(fields[1])?,
            encode_wire_text_field(fields[2])?,
            encode_wire_text_field(fields[3])?,
            encode_wire_text_field(fields[4])?,
            encode_wire_text_field(fields[5])?,
            encode_wire_text_field(fields[6])?,
            encode_wire_text_field(fields[7])?,
            encode_wire_text_field(fields[8])?,
        ],
        identity.source,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.from_account@ == fields@[0].text@,
    identity.from_region@ == fields@[1].text@,
    identity.from_kind@ == fields@[2].text@,
    identity.from_id@ == fields@[3].text@,
    identity.to_account@ == fields@[4].text@,
    identity.to_region@ == fields@[5].text@,
    identity.to_kind@ == fields@[6].text@,
    identity.to_id@ == fields@[7].text@,
    identity.relation@ == fields@[8].text@,
    identity.source == source,
))]
pub(super) fn decode_edge_frame_fields<'a>(
    fields: [WireTextField<'a>; 9],
    source: u8,
) -> EdgeWireIdentity<'a> {
    EdgeWireIdentity::from_wire_text_fields(
        [
            fields[0].text(),
            fields[1].text(),
            fields[2].text(),
            fields[3].text(),
            fields[4].text(),
            fields[5].text(),
            fields[6].text(),
            fields[7].text(),
            fields[8].text(),
        ],
        source,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == value@))]
pub(super) fn wire_text_bytes(value: &str) -> &[u8] {
    value.as_bytes()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    match decoded {
        Some(value) => value@ == bytes@,
        None => true,
    },
))]
pub(super) fn wire_text_from_bytes(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes).ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(roundtripped => ensures
    match roundtripped {
        Some(value) => value.same_as(&identity),
        None => identity.from_account@.len() > u32::MAX as int
            || identity.from_region@.len() > u32::MAX as int
            || identity.from_kind@.len() > u32::MAX as int
            || identity.from_id@.len() > u32::MAX as int
            || identity.to_account@.len() > u32::MAX as int
            || identity.to_region@.len() > u32::MAX as int
            || identity.to_kind@.len() > u32::MAX as int
            || identity.to_id@.len() > u32::MAX as int
            || identity.relation@.len() > u32::MAX as int,
    },
))]
pub(super) fn edge_wire_identity_roundtrip<'a>(
    identity: EdgeWireIdentity<'a>,
) -> Option<EdgeWireIdentity<'a>> {
    let (fields, source) = encode_edge_frame_fields(identity)?;
    Some(decode_edge_frame_fields(fields, source))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(fields => ensures
    fields@[0]@ == from@[0]@,
    fields@[1]@ == from@[1]@,
    fields@[2]@ == from@[2]@,
    fields@[3]@ == from@[3]@,
    fields@[4]@ == to@[0]@,
    fields@[5]@ == to@[1]@,
    fields@[6]@ == to@[2]@,
    fields@[7]@ == to@[3]@,
    fields@[8]@ == relation@,
))]
pub(super) fn edge_wire_text_fields<'a>(
    from: [&'a str; 4],
    to: [&'a str; 4],
    relation: &'a str,
) -> [&'a str; 9] {
    let [from_account, from_region, from_kind, from_id] = from;
    let [to_account, to_region, to_kind, to_id] = to;
    [
        from_account,
        from_region,
        from_kind,
        from_id,
        to_account,
        to_region,
        to_kind,
        to_id,
        relation,
    ]
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.from_account@ == from@[0]@,
    identity.from_region@ == from@[1]@,
    identity.from_kind@ == from@[2]@,
    identity.from_id@ == from@[3]@,
    identity.to_account@ == to@[0]@,
    identity.to_region@ == to@[1]@,
    identity.to_kind@ == to@[2]@,
    identity.to_id@ == to@[3]@,
    identity.relation@ == relation@,
    identity.source == source,
))]
pub(super) fn edge_wire_identity_from_parts<'a>(
    from: [&'a str; 4],
    to: [&'a str; 4],
    relation: &'a str,
    source: u8,
) -> EdgeWireIdentity<'a> {
    EdgeWireIdentity::from_wire_text_fields(
        edge_wire_text_fields(from, to, relation),
        source,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(parts => ensures
    parts.0@[0]@ == fields@[0]@,
    parts.0@[1]@ == fields@[1]@,
    parts.0@[2]@ == fields@[2]@,
    parts.0@[3]@ == fields@[3]@,
    parts.1@[0]@ == fields@[4]@,
    parts.1@[1]@ == fields@[5]@,
    parts.1@[2]@ == fields@[6]@,
    parts.1@[3]@ == fields@[7]@,
    parts.2@ == fields@[8]@,
))]
pub(super) fn edge_wire_key_fields(
    fields: [&str; 9],
) -> ([&str; 4], [&str; 4], &str) {
    let [
        from_account,
        from_region,
        from_kind,
        from_id,
        to_account,
        to_region,
        to_kind,
        to_id,
        relation,
    ] = fields;
    (
        [from_account, from_region, from_kind, from_id],
        [to_account, to_region, to_kind, to_id],
        relation,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StreamAdmissionState {
    previous: Option<(u64, u64)>,
    row_count: usize,
    frame_bytes: usize,
}

impl StreamAdmissionState {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(state => ensures
        state.previous == None,
        state.row_count == 0,
        state.frame_bytes == frame_bytes,
    ))]
    pub(super) const fn initial(frame_bytes: usize) -> Self {
        Self {
            previous: None,
            row_count: 0,
            frame_bytes,
        }
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(previous => ensures previous == self.previous))]
    pub(super) fn previous(&self) -> Option<(u64, u64)> {
        self.previous
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(count => ensures count == self.row_count))]
    pub(super) fn row_count(&self) -> usize {
        self.row_count
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes == self.frame_bytes))]
    pub(super) fn frame_bytes(&self) -> usize {
        self.frame_bytes
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EdgeWireIdentity<'a> {
    pub(super) from_account: &'a str,
    pub(super) from_region: &'a str,
    pub(super) from_kind: &'a str,
    pub(super) from_id: &'a str,
    pub(super) to_account: &'a str,
    pub(super) to_region: &'a str,
    pub(super) to_kind: &'a str,
    pub(super) to_id: &'a str,
    pub(super) relation: &'a str,
    pub(super) source: u8,
}

impl<'a> EdgeWireIdentity<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(bytes => ensures
        match bytes {
            Some(length) => length as int ==
                53 + self.from_account@.len() + self.from_region@.len()
                + self.from_kind@.len() + self.from_id@.len()
                + self.to_account@.len() + self.to_region@.len()
                + self.to_kind@.len() + self.to_id@.len()
                + self.relation@.len(),
            None => true,
        },
    ))]
    pub(super) fn wire_len(&self) -> Option<usize> {
        let key_len = |parts: [&str; 4]| {
            parts.into_iter().try_fold(0usize, |total, part| {
                total.checked_add(4)?.checked_add(part.len())
            })
        };
        16usize
            .checked_add(key_len([
                self.from_account,
                self.from_region,
                self.from_kind,
                self.from_id,
            ])?)?
            .checked_add(key_len([
                self.to_account,
                self.to_region,
                self.to_kind,
                self.to_id,
            ])?)?
            .checked_add(5)?
            .checked_add(self.relation.len())
    }
}

impl<'a> EdgeWireIdentity<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(identity => ensures
        identity.from_account@ == from@[0]@,
        identity.from_region@ == from@[1]@,
        identity.from_kind@ == from@[2]@,
        identity.from_id@ == from@[3]@,
        identity.to_account@ == to@[0]@,
        identity.to_region@ == to@[1]@,
        identity.to_kind@ == to@[2]@,
        identity.to_id@ == to@[3]@,
        identity.relation@ == relation@,
        identity.source == source,
    ))]
    pub(super) fn new(
        from: [&'a str; 4],
        to: [&'a str; 4],
        relation: &'a str,
        source: u8,
    ) -> Self {
        let [from_account, from_region, from_kind, from_id] = from;
        let [to_account, to_region, to_kind, to_id] = to;
        Self {
            from_account,
            from_region,
            from_kind,
            from_id,
            to_account,
            to_region,
            to_kind,
            to_id,
            relation,
            source,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(fields => ensures
        fields@[0]@ == self.from_account@,
        fields@[1]@ == self.from_region@,
        fields@[2]@ == self.from_kind@,
        fields@[3]@ == self.from_id@,
        fields@[4]@ == self.to_account@,
        fields@[5]@ == self.to_region@,
        fields@[6]@ == self.to_kind@,
        fields@[7]@ == self.to_id@,
        fields@[8]@ == self.relation@,
    ))]
    pub(super) fn wire_text_fields(&self) -> [&'a str; 9] {
        edge_wire_text_fields(
            [
                self.from_account,
                self.from_region,
                self.from_kind,
                self.from_id,
            ],
            [
                self.to_account,
                self.to_region,
                self.to_kind,
                self.to_id,
            ],
            self.relation,
        )
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(identity => ensures
        identity.from_account@ == fields@[0]@,
        identity.from_region@ == fields@[1]@,
        identity.from_kind@ == fields@[2]@,
        identity.from_id@ == fields@[3]@,
        identity.to_account@ == fields@[4]@,
        identity.to_region@ == fields@[5]@,
        identity.to_kind@ == fields@[6]@,
        identity.to_id@ == fields@[7]@,
        identity.relation@ == fields@[8]@,
        identity.source == source,
    ))]
    pub(super) fn from_wire_text_fields(
        fields: [&'a str; 9],
        source: u8,
    ) -> Self {
        let [
            from_account,
            from_region,
            from_kind,
            from_id,
            to_account,
            to_region,
            to_kind,
            to_id,
            relation,
        ] = fields;
        Self::new(
            [from_account, from_region, from_kind, from_id],
            [to_account, to_region, to_kind, to_id],
            relation,
            source,
        )
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(equal => ensures
        equal == (
            self.from_account@ == other.from_account@
            && self.from_region@ == other.from_region@
            && self.from_kind@ == other.from_kind@
            && self.from_id@ == other.from_id@
            && self.to_account@ == other.to_account@
            && self.to_region@ == other.to_region@
            && self.to_kind@ == other.to_kind@
            && self.to_id@ == other.to_id@
            && self.relation@ == other.relation@
            && self.source == other.source
        ),
    ))]
    pub(super) fn same_as(&self, other: &Self) -> bool {
        self.from_account == other.from_account
            && self.from_region == other.from_region
            && self.from_kind == other.from_kind
            && self.from_id == other.from_id
            && self.to_account == other.to_account
            && self.to_region == other.to_region
            && self.to_kind == other.to_kind
            && self.to_id == other.to_id
            && self.relation == other.relation
            && self.source == other.source
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AdmittedStreamRow<'a> {
    next_state: StreamAdmissionState,
    identity: EdgeWireIdentity<'a>,
}

impl<'a> AdmittedStreamRow<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(state => ensures state == self.next_state))]
    pub(super) fn next_state(&self) -> StreamAdmissionState {
        self.next_state
    }

    #[cfg(inventory_verus)]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(identity => ensures
        identity.from_account@ == self.identity.from_account@,
        identity.from_region@ == self.identity.from_region@,
        identity.from_kind@ == self.identity.from_kind@,
        identity.from_id@ == self.identity.from_id@,
        identity.to_account@ == self.identity.to_account@,
        identity.to_region@ == self.identity.to_region@,
        identity.to_kind@ == self.identity.to_kind@,
        identity.to_id@ == self.identity.to_id@,
        identity.relation@ == self.identity.relation@,
        identity.source == self.identity.source,
    ))]
    pub(super) fn identity(&self) -> EdgeWireIdentity<'a> {
        self.identity
    }
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (source != 0u64 && match previous {
        None => true,
        Some((previous_source, previous_edge)) =>
            (source > previous_source)
                || (source == previous_source && edge > previous_edge),
    }),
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
    frame_bytes
        .checked_add(row_bytes)
        .filter(|length| *length <= super::MAX_FRAME_BYTES)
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
        && match state.previous {
            None => true,
            Some((previous_source, previous_edge)) =>
                (source > previous_source)
                    || (source == previous_source && edge > previous_edge),
        }
        && state.row_count < super::MAX_EDGE_ROWS
        && match row_bytes {
            Some(bytes) => state.frame_bytes as int + bytes as int
                <= super::MAX_FRAME_BYTES as int,
            None => false,
        }
    ),
    match admitted {
        Ok(value) => {
            value.next_state.previous == Some((source, edge))
            && value.next_state.row_count as int == state.row_count as int + 1
            && match row_bytes {
                Some(bytes) => value.next_state.frame_bytes as int
                    == state.frame_bytes as int + bytes as int,
                None => false,
            }
            && value.identity.from_account@ == identity.from_account@
            && value.identity.from_region@ == identity.from_region@
            && value.identity.from_kind@ == identity.from_kind@
            && value.identity.from_id@ == identity.from_id@
            && value.identity.to_account@ == identity.to_account@
            && value.identity.to_region@ == identity.to_region@
            && value.identity.to_kind@ == identity.to_kind@
            && value.identity.to_id@ == identity.to_id@
            && value.identity.relation@ == identity.relation@
            && value.identity.source == identity.source
        },
        Err(StreamRowError::CursorOrder) =>
            !stream_cursor_admitted(state.previous, source, edge),
        Err(StreamRowError::RowLimit) =>
            stream_cursor_admitted(state.previous, source, edge)
                && !stream_row_count_admitted(state.row_count),
        Err(StreamRowError::FrameLimit) =>
            stream_cursor_admitted(state.previous, source, edge)
                && stream_row_count_admitted(state.row_count)
                && match row_bytes {
                    None => true,
                    Some(bytes) => state.frame_bytes as int + bytes as int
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

#[cfg_attr(flux, flux::sig(fn(previous_source: u64, previous_edge: u64, next_source: u64, next_edge: u64) -> bool[(next_source > previous_source) || (next_source == previous_source && next_edge > previous_edge)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(advances => ensures
    advances == ((next_source > previous_source)
        || (next_source == previous_source && next_edge > previous_edge)),
))]
pub(super) fn cursor_advances(
    previous_source: u64,
    previous_edge: u64,
    next_source: u64,
    next_edge: u64,
) -> bool {
    if next_source > previous_source {
        true
    } else if next_source == previous_source {
        next_edge > previous_edge
    } else {
        false
    }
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

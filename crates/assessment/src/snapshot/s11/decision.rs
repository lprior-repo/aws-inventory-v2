#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn u64_wire_bytes_spec(value: u64) -> [u8; 8] {
        [
            ((value >> 56) % 256) as u8,
            ((value >> 48) % 256) as u8,
            ((value >> 40) % 256) as u8,
            ((value >> 32) % 256) as u8,
            ((value >> 24) % 256) as u8,
            ((value >> 16) % 256) as u8,
            ((value >> 8) % 256) as u8,
            (value % 256) as u8,
        ]
    }

    pub open spec fn u32_wire_bytes_spec(value: u32) -> [u8; 4] {
        [
            ((value >> 24) % 256) as u8,
            ((value >> 16) % 256) as u8,
            ((value >> 8) % 256) as u8,
            (value % 256) as u8,
        ]
    }

    pub open spec fn u64_from_wire_bytes_spec(bytes: [u8; 8]) -> u64 {
        ((bytes@[0] as u64) << 56)
            | ((bytes@[1] as u64) << 48)
            | ((bytes@[2] as u64) << 40)
            | ((bytes@[3] as u64) << 32)
            | ((bytes@[4] as u64) << 24)
            | ((bytes@[5] as u64) << 16)
            | ((bytes@[6] as u64) << 8)
            | bytes@[7] as u64
    }

    pub open spec fn u32_from_wire_bytes_spec(bytes: [u8; 4]) -> u32 {
        ((bytes@[0] as u32) << 24)
            | ((bytes@[1] as u32) << 16)
            | ((bytes@[2] as u32) << 8)
            | bytes@[3] as u32
    }

    proof fn u64_wire_bytes_roundtrip(value: u64)
        ensures u64_from_wire_bytes_spec(u64_wire_bytes_spec(value)) == value
    {
        assert(u64_from_wire_bytes_spec(u64_wire_bytes_spec(value)) == value) by (bit_vector);
    }

    proof fn u32_wire_bytes_roundtrip(value: u32)
        ensures u32_from_wire_bytes_spec(u32_wire_bytes_spec(value)) == value
    {
        assert(u32_from_wire_bytes_spec(u32_wire_bytes_spec(value)) == value) by (bit_vector);
    }

    pub open spec fn stream_cursor_admitted_spec(
        previous: Option<(u64, u64)>,
        source: u64,
        edge: u64,
    ) -> bool {
        source != 0u64 && match previous {
            None => true,
            Some((previous_source, previous_edge)) =>
                source > previous_source
                    || (source == previous_source && edge > previous_edge),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(byte => ensures byte as int == input as int % 256))]
fn low_byte_u64(input: u64) -> u8 {
    u8::try_from(input % 256).unwrap_or(0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == u64_wire_bytes_spec(value)@))]
pub(super) fn u64_wire_bytes(value: u64) -> [u8; 8] {
    [
        low_byte_u64(value >> 56),
        low_byte_u64(value >> 48),
        low_byte_u64(value >> 40),
        low_byte_u64(value >> 32),
        low_byte_u64(value >> 24),
        low_byte_u64(value >> 16),
        low_byte_u64(value >> 8),
        low_byte_u64(value),
    ]
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded == u64_from_wire_bytes_spec(bytes),
))]
pub(super) fn u64_from_wire_bytes(bytes: [u8; 8]) -> u64 {
    (u64::from(bytes[0]) << 56)
        | (u64::from(bytes[1]) << 48)
        | (u64::from(bytes[2]) << 40)
        | (u64::from(bytes[3]) << 32)
        | (u64::from(bytes[4]) << 24)
        | (u64::from(bytes[5]) << 16)
        | (u64::from(bytes[6]) << 8)
        | u64::from(bytes[7])
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(wire => ensures
    wire.0@ == u64_wire_bytes_spec(source)@,
    wire.1@ == u64_wire_bytes_spec(edge)@,
))]
pub(super) fn cursor_wire_bytes(source: u64, edge: u64) -> ([u8; 8], [u8; 8]) {
    (u64_wire_bytes(source), u64_wire_bytes(edge))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded.0 == u64_from_wire_bytes_spec(source),
    decoded.1 == u64_from_wire_bytes_spec(edge),
))]
pub(super) fn cursor_from_wire_bytes(source: [u8; 8], edge: [u8; 8]) -> (u64, u64) {
    (u64_from_wire_bytes(source), u64_from_wire_bytes(edge))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == u32_wire_bytes_spec(value)@))]
pub(super) fn u32_wire_bytes(value: u32) -> [u8; 4] {
    [
        low_byte_u64(u64::from(value >> 24)),
        low_byte_u64(u64::from(value >> 16)),
        low_byte_u64(u64::from(value >> 8)),
        low_byte_u64(u64::from(value)),
    ]
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded == u32_from_wire_bytes_spec(bytes),
))]
pub(super) fn u32_from_wire_bytes(bytes: [u8; 4]) -> u32 {
    (u32::from(bytes[0]) << 24)
        | (u32::from(bytes[1]) << 16)
        | (u32::from(bytes[2]) << 8)
        | u32::from(bytes[3])
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn wire_text_byte_length(bytes: [u8; 4]) -> nat {
        u32_from_wire_bytes_spec(bytes) as nat
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct WireTextField<'a> {
    pub(super) length: [u8; 4],
    pub(super) text: &'a str,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> WireTextField<'a> {
        pub(super) closed spec fn length_view(&self) -> [u8; 4] {
            self.length
        }

        pub(super) closed spec fn text_view(&self) -> &'a str {
            self.text
        }
    }
}

impl<'a> WireTextField<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(length => ensures length == self.length_view()))]
    pub(super) fn length(&self) -> [u8; 4] {
        self.length
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(text => ensures text@ == self.text_view()@))]
    pub(super) fn text(&self) -> &'a str {
        self.text
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(encoded => ensures
    encoded.is_some() == (value.spec_bytes().len() <= u32::MAX as int),
    match encoded {
        Some(field) => field.text_view()@ == value@ &&
            wire_text_byte_length(field.length_view()) == field.text_view().spec_bytes().len(),
        None => true,
    },
))]
pub(super) fn encode_wire_text_field(value: &str) -> Option<WireTextField<'_>> {
    let length = u32::try_from(wire_text_bytes(value).len()).ok()?;
    #[cfg(inventory_verus)]
    proof! {
        u32_wire_bytes_roundtrip(length);
    }
    Some(WireTextField {
        length: u32_wire_bytes(length),
        text: value,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(field => ensures
    field.is_some() == (wire_text_byte_length(length) == text.spec_bytes().len()),
    match field {
        Some(value) => value.text_view()@ == text@ && value.length_view() == length,
        None => true,
    },
))]
pub(super) fn decode_wire_text_field<'a>(
    length: [u8; 4],
    text: &'a str,
) -> Option<WireTextField<'a>> {
    if u32::try_from(wire_text_bytes(text).len()).ok()? != u32_from_wire_bytes(length) {
        return None;
    }
    Some(WireTextField { length, text })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(frame => ensures
    frame.is_some() == (
        identity.from_account.spec_bytes().len() <= u32::MAX as int &&
        identity.from_region.spec_bytes().len() <= u32::MAX as int &&
        identity.from_kind.spec_bytes().len() <= u32::MAX as int &&
        identity.from_id.spec_bytes().len() <= u32::MAX as int &&
        identity.to_account.spec_bytes().len() <= u32::MAX as int &&
        identity.to_region.spec_bytes().len() <= u32::MAX as int &&
        identity.to_kind.spec_bytes().len() <= u32::MAX as int &&
        identity.to_id.spec_bytes().len() <= u32::MAX as int &&
        identity.relation.spec_bytes().len() <= u32::MAX as int
    ),
    match frame {
        Some((fields, source)) =>
            fields@[0].text_view()@ == identity.from_account@ &&
            u32_from_wire_bytes_spec(fields@[0].length_view()) as int == identity.from_account.spec_bytes().len() &&
            fields@[1].text_view()@ == identity.from_region@ &&
            u32_from_wire_bytes_spec(fields@[1].length_view()) as int == identity.from_region.spec_bytes().len() &&
            fields@[2].text_view()@ == identity.from_kind@ &&
            u32_from_wire_bytes_spec(fields@[2].length_view()) as int == identity.from_kind.spec_bytes().len() &&
            fields@[3].text_view()@ == identity.from_id@ &&
            u32_from_wire_bytes_spec(fields@[3].length_view()) as int == identity.from_id.spec_bytes().len() &&
            fields@[4].text_view()@ == identity.to_account@ &&
            u32_from_wire_bytes_spec(fields@[4].length_view()) as int == identity.to_account.spec_bytes().len() &&
            fields@[5].text_view()@ == identity.to_region@ &&
            u32_from_wire_bytes_spec(fields@[5].length_view()) as int == identity.to_region.spec_bytes().len() &&
            fields@[6].text_view()@ == identity.to_kind@ &&
            u32_from_wire_bytes_spec(fields@[6].length_view()) as int == identity.to_kind.spec_bytes().len() &&
            fields@[7].text_view()@ == identity.to_id@ &&
            u32_from_wire_bytes_spec(fields@[7].length_view()) as int == identity.to_id.spec_bytes().len() &&
            fields@[8].text_view()@ == identity.relation@ &&
            u32_from_wire_bytes_spec(fields@[8].length_view()) as int == identity.relation.spec_bytes().len() &&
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
    identity.from_account@ == fields@[0].text_view()@,
    identity.from_region@ == fields@[1].text_view()@,
    identity.from_kind@ == fields@[2].text_view()@,
    identity.from_id@ == fields@[3].text_view()@,
    identity.to_account@ == fields@[4].text_view()@,
    identity.to_region@ == fields@[5].text_view()@,
    identity.to_kind@ == fields@[6].text_view()@,
    identity.to_id@ == fields@[7].text_view()@,
    identity.relation@ == fields@[8].text_view()@,
    identity.source == source,
))]
pub(super) fn decode_edge_frame_fields<'a>(
    fields: [WireTextField<'a>; 9],
    source: u8,
) -> EdgeWireIdentity<'a> {
    edge_wire_identity_from_parts(
        [
            fields[0].text(),
            fields[1].text(),
            fields[2].text(),
            fields[3].text(),
        ],
        [
            fields[4].text(),
            fields[5].text(),
            fields[6].text(),
            fields[7].text(),
        ],
        fields[8].text(),
        source,
    )
}

#[cfg(inventory_verus)]
verus! {
    pub(super) proof fn edge_wire_identity_fields_roundtrip(identity: EdgeWireIdentity)
        requires
            identity.from_account.spec_bytes().len() <= u32::MAX as int,
            identity.from_region.spec_bytes().len() <= u32::MAX as int,
            identity.from_kind.spec_bytes().len() <= u32::MAX as int,
            identity.from_id.spec_bytes().len() <= u32::MAX as int,
            identity.to_account.spec_bytes().len() <= u32::MAX as int,
            identity.to_region.spec_bytes().len() <= u32::MAX as int,
            identity.to_kind.spec_bytes().len() <= u32::MAX as int,
            identity.to_id.spec_bytes().len() <= u32::MAX as int,
            identity.relation.spec_bytes().len() <= u32::MAX as int,
        ensures match encode_edge_frame_fields(identity) {
            Some((fields, source)) =>
                decode_edge_frame_fields(fields, source).same_as(&identity),
            None => true,
        }
    {
        match encode_edge_frame_fields(identity) {
            Some((fields, source)) => {
                assert(fields[0].text_view()@ == identity.from_account@);
                assert(fields[1].text_view()@ == identity.from_region@);
                assert(fields[2].text_view()@ == identity.from_kind@);
                assert(fields[3].text_view()@ == identity.from_id@);
                assert(fields[4].text_view()@ == identity.to_account@);
                assert(fields[5].text_view()@ == identity.to_region@);
                assert(fields[6].text_view()@ == identity.to_kind@);
                assert(fields[7].text_view()@ == identity.to_id@);
                assert(fields[8].text_view()@ == identity.relation@);
                assert(source == identity.source);
                let decoded = decode_edge_frame_fields(fields, source);
                assert(decoded.same_as(&identity));
            }
            None => {}
        }
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(decoded) => decoded.same_as(&identity),
        None => true,
    },
))]
pub(super) fn edge_wire_identity_roundtrip<'a>(
    identity: EdgeWireIdentity<'a>,
) -> Option<EdgeWireIdentity<'a>> {
    let (fields, source) = encode_edge_frame_fields(identity)?;
    Some(decode_edge_frame_fields(fields, source))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == value.spec_bytes()))]
pub(super) fn wire_text_bytes(value: &str) -> &[u8] {
    value.as_bytes()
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
    let [from_account, from_region, from_kind, from_id] = from;
    let [to_account, to_region, to_kind, to_id] = to;
    EdgeWireIdentity {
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
pub(super) fn edge_wire_key_fields(fields: [&str; 9]) -> ([&str; 4], [&str; 4], &str) {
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
    pub(super) previous: Option<(u64, u64)>,
    pub(super) row_count: usize,
    pub(super) frame_bytes: usize,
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
                53 + self.from_account.spec_bytes().len() + self.from_region.spec_bytes().len()
                + self.from_kind.spec_bytes().len() + self.from_id.spec_bytes().len()
                + self.to_account.spec_bytes().len() + self.to_region.spec_bytes().len()
                + self.to_kind.spec_bytes().len() + self.to_id.spec_bytes().len()
                + self.relation.spec_bytes().len(),
            None => true,
        },
    ))]
    pub(super) fn wire_len(&self) -> Option<usize> {
        53usize
            .checked_add(wire_text_bytes(self.from_account).len())?
            .checked_add(wire_text_bytes(self.from_region).len())?
            .checked_add(wire_text_bytes(self.from_kind).len())?
            .checked_add(wire_text_bytes(self.from_id).len())?
            .checked_add(wire_text_bytes(self.to_account).len())?
            .checked_add(wire_text_bytes(self.to_region).len())?
            .checked_add(wire_text_bytes(self.to_kind).len())?
            .checked_add(wire_text_bytes(self.to_id).len())?
            .checked_add(wire_text_bytes(self.relation).len())
    }
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> EdgeWireIdentity<'a> {
        pub(super) open spec fn same_as(&self, other: &Self) -> bool {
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
        }
    }

}

impl<'a> EdgeWireIdentity<'a> {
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
            [self.to_account, self.to_region, self.to_kind, self.to_id],
            self.relation,
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AdmittedStreamRow<'a> {
    pub(super) next_state: StreamAdmissionState,
    pub(super) identity: EdgeWireIdentity<'a>,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> AdmittedStreamRow<'a> {
        pub(super) closed spec fn next_state_view(&self) -> StreamAdmissionState {
            self.next_state
        }

        pub(super) closed spec fn identity_view(&self) -> EdgeWireIdentity<'a> {
            self.identity
        }
    }
}

impl<'a> AdmittedStreamRow<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(state => ensures state == self.next_state_view()))]
    pub(super) fn next_state(&self) -> StreamAdmissionState {
        self.next_state
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == stream_cursor_admitted_spec(previous, source, edge),
))]
pub(super) fn stream_cursor_admitted(previous: Option<(u64, u64)>, source: u64, edge: u64) -> bool {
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
            row_count: state
                .row_count
                .checked_add(1)
                .ok_or(StreamRowError::RowLimit)?,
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

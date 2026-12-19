#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn u64_wire_bytes_spec(value: u64) -> [u8; 8] {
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

    pub(crate) open spec fn u32_wire_bytes_spec(value: u32) -> [u8; 4] {
        [
            ((value >> 24) % 256) as u8,
            ((value >> 16) % 256) as u8,
            ((value >> 8) % 256) as u8,
            (value % 256) as u8,
        ]
    }

    pub(crate) open spec fn u64_from_wire_bytes_spec(bytes: [u8; 8]) -> u64 {
        ((bytes@[0] as u64) << 56)
            | ((bytes@[1] as u64) << 48)
            | ((bytes@[2] as u64) << 40)
            | ((bytes@[3] as u64) << 32)
            | ((bytes@[4] as u64) << 24)
            | ((bytes@[5] as u64) << 16)
            | ((bytes@[6] as u64) << 8)
            | bytes@[7] as u64
    }

    pub(crate) open spec fn u32_from_wire_bytes_spec(bytes: [u8; 4]) -> u32 {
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

    pub(crate) open spec fn wire_text_byte_length(bytes: [u8; 4]) -> nat {
        u32_from_wire_bytes_spec(bytes) as nat
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(byte => ensures byte as int == input as int % 256))]
pub(crate) fn low_byte_u64(input: u64) -> u8 {
    u8::try_from(input % 256).unwrap_or(0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == u64_wire_bytes_spec(value)@))]
pub(crate) fn u64_wire_bytes(value: u64) -> [u8; 8] {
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
pub(crate) fn u64_from_wire_bytes(bytes: [u8; 8]) -> u64 {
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
pub(crate) fn cursor_wire_bytes(source: u64, edge: u64) -> ([u8; 8], [u8; 8]) {
    (u64_wire_bytes(source), u64_wire_bytes(edge))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decoded => ensures
    decoded.0 == u64_from_wire_bytes_spec(source),
    decoded.1 == u64_from_wire_bytes_spec(edge),
))]
pub(crate) fn cursor_from_wire_bytes(source: [u8; 8], edge: [u8; 8]) -> (u64, u64) {
    (
        u64_from_wire_bytes(source),
        u64_from_wire_bytes(edge),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == u32_wire_bytes_spec(value)@))]
pub(crate) fn u32_wire_bytes(value: u32) -> [u8; 4] {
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
pub(crate) fn u32_from_wire_bytes(bytes: [u8; 4]) -> u32 {
    (u32::from(bytes[0]) << 24)
        | (u32::from(bytes[1]) << 16)
        | (u32::from(bytes[2]) << 8)
        | u32::from(bytes[3])
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(crate) struct WireTextField<'a> {
    pub(crate) length: [u8; 4],
    pub(crate) text: &'a str,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> WireTextField<'a> {
        pub(crate) closed spec fn length_view(&self) -> [u8; 4] {
            self.length
        }

        pub(crate) closed spec fn text_view(&self) -> &'a str {
            self.text
        }
    }
}

impl<'a> WireTextField<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(length => ensures length == self.length_view()))]
    pub(crate) fn length(&self) -> [u8; 4] {
        self.length
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(text => ensures text@ == self.text_view()@))]
    pub(crate) fn text(&self) -> &'a str {
        self.text
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes@ == value.spec_bytes()))]
pub(crate) fn wire_text_bytes(value: &str) -> &[u8] {
    value.as_bytes()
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
pub(crate) fn encode_wire_text_field(value: &str) -> Option<WireTextField<'_>> {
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
pub(crate) fn decode_wire_text_field<'a>(
    length: [u8; 4],
    text: &'a str,
) -> Option<WireTextField<'a>> {
    if u32::try_from(wire_text_bytes(text).len()).ok()? != u32_from_wire_bytes(length) {
        return None;
    }
    Some(WireTextField { length, text })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeWireIdentity<'a> {
    pub(crate) from_account: &'a str,
    pub(crate) from_region: &'a str,
    pub(crate) from_kind: &'a str,
    pub(crate) from_id: &'a str,
    pub(crate) to_account: &'a str,
    pub(crate) to_region: &'a str,
    pub(crate) to_kind: &'a str,
    pub(crate) to_id: &'a str,
    pub(crate) relation: &'a str,
    pub(crate) source: u8,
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
    pub(crate) fn wire_len(&self) -> Option<usize> {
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
    pub(crate) fn wire_text_fields(&self) -> [&'a str; 9] {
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
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> EdgeWireIdentity<'a> {
        pub(crate) open spec fn same_as(&self, other: &Self) -> bool {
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

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn cursor_advances_spec(
        previous_source: u64,
        previous_edge: u64,
        next_source: u64,
        next_edge: u64,
    ) -> bool {
        next_source > previous_source
            || (next_source == previous_source && next_edge > previous_edge)
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn edge_wire_identity_from_wire_fields_spec<'a>(
        fields: [WireTextField<'a>; 9],
        source: u8,
    ) -> EdgeWireIdentity<'a> {
        edge_wire_identity_from_fields_spec(
            [
                fields@[0].text_view(),
                fields@[1].text_view(),
                fields@[2].text_view(),
                fields@[3].text_view(),
                fields@[4].text_view(),
                fields@[5].text_view(),
                fields@[6].text_view(),
                fields@[7].text_view(),
                fields@[8].text_view(),
            ],
            source,
        )
    }
}
#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn edge_wire_identity_from_fields_spec<'a>(
        fields: [&'a str; 9],
        source: u8,
    ) -> EdgeWireIdentity<'a> {
        let [from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation] = fields;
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

    pub(crate) open spec fn edge_wire_identity_roundtrip_spec<'a>(
        identity: EdgeWireIdentity<'a>,
    ) -> bool {
        edge_wire_identity_from_fields_spec(
            [
                identity.from_account,
                identity.from_region,
                identity.from_kind,
                identity.from_id,
                identity.to_account,
                identity.to_region,
                identity.to_kind,
                identity.to_id,
                identity.relation,
            ],
            identity.source,
        )
        .same_as(&identity)
    }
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
pub(crate) fn edge_wire_text_fields<'a>(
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
pub(crate) fn edge_wire_identity_from_parts<'a>(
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
pub(crate) fn edge_wire_key_fields(
    fields: [&str; 9],
) -> ([&str; 4], [&str; 4], &str) {
    let [from_account, from_region, from_kind, from_id, to_account, to_region, to_kind, to_id, relation] = fields;
    (
        [from_account, from_region, from_kind, from_id],
        [to_account, to_region, to_kind, to_id],
        relation,
    )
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
            edge_wire_identity_from_wire_fields_spec(fields, source).same_as(&identity),
        None => true,
    },
))]
pub(crate) fn encode_edge_frame_fields<'a>(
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
    identity.same_as(&edge_wire_identity_from_wire_fields_spec(fields, source)),
))]
pub(crate) fn decode_edge_frame_fields<'a>(
    fields: [WireTextField<'a>; 9],
    source: u8,
) -> EdgeWireIdentity<'a> {
    edge_wire_identity_from_parts(
        [fields[0].text(), fields[1].text(), fields[2].text(), fields[3].text()],
        [fields[4].text(), fields[5].text(), fields[6].text(), fields[7].text()],
        fields[8].text(),
        source,
    )
}

#[cfg_attr(flux, flux::sig(fn(previous_source: u64, previous_edge: u64, next_source: u64, next_edge: u64) -> bool[(next_source > previous_source) || (next_source == previous_source && next_edge > previous_edge)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(advances => ensures
    advances == cursor_advances_spec(
        previous_source,
        previous_edge,
        next_source,
        next_edge,
    ),
))]
pub(crate) fn cursor_advances(
    previous_source: u64,
    previous_edge: u64,
    next_source: u64,
    next_edge: u64,
) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        if next_source > previous_source {
            assert(cursor_advances_spec(
                previous_source,
                previous_edge,
                next_source,
                next_edge,
            ));
        } else if next_source == previous_source {
            assert(cursor_advances_spec(
                previous_source,
                previous_edge,
                next_source,
                next_edge,
            ) == (next_edge > previous_edge));
        } else {
            assert(!cursor_advances_spec(
                previous_source,
                previous_edge,
                next_source,
                next_edge,
            ));
        }
    }
    if next_source > previous_source {
        true
    } else if next_source == previous_source {
        next_edge > previous_edge
    } else {
        false
    }
}


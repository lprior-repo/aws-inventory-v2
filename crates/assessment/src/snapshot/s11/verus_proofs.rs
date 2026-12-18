#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(inventory_verus)]
verus! {
    proof fn public_stream_boundary_rejects_an_error_after_a_valid_row()
    {
        match (
            super::AccountId::parse("123456789012"),
            super::Region::parse("us-east-1"),
            super::Kind::parse("aws::ec2::instance"),
            super::ResourceId::parse("node-a"),
            super::ResourceId::parse("node-b"),
            super::Relation::parse("links"),
            super::Cursor::new(3, 1),
        ) {
            (
                Ok(account),
                Ok(region),
                Ok(kind),
                Ok(from_id),
                Ok(to_id),
                Ok(relation),
                Ok(cursor),
            ) => {
                let edge = super::Edge {
                    from: super::ResourceKey {
                        account: account.clone(),
                        region: region.clone(),
                        kind: kind.clone(),
                        id: from_id,
                    },
                    to: super::ResourceKey {
                        account,
                        region,
                        kind,
                        id: to_id,
                    },
                    relation,
                    source: inventory_core::inventory::EdgeSource::Model,
                };
                let accepted_rows = [Ok::<(super::Cursor, super::Edge), u8>((
                    cursor,
                    edge.clone(),
                ))];
                let accepted = super::EdgeFrame::from_stream(
                    7,
                    super::ReadStatus::complete(7),
                    super::ReadStatus::complete(7),
                    accepted_rows,
                );
                match accepted {
                    Ok(frame) => {
                        assert(frame.rows().len() == 1);
                        match frame.rows().first() {
                            Some((accepted_cursor, accepted_edge)) => {
                                assert(accepted_cursor == &cursor);
                                assert(accepted_edge == &edge);
                            }
                            None => assert(false),
                        }
                        let rows = [Ok((cursor, edge)), Err(17u8)];
                        let result = super::EdgeFrame::from_stream(
                            7,
                            super::ReadStatus::complete(7),
                            super::ReadStatus::complete(7),
                            rows,
                        );
                        assert(matches!(
                            result,
                            Err(super::StreamError::Stream(17))
                                | Err(super::StreamError::Allocation),
                        ));
                    }
                    Err(super::StreamError::Allocation) => {}
                    Err(_) => assert(false),
                }
            }
            _ => assert(false),
        }
    }

    proof fn production_edge_identity_bytes_roundtrip_when_writer_succeeds<'a>(
        identity: super::decision::EdgeWireIdentity<'a>,
    )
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
            53 + identity.from_account.spec_bytes().len()
                + identity.from_region.spec_bytes().len()
                + identity.from_kind.spec_bytes().len()
                + identity.from_id.spec_bytes().len()
                + identity.to_account.spec_bytes().len()
                + identity.to_region.spec_bytes().len()
                + identity.to_kind.spec_bytes().len()
                + identity.to_id.spec_bytes().len()
                + identity.relation.spec_bytes().len()
                <= super::MAX_FRAME_BYTES as int,
    {
        let mut writer = super::Writer { bytes: Vec::new() };
        match writer.edge_identity(identity) {
            Ok(()) => {
                let mut reader = super::Reader {
                    input: &writer.bytes,
                    position: 0,
                };
                match reader.edge_identity() {
                    Ok(decoded) => {
                        assert(decoded.same_as(&identity));
                        assert(reader.is_finished());
                    }
                    Err(_) => assert(false),
                }
            }
            Err(super::FrameError::Allocation) => {}
            Err(_) => assert(false),
        }
    }

    proof fn real_edge_maps_to_the_production_wire_field_order(edge: &super::Edge)
        requires
            edge.from.account.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.from.region.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.from.kind.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.from.id.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.to.account.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.to.region.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.to.kind.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.to.id.as_str().spec_bytes().len() <= u32::MAX as int,
            edge.relation.as_str().spec_bytes().len() <= u32::MAX as int,
        ensures
            super::edge_wire_identity(edge).from_account@ == edge.from.account.as_str()@,
            super::edge_wire_identity(edge).from_region@ == edge.from.region.as_str()@,
            super::edge_wire_identity(edge).from_kind@ == edge.from.kind.as_str()@,
            super::edge_wire_identity(edge).from_id@ == edge.from.id.as_str()@,
            super::edge_wire_identity(edge).to_account@ == edge.to.account.as_str()@,
            super::edge_wire_identity(edge).to_region@ == edge.to.region.as_str()@,
            super::edge_wire_identity(edge).to_kind@ == edge.to.kind.as_str()@,
            super::edge_wire_identity(edge).to_id@ == edge.to.id.as_str()@,
            super::edge_wire_identity(edge).relation@ == edge.relation.as_str()@,
            super::source_from_code(super::edge_wire_identity(edge).source)
                == Some(edge.source),
    {
        let identity = super::edge_wire_identity(edge);
        assert(identity.from_account@ == edge.from.account.as_str()@);
        assert(identity.from_region@ == edge.from.region.as_str()@);
        assert(identity.from_kind@ == edge.from.kind.as_str()@);
        assert(identity.from_id@ == edge.from.id.as_str()@);
        assert(identity.to_account@ == edge.to.account.as_str()@);
        assert(identity.to_region@ == edge.to.region.as_str()@);
        assert(identity.to_kind@ == edge.to.kind.as_str()@);
        assert(identity.to_id@ == edge.to.id.as_str()@);
        assert(identity.relation@ == edge.relation.as_str()@);
        let encoded = super::decision::encode_edge_frame_fields(identity);
        match encoded {
            Some((fields, source)) => {
                assert(fields[0].text()@ == edge.from.account.as_str()@);
                assert(fields[1].text()@ == edge.from.region.as_str()@);
                assert(fields[2].text()@ == edge.from.kind.as_str()@);
                assert(fields[3].text()@ == edge.from.id.as_str()@);
                assert(fields[4].text()@ == edge.to.account.as_str()@);
                assert(fields[5].text()@ == edge.to.region.as_str()@);
                assert(fields[6].text()@ == edge.to.kind.as_str()@);
                assert(fields[7].text()@ == edge.to.id.as_str()@);
                assert(fields[8].text()@ == edge.relation.as_str()@);
                assert(source == super::source_code(edge.source));
                assert(super::decision::decode_edge_frame_fields(fields, source)
                    .same_as(&identity));
            }
            None => assert(false),
        }
        match edge.source {
            inventory_core::inventory::EdgeSource::Model => {
                assert(super::source_from_code(identity.source)
                    == Some(inventory_core::inventory::EdgeSource::Model));
            }
            inventory_core::inventory::EdgeSource::ReviewedRule => {
                assert(super::source_from_code(identity.source)
                    == Some(inventory_core::inventory::EdgeSource::ReviewedRule));
            }
            inventory_core::inventory::EdgeSource::InferredExact => {
                assert(super::source_from_code(identity.source)
                    == Some(inventory_core::inventory::EdgeSource::InferredExact));
            }
        }
    }

    proof fn production_edge_wire_mapping_roundtrips_every_field(
        from: [&str; 4],
        to: [&str; 4],
        relation: &str,
        source: u8,
    )
        requires
            source == 1 || source == 2 || source == 3,
            from@[0].spec_bytes().len() <= u32::MAX as int,
            from@[1].spec_bytes().len() <= u32::MAX as int,
            from@[2].spec_bytes().len() <= u32::MAX as int,
            from@[3].spec_bytes().len() <= u32::MAX as int,
            to@[0].spec_bytes().len() <= u32::MAX as int,
            to@[1].spec_bytes().len() <= u32::MAX as int,
            to@[2].spec_bytes().len() <= u32::MAX as int,
            to@[3].spec_bytes().len() <= u32::MAX as int,
            relation.spec_bytes().len() <= u32::MAX as int,
        ensures
            match super::decision::encode_edge_frame_fields(
                super::decision::edge_wire_identity_from_parts(from, to, relation, source),
            ) {
                Some((fields, encoded_source)) =>
                    fields@[0].text()@ == from@[0]@
                    && fields@[1].text()@ == from@[1]@
                    && fields@[2].text()@ == from@[2]@
                    && fields@[3].text()@ == from@[3]@
                    && fields@[4].text()@ == to@[0]@
                    && fields@[5].text()@ == to@[1]@
                    && fields@[6].text()@ == to@[2]@
                    && fields@[7].text()@ == to@[3]@
                    && fields@[8].text()@ == relation@
                    && encoded_source == source
                    && super::decision::decode_edge_frame_fields(fields, encoded_source)
                        .same_as(&super::decision::edge_wire_identity_from_parts(
                            from, to, relation, source,
                        ))
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).0@[0]@ == from@[0]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).0@[1]@ == from@[1]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).0@[2]@ == from@[2]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).0@[3]@ == from@[3]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).1@[0]@ == to@[0]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).1@[1]@ == to@[1]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).1@[2]@ == to@[2]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).1@[3]@ == to@[3]@
                    && super::decision::edge_wire_key_fields(
                        super::decision::decode_edge_frame_fields(fields, encoded_source)
                            .wire_text_fields(),
                    ).2@ == relation@,
                None => false,
            },
    {
        let identity = super::decision::edge_wire_identity_from_parts(from, to, relation, source);
        let encoded = super::decision::encode_edge_frame_fields(identity);
        match encoded {
            Some((fields, encoded_source)) => {
                assert(fields[0].text()@ == from@[0]@);
                assert(fields[1].text()@ == from@[1]@);
                assert(fields[2].text()@ == from@[2]@);
                assert(fields[3].text()@ == from@[3]@);
                assert(fields[4].text()@ == to@[0]@);
                assert(fields[5].text()@ == to@[1]@);
                assert(fields[6].text()@ == to@[2]@);
                assert(fields[7].text()@ == to@[3]@);
                assert(fields[8].text()@ == relation@);
                assert(encoded_source == source);
                let decoded = super::decision::decode_edge_frame_fields(fields, encoded_source);
                assert(decoded.same_as(&identity));
                let (from_fields, to_fields, relation_field) =
                    super::decision::edge_wire_key_fields(decoded.wire_text_fields());
                assert(from_fields@[0]@ == from@[0]@);
                assert(from_fields@[1]@ == from@[1]@);
                assert(from_fields@[2]@ == from@[2]@);
                assert(from_fields@[3]@ == from@[3]@);
                assert(to_fields@[0]@ == to@[0]@);
                assert(to_fields@[1]@ == to@[1]@);
                assert(to_fields@[2]@ == to@[2]@);
                assert(to_fields@[3]@ == to@[3]@);
                assert(relation_field@ == relation@);
            }
            None => assert(false),
        }
    }

    fn cyclic_proof_edge(from_id: &str, to_id: &str, source: super::EdgeSource) -> Option<super::Edge> {
        let account = super::AccountId::parse("123456789012").ok()?;
        let region = super::Region::parse("us-east-1").ok()?;
        let kind = super::Kind::parse("aws::ec2::instance").ok()?;
        let from = super::ResourceId::parse(from_id).ok()?;
        let to = super::ResourceId::parse(to_id).ok()?;
        Some(super::Edge {
            from: super::ResourceKey {
                account: account.clone(),
                region: region.clone(),
                kind: kind.clone(),
                id: from,
            },
            to: super::ResourceKey { account, region, kind, id: to },
            relation: super::Relation::parse("depends-on").ok()?,
            source,
        })
    }

    pub proof fn public_frame_wire_roundtrip_preserves_ordered_cycle_and_statuses()
    {
        let (ab, bc, ca) = match (
            cyclic_proof_edge("node-a", "node-b", super::EdgeSource::Model),
            cyclic_proof_edge("node-b", "node-c", super::EdgeSource::ReviewedRule),
            cyclic_proof_edge("node-c", "node-a", super::EdgeSource::InferredExact),
        ) {
            (Some(ab), Some(bc), Some(ca)) => (ab, bc, ca),
            _ => assert(false),
        };
        let (first, second, third) = match (
            super::Cursor::new(3, 1), super::Cursor::new(3, 2), super::Cursor::new(3, 3),
        ) {
            (Ok(first), Ok(second), Ok(third)) => (first, second, third),
            _ => assert(false),
        };
        assert(ab.to == bc.from && bc.to == ca.from && ca.to == ab.from);
        match super::EdgeFrame::from_stream(
            7,
            super::ReadStatus::complete(7),
            super::ReadStatus::complete(7),
            [Ok::<_, u8>((first, ab)), Ok((second, bc)), Ok((third, ca))],
        ) {
            Ok(frame) => match frame.encode_to_vec() {
                Ok(bytes) => match super::EdgeFrame::decode(&bytes) {
                    Ok(decoded) => {
                        assert(frame.rows().len() == 3);
                        assert(decoded == frame);
                        assert(decoded.snapshot_id() == frame.snapshot_id());
                        assert(decoded.source_status == frame.source_status);
                        assert(decoded.reference_status == frame.reference_status);
                        assert(decoded.rows() == frame.rows());
                    }
                    Err(super::FrameError::Allocation) => {}
                    Err(_) => assert(false),
                },
                Err(super::FrameError::Allocation) => {}
                Err(_) => assert(false),
            },
            Err(super::StreamError::Allocation) => {}
            Err(_) => assert(false),
        }
    }

    proof fn cyclic_edge_wire_fields_roundtrip_in_production_order()
        requires
            "123456789012".spec_bytes().len() <= u32::MAX as int,
            "us-east-1".spec_bytes().len() <= u32::MAX as int,
            "instance".spec_bytes().len() <= u32::MAX as int,
            "node-a".spec_bytes().len() <= u32::MAX as int,
            "node-b".spec_bytes().len() <= u32::MAX as int,
            "node-c".spec_bytes().len() <= u32::MAX as int,
            "related".spec_bytes().len() <= u32::MAX as int,
        ensures
            super::decision::cursor_advances_spec(3, 1, 3, 2)
            && super::decision::cursor_advances_spec(3, 2, 3, 3)
            && !super::decision::cursor_advances_spec(3, 3, 3, 1)
            && match super::decision::encode_edge_frame_fields(
                super::decision::edge_wire_identity_from_parts(
                    ["123456789012", "us-east-1", "instance", "node-a"],
                    ["123456789012", "us-east-1", "instance", "node-b"],
                    "related",
                    1,
                ),
            ) {
                Some((fields, source)) => {
                    let decoded = super::decision::decode_edge_frame_fields(fields, source);
                    decoded.from_id@ == "node-a"@ && decoded.to_id@ == "node-b"@
                }
                None => false,
            }
            && match super::decision::encode_edge_frame_fields(
                super::decision::edge_wire_identity_from_parts(
                    ["123456789012", "us-east-1", "instance", "node-b"],
                    ["123456789012", "us-east-1", "instance", "node-c"],
                    "related",
                    2,
                ),
            ) {
                Some((fields, source)) => {
                    let decoded = super::decision::decode_edge_frame_fields(fields, source);
                    decoded.from_id@ == "node-b"@ && decoded.to_id@ == "node-c"@
                }
                None => false,
            }
            && match super::decision::encode_edge_frame_fields(
                super::decision::edge_wire_identity_from_parts(
                    ["123456789012", "us-east-1", "instance", "node-c"],
                    ["123456789012", "us-east-1", "instance", "node-a"],
                    "related",
                    3,
                ),
            ) {
                Some((fields, source)) => {
                    let decoded = super::decision::decode_edge_frame_fields(fields, source);
                    decoded.from_id@ == "node-c"@ && decoded.to_id@ == "node-a"@
                }
                None => false,
            }
    {
        let ab = super::decision::edge_wire_identity_from_parts(
            ["123456789012", "us-east-1", "instance", "node-a"],
            ["123456789012", "us-east-1", "instance", "node-b"],
            "related",
            1,
        );
        let bc = super::decision::edge_wire_identity_from_parts(
            ["123456789012", "us-east-1", "instance", "node-b"],
            ["123456789012", "us-east-1", "instance", "node-c"],
            "related",
            2,
        );
        let ca = super::decision::edge_wire_identity_from_parts(
            ["123456789012", "us-east-1", "instance", "node-c"],
            ["123456789012", "us-east-1", "instance", "node-a"],
            "related",
            3,
        );
        production_edge_identity_bytes_roundtrip_when_writer_succeeds(ab);
        production_edge_identity_bytes_roundtrip_when_writer_succeeds(bc);
        production_edge_identity_bytes_roundtrip_when_writer_succeeds(ca);
        match super::decision::encode_edge_frame_fields(ab) {
            Some((fields, source)) => {
                assert(super::decision::decode_edge_frame_fields(fields, source)
                    .same_as(&ab));
            }
            None => assert(false),
        }
        match super::decision::encode_edge_frame_fields(bc) {
            Some((fields, source)) => {
                assert(super::decision::decode_edge_frame_fields(fields, source)
                    .same_as(&bc));
            }
            None => assert(false),
        }
        match super::decision::encode_edge_frame_fields(ca) {
            Some((fields, source)) => {
                assert(super::decision::decode_edge_frame_fields(fields, source)
                    .same_as(&ca));
            }
            None => assert(false),
        }
        assert(ab.from_id@ == "node-a"@ && ab.to_id@ == "node-b"@);
        assert(bc.from_id@ == "node-b"@ && bc.to_id@ == "node-c"@);
        assert(ca.from_id@ == "node-c"@ && ca.to_id@ == "node-a"@);
        assert(ab.to_id@ == bc.from_id@);
        assert(bc.to_id@ == ca.from_id@);
        assert(ca.to_id@ == ab.from_id@);
        assert(super::decision::cursor_advances_spec(3, 1, 3, 2));
        assert(super::decision::cursor_advances_spec(3, 2, 3, 3));
        assert(!super::decision::cursor_advances_spec(3, 3, 3, 1));
    }

    proof fn invalid_cursor_and_oversized_edge_are_rejected_by_the_production_admission_core()
    {
        let identity = super::decision::edge_wire_identity_from_parts(
            ["123456789012", "us-east-1", "instance", "node-a"],
            ["123456789012", "us-east-1", "instance", "node-b"],
            "related",
            1,
        );
        let invalid_cursor = super::Cursor::new(0, 1);
        assert(matches!(invalid_cursor, Err(super::CursorError::InvalidSource)));
        let initial = super::decision::initial_stream_admission_state(
            super::FRAME_HEADER_BYTES,
        );
        let invalid_source = super::decision::admit_stream_row(
            initial,
            0,
            1,
            identity,
            Some(100),
        );
        assert(matches!(
            invalid_source,
            Err(super::decision::StreamRowError::CursorOrder),
        ));

        let oversized = super::decision::admit_stream_row(
            initial,
            1,
            1,
            identity,
            Some(super::MAX_FRAME_BYTES),
        );
        assert(matches!(
            oversized,
            Err(super::decision::StreamRowError::FrameLimit),
        ));
        let missing_length = super::decision::admit_stream_row(
            initial,
            1,
            1,
            identity,
            None,
        );
        assert(matches!(
            missing_length,
            Err(super::decision::StreamRowError::FrameLimit),
        ));
    }

    proof fn production_cursor_api_accepts_adjacent_edges_from_one_source()
    {
        let first = super::Cursor::new(3, 1);
        let second = super::Cursor::new(3, 2);
        let adjacent_source = super::Cursor::new(4, 1);
        assert(first.is_ok() && second.is_ok() && adjacent_source.is_ok());
        match (first, second, adjacent_source) {
            (Ok(first_cursor), Ok(second_cursor), Ok(adjacent_cursor)) => {
                assert(first_cursor.source_id() == 3);
                assert(second_cursor.source_id() == 3);
                assert(first_cursor.edge_id() == 1);
                assert(second_cursor.edge_id() == 2);
                assert(first_cursor.same_source(&second_cursor));
                assert(second_cursor.is_after(&first_cursor));
                assert(!first_cursor.is_after(&second_cursor));
                assert(!first_cursor.same_source(&adjacent_cursor));
                assert(adjacent_cursor.is_after(&second_cursor));
            },
            _ => assert(false),
        }
    }

    proof fn production_cursor_wire_roundtrip_through_encode_and_decode_helpers()
        ensures
            super::decision::cursor_from_wire_bytes(
                super::decision::cursor_wire_bytes(3, 1).0,
                super::decision::cursor_wire_bytes(3, 1).1,
            ) == (3, 1)
            && super::decision::cursor_from_wire_bytes(
                super::decision::cursor_wire_bytes(3, 2).0,
                super::decision::cursor_wire_bytes(3, 2).1,
            ) == (3, 2)
            && super::decision::cursor_advances_spec(3, 1, 3, 2),
    {
        let first_wire = super::decision::cursor_wire_bytes(3, 1);
        let second_wire = super::decision::cursor_wire_bytes(3, 2);
        let first_decoded = super::decision::cursor_from_wire_bytes(
            first_wire.0,
            first_wire.1,
        );
        let second_decoded = super::decision::cursor_from_wire_bytes(
            second_wire.0,
            second_wire.1,
        );
        assert(first_decoded == (3, 1));
        assert(second_decoded == (3, 2));
        let first = super::Cursor::new(first_decoded.0, first_decoded.1);
        let second = super::Cursor::new(second_decoded.0, second_decoded.1);
        assert(first.is_ok() && second.is_ok());
        match (first, second) {
            (Ok(first_cursor), Ok(second_cursor)) => {
                assert(second_cursor.is_after(&first_cursor));
            },
            _ => assert(false),
        }
    }

    proof fn production_cursor_wire_roundtrip(value: u64)
        ensures
            super::decision::u64_from_wire_bytes(
                super::decision::u64_wire_bytes(value),
            ) == value,
    {
        assert(super::decision::u64_from_wire_bytes(
            super::decision::u64_wire_bytes(value),
        ) == value);
    }

    proof fn cyclic_edge_cursor_wire_roundtrip_preserves_production_order()
        ensures
            super::decision::cursor_from_wire_bytes(
                super::decision::cursor_wire_bytes(3, 1).0,
                super::decision::cursor_wire_bytes(3, 1).1,
            ) == (3, 1)
            && super::decision::cursor_from_wire_bytes(
                super::decision::cursor_wire_bytes(3, 2).0,
                super::decision::cursor_wire_bytes(3, 2).1,
            ) == (3, 2)
            && super::decision::cursor_from_wire_bytes(
                super::decision::cursor_wire_bytes(3, 3).0,
                super::decision::cursor_wire_bytes(3, 3).1,
            ) == (3, 3)
            && super::decision::cursor_advances_spec(3, 1, 3, 2)
            && super::decision::cursor_advances_spec(3, 2, 3, 3)
            && !super::decision::cursor_advances_spec(3, 3, 3, 1),
    {
        let first = super::decision::cursor_wire_bytes(3, 1);
        let second = super::decision::cursor_wire_bytes(3, 2);
        let third = super::decision::cursor_wire_bytes(3, 3);
        assert(super::decision::cursor_from_wire_bytes(first.0, first.1) == (3, 1));
        assert(super::decision::cursor_from_wire_bytes(second.0, second.1) == (3, 2));
        assert(super::decision::cursor_from_wire_bytes(third.0, third.1) == (3, 3));
        assert(super::decision::cursor_advances_spec(3, 1, 3, 2));
        assert(super::decision::cursor_advances_spec(3, 2, 3, 3));
        assert(!super::decision::cursor_advances_spec(3, 3, 3, 1));
    }

    proof fn different_cursor_sources_are_not_equal(
        left_source: u64,
        left_edge: u64,
        right_source: u64,
        right_edge: u64,
    )
        requires left_source != right_source,
        ensures
            !super::decision::source_ids_equal(left_source, right_source),
            super::decision::cursor_advances_spec(
                left_source,
                left_edge,
                right_source,
                right_edge,
            ) == (right_source > left_source),
    {
        assert(!super::decision::source_ids_equal(left_source, right_source));
        assert(
            super::decision::cursor_advances_spec(
                left_source,
                left_edge,
                right_source,
                right_edge,
            ) == (right_source > left_source),
        );
    }

    proof fn complete_read_statuses_require_one_nonzero_snapshot(
        expected: u64,
        source: u64,
        reference: u64,
        source_complete: bool,
        reference_complete: bool,
    )
        ensures
            super::decision::snapshot_admission_code(
                expected,
                source,
                reference,
                source_complete,
                reference_complete,
            ) == 0u8 == (expected != 0
                && expected == source
                && expected == reference
                && source_complete
                && reference_complete),
    {
        assert(
            super::decision::snapshot_admission_code(
                expected,
                source,
                reference,
                source_complete,
                reference_complete,
            ) == 0u8 == (expected != 0
                && expected == source
                && expected == reference
                && source_complete
                && reference_complete)
        );
    }

    proof fn decoder_row_count_guard_uses_the_production_minimum_wire_bound(
        row_count: usize,
        remaining: usize,
    )
        ensures
            super::frame_row_count_admitted(row_count, remaining)
                == (row_count <= super::MAX_EDGE_ROWS
                    && row_count <= remaining / super::MIN_ROW_BYTES),
    {
        assert(
            super::frame_row_count_admitted(row_count, remaining)
                == (row_count <= super::MAX_EDGE_ROWS
                    && row_count <= remaining / super::MIN_ROW_BYTES)
        );
    }

    proof fn edge_frame_construction_rejects_incomplete_snapshot_evidence(
        expected: u64,
        source_complete: bool,
        reference_complete: bool,
    )
        requires
            expected != 0,
            !(source_complete && reference_complete),
        ensures
            super::decision::snapshot_admission_code(
                expected,
                expected,
                expected,
                source_complete,
                reference_complete,
            ) != 0u8,
    {
        assert(
            super::decision::snapshot_admission_code(
                expected,
                expected,
                expected,
                source_complete,
                reference_complete,
            ) != 0u8
        );
    }
}

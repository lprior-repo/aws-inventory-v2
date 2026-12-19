use super::*;

fn key(id: &str) -> ResourceKey {
    ResourceKey {
        account: fixed_account(),
        region: fixed_region(),
        kind: fixed_kind(),
        id: fixed_id(id),
    }
}

fn fixed_account() -> AccountId {
    match AccountId::parse("123456789012") {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

fn fixed_region() -> Region {
    match Region::parse("us-east-1") {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

fn fixed_kind() -> Kind {
    match Kind::parse("aws::ec2::instance") {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

fn fixed_id(value: &str) -> ResourceId {
    match ResourceId::parse(value) {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

fn fixed_relation() -> Relation {
    match Relation::parse("links") {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

fn edge(from: &str, to: &str) -> Edge {
    Edge {
        from: key(from),
        to: key(to),
        relation: fixed_relation(),
        source: EdgeSource::Model,
    }
}

fn minimum_valid_edge() -> Edge {
    Edge {
        from: ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("a-0").unwrap(),
            kind: Kind::parse("a::b::c").unwrap(),
            id: ResourceId::parse("x").unwrap(),
        },
        to: ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("a-0").unwrap(),
            kind: Kind::parse("a::b::c").unwrap(),
            id: ResourceId::parse("x").unwrap(),
        },
        relation: Relation::parse("x").unwrap(),
        source: EdgeSource::Model,
    }
}

fn complete_status(snapshot_id: u64) -> ReadStatus {
    ReadStatus::new(snapshot_id, ScopeOutcome::Complete)
}

#[kani::proof]
#[kani::unwind(8)]
fn decision_cursors_keep_adjacent_source_identifiers_distinct() {
    let first_source: u64 = kani::any();
    let first_edge: u64 = kani::any();
    let next_edge: u64 = kani::any();
    let second_source = first_source.saturating_add(1);
    kani::cover!(
        first_source == 0 && second_source == 1,
        "first adjacent source pair"
    );
    if first_source < u64::MAX {
        assert!(!decision::source_ids_equal(first_source, second_source));
        assert!(decision::cursor_advances(
            first_source,
            first_edge,
            second_source,
            next_edge
        ));
        kani::cover!(
            first_source == 1 && second_source == 2,
            "nonzero adjacent source identifiers"
        );
    }
    assert!(!decision::source_id_valid(0));
    assert!(decision::source_id_valid(1));
    kani::cover!(
        decision::source_id_valid(u64::MAX),
        "maximum valid source identifier"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn cyclic_edge_set_roundtrips_through_the_public_frame_boundary() {
    let rows: Vec<Result<(Cursor, Edge), ()>> = vec![
        Ok((Cursor::new(3, 1).unwrap(), edge("a", "b"))),
        Ok((Cursor::new(3, 2).unwrap(), edge("b", "c"))),
        Ok((Cursor::new(3, 3).unwrap(), edge("c", "a"))),
    ];
    let frame = EdgeFrame::from_stream(17, complete_status(17), complete_status(17), rows);
    assert!(frame.is_ok());
    let frame = match frame {
        Ok(frame) => frame,
        Err(_) => return,
    };
    assert_eq!(frame.rows().len(), 3);
    assert_eq!(frame.rows()[0].1.from.id.as_str(), "a");
    assert_eq!(frame.rows()[0].1.to.id.as_str(), "b");
    assert_eq!(frame.rows()[0].0.source_id(), 3);
    assert_eq!(frame.rows()[0].0.edge_id(), 1);
    assert_eq!(frame.rows()[1].1.from.id.as_str(), "b");
    assert_eq!(frame.rows()[1].1.to.id.as_str(), "c");
    assert_eq!(frame.rows()[2].1.from.id.as_str(), "c");
    assert_eq!(frame.rows()[2].1.to.id.as_str(), "a");
    let bytes = frame.encode_to_vec();
    assert!(bytes.is_ok());
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    let decoded = EdgeFrame::decode(&bytes);
    assert_eq!(decoded, Ok(frame));
}

#[kani::proof]
#[kani::unwind(8)]
fn minimum_valid_encoded_row_roundtrips_through_the_public_frame_boundary() {
    let short_frame = EdgeFrame::from_stream(
        17,
        complete_status(17),
        complete_status(17),
        vec![Ok((Cursor::new(1, 1).unwrap(), minimum_valid_edge()))],
    );
    assert!(short_frame.is_ok());
    let short_frame = match short_frame {
        Ok(frame) => frame,
        Err(_) => return,
    };
    let short_bytes = short_frame.encode_to_vec();
    assert!(short_bytes.is_ok());
    let short_bytes = match short_bytes {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    assert_eq!(short_bytes.len(), 135);
    assert_eq!(EdgeFrame::decode(&short_bytes), Ok(short_frame));
}

#[kani::proof]
fn minimum_row_count_guard_accepts_and_rejects_exact_byte_boundaries() {
    assert!(!frame_row_count_admitted(1, 99));
    assert!(frame_row_count_admitted(1, 100));
    assert!(!frame_row_count_admitted(2, 199));
    assert!(frame_row_count_admitted(2, 200));
    assert!(frame_row_count_admitted(0, 0));
    assert!(!frame_row_count_admitted(MAX_EDGE_ROWS + 1, usize::MAX));
    kani::cover!(frame_row_count_admitted(1, 100));
    kani::cover!(!frame_row_count_admitted(1, 99));
}

#[kani::proof]
#[kani::unwind(8)]
fn broken_stream_after_an_accepted_frame_returns_no_new_frame() {
    let accepted = EdgeFrame::from_stream(
        19,
        complete_status(19),
        complete_status(19),
        vec![Ok((Cursor::new(4, 1).unwrap(), edge("a", "b")))],
    );
    assert!(accepted.is_ok());
    let broken = EdgeFrame::from_stream(
        19,
        complete_status(19),
        complete_status(19),
        vec![Ok((Cursor::new(4, 1).unwrap(), edge("a", "b"))), Err(())],
    );
    assert!(matches!(broken, Err(StreamError::Stream(()))));
    assert!(matches!(
        &accepted,
        Ok(frame) if frame.rows().len() == 1 && frame.rows()[0].1.from.id.as_str() == "a"
    ));
}

#[kani::proof]
fn cursor_sources_remain_distinct_at_adjacent_and_invalid_boundaries() {
    let first_source: u64 = kani::any();
    let second_source: u64 = kani::any();
    let first = Cursor::new(first_source, 1);
    let second = Cursor::new(second_source, 1);

    if first_source == 0 {
        assert_eq!(first, Err(CursorError::InvalidSource));
        kani::cover!(first_source == 0, "zero source identifier rejected");
    } else if let Ok(first_cursor) = first {
        kani::cover!(first_source == 1, "lowest valid source identifier");
        if second_source == 0 {
            assert_eq!(second, Err(CursorError::InvalidSource));
            kani::cover!(second_source == 0, "second zero source identifier rejected");
        } else if let Ok(second_cursor) = second {
            assert_eq!(
                first_cursor.same_source(&second_cursor),
                first_source == second_source
            );
            if first_source != second_source {
                assert!(!first_cursor.same_source(&second_cursor));
            }
            if second_source > first_source {
                assert!(second_cursor.is_after(&first_cursor));
            } else if second_source < first_source {
                assert!(!second_cursor.is_after(&first_cursor));
            }
            kani::cover!(
                first_source == 1
                    && second_source == 2
                    && !first_cursor.same_source(&second_cursor)
                    && second_cursor.is_after(&first_cursor),
                "adjacent source identifiers remain distinct"
            );
        }
    }

    let earlier = Cursor::new(7, 1);
    let later = Cursor::new(7, 2);
    assert!(matches!((earlier, later), (Ok(a), Ok(b)) if b.is_after(&a)));
}

#[kani::proof]
fn incomplete_or_mixed_snapshot_evidence_cannot_publish_a_frame() {
    let rows = Vec::<Result<(Cursor, Edge), ()>>::new();
    let incomplete = EdgeFrame::from_stream(
        23,
        ReadStatus::new(23, ScopeOutcome::Partial),
        complete_status(23),
        rows,
    );
    assert!(matches!(incomplete, Err(StreamError::IncompleteEvidence)));

    let mixed = EdgeFrame::from_stream(
        23,
        complete_status(22),
        complete_status(23),
        Vec::<Result<(Cursor, Edge), ()>>::new(),
    );
    assert!(matches!(mixed, Err(StreamError::SnapshotMismatch)));
}

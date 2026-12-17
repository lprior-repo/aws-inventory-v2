use super::decision;

#[kani::proof]
#[kani::unwind(16)]
fn same_id_across_accounts_never_joins_another_accounts_tags() {
    let other: bool = kani::any();
    let metadata: bool = kani::any();
    let truncated: bool = kani::any();
    let complete: bool = kani::any();
    let valid: bool = kani::any();
    let identity = |account| decision::Identity {
        account,
        region: "global",
        kind: "bucket",
        id: "same",
    };
    let header = identity("111111111111");
    let detail = identity(if other {
        "222222222222"
    } else {
        "111111111111"
    });
    let accepted = decision::row_admitted(header, detail, metadata, truncated, complete, valid);
    assert_eq!(
        accepted,
        !other && metadata && !truncated && complete && valid
    );
    kani::cover!(accepted, "exact row preserved");
    kani::cover!(
        other && metadata && !truncated && complete && valid && !accepted,
        "different account excluded"
    );
    kani::cover!(
        !other && metadata && !truncated && !complete && valid && !accepted,
        "partial observations excluded"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn exact_limit_single_row_fits_and_adjacent_budget_fails_atomically() {
    let record: u16 = kani::any();
    let key: u8 = kani::any();
    let value: u8 = kani::any();
    let size =
        usize::from(record) + 12 + 9 + 10 + 4 + 256 + usize::from(key) + usize::from(value) + 64;
    let retained = decision::row_bytes(usize::from(record), 12, 9, 10, 4, 0)
        .and_then(|bytes| decision::with_tag(bytes, usize::from(key), usize::from(value)));
    assert_eq!(retained, Some(size));
    kani::cover!(
        size == 1024 && key > 0,
        "minimum native budget fits one tagged row"
    );
    kani::cover!(size > 1024 && value > 0, "larger tagged row");
    assert!(decision::page_admitted(1, 1, size, size, true));
    assert!(!decision::page_admitted(1, 1, size, size - 1, true));
    assert!(!decision::page_admitted(1, 1, size, size, false));
    assert!(!decision::page_admitted(0, 1, size, size, true));
}

#[kani::proof]
#[kani::unwind(8)]
fn page_decision_rejects_row_count_and_byte_overflow_boundaries() {
    let rows: usize = kani::any();
    let expected: usize = kani::any();
    let retained: usize = kani::any();
    let budget: usize = kani::any();
    let evidence: bool = kani::any();
    let admitted = decision::page_admitted(rows, expected, retained, budget, evidence);
    if admitted {
        assert_eq!(rows, expected);
        assert!(evidence);
        assert!(decision::page_admitted(
            rows,
            expected,
            retained,
            usize::MAX,
            true
        ));
        assert!(!decision::page_admitted(
            rows, expected, retained, budget, false
        ));
        if retained != 0 {
            assert!(!decision::page_admitted(
                rows,
                expected,
                retained,
                retained - 1,
                evidence
            ));
        }
    }
    if rows != expected || retained > budget {
        assert!(!admitted);
    }
    kani::cover!(
        admitted && rows == expected && retained == budget,
        "exact budget and row count"
    );
    kani::cover!(rows != expected && !admitted, "row count mismatch rejected");
    kani::cover!(
        retained > budget && !admitted,
        "byte budget overflow rejected"
    );
}

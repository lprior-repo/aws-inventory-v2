use super::{BatchCounts, MAX_COMMIT_BATCH_BYTES, MAX_COMMIT_BATCH_PAGES, StoreError};

fn counts(rows: &[usize; 6], pages: usize, items: usize, payload: usize) -> BatchCounts {
    BatchCounts {
        rows: *rows,
        pages,
        items,
        payload,
    }
}

#[test]
fn merge_accepts_exact_limits_and_rejects_each_excess_atomically() -> Result<(), StoreError> {
    let limits = [100_000, 10_000, 10_000, 50_000, 50_000, 10_000];
    let full = counts(&limits, 200, MAX_COMMIT_BATCH_PAGES, MAX_COMMIT_BATCH_BYTES);
    let mut merged = counts(
        &limits.map(|bound| bound - 1),
        199,
        MAX_COMMIT_BATCH_PAGES - 1,
        MAX_COMMIT_BATCH_BYTES - 1,
    );
    merged.try_merge(&counts(&[1; 6], 1, 1, 1))?;
    assert_eq!(merged, full);
    assert_eq!(merged.pages(), 200);
    assert_eq!(merged.items(), MAX_COMMIT_BATCH_PAGES);
    assert_eq!(merged.payload_bytes(), MAX_COMMIT_BATCH_BYTES);
    let row_deltas =
        (0..6).map(|column| counts(&std::array::from_fn(|i| usize::from(i == column)), 0, 0, 0));
    for delta in row_deltas.chain([counts(&[0; 6], 1, 1, 0), counts(&[0; 6], 0, 0, 1)]) {
        assert!(
            matches!(
                merged.try_merge(&delta),
                Err(StoreError::Invalid(
                    "commit batch payload or row counts exceed bounds"
                ))
            ),
            "{delta:?}"
        );
        assert_eq!(merged, full);
    }
    Ok(())
}

#[test]
fn merge_rejects_arithmetic_overflow_without_partial_updates() {
    let initial = counts(&[1; 6], 1, 1, 1);
    for delta in [
        counts(&[usize::MAX; 6], 0, 0, 0),
        counts(&[1, 1, 1, 1, 1, usize::MAX], 0, 0, 0),
        counts(&[1; 6], usize::MAX, 1, 1),
        counts(&[1; 6], 1, usize::MAX, 1),
        counts(&[1; 6], 1, 1, usize::MAX),
    ] {
        let mut merged = initial;
        assert!(
            matches!(
                merged.try_merge(&delta),
                Err(StoreError::Invalid("commit batch size overflow"))
            ),
            "{delta:?}"
        );
        assert_eq!(merged, initial);
    }
}

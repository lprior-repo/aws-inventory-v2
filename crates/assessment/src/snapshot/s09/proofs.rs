use super::decision::{Settlement, accept_batch, request_admitted, retain, settle};

#[kani::proof]
#[kani::unwind(9)]
fn absent_scope_survives_only_in_the_pinned_batch() {
    let key: [u8; 4] = kani::any();
    let count: usize = kani::any();
    let changed: bool = kani::any();
    let cancel: bool = kani::any();
    let stamp = if changed { "1:4:3" } else { "1:4:2" };
    let row = retain(key, None::<u64>);
    let draft = accept_batch("1:4:2", stamp, 1, count, row).ok_or(7_u8);
    let settled = settle(draft, cancel);
    match settled {
        Settlement::Commit(value) => {
            assert!(!cancel && !changed && count == 1);
            assert_eq!(value.key, key);
            assert!(value.observation.is_none());
            kani::cover!(true, "requested key retained without an observed row");
        }
        Settlement::Rollback(error) => {
            assert_eq!(error, 7);
            assert!(!cancel && (changed || count != 1));
            kani::cover!(changed && count == 1);
            kani::cover!(!changed && count == 0);
            kani::cover!(!changed && count == 2);
        }
        Settlement::Cancel => {
            assert!(cancel);
            kani::cover!(!changed && count == 1);
            kani::cover!(changed && count == 1);
        }
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn batches_retain_observations_at_exact_bounds() {
    let count: usize = kani::any();
    let id: usize = kani::any();
    let key: u64 = kani::any();
    let observed: i64 = kani::any();
    let admitted = request_admitted(count, id);
    let row = retain(key, Some(observed));
    let result = accept_batch("2:3:", "2:3:", count, count, row);
    if let Some(value) = result {
        assert_eq!(value.key, key);
        assert_eq!(value.observation, Some(observed));
        assert!((1..=64).contains(&count));
    } else {
        assert!(count == 0 || count > 64);
    }
    if admitted {
        assert!((1..=4096).contains(&count));
        assert!((1..=128).contains(&id));
    } else {
        assert!(count == 0 || id == 0 || count > 4096 || id > 128);
    }
    kani::cover!(count == 64 && admitted);
    kani::cover!(count == 65 && admitted);
    kani::cover!(count == 4096 && id == 128 && admitted);
    kani::cover!(count == 4097 && id == 128 && !admitted);
    kani::cover!(count == 0 && id == 1 && !admitted);
    kani::cover!(count == 1 && id == 129 && !admitted);
    kani::cover!(count == 1 && id == 0 && !admitted);
}

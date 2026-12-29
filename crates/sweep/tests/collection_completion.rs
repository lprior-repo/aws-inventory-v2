#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_sweep::ScopeOutcomes;

#[test]
fn all_presence_combinations_match_the_public_completion_contract() {
    for mask in 0_u32..32 {
        let outcomes = ScopeOutcomes {
            complete: u64::MAX,
            partial: if mask & 1 != 0 { 1 } else { 0 },
            inaccessible: if mask & 2 != 0 { 1 } else { 0 },
            unsupported: if mask & 4 != 0 { 1 } else { 0 },
            failed: if mask & 8 != 0 { 1 } else { 0 },
            unobserved: if mask & 16 != 0 { 1 } else { 0 },
        };
        assert_eq!(
            outcomes.incomplete_count(),
            Some(u64::from(mask.count_ones())),
            "incomplete outcome mask: {mask:05b}"
        );
        for work_remaining in [0, 1, u64::MAX] {
            assert_eq!(
                outcomes.is_collection_complete(work_remaining),
                mask == 0 && work_remaining == 0,
                "incomplete outcome mask: {mask:05b}, remaining work: {work_remaining}"
            );
        }
    }
}

#[test]
fn a_mixed_count_at_the_limit_is_distinct_from_overflow() {
    let at_limit = ScopeOutcomes {
        partial: u64::MAX >> 1,
        inaccessible: u64::MAX >> 1,
        failed: 1,
        ..ScopeOutcomes::default()
    };
    assert_eq!(at_limit.incomplete_count(), Some(u64::MAX));
    assert!(!at_limit.is_collection_complete(0));

    let overflow = ScopeOutcomes {
        unsupported: 1,
        ..at_limit
    };
    assert_eq!(overflow.incomplete_count(), None);
    assert!(!overflow.is_collection_complete(0));
}

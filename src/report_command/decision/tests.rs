#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;
use proptest::prelude::*;

const ALL_REASONS: [Reason; 17] = [
    Reason::InvalidQuery,
    Reason::TooManyQueries,
    Reason::QueryNeedsDatabase,
    Reason::OutputExists,
    Reason::CostRefused,
    Reason::DbUnavailable,
    Reason::HistoryInvalid,
    Reason::NoSnapshot,
    Reason::Catalog,
    Reason::SnapshotExpired,
    Reason::SourceTooLarge,
    Reason::TooManyScopes,
    Reason::EmptySelection,
    Reason::SectionTooLarge,
    Reason::QueryTimeout,
    Reason::OutputTooLarge,
    Reason::IoFailed,
];

#[test]
fn every_refusal_reason_has_the_models_name() {
    let names = ALL_REASONS.map(Reason::as_str);
    assert_eq!(
        names,
        [
            "invalid_query",
            "too_many_queries",
            "query_needs_database",
            "output_exists",
            "cost_refused",
            "db_unavailable",
            "history_invalid",
            "no_snapshot",
            "catalog",
            "snapshot_expired",
            "source_too_large",
            "too_many_scopes",
            "empty_selection",
            "section_too_large",
            "query_timeout",
            "output_too_large",
            "io_failed",
        ]
    );
    let refusal = refuse(Reason::Catalog, "detail");
    assert_eq!(refusal.to_string(), "catalog: detail");
}

#[test]
fn bounds_are_the_documented_sizes() {
    assert_eq!(MAX_SOURCE_BYTES, 67_108_864);
    assert_eq!(MAX_SOURCE_RECORDS, 16_384);
    assert_eq!(MAX_SCOPES, 4_096);
    assert_eq!(MAX_SECTION_RESOURCES, 4_096);
    assert_eq!(MAX_QUERIES, 16);
}

#[test]
fn source_read_refuses_one_past_each_bound() {
    assert_eq!(read_step(0, 0, 10), Ok((1, 10)));
    assert_eq!(
        read_step(MAX_SOURCE_RECORDS - 1, 0, 0),
        Ok((MAX_SOURCE_RECORDS, 0))
    );
    assert_eq!(
        read_step(MAX_SOURCE_RECORDS, 0, 0),
        Err(Reason::SourceTooLarge)
    );
    assert_eq!(
        read_step(0, MAX_SOURCE_BYTES - 1, 1),
        Ok((1, MAX_SOURCE_BYTES))
    );
    assert_eq!(
        read_step(0, MAX_SOURCE_BYTES, 1),
        Err(Reason::SourceTooLarge)
    );
    assert_eq!(read_step(usize::MAX, 0, 0), Err(Reason::SourceTooLarge));
    assert_eq!(read_step(0, usize::MAX, 1), Err(Reason::SourceTooLarge));
    assert!(!over(4_096, 4_096) && over(4_097, 4_096));
}

#[test]
fn selection_bounds_refuse_in_the_models_order() {
    assert_eq!(selection_refusal(0, 0), Some(Reason::EmptySelection));
    assert_eq!(selection_refusal(0, 1), None);
    assert_eq!(selection_refusal(1, 0), None);
    assert_eq!(selection_refusal(4_096, 4_096), None);
    assert_eq!(selection_refusal(4_097, 0), Some(Reason::SectionTooLarge));
    assert_eq!(selection_refusal(0, 4_097), Some(Reason::SectionTooLarge));
    assert_eq!(selection_refusal(1, 4_097), Some(Reason::SectionTooLarge));
}

#[test]
fn dispositions_map_onto_view_eligibility() {
    assert_eq!(coverage(Disposition::Deployed), Coverage::Eligible);
    assert_eq!(coverage(Disposition::Excluded), Coverage::Default);
    assert_eq!(coverage(Disposition::Unknown), Coverage::Unknown);
    assert_eq!(coverage(Disposition::Unreadable), Coverage::Unknown);
}

#[test]
fn counts_overflow_is_none_never_a_wrap() {
    let full = Counts {
        unknown: usize::MAX,
        ..Counts::default()
    };
    assert_eq!(full.add(Disposition::Unknown), None);
    assert_eq!(
        full.add(Disposition::Deployed)
            .map(|counts| counts.deployed),
        Some(1)
    );
    assert_eq!(
        Counts {
            unknown: usize::MAX,
            unreadable: 1,
            ..Counts::default()
        }
        .unclassified(),
        None
    );
}

#[test]
fn section_is_complete_only_with_classified_resources_and_complete_scopes() {
    let classified = Counts {
        deployed: 2,
        excluded: 1,
        ..Counts::default()
    };
    assert!(section_complete(classified, 3, 3));
    assert!(section_complete(Counts::default(), 1, 1), "an honest zero");
    assert!(!section_complete(classified, 0, 0), "no scope");
    assert!(!section_complete(classified, 3, 2), "an incomplete scope");
    for unclassified in [
        Counts {
            unknown: 1,
            ..classified
        },
        Counts {
            unreadable: 1,
            ..classified
        },
    ] {
        assert!(!section_complete(unclassified, 3, 3));
    }
}

#[test]
fn a_gap_is_unobserved_and_a_stored_fold_is_kept() {
    assert_eq!(scope_state(None, "unobserved"), "unobserved");
    assert_eq!(scope_state(Some("partial"), "unobserved"), "partial");
}

#[test]
fn query_entries_follow_the_query_commands_order() {
    use Entry::{Answer, Fail, Refuse, Withhold};
    let runs = [
        None,
        Some(RunOutcome::Complete),
        Some(RunOutcome::CoverageIncomplete),
        Some(RunOutcome::ResultTooLarge),
        Some(RunOutcome::Timeout),
        Some(RunOutcome::Failed),
    ];
    for fits in [false, true] {
        for run in runs {
            assert_eq!(
                query_entry(Some(Gate::NotSwept), fits, run),
                Withhold(Withheld::NotSwept)
            );
            assert_eq!(
                query_entry(Some(Gate::CoverageIncomplete), fits, run),
                Withhold(Withheld::CoverageIncomplete)
            );
            assert_eq!(query_entry(None, false, run), Withhold(Withheld::TooLarge));
        }
    }
    assert_eq!(query_entry(None, true, Some(RunOutcome::Complete)), Answer);
    assert_eq!(
        query_entry(None, true, Some(RunOutcome::CoverageIncomplete)),
        Withhold(Withheld::CoverageIncomplete)
    );
    assert_eq!(
        query_entry(None, true, Some(RunOutcome::ResultTooLarge)),
        Withhold(Withheld::ResultTooLarge)
    );
    assert_eq!(
        query_entry(None, true, Some(RunOutcome::Timeout)),
        Refuse(Reason::QueryTimeout)
    );
    assert_eq!(query_entry(None, true, Some(RunOutcome::Failed)), Fail);
    assert_eq!(query_entry(None, true, None), Fail);
    assert_eq!(
        [
            Withheld::NotSwept,
            Withheld::CoverageIncomplete,
            Withheld::TooLarge,
            Withheld::ResultTooLarge
        ]
        .map(Withheld::as_str),
        [
            "not_swept",
            "coverage_incomplete",
            "too_large",
            "result_too_large"
        ]
    );
}

fn disposition() -> impl Strategy<Value = Disposition> {
    prop_oneof![
        Just(Disposition::Deployed),
        Just(Disposition::Excluded),
        Just(Disposition::Unknown),
        Just(Disposition::Unreadable),
    ]
}

proptest! {
    /// `EstateConservation`: every resource lands in exactly its own bucket.
    #[test]
    fn estate_counts_conserve_every_resource(items in proptest::collection::vec(disposition(), 0..200)) {
        let counts = count(items.iter().copied()).ok_or_else(|| TestCaseError::fail("overflow"))?;
        let of = |wanted| items.iter().filter(|item| **item == wanted).count();
        prop_assert_eq!(counts.deployed, of(Disposition::Deployed));
        prop_assert_eq!(counts.excluded, of(Disposition::Excluded));
        prop_assert_eq!(counts.unknown, of(Disposition::Unknown));
        prop_assert_eq!(counts.unreadable, of(Disposition::Unreadable));
        prop_assert_eq!(
            counts.deployed + counts.excluded + counts.unknown + counts.unreadable,
            items.len()
        );
        let complete = section_complete(counts, 1, 1);
        prop_assert_eq!(complete, items.iter().all(|item| matches!(item, Disposition::Deployed | Disposition::Excluded)));
    }
}

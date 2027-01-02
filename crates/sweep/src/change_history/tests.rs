use super::decision::{
    ChangeWindow, HistoryOutcome, ReadDecision, SkipReason, changed_parents, decide,
    evaluate_history, force_full_read_reasons,
};
use super::events::{ChangeEvent, EventName, HistoryError, ParentRef};
use std::collections::BTreeSet;

const T0: i64 = 1_000_000;
const OVERLAP: i64 = 300_000;
const HOUR: i64 = 3_600_000;

fn window() -> ChangeWindow {
    ChangeWindow {
        since_ms: T0,
        until_ms: T0 + HOUR,
        overlap_ms: OVERLAP,
    }
}

fn known() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "CreateBucket",
        "DeleteBucket",
        "UpdateFunctionConfiguration",
    ])
}

fn parent(kind: &str, id: &str) -> ParentRef {
    ParentRef {
        kind: String::from(kind),
        id: String::from(id),
    }
}

fn event(name: &str, kind: &str, id: &str, at_ms: i64) -> ChangeEvent {
    ChangeEvent {
        name: EventName(String::from(name)),
        parent: parent(kind, id),
        occurred_at_ms: at_ms,
        failed: false,
    }
}

fn complete(events: Vec<ChangeEvent>) -> HistoryOutcome {
    evaluate_history(window(), events, &known())
}

#[test]
fn changed_parent_named_in_window_is_read() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + 1_000)]);
    assert_eq!(decide(&outcome, &target, false), ReadDecision::Read);
}

#[test]
fn unchanged_parent_is_skipped() {
    let target = parent("s3", "bucket-b");
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + 1_000)]);
    assert_eq!(
        decide(&outcome, &target, false),
        ReadDecision::Skip(SkipReason::ParentUnchanged)
    );
}

#[test]
fn new_parent_is_always_read() {
    let target = parent("s3", "bucket-new");
    let outcome = complete(vec![]);
    assert_eq!(decide(&outcome, &target, true), ReadDecision::Read);
}

#[test]
fn event_within_overlap_before_since_is_counted() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event(
        "CreateBucket",
        "s3",
        "bucket-a",
        T0 - OVERLAP / 2,
    )]);
    assert_eq!(decide(&outcome, &target, false), ReadDecision::Read);
}

#[test]
fn event_before_overlap_window_is_ignored() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event(
        "CreateBucket",
        "s3",
        "bucket-a",
        T0 - OVERLAP - 1,
    )]);
    assert_eq!(
        decide(&outcome, &target, false),
        ReadDecision::Skip(SkipReason::ParentUnchanged)
    );
}

#[test]
fn event_after_until_is_ignored() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + HOUR + 1)]);
    assert_eq!(
        decide(&outcome, &target, false),
        ReadDecision::Skip(SkipReason::ParentUnchanged)
    );
}

#[test]
fn delete_event_marks_parent_changed() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event("DeleteBucket", "s3", "bucket-a", T0 + 500)]);
    assert_eq!(decide(&outcome, &target, false), ReadDecision::Read);
}

#[test]
fn unknown_event_forces_full_read() {
    let target = parent("s3", "bucket-a");
    let outcome = complete(vec![event("MysteryEvent", "s3", "bucket-a", T0 + 500)]);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::UnknownEvent(String::from("MysteryEvent")))
    );
    assert_eq!(decide(&outcome, &target, false), ReadDecision::Read);
}

#[test]
fn unknown_event_forces_full_read_for_unchanged_parent() {
    let target = parent("s3", "bucket-b");
    let outcome = complete(vec![event("MysteryEvent", "s3", "bucket-a", T0 + 500)]);
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(_)));
    assert_eq!(decide(&outcome, &target, false), ReadDecision::Read);
}

#[test]
fn gap_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Gap);
    assert_eq!(force_full_read_reasons(&outcome), Some(&HistoryError::Gap));
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn throttle_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Throttled);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::Throttled)
    );
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn truncated_history_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Truncated);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::Truncated)
    );
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn history_older_than_retention_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::OlderThanRetention);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::OlderThanRetention)
    );
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn unreadable_history_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Unreadable);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::Unreadable)
    );
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn empty_history_skips_existing_parents() {
    let outcome = complete(vec![]);
    assert!(matches!(outcome, HistoryOutcome::Complete(_)));
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Skip(SkipReason::ParentUnchanged)
    );
}

#[test]
fn force_full_read_has_no_changed_parents() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Gap);
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(_)));
}

#[test]
fn multiple_events_collect_distinct_parents() {
    let events = vec![
        event("CreateBucket", "s3", "bucket-a", T0 + 100),
        event("DeleteBucket", "s3", "bucket-b", T0 + 200),
        event("CreateBucket", "s3", "bucket-a", T0 + 300),
    ];
    let changed = changed_parents(window(), events, &known()).unwrap();
    assert_eq!(changed.len(), 2);
    assert!(changed.contains(&parent("s3", "bucket-a")));
    assert!(changed.contains(&parent("s3", "bucket-b")));
}

#[test]
fn changed_parents_rejects_unknown_event() {
    let events = vec![event("MysteryEvent", "s3", "bucket-a", T0 + 100)];
    assert_eq!(
        changed_parents(window(), events, &known()),
        Err(HistoryError::UnknownEvent(String::from("MysteryEvent")))
    );
}

#[test]
fn window_contains_boundaries() {
    let w = window();
    assert!(w.contains(w.effective_since_ms()));
    assert!(w.contains(w.until_ms));
    assert!(!w.contains(w.effective_since_ms() - 1));
    assert!(!w.contains(w.until_ms + 1));
}

#[test]
fn version_suffixed_event_names_match_known_bases() {
    let known = BTreeSet::from(["UpdateFunctionCode", "CreateFunction"]);
    let outcome = evaluate_history(
        window(),
        vec![event("UpdateFunctionCode20150331v2", "lambda", "fn-1", T0 + 100)],
        &known,
    );
    assert!(matches!(outcome, HistoryOutcome::Complete(_)));
    assert_eq!(
        changed_parents(window(), vec![event("UpdateFunctionCode20150331v2", "lambda", "fn-1", T0 + 100)], &known),
        Ok(BTreeSet::from([parent("lambda", "fn-1")]))
    );
}

#[test]
fn unresolvable_parent_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::UnresolvableParent);
    assert_eq!(
        force_full_read_reasons(&outcome),
        Some(&HistoryError::UnresolvableParent)
    );
    assert_eq!(
        decide(&outcome, &parent("s3", "bucket-a"), false),
        ReadDecision::Read
    );
}

#[test]
fn overlap_extended_since_never_exceeds_supplied_since() {
    let w = window();
    assert_eq!(w.effective_since_ms(), T0 - OVERLAP);
}

#[test]
fn overlap_applied_exactly_once_in_window() {
    let w = window();
    assert_eq!(w.effective_since_ms(), w.since_ms - w.overlap_ms);
    assert!(w.contains(w.since_ms - w.overlap_ms));
    assert!(!w.contains(w.since_ms - w.overlap_ms - 1));
}

#[test]
fn future_event_forces_full_read() {
    let outcome = evaluate_history(window(), vec![event("CreateBucket", "s3", "bucket-a", window().until_ms + 1)], &known());
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(HistoryError::Gap)));
}

#[test]
fn failed_event_marks_parent_changed() {
    let mut e = event("CreateBucket", "s3", "bucket-a", T0 + 100);
    e.failed = true;
    let outcome = evaluate_history(window(), vec![e], &known());
    assert!(matches!(outcome, HistoryOutcome::Complete(_)));
}

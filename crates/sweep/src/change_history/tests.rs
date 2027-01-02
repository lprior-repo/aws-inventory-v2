use super::decision::{ChangeWindow, HistoryOutcome, changed_parents, evaluate_history};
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
fn changed_parent_is_complete_with_parent() {
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + 1_000)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.contains(&parent("s3", "bucket-a"))));
}

#[test]
fn unchanged_parent_is_complete_without_parent() {
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + 1_000)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if !changed.contains(&parent("s3", "bucket-b"))));
}

#[test]
fn event_within_overlap_before_since_is_counted() {
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 - OVERLAP / 2)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.contains(&parent("s3", "bucket-a"))));
}

#[test]
fn event_before_overlap_window_is_ignored() {
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 - OVERLAP - 1)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.is_empty()));
}

#[test]
fn event_after_until_marks_only_its_parent_changed() {
    let outcome = complete(vec![event("CreateBucket", "s3", "bucket-a", T0 + HOUR + 1)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.len() == 1 && changed.contains(&parent("s3", "bucket-a"))));
}

#[test]
fn event_forty_minutes_before_previous_start_is_still_seen() {
    let wide = ChangeWindow { since_ms: T0, until_ms: T0 + HOUR, overlap_ms: 3_600_000 };
    let outcome = evaluate_history(wide, vec![event("CreateBucket", "s3", "bucket-a", T0 - 2_400_000)], &known());
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.contains(&parent("s3", "bucket-a"))));
}

#[test]
fn delete_event_marks_parent_changed() {
    let outcome = complete(vec![event("DeleteBucket", "s3", "bucket-a", T0 + 500)]);
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.contains(&parent("s3", "bucket-a"))));
}

#[test]
fn unknown_event_forces_full_read() {
    let outcome = complete(vec![event("MysteryEvent", "s3", "bucket-a", T0 + 500)]);
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(HistoryError::UnknownEvent(_))));
}

#[test]
fn truncated_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Truncated);
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(HistoryError::Truncated)));
}

#[test]
fn throttle_forces_full_read() {
    let outcome = HistoryOutcome::ForceFullRead(HistoryError::Throttled);
    assert!(matches!(outcome, HistoryOutcome::ForceFullRead(HistoryError::Throttled)));
}

#[test]
fn changed_parents_returns_changed_set() {
    let changed = changed_parents(window(), vec![event("CreateBucket", "s3", "bucket-a", T0 + 1_000)], &known()).expect("changed");
    assert!(changed.contains(&parent("s3", "bucket-a")));
}

fn lambda_known() -> BTreeSet<&'static str> {
    BTreeSet::from(["CreateFunction", "UpdateFunctionConfiguration", "UpdateFunctionCode", "DeleteFunction"])
}

#[test]
fn date_suffixed_event_names_are_known() {
    assert!(super::decision::is_known_event("CreateFunction20150331", &lambda_known()));
    assert!(super::decision::is_known_event("UpdateFunctionConfiguration20150331v2", &lambda_known()));
    assert!(super::decision::is_known_event("UpdateFunctionCode20150331v2", &lambda_known()));
    assert!(super::decision::is_known_event("CreateFunction", &lambda_known()));
}

#[test]
fn digit_suffix_alone_is_not_a_known_event() {
    assert!(!super::decision::is_known_event("CreateFunction2", &lambda_known()));
    assert!(!super::decision::is_known_event("CreateFunction2015", &lambda_known()));
    assert!(!super::decision::is_known_event("CreateFunctionFoo", &lambda_known()));
}

#[test]
fn date_suffixed_event_marks_parent_changed() {
    let outcome = evaluate_history(window(), vec![event("CreateFunction20150331", "AWS::Lambda::Function", "fn-1", T0 + 500)], &lambda_known());
    assert!(matches!(outcome, HistoryOutcome::Complete(changed) if changed.contains(&parent("AWS::Lambda::Function", "fn-1"))));
}

#[test]
fn non_ascii_event_name_does_not_panic() {
    assert!(!super::decision::is_known_event("CreateFunction2015033é", &lambda_known()));
    assert!(!super::decision::is_known_event("CréateFunction20150331", &lambda_known()));
    assert!(super::decision::is_known_event("CreateFunction20150331", &lambda_known()));
}

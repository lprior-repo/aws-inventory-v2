use super::*;

const COMPLETE: &str = "resource_writes_scope=invocation resource_writes=6 rows=6 scopes=8 complete=8 partial=0 inaccessible=0 unsupported=0 failed=0 unobserved=0 work_remaining=0 graph_pending=0";
const EMULATOR: &str = "resource_writes_scope=invocation resource_writes=96 rows=96 scopes=166 complete=141 partial=0 inaccessible=0 unsupported=19 failed=5 unobserved=1 work_remaining=0 graph_pending=0";

#[test]
fn given_collector_exit_table_when_classified_then_only_completed_invocations_pass() {
    assert!(accept(Some(0), COMPLETE).is_ok());
    assert!(accept(Some(2), EMULATOR).is_ok());
    assert!(accept(Some(0), EMULATOR).is_err());
    assert!(accept(Some(2), COMPLETE).is_err());
    [Some(1), Some(3), Some(4), Some(5), Some(9), None]
        .iter()
        .for_each(|code| assert!(accept(*code, COMPLETE).is_err()));
}

#[test]
fn given_usage_or_incomplete_summary_when_exit_is_two_then_invocation_still_fails() {
    [
        "usage: collector",
        &EMULATOR.replace("partial=0", "partial=1"),
        &EMULATOR.replace("work_remaining=0", "work_remaining=1"),
        &EMULATOR.replace("graph_pending=0", "graph_pending=1"),
    ]
    .iter()
    .for_each(|summary| assert!(accept(Some(2), summary).is_err()));
    assert!(
        accept(
            Some(0),
            &COMPLETE.replace("work_remaining=0", "work_remaining=1")
        )
        .is_err()
    );
    assert!(accept(Some(0), COMPLETE).is_ok());
}

#[test]
fn collector_rejects_missing_contradictory_or_vacuous_scope_evidence() {
    for receipt in [
        COMPLETE.replace("scopes=8 complete=8", "scopes=0 complete=0"),
        COMPLETE.replace("scopes=8", "scopes=7"),
        COMPLETE.replace(" inaccessible=0", ""),
        COMPLETE.replace(" unobserved=0", ""),
        COMPLETE.replace("failed=0", "failed=0 failed=2"),
        COMPLETE.replace("scopes=8", "scopes=+8"),
        COMPLETE.replace("scopes=8", "scopes=18446744073709551616"),
    ] {
        assert!(accept(Some(0), &receipt).is_err(), "{receipt}");
    }
    let overflow = EMULATOR.replace("complete=141", "complete=18446744073709551615");
    assert!(accept(Some(2), &overflow).is_err());
}

#[test]
fn collector_keeps_positively_observed_empty_inventory_distinct_from_no_work() {
    let empty = COMPLETE
        .replace("rows=6", "rows=0")
        .replace("resource_writes=6", "resource_writes=0");
    assert!(accept(Some(0), &empty).is_ok());
}

#[test]
fn database_outcome_allows_graph_backlog_but_requires_a_present_numeric_metric() {
    let pending = COMPLETE.replace("graph_pending=0", "graph_pending=37");
    assert!(accept_database(Some(0), &pending).is_ok());
    assert!(accept(Some(0), &pending).is_err());

    let missing = COMPLETE.replace(" graph_pending=0", "");
    let malformed = COMPLETE.replace("graph_pending=0", "graph_pending=none");
    let duplicate = COMPLETE.replace("graph_pending=0", "graph_pending=0 graph_pending=1");
    for summary in [missing, malformed, duplicate] {
        assert!(accept_database(Some(0), &summary).is_err(), "{summary}");
    }
}

#[test]
fn database_outcome_keeps_collector_exit_and_durable_scope_checks_strict() {
    assert!(accept_database(Some(2), &EMULATOR).is_ok());
    assert!(accept_database(Some(0), &EMULATOR).is_err());
    assert!(accept_database(Some(2), COMPLETE).is_err());
    [Some(1), Some(3), Some(4), Some(5), Some(9), None]
        .iter()
        .for_each(|code| assert!(accept_database(*code, COMPLETE).is_err()));

    for summary in [
        COMPLETE.replace("partial=0", "partial=1"),
        COMPLETE.replace("work_remaining=0", "work_remaining=1"),
        COMPLETE.replace("scopes=8", "scopes=7"),
        COMPLETE.replace("scopes=8 complete=8", "scopes=0 complete=0"),
        COMPLETE.replace("failed=0", "failed=0 failed=2"),
    ] {
        assert!(accept_database(Some(0), &summary).is_err(), "{summary}");
    }
}

use super::{Page, Replay, Walk, compare_sample, page_next, replay_verdict, safe_error_code};
use aws_sdk_ec2::types::{ReplaceRootVolumeTask, ReplaceRootVolumeTaskState};
use std::collections::HashSet;

fn task(
    task_id: &str,
    instance_id: Option<&str>,
    state: ReplaceRootVolumeTaskState,
) -> ReplaceRootVolumeTask {
    let builder = ReplaceRootVolumeTask::builder()
        .replace_root_volume_task_id(task_id)
        .task_state(state)
        .start_time("2025-01-02T03:04:05Z")
        .image_id("ami-reviewed")
        .snapshot_id("snap-reviewed")
        .delete_replaced_root_volume(false);
    match instance_id {
        Some(id) => builder.instance_id(id).build(),
        None => builder.build(),
    }
}

#[test]
fn historical_task_without_instance_id_is_valid_and_compares_by_task_id() {
    let historical = task(
        "replace-root-vol-1",
        None,
        ReplaceRootVolumeTaskState::Succeeded,
    );
    let reference = walk(historical);
    assert_eq!(compare_sample(&reference, &reference, &reference), Ok(()));
    assert_eq!(
        compare_sample(&reference, &Walk::default(), &reference),
        Err("task identities differ")
    );
}

fn walk(row: ReplaceRootVolumeTask) -> Walk {
    let mut w = Walk::default();
    w.insert(row);
    w
}

#[test]
fn missing_or_duplicate_task_ids_are_rejected_even_across_shards() {
    let missing = walk(ReplaceRootVolumeTask::builder().build());
    assert_eq!(missing.rejection.as_deref(), Some("missing task id"));
    let empty = walk(
        ReplaceRootVolumeTask::builder()
            .replace_root_volume_task_id("")
            .build(),
    );
    assert_eq!(empty.rejection.as_deref(), Some("missing task id"));
    let first = task(
        "replace-root-vol-1",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Pending,
    );
    let mut duplicate = walk(first.clone());
    duplicate.insert(first.clone());
    assert_eq!(duplicate.rejection.as_deref(), Some("duplicate task id"));
    let mut merged = walk(first.clone());
    merged.merge(walk(first));
    assert_eq!(
        merged.rejection.as_deref(),
        Some("duplicate task across shards")
    );
}

#[test]
fn changed_id_payload_or_reference_is_rejected() {
    let a = walk(task(
        "replace-root-vol-1",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Pending,
    ));
    let b = walk(task(
        "replace-root-vol-2",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Pending,
    ));
    let c = walk(task(
        "replace-root-vol-1",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Succeeded,
    ));
    assert_eq!(compare_sample(&a, &b, &a), Err("task identities differ"));
    assert_eq!(compare_sample(&a, &c, &a), Err("task payloads differ"));
    assert_eq!(
        compare_sample(&a, &a, &c),
        Err("unfiltered references changed")
    );
}

#[test]
fn empty_page_continuation_is_preserved_and_counted() {
    let mut seen = HashSet::new();
    let mut empty_continuations = 0;
    assert_eq!(
        page_next(
            &mut seen,
            Some("next-1".to_owned()),
            true,
            &mut empty_continuations
        ),
        Ok(Some("next-1".to_owned()))
    );
    assert_eq!(empty_continuations, 1);
    assert_eq!(
        page_next(&mut seen, None, true, &mut empty_continuations),
        Ok(None)
    );
    assert_eq!(empty_continuations, 1);
}

#[test]
fn empty_or_repeated_continuation_token_is_rejected() {
    let mut seen = HashSet::new();
    let mut empty_continuations = 0;
    assert_eq!(
        page_next(
            &mut seen,
            Some(String::new()),
            false,
            &mut empty_continuations
        ),
        Err("empty continuation token")
    );
    assert_eq!(
        page_next(
            &mut seen,
            Some("next-1".to_owned()),
            false,
            &mut empty_continuations
        ),
        Ok(Some("next-1".to_owned()))
    );
    assert_eq!(
        page_next(
            &mut seen,
            Some("next-1".to_owned()),
            false,
            &mut empty_continuations
        ),
        Err("repeated continuation token")
    );
}

#[test]
fn empty_candidate_or_missing_reference_never_proves_complete_coverage() {
    let row = task(
        "replace-root-vol-1",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Succeeded,
    );
    let mut before = Walk::default();
    before.insert(row.clone());
    let candidate = Walk::default();
    let mut after = Walk::default();
    after.insert(row);
    assert_eq!(
        compare_sample(&before, &candidate, &after),
        Err("task identities differ")
    );

    let empty = Walk::default();
    assert_eq!(
        compare_sample(&empty, &candidate, &empty),
        Err("reference has zero task rows")
    );
}

#[test]
fn request_error_rejects_sample_and_safe_error_code_does_not_echo_messages() {
    let row = task(
        "replace-root-vol-1",
        Some("i-1"),
        ReplaceRootVolumeTaskState::Succeeded,
    );
    let mut reference = Walk::default();
    reference.insert(row);
    let mut rejected = Walk::default();
    rejected.reject("AccessDenied");
    assert_eq!(
        compare_sample(&reference, &rejected, &reference),
        Err("walk rejected")
    );
    rejected.rejection = Some("transport".to_owned());
    assert_eq!(
        compare_sample(&reference, &rejected, &reference),
        Err("request rejected or timed out")
    );
    assert_eq!(safe_error_code(Some("AccessDenied")), "AccessDenied");
    assert_eq!(
        safe_error_code(Some("secret detail with spaces")),
        "transport"
    );
}

#[test]
fn a_fast_error_or_a_slow_match_cannot_win() {
    let sample = |micros| super::Sample {
        micros,
        walk: walk(task(
            "replace-root-vol-1",
            None,
            ReplaceRootVolumeTaskState::Succeeded,
        )),
    };
    let before = sample(100);
    let after = sample(90);
    assert_eq!(super::verdict(&before, &sample(89), &after), Ok(()));
    for t in [90, 95, 110] {
        assert_eq!(
            super::verdict(&before, &sample(t), &after),
            Err("did not beat both references")
        );
    }
    let mut failed = sample(1);
    failed.walk.reject("InvalidParameterValue");
    assert_eq!(
        super::verdict(&before, &failed, &after),
        Err("walk rejected")
    );
}

fn recorded(request: Option<&str>, next: Option<&str>) -> Page {
    Page {
        request: request.map(str::to_owned),
        ids: Vec::new(),
        next: next.map(str::to_owned),
        micros: 0,
    }
}

fn replayed(same: bool) -> Replay {
    Replay {
        micros: 0,
        slowest: 0,
        same,
        rejection: None,
    }
}

#[test]
fn parallel_walk_needs_identical_tokens_and_matching_replays() {
    let walk = |token| vec![recorded(None, Some(token)), recorded(Some(token), None)];
    let (first, same) = (walk("a"), walk("a"));
    assert_eq!(
        replay_verdict(&first, &same, &replayed(true), &replayed(true)),
        Ok(())
    );
    assert_eq!(
        replay_verdict(&first, &walk("b"), &replayed(true), &replayed(true)),
        Err("tokens differ between walks")
    );
    assert_eq!(
        replay_verdict(&first, &same, &replayed(false), &replayed(true)),
        Err("replayed pages differ")
    );
    assert_eq!(
        replay_verdict(&first, &same, &replayed(true), &replayed(false)),
        Err("tokens stopped matching after the hold")
    );
    let single = vec![recorded(None, None)];
    assert_eq!(
        replay_verdict(&single, &single, &replayed(true), &replayed(true)),
        Err("single page")
    );
}

#[path = "../support/ec2_peer.rs"]
mod peer;
#[path = "wire.rs"]
mod wire;

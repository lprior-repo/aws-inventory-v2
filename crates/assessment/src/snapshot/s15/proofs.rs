use super::decision::{
    ChildAction, ChildAdmission, ChildEvidence, ChildReadiness, CursorInput, PageAction, Progress,
    child_update_transition, commit_page_history, completion_is_ready, continuation_shape_valid,
    next_cursor_valid, page_transition, prepare_page_transition, take_completion,
};
use super::{
    ChildUpdate, ExpectedChildPlan, PageProgress, SessionStatus, SnapshotError, SnapshotSession,
    SourceObservationKey, SourcePage, MAX_ACCEPTED_PAGES as MAX_PAGES,
    MAX_CONTINUATION_BYTES as MAX_CURSOR_BYTES, MAX_EXPECTED_CHILDREN as MAX_CHILDREN,
    MAX_PAGE_RETRIES as MAX_RETRIES,
};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use std::collections::BTreeMap;

fn public_source(value: i64) -> SourceObservationKey {
    let resource = ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::S3::Bucket").unwrap(),
        id: ResourceId::parse("source").unwrap(),
    };
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1).unwrap()),
        Value::Int(value),
    )])))
    .unwrap();
    let observation = Observation::new(resource, record, &Exclusions::none(), None).unwrap();
    SourceObservationKey::from_observation(&observation)
}

fn public_child(source: &SourceObservationKey, branch: &str) -> ScopeKey {
    ScopeKey::new(
        source.resource().account.clone(),
        source.resource().region.clone(),
        ServiceId::parse("s3").unwrap(),
        OperationId::parse("ListObjectsV2").unwrap(),
        Some(source.resource().clone()),
    )
    .unwrap()
    .with_branch(branch.to_owned())
    .unwrap()
}

fn public_checkpoint() -> (Vec<u8>, [u8; 32]) {
    let request = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1).unwrap()),
        Value::Text("next".to_owned()),
    )])))
    .unwrap();
    let digest = *request.content_hash(&Exclusions::none()).unwrap().as_bytes();
    let checkpoint = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(FieldId::new(65_530).unwrap()),
            Value::Int(1),
        ),
        (
            Key::Field(FieldId::new(65_532).unwrap()),
            Value::Bytes(request.into_bytes()),
        ),
        (
            Key::Field(FieldId::new(65_533).unwrap()),
            Value::Bool(false),
        ),
    ])))
    .unwrap()
    .into_bytes();
    (checkpoint, digest)
}

fn public_page<'a>(
    source: &'a SourceObservationKey,
    cursor: Option<(&'a [u8], [u8; 32])>,
    next: Option<(&'a [u8], [u8; 32])>,
    children: &'a [ChildUpdate<'a>],
    evidence_verified: bool,
    done: bool,
) -> SourcePage<'a> {
    SourcePage {
        source,
        cursor: cursor.map(|(bytes, _)| bytes),
        continuation_digest: cursor.map(|(_, digest)| digest),
        next_cursor: next.map(|(bytes, _)| bytes),
        next_continuation_digest: next.map(|(_, digest)| digest),
        children,
        evidence_verified,
        done,
    }
}

static FULL_HISTORY: [[u8; 32]; 63] = {
    let mut history = [[0; 32]; 63];
    let mut remaining: &mut [[u8; 32]] = &mut history;
    let mut marker = 0_u8;
    while let Some((slot, tail)) = remaining.split_first_mut() {
        *slot = [marker; 32];
        marker = marker.saturating_add(1);
        remaining = tail;
    }
    history
};

fn matching_cursor(next: Option<(usize, [u8; 32])>, history: &[[u8; 32]]) -> CursorInput<'_> {
    let (next_cursor_bytes, next_digest) = match next {
        Some((bytes, digest)) => (Some(bytes), Some(digest)),
        None => (None, None),
    };
    CursorInput {
        cursor_matches: true,
        done: next_cursor_bytes.is_none(),
        next_cursor_bytes,
        next_digest,
        seen_digests: history,
    }
}

fn verified_page(
    progress: Progress,
    next: Option<(usize, [u8; 32])>,
    history: &[[u8; 32]],
) -> (PageAction, bool, Progress) {
    page_transition(progress, true, matching_cursor(next, history), true)
}

fn commit_first_continuation(
    history: &mut Vec<[u8; 32]>,
    length: usize,
    digest: [u8; 32],
) -> Progress {
    let (action, seen, next, admission) = prepare_page_transition(
        Progress::default(),
        true,
        matching_cursor(Some((length, digest)), history),
        true,
    );
    assert_eq!(action, PageAction::Continue);
    assert!(!seen);
    assert_eq!(next.accepted_pages, 1);
    commit_page_history(history, admission);
    assert_eq!(history.len(), 1);
    assert_eq!(history.first(), Some(&digest));
    next
}

fn verify_child(index: usize) -> ChildReadiness {
    let (action, child) = child_update_transition(
        ChildAdmission {
            source_matches: true,
            child_index: index,
            children_len: 2,
        },
        ChildReadiness::Pending,
        ChildEvidence::Verified,
    );
    assert_eq!(action, ChildAction::MarkReady);
    assert_eq!(child, ChildReadiness::Ready);
    child
}

#[kani::proof]
#[kani::unwind(65)]
fn public_session_two_pages_waits_for_child_evidence_and_publishes_once() {
    let source = public_source(1);
    let child = public_child(&source, "branch");
    let children = [child.clone()];
    let mut session = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    let (checkpoint, digest) = public_checkpoint();
    assert_eq!(
        session.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    assert_eq!(session.status(), SessionStatus::InProgress);
    assert_eq!(session.take_publication().unwrap(), None);

    let unknown = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Unknown,
    }];
    assert_eq!(
        session.accept_page(public_page(
            &source,
            Some((checkpoint.as_slice(), digest)),
            None,
            &unknown,
            true,
            true,
        )),
        Ok(PageProgress::WaitingForChildren { accepted_pages: 2 })
    );
    assert_eq!(session.status(), SessionStatus::WaitingForChildren);
    assert_eq!(session.take_publication().unwrap(), None);

    let partial = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Partial,
    }];
    assert_eq!(
        session.update_children(&source, &partial),
        Ok(SessionStatus::WaitingForChildren)
    );
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Partial));
    let verified = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.update_children(&source, &verified),
        Ok(SessionStatus::Complete)
    );
    let publication = session.take_publication().unwrap();
    assert_eq!(publication, Some(vec![&child]));
    assert_eq!(
        session.update_children(&source, &verified),
        Ok(SessionStatus::Complete)
    );
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Ready));
    assert_eq!(session.take_publication().unwrap(), None);
    kani::cover!(
        session.accepted_pages() == 2
            && session.status() == SessionStatus::Complete
            && publication == Some(vec![&child])
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn public_loop_rejection_does_not_hide_an_earlier_completion() {
    let accepted_source = public_source(1);
    let rejected_source = public_source(2);
    let child = public_child(&accepted_source, "branch");
    let children = [child.clone()];
    let (checkpoint, digest) = public_checkpoint();
    let mut accepted = SnapshotSession::new(
        accepted_source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    assert_eq!(
        accepted.accept_page(public_page(
            &accepted_source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    let verified = [ChildUpdate {
        source: &accepted_source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        accepted.accept_page(public_page(
            &accepted_source,
            Some((checkpoint.as_slice(), digest)),
            None,
            &verified,
            true,
            true,
        )),
        Ok(PageProgress::Complete { accepted_pages: 2 })
    );
    let prior_publication = accepted.take_publication().unwrap();
    assert_eq!(prior_publication, Some(vec![&child]));
    assert_eq!(accepted.take_publication().unwrap(), None);

    let rejected_child = public_child(&rejected_source, "branch");
    let rejected_children = [rejected_child.clone()];
    let mut rejected = SnapshotSession::new(
        rejected_source.clone(),
        ExpectedChildPlan::Complete(&rejected_children),
    )
    .unwrap();
    assert_eq!(
        rejected.accept_page(public_page(
            &rejected_source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    let rejected_update = [ChildUpdate {
        source: &rejected_source,
        child: &rejected_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        rejected.accept_page(public_page(
            &rejected_source,
            Some((checkpoint.as_slice(), digest)),
            Some((checkpoint.as_slice(), digest)),
            &rejected_update,
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(rejected.status(), SessionStatus::Incomplete);
    assert_eq!(rejected.child_readiness(&rejected_child), Some(ChildReadiness::Pending));
    assert_eq!(rejected.take_publication().unwrap(), None);
    assert_eq!(
        rejected.accept_page(public_page(
            &rejected_source,
            Some((checkpoint.as_slice(), digest)),
            None,
            &rejected_update,
            true,
            true,
        )),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(rejected.take_publication().unwrap(), None);
    assert_eq!(accepted.status(), SessionStatus::Complete);
    assert_eq!(accepted.take_publication().unwrap(), None);
    kani::cover!(
        prior_publication == Some(vec![&child])
            && rejected.status() == SessionStatus::Incomplete
            && accepted.status() == SessionStatus::Complete
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn public_session_rejects_repeated_cursor_after_valid_progress_without_publication() {
    let source = public_source(1);
    let child = public_child(&source, "branch");
    let children = [child.clone()];
    let mut session = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    let (checkpoint, digest) = public_checkpoint();
    assert_eq!(
        session.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    let verified = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    let repeated = session.accept_page(public_page(
        &source,
        Some((checkpoint.as_slice(), digest)),
        Some((checkpoint.as_slice(), digest)),
        &verified,
        true,
        false,
    ));
    assert_eq!(repeated, Err(SnapshotError::CursorLoop));
    assert_eq!(session.accepted_pages(), 1);
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Pending));
    assert_eq!(session.take_publication().unwrap(), None);
    assert_eq!(
        session.accept_page(public_page(
            &source,
            Some((checkpoint.as_slice(), digest)),
            None,
            &verified,
            true,
            true,
        )),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(session.take_publication().unwrap(), None);
    kani::cover!(
        repeated == Err(SnapshotError::CursorLoop)
            && session.accepted_pages() == 1
            && session.status() == SessionStatus::Incomplete
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn public_session_retry_budget_recovers_or_blocks_without_advancing() {
    let source = public_source(1);
    let (checkpoint, digest) = public_checkpoint();
    let mut recovered = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&[]),
    )
    .unwrap();
    assert_eq!(
        recovered.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            false,
            false,
        )),
        Ok(PageProgress::Retry {
            retries_remaining: MAX_RETRIES - 1,
        })
    );
    assert_eq!(recovered.accepted_pages(), 0);
    assert_eq!(
        recovered.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    assert_eq!(recovered.retries_remaining(), MAX_RETRIES);

    let mut exhausted = SnapshotSession::new(source.clone(), ExpectedChildPlan::Complete(&[]))
        .unwrap();
    for remaining in (0..MAX_RETRIES).rev() {
        assert_eq!(
            exhausted.accept_page(public_page(
                &source,
                None,
                Some((checkpoint.as_slice(), digest)),
                &[],
                false,
                false,
            )),
            Ok(PageProgress::Retry {
                retries_remaining: remaining,
            })
        );
        assert_eq!(exhausted.accepted_pages(), 0);
        assert_eq!(exhausted.take_publication().unwrap(), None);
    }
    assert_eq!(
        exhausted.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            false,
            false,
        )),
        Err(SnapshotError::RetryExhausted)
    );
    assert_eq!(exhausted.status(), SessionStatus::Incomplete);
    assert_eq!(exhausted.accepted_pages(), 0);
    assert_eq!(exhausted.take_publication().unwrap(), None);
    assert_eq!(
        exhausted.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Err(SnapshotError::Blocked)
    );
    kani::cover!(
        recovered.accepted_pages() == 1
            && exhausted.status() == SessionStatus::Incomplete
            && exhausted.accepted_pages() == 0
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn public_child_claims_are_idempotent_and_invalid_batches_are_atomic() {
    let source = public_source(1);
    let other_source = public_source(2);
    let first = public_child(&source, "first");
    let second = public_child(&source, "second");
    let children = [first.clone(), second.clone()];
    let mut duplicate_session = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    let duplicate_claims = [
        ChildUpdate {
            source: &source,
            child: &first,
            evidence: ChildEvidence::Verified,
        },
        ChildUpdate {
            source: &source,
            child: &first,
            evidence: ChildEvidence::Verified,
        },
    ];
    assert_eq!(
        duplicate_session.update_children(&source, &duplicate_claims),
        Ok(SessionStatus::InProgress)
    );
    assert_eq!(
        duplicate_session.child_readiness(&first),
        Some(ChildReadiness::Ready)
    );
    assert_eq!(
        duplicate_session.update_children(&source, &duplicate_claims),
        Ok(SessionStatus::InProgress)
    );
    assert_eq!(
        duplicate_session.child_readiness(&first),
        Some(ChildReadiness::Ready)
    );
    for evidence in [ChildEvidence::Unknown, ChildEvidence::Partial] {
        let stale_claim = [ChildUpdate {
            source: &source,
            child: &first,
            evidence,
        }];
        assert_eq!(
            duplicate_session.update_children(&source, &stale_claim),
            Ok(SessionStatus::InProgress)
        );
        assert_eq!(
            duplicate_session.child_readiness(&first),
            Some(ChildReadiness::Ready)
        );
    }

    let mut atomic_session = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    let invalid_batch = [
        ChildUpdate {
            source: &source,
            child: &first,
            evidence: ChildEvidence::Verified,
        },
        ChildUpdate {
            source: &other_source,
            child: &second,
            evidence: ChildEvidence::Verified,
        },
    ];
    assert_eq!(
        atomic_session.update_children(&source, &invalid_batch),
        Err(SnapshotError::ChildMismatch)
    );
    assert_eq!(
        atomic_session.child_readiness(&first),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(
        atomic_session.child_readiness(&second),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(atomic_session.status(), SessionStatus::Incomplete);
    assert_eq!(atomic_session.take_publication().unwrap(), None);

    let (checkpoint, digest) = public_checkpoint();
    let mut page_session = SnapshotSession::new(
        source.clone(),
        ExpectedChildPlan::Complete(&children),
    )
    .unwrap();
    assert_eq!(
        page_session.accept_page(public_page(
            &source,
            None,
            Some((checkpoint.as_slice(), digest)),
            &[],
            true,
            false,
        )),
        Ok(PageProgress::Advanced { accepted_pages: 1 })
    );
    assert_eq!(
        page_session.accept_page(public_page(
            &source,
            Some((checkpoint.as_slice(), digest)),
            None,
            &invalid_batch,
            true,
            true,
        )),
        Err(SnapshotError::ChildMismatch)
    );
    assert_eq!(page_session.accepted_pages(), 1);
    assert_eq!(page_session.status(), SessionStatus::Incomplete);
    assert_eq!(
        page_session.child_readiness(&first),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(
        page_session.child_readiness(&second),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(page_session.take_publication().unwrap(), None);
    kani::cover!(
        duplicate_session.child_readiness(&first) == Some(ChildReadiness::Ready)
            && atomic_session.child_readiness(&first) == Some(ChildReadiness::Pending)
            && atomic_session.child_readiness(&second) == Some(ChildReadiness::Pending)
    );
    kani::cover!(
        page_session.accepted_pages() == 1
            && page_session.status() == SessionStatus::Incomplete
            && page_session.child_readiness(&first) == Some(ChildReadiness::Pending)
            && page_session.child_readiness(&second) == Some(ChildReadiness::Pending)
    );
}

#[kani::proof]
#[kani::unwind(34)]
fn exact_two_page_success_has_one_completion() {
    let first_digest: [u8; 32] = kani::any();
    let mut history = Vec::with_capacity(1);
    let after_first = commit_first_continuation(&mut history, 6, first_digest);
    let mut emitted = false;
    assert!(!take_completion(after_first, 2, 2, &mut emitted));
    assert!(!emitted);

    let (second, second_seen, after_second, admission) =
        prepare_page_transition(after_first, true, matching_cursor(None, &history), true);
    assert_eq!(second, PageAction::Complete);
    assert!(!second_seen);
    assert_eq!(after_second.accepted_pages, 2);
    assert!(after_second.terminal && !after_second.blocked);
    commit_page_history(&mut history, admission);
    assert_eq!(history.len(), 1);
    assert_eq!(history.first(), Some(&first_digest));

    let first_child = verify_child(0);
    let ready = usize::from(first_child == ChildReadiness::Ready);
    assert!(!take_completion(after_second, ready, 2, &mut emitted));
    assert!(!emitted);
    let second_child = verify_child(1);
    let ready = [first_child, second_child]
        .into_iter()
        .filter(|child| *child == ChildReadiness::Ready)
        .count();
    assert!(take_completion(after_second, ready, 2, &mut emitted));
    assert!(emitted);

    let (replay, replay_seen, replayed, admission) =
        prepare_page_transition(after_second, true, matching_cursor(None, &history), true);
    assert_eq!(replay, PageAction::AlreadyFinished);
    assert!(!replay_seen);
    assert_eq!(replayed, after_second);
    assert!(admission.is_none());
    assert!(!take_completion(replayed, ready, 2, &mut emitted));
    assert!(emitted);
    kani::cover!(after_second.accepted_pages == 2 && after_second.terminal && emitted);
}

#[kani::proof]
#[kani::unwind(34)]
fn cursor_loop_cannot_complete_and_blocks_publication_state() {
    let length: usize = kani::any();
    let digest = [7u8; 32];
    let mut history = Vec::with_capacity(1);
    let progress = commit_first_continuation(&mut history, 1, digest);
    let (action, repeated, rejected, admission) = prepare_page_transition(
        progress,
        true,
        matching_cursor(Some((length, digest)), &history),
        true,
    );
    assert!(repeated);
    assert_eq!(action, PageAction::InvalidCursor);
    assert!(admission.is_none());
    assert!(rejected.blocked && !rejected.terminal);
    assert_eq!(rejected.accepted_pages, 1);
    let mut emitted = false;
    assert!(!take_completion(rejected, 0, 0, &mut emitted));
    assert!(!emitted);

    let (done, seen, after_done, admission) =
        prepare_page_transition(rejected, true, matching_cursor(None, &history), true);
    assert_eq!(done, PageAction::Blocked);
    assert!(!seen);
    assert_eq!(after_done, rejected);
    assert!(admission.is_none());
    assert!(!take_completion(after_done, 0, 0, &mut emitted));
    assert!(!emitted);
    kani::cover!(length == 0 && repeated && done == PageAction::Blocked);
    kani::cover!(length == MAX_CURSOR_BYTES && repeated && done == PageAction::Blocked);
}

#[kani::proof]
#[kani::unwind(8)]
fn retry_budget_decreases_to_exhaustion_without_advancing() {
    assert_eq!(MAX_RETRIES, 3);
    let mut progress = Progress::default();
    for remaining in (0..MAX_RETRIES).rev() {
        let (action, _, next) = page_transition(
            progress,
            true,
            CursorInput {
                cursor_matches: true,
                done: false,
                next_cursor_bytes: Some(1),
                next_digest: Some([3; 32]),
                seen_digests: &[],
            },
            false,
        );
        assert_eq!(action, PageAction::Retry);
        progress = next;
        assert_eq!(progress.retries_remaining, remaining);
        assert_eq!(progress.accepted_pages, 0);
        assert!(!progress.terminal && !progress.blocked);
    }
    let (exhausted_action, _, exhausted) = page_transition(
        progress,
        true,
        CursorInput {
            cursor_matches: true,
            done: false,
            next_cursor_bytes: Some(1),
            next_digest: Some([3; 32]),
            seen_digests: &[],
        },
        false,
    );
    assert_eq!(exhausted_action, PageAction::RetryExhausted);
    assert!(exhausted.blocked && !exhausted.terminal);
    assert_eq!(exhausted.accepted_pages, 0);
    assert_eq!(exhausted.retries_remaining, 0);
    let (retry_action, _, retry) = page_transition(
        Progress::default(),
        true,
        CursorInput {
            cursor_matches: true,
            done: false,
            next_cursor_bytes: Some(1),
            next_digest: Some([3; 32]),
            seen_digests: &[],
        },
        false,
    );
    assert_eq!(retry_action, PageAction::Retry);
    assert_eq!(retry.retries_remaining, MAX_RETRIES - 1);
    let (accepted_action, _, accepted) = page_transition(
        retry,
        true,
        CursorInput {
            cursor_matches: true,
            done: false,
            next_cursor_bytes: Some(1),
            next_digest: Some([3; 32]),
            seen_digests: &[],
        },
        true,
    );
    assert_eq!(accepted_action, PageAction::Continue);
    assert_eq!(accepted.accepted_pages, 1);
    assert_eq!(accepted.retries_remaining, MAX_RETRIES);
    assert!(!accepted.terminal && !accepted.blocked);
    kani::cover!(progress.retries_remaining == 0);
}

#[kani::proof]
fn malformed_page_admission_boundaries_are_distinguished() {
    assert!(continuation_shape_valid(false, true, true));
    assert!(continuation_shape_valid(true, false, false));
    assert!(!continuation_shape_valid(false, false, false));
    assert!(!continuation_shape_valid(false, false, true));
    assert!(!continuation_shape_valid(false, true, false));
    assert!(!continuation_shape_valid(true, false, true));
    assert!(!continuation_shape_valid(true, true, false));
    assert!(!continuation_shape_valid(true, true, true));
    assert!(next_cursor_valid(false, 0, true));
    assert!(next_cursor_valid(true, 1, false));
    assert!(next_cursor_valid(true, MAX_CURSOR_BYTES, false));
    assert!(!next_cursor_valid(true, 0, false));
    assert!(!next_cursor_valid(true, MAX_CURSOR_BYTES + 1, false));
    assert!(!next_cursor_valid(true, 1, true));
    kani::cover!(continuation_shape_valid(false, true, true));
    kani::cover!(!next_cursor_valid(true, 1, true));
}

#[kani::proof]
#[kani::unwind(4)]
fn cursor_byte_limit_is_inclusive_in_page_admission() {
    assert_eq!(MAX_CURSOR_BYTES, 65_536);
    let length: usize = kani::any();
    let initial = Progress::default();
    let (action, seen, next) = verified_page(initial, Some((length, [1; 32])), &[]);
    assert!(!seen);
    if (1..=65_536).contains(&length) {
        assert_eq!(action, PageAction::Continue);
        assert_eq!(next.accepted_pages, 1);
        assert!(!next.blocked && !next.terminal);
    } else {
        assert_eq!(action, PageAction::InvalidCursor);
        assert_eq!(next.accepted_pages, 0);
        assert!(next.blocked && !next.terminal);
    }
    assert_eq!(next.retries_remaining, initial.retries_remaining);
    assert!(!completion_is_ready(next, 0, 0, false));
    kani::cover!(length == 0 && action == PageAction::InvalidCursor);
    kani::cover!(length == 1 && action == PageAction::Continue);
    kani::cover!(length == 65_535 && action == PageAction::Continue);
    kani::cover!(length == 65_536 && action == PageAction::Continue);
    kani::cover!(length == 65_537 && action == PageAction::InvalidCursor);
}

#[kani::proof]
fn duplicate_child_is_idempotent_and_unknown_never_implies_ready() {
    assert_eq!(MAX_CHILDREN, 4_096);
    let index: usize = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= MAX_CHILDREN);
    let source_matches: bool = kani::any();
    let evidence: ChildEvidence = match kani::any::<u8>() % 3 {
        0 => ChildEvidence::Unknown,
        1 => ChildEvidence::Partial,
        _ => ChildEvidence::Verified,
    };
    let prior: ChildReadiness = match kani::any::<u8>() % 4 {
        0 => ChildReadiness::Pending,
        1 => ChildReadiness::Unknown,
        2 => ChildReadiness::Partial,
        _ => ChildReadiness::Ready,
    };
    let admission = ChildAdmission {
        source_matches,
        child_index: index,
        children_len: length,
    };
    let (action, once) = child_update_transition(admission, prior, evidence);
    let (expected_action, expected_readiness) = if !source_matches || index >= length {
        (ChildAction::Reject, prior)
    } else {
        match (prior, evidence) {
            (ChildReadiness::Ready, ChildEvidence::Verified) => (ChildAction::Duplicate, prior),
            (ChildReadiness::Ready, _) => (ChildAction::Keep, prior),
            (_, ChildEvidence::Verified) => (ChildAction::MarkReady, ChildReadiness::Ready),
            (_, ChildEvidence::Partial) => (ChildAction::MarkPartial, ChildReadiness::Partial),
            (ChildReadiness::Pending, ChildEvidence::Unknown) => {
                (ChildAction::MarkUnknown, ChildReadiness::Unknown)
            }
            (_, ChildEvidence::Unknown) => (ChildAction::MarkUnknown, prior),
        }
    };
    assert_eq!((action, once), (expected_action, expected_readiness));
    let (repeated_action, twice) = child_update_transition(admission, once, evidence);
    let expected_repeat = if expected_action == ChildAction::MarkReady {
        ChildAction::Duplicate
    } else {
        expected_action
    };
    assert_eq!(repeated_action, expected_repeat);
    assert_eq!(twice, once);
    if evidence != ChildEvidence::Verified && prior != ChildReadiness::Ready {
        assert_ne!(once, ChildReadiness::Ready);
    }
    kani::cover!(
        source_matches && length == 4_095 && index == 4_094 && action != ChildAction::Reject
    );
    kani::cover!(
        source_matches && length == 4_095 && index == 4_095 && action == ChildAction::Reject
    );
    kani::cover!(
        source_matches && length == 4_096 && index == 4_095 && action != ChildAction::Reject
    );
    kani::cover!(
        source_matches && length == 4_096 && index == 4_096 && action == ChildAction::Reject
    );
    kani::cover!(source_matches && index < length && action != ChildAction::Reject);
    kani::cover!(source_matches && index == length && action == ChildAction::Reject);
    kani::cover!(source_matches && index > length && action == ChildAction::Reject);
    kani::cover!(
        source_matches && length == 4_096 && index == 4_097 && action == ChildAction::Reject
    );
    kani::cover!(source_matches && length == 0 && index == 0 && action == ChildAction::Reject);
    kani::cover!(!source_matches && action == ChildAction::Reject);
    kani::cover!(prior == ChildReadiness::Ready && action == ChildAction::Duplicate);
    kani::cover!(
        evidence == ChildEvidence::Unknown
            && prior == ChildReadiness::Pending
            && once == ChildReadiness::Unknown
    );
    kani::cover!(
        evidence == ChildEvidence::Partial
            && prior == ChildReadiness::Pending
            && once == ChildReadiness::Partial
    );
    kani::cover!(
        evidence == ChildEvidence::Verified
            && prior != ChildReadiness::Ready
            && once == ChildReadiness::Ready
    );
}

#[kani::proof]
#[kani::unwind(34)]
fn repeated_token_digest_blocks_the_real_page_decision() {
    let first: [u8; 32] = kani::any();
    let second: [u8; 32] = kani::any();
    let candidate: [u8; 32] = kani::any();
    let history = [first, second];
    let repeated = candidate == first || candidate == second;
    let progress = Progress {
        accepted_pages: 2,
        ..Progress::default()
    };
    let (action, seen, next) = verified_page(progress, Some((1, candidate)), &history);
    assert_eq!(seen, repeated);
    if repeated {
        assert_eq!(action, PageAction::InvalidCursor);
        assert!(next.blocked && !next.terminal);
        assert_eq!(next.accepted_pages, 2);
    } else {
        assert_eq!(action, PageAction::Continue);
        assert_eq!(next.accepted_pages, 3);
        assert!(!next.blocked && !next.terminal);
    }
    kani::cover!(candidate == first && candidate != second && seen);
    kani::cover!(candidate == second && candidate != first && seen);
    kani::cover!(candidate == first && candidate == second && seen);
    kani::cover!(candidate != first && candidate != second && !seen);
}

#[kani::proof]
#[kani::unwind(65)]
fn full_continuation_history_distinguishes_loop_from_page_limit() {
    let candidate: [u8; 32] = kani::any();
    let [marker, ..] = candidate;
    let repeated = marker < 63 && candidate == [marker; 32];
    let progress = Progress {
        accepted_pages: FULL_HISTORY.len(),
        ..Progress::default()
    };
    let (action, seen, next) = verified_page(progress, Some((1, candidate)), &FULL_HISTORY);
    assert_eq!(seen, repeated);
    assert_eq!(
        action,
        if repeated {
            PageAction::InvalidCursor
        } else {
            PageAction::PageLimit
        }
    );
    assert!(next.blocked && !next.terminal);
    assert_eq!(next.accepted_pages, 63);
    assert_eq!(next.retries_remaining, progress.retries_remaining);
    assert!(!completion_is_ready(next, 0, 0, false));
    kani::cover!(candidate == [0; 32] && seen);
    kani::cover!(candidate == [31; 32] && seen);
    kani::cover!(candidate == [62; 32] && seen);
    kani::cover!(candidate == [63; 32] && !seen);
    kani::cover!(marker == 62 && !seen);
}

#[kani::proof]
#[kani::unwind(65)]
fn page_count_stops_at_exact_limit() {
    assert_eq!(MAX_PAGES, 64);
    let (prefix, _) = FULL_HISTORY.split_at(62);
    let before_last_slot = Progress {
        accepted_pages: prefix.len(),
        ..Progress::default()
    };
    let (advance, seen, last_slot) = verified_page(before_last_slot, Some((1, [62; 32])), prefix);
    assert_eq!(advance, PageAction::Continue);
    assert!(!seen);
    assert_eq!(last_slot.accepted_pages, 63);
    assert!(!last_slot.blocked && !last_slot.terminal);

    let (continuation_action, seen, continuation) =
        verified_page(last_slot, Some((1, [63; 32])), &FULL_HISTORY);
    assert_eq!(continuation_action, PageAction::PageLimit);
    assert!(!seen);
    assert!(continuation.blocked && !continuation.terminal);
    assert_eq!(continuation.accepted_pages, 63);
    assert!(!completion_is_ready(continuation, 0, 0, false));

    let (final_action, seen, final_page) = verified_page(last_slot, None, &FULL_HISTORY);
    assert_eq!(final_action, PageAction::Complete);
    assert!(!seen);
    assert_eq!(final_page.accepted_pages, 64);
    assert!(final_page.terminal && !final_page.blocked);
    assert!(completion_is_ready(final_page, 0, 0, false));

    let (replay_action, seen, replay) = verified_page(final_page, None, &FULL_HISTORY);
    assert_eq!(replay_action, PageAction::AlreadyFinished);
    assert!(!seen);
    assert_eq!(replay, final_page);

    let progress = Progress {
        accepted_pages: MAX_PAGES,
        ..Progress::default()
    };
    let (excess_action, seen, excess) = verified_page(progress, None, &FULL_HISTORY);
    assert_eq!(excess_action, PageAction::PageLimit);
    assert!(!seen);
    assert!(excess.blocked && !excess.terminal);
    assert_eq!(excess.accepted_pages, MAX_PAGES);
    kani::cover!(advance == PageAction::Continue && last_slot.accepted_pages == 63);
    kani::cover!(final_action == PageAction::Complete && final_page.accepted_pages == 64);
    kani::cover!(continuation_action == PageAction::PageLimit && continuation.blocked);
    kani::cover!(excess_action == PageAction::PageLimit && excess.accepted_pages == 64);
}

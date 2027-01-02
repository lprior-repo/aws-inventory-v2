use std::collections::btree_map::Entry;

use inventory_core::inventory::sweep_cursor::SweepCursorMarker;

use super::decision::{
    Admission, ChildBatch, CursorMarker, Input, PageUpdate, Publication, Refusal, apply_claim,
    apply_settlement_from_cursor, bounded_children, plan_commit_with_children, publish_commit,
    ready_for_claim,
};
use super::{
    Claim, Committed, DIGEST_BYTES, LeaseIdentity, Outcome, Page, QueueState, ScopeState, Scopes,
    Seed, SweepError, try_compact_capacity,
};

impl From<Refusal> for SweepError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Shape => Self::Shape,
            Refusal::TokenBytes => Self::TokenBytes,
            Refusal::Clock => Self::Clock,
            Refusal::Stale => Self::Stale,
            Refusal::Interval => Self::Interval,
            Refusal::Deadline => Self::Deadline,
            Refusal::HistoryLimit => Self::HistoryLimit,
            Refusal::Generation => Self::Generation,
        }
    }
}

#[must_use]
pub fn claimable(state: &ScopeState, now_ms: i64) -> bool {
    !state.unavailable && ready_for_claim(state.outcome, state.until_ms, now_ms)
}

pub fn claim(
    queue: &mut QueueState<'_>,
    caller_selected_scope: &[u8],
    now_ms: i64,
    lease_ms: i64,
) -> Result<Option<Claim>, SweepError> {
    claim_address(queue, None, caller_selected_scope, now_ms, lease_ms)
}

pub fn claim_source(
    queue: &mut QueueState<'_>,
    source: &super::super::s15::SourceObservationKey,
    caller_selected_scope: &[u8],
    now_ms: i64,
    lease_ms: i64,
) -> Result<Option<super::QualifiedClaim>, SweepError> {
    let Some(claim) = claim_address(queue, Some(source), caller_selected_scope, now_ms, lease_ms)?
    else {
        return Ok(None);
    };
    let lease = queue
        .source_lease_identity(source, caller_selected_scope)?
        .ok_or(SweepError::Stale)?;
    Ok(Some(super::QualifiedClaim { claim, lease }))
}

fn claim_address(
    queue: &mut QueueState<'_>,
    source: Option<&super::super::s15::SourceObservationKey>,
    caller_selected_scope: &[u8],
    now_ms: i64,
    lease_ms: i64,
) -> Result<Option<Claim>, SweepError> {
    let state = queue
        .scope_state_mut(source, caller_selected_scope)
        .ok_or(SweepError::Stale)?;
    if state.unavailable {
        let mut claimed_at_ms = state.claimed_at_ms;
        let mut until_ms = state.until_ms;
        let mut generation = state.generation;
        return apply_claim(
            state.outcome,
            &mut claimed_at_ms,
            &mut until_ms,
            &mut generation,
            now_ms,
            lease_ms,
        )
        .map(|_| None)
        .map_err(Into::into);
    }
    apply_claim(
        state.outcome,
        &mut state.claimed_at_ms,
        &mut state.until_ms,
        &mut state.generation,
        now_ms,
        lease_ms,
    )
    .map_err(Into::into)
}

pub(super) fn commit_admitted_page<E: From<SweepError>, G>(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    page: Page<'_>,
    children: Vec<Seed>,
    check_payload: impl FnOnce(&QueueState<'_>) -> Result<G, E>,
) -> Result<Committed, E> {
    commit_admitted_page_from(queue, &(None, scope), page, children, check_payload)
}

pub(super) fn commit_admitted_page_from<E: From<SweepError>, G>(
    queue: &mut QueueState<'_>,
    &(source, scope): &(Option<&super::super::s15::SourceObservationKey>, &[u8]),
    page: Page<'_>,
    children: Vec<Seed>,
    check_payload: impl FnOnce(&QueueState<'_>) -> Result<G, E>,
) -> Result<Committed, E> {
    let resolved_children = bounded_children(children).ok_or(SweepError::ChildLimit)?;
    let state = queue.scope_state(source, scope).ok_or(SweepError::Stale)?;
    if state.unavailable {
        return Err(SweepError::Stale.into());
    }
    let plan = plan_page(queue, scope, state, page, resolved_children);
    let _permit = if matches!(
        plan,
        Ok(_) | Err(SweepError::HistoryLimit | SweepError::Deadline)
    ) {
        Some(check_payload(queue)?)
    } else {
        None
    };
    let prepared =
        plan.and_then(|(update, next_children)| prepare_page(queue, state, update, next_children));
    let QueueState {
        scopes,
        tokens,
        bytes,
        inactive,
        ..
    } = queue;
    let next_state = scopes
        .iter_mut()
        .find(|(address, _)| address.matches(source, scope))
        .map(|(_, item_state)| item_state)
        .ok_or(SweepError::Stale)?;
    let publication = match prepared {
        Ok((update, admission)) => prepare_publication(next_state, update, admission),
        Err(error) => Publication::Rejected(error),
    };
    let (receipt, next_children) = publish_commit(
        publication,
        &mut next_state.token,
        &mut next_state.claimed_at_ms,
        &mut next_state.until_ms,
        &mut next_state.outcome,
        tokens,
        bytes,
    )?;
    let became_inactive = next_state.outcome.is_some();
    let next_inactive = inactive.saturating_add(usize::from(became_inactive));
    *inactive = install_prepared_children(scopes, next_children, next_inactive);
    Ok(receipt)
}

fn install_prepared_children(scopes: &mut Scopes, children: Scopes, mut inactive: usize) -> usize {
    for (scope, child) in children {
        if let Entry::Vacant(slot) = scopes.entry(scope) {
            let unavailable = usize::from(child.unavailable);
            slot.insert(child);
            inactive = inactive.saturating_add(unavailable);
        }
    }
    inactive
}

fn prepare_publication(
    state: &mut ScopeState,
    update: PageUpdate,
    admission: Admission<Scopes>,
) -> Publication<Scopes, SweepError> {
    if let Some((index, digest)) = update.record
        && let Err(error) = state.record_digest(index, &digest)
    {
        return Publication::Rejected(error);
    }
    Publication::Admitted(update.effects, admission)
}

fn prepare_page(
    queue: &QueueState<'_>,
    state: &ScopeState,
    mut update: PageUpdate,
    children: Vec<Seed>,
) -> Result<(PageUpdate, Admission<Scopes>), SweepError> {
    let records = update.record.is_some();
    let tokens = queue
        .tokens
        .checked_add(usize::from(records))
        .ok_or(SweepError::HistoryLimit)?;
    let digest_bytes = if records { DIGEST_BYTES } else { 0 };
    let bytes = queue.page_bytes(state.token(), update.effects.next.as_deref(), digest_bytes)?;
    let (resolved_children, resolved_bytes) = queue.prepare_children(children, bytes)?;
    update.effects.next = update.effects.next.map(try_compact_capacity).transpose()?;
    Ok((
        update,
        Admission {
            children: resolved_children,
            tokens,
            bytes: resolved_bytes,
        },
    ))
}

fn plan_page(
    queue: &QueueState<'_>,
    scope: &[u8],
    state: &ScopeState,
    page: Page<'_>,
    children: ChildBatch<Seed>,
) -> Result<(PageUpdate, Vec<Seed>), SweepError> {
    let digest = page
        .continuation_digest
        .map(|digest| (digest, state.history.binary_search(&digest)));
    let input = Input {
        done: page.done,
        token_len: page.next_token.as_ref().map(Vec::len),
        digest_present: digest.is_some(),
        observed_at_ms: page.observed_at_ms,
        claimed_at_ms: state.claimed_at_ms,
        lease_until_ms: state.until_ms,
        identity_matches: matches_lease(queue.sweep, scope, state, &page.lease),
        keep_ms: page.keep_ms,
        repeated: digest.as_ref().is_some_and(|(_, index)| index.is_ok()),
        history_len: queue.tokens,
        max_tokens: queue.max_tokens,
    };
    let marker = if input.identity_matches {
        read_cursor_marker(state.token())
    } else {
        CursorMarker::Unmarked
    };
    let candidate = match digest {
        Some((matched_digest, Err(index))) => Some((index, matched_digest)),
        _ => None,
    };
    plan_commit_with_children(&input, page.next_token, children, marker, &candidate)
        .map_err(Into::into)
}

pub fn settle_partial(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    lease: LeaseIdentity<'_>,
    observed_at_ms: i64,
) -> Result<(), SweepError> {
    settle(
        queue,
        &(None, scope),
        lease,
        observed_at_ms,
        Outcome::Partial,
    )
}

pub fn settle_partial_source(
    queue: &mut QueueState<'_>,
    lease: super::QualifiedLeaseIdentity,
    observed_at_ms: i64,
) -> Result<(), SweepError> {
    settle(
        queue,
        &(Some(lease.source()), lease.lease().scope),
        lease.lease(),
        observed_at_ms,
        Outcome::Partial,
    )
}

pub fn settle_complete(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    lease: LeaseIdentity<'_>,
    observed_at_ms: i64,
) -> Result<(), SweepError> {
    settle(
        queue,
        &(None, scope),
        lease,
        observed_at_ms,
        Outcome::Complete,
    )
}

pub fn settle_complete_source(
    queue: &mut QueueState<'_>,
    lease: super::QualifiedLeaseIdentity,
    observed_at_ms: i64,
) -> Result<(), SweepError> {
    settle(
        queue,
        &(Some(lease.source()), lease.lease().scope),
        lease.lease(),
        observed_at_ms,
        Outcome::Complete,
    )
}

fn settle(
    queue: &mut QueueState<'_>,
    &(source, scope): &(Option<&super::super::s15::SourceObservationKey>, &[u8]),
    lease: LeaseIdentity<'_>,
    observed_at_ms: i64,
    requested: Outcome,
) -> Result<(), SweepError> {
    let QueueState {
        sweep,
        inactive,
        scopes,
        ..
    } = queue;
    let inner_sweep = *sweep;
    let next_inactive = inactive.saturating_add(1);
    let state = scopes
        .iter_mut()
        .find(|(address, _)| address.matches(source, scope))
        .map(|(_, state)| state)
        .ok_or(SweepError::Stale)?;
    if state.unavailable {
        return Err(SweepError::Stale);
    }
    let identity_matches = matches_lease(inner_sweep, scope, state, &lease);
    let marker = if identity_matches && matches!(requested, Outcome::Complete) {
        read_cursor_marker(state.token())
    } else {
        CursorMarker::Unmarked
    };
    apply_settlement_from_cursor(
        requested,
        marker,
        identity_matches,
        observed_at_ms,
        &mut state.claimed_at_ms,
        &mut state.until_ms,
        &mut state.outcome,
    )?;
    *inactive = next_inactive;
    Ok(())
}

fn read_cursor_marker(cursor_bytes: Option<&[u8]>) -> CursorMarker {
    match SweepCursorMarker::read(cursor_bytes) {
        SweepCursorMarker::Opaque => CursorMarker::Unmarked,
        SweepCursorMarker::Complete => CursorMarker::Flag(false),
        SweepCursorMarker::Partial => CursorMarker::Flag(true),
        SweepCursorMarker::Malformed => CursorMarker::Malformed,
    }
}

fn matches_lease(
    sweep: &[u8],
    scope: &[u8],
    state: &ScopeState,
    lease: &LeaseIdentity<'_>,
) -> bool {
    lease.generation == state.generation
        && lease.sweep == sweep
        && lease.scope == scope
        && lease.token == state.token.as_deref()
        && lease.bindings == state.bindings.as_slice()
        && lease.context == state.context.as_slice()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use inventory_core::record::{FieldId, Key, Record, Value};

    use super::super::child_budget::commit_with_queue_input_limit;
    use super::super::{
        QueueLimits, ScopeIdentity, commit, commit_with_children, settle_complete, settle_partial,
    };
    use super::{Committed, LeaseIdentity, Outcome, Page, QueueState, Seed, SweepError, claim};

    fn page_cursor(partial: bool) -> Result<Record, inventory_core::record::RecordError> {
        let request = if partial {
            BTreeMap::new()
        } else {
            BTreeMap::from([(Key::Field(FieldId::new(1)?), Value::Int(42))])
        };
        let current = Record::encode(&Value::Map(request))?;
        Record::encode(&Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(65_530)?), Value::Int(1)),
            (
                Key::Field(FieldId::new(65_532)?),
                Value::Bytes(current.into_bytes()),
            ),
            (Key::Field(FieldId::new(65_533)?), Value::Bool(partial)),
        ])))
    }

    #[test]
    fn outgoing_continuation_validation_precedes_missing_scope() -> Result<(), SweepError> {
        let mut queue = QueueState::new(b"s", 1, 1)?;
        let before = queue.checkpoint_digest();
        for (done, next_token, continuation_digest, expected) in [
            (false, None, None, SweepError::Shape),
            (true, Some(vec![7]), Some([1; 32]), SweepError::Shape),
            (
                false,
                Some(vec![7; super::super::MAX_TOKEN_BYTES + 1]),
                Some([1; 32]),
                SweepError::TokenBytes,
            ),
            (false, Some(vec![7]), Some([1; 32]), SweepError::Stale),
        ] {
            let page = Page {
                lease: LeaseIdentity {
                    sweep: b"s",
                    scope: b"r",
                    generation: 1,
                    ..LeaseIdentity::default()
                },
                observed_at_ms: 1,
                next_token,
                continuation_digest,
                done,
                keep_ms: None,
            };
            assert_eq!(commit(&mut queue, b"r", page), Err(expected));
            assert_eq!(queue.checkpoint_digest(), before);
        }
        Ok(())
    }

    #[test]
    fn page_budget_marker_fences_the_live_successor() -> Result<(), Box<dyn std::error::Error>> {
        assert_live_successor(page_cursor(true)?.as_bytes(), true)?;
        assert_live_successor(page_cursor(false)?.as_bytes(), false)?;
        Ok(())
    }

    #[test]
    fn malformed_map_cursor_is_fenced_but_opaque_token_is_not() -> Result<(), SweepError> {
        assert_live_successor(&[0xa1], true)?;
        assert_live_successor(&[0xa1, 0x19, 0xff, 0xfd, 0], true)?;
        assert_live_successor(&[0xa0], false)?;
        assert_live_successor(b"opaque", false)
    }

    fn assert_live_successor(cursor: &[u8], blocked: bool) -> Result<(), SweepError> {
        let mut queue = QueueState::new(b"s", 2, 2)?;
        queue.seed_scope(ScopeIdentity::new(b"r".to_vec(), Vec::new(), Vec::new())?)?;
        let grant = claim(&mut queue, b"r", 0, 10)?.ok_or(SweepError::Stale)?;
        let fence = || LeaseIdentity {
            sweep: b"s",
            scope: b"r",
            generation: grant.generation,
            token: Some(cursor),
            ..LeaseIdentity::default()
        };
        let receipt = commit(
            &mut queue,
            b"r",
            Page {
                lease: LeaseIdentity {
                    token: None,
                    ..fence()
                },
                observed_at_ms: 1,
                next_token: Some(cursor.to_vec()),
                continuation_digest: Some([1; 32]),
                done: false,
                keep_ms: Some(3),
            },
        )?;
        assert_eq!(
            receipt,
            Committed {
                repeated: false,
                held_until_ms: Some(11),
            }
        );
        if blocked {
            assert_partial_cursor_fences(&mut queue, fence)?;
        } else {
            settle_complete(&mut queue, b"r", fence(), 2)?;
        }
        let root = queue.scope(b"r").ok_or(SweepError::Stale)?;
        assert_eq!(root.token(), Some(cursor));
        assert_eq!(root.history(), &[[1; 32]]);
        assert_eq!(root.claimed_at_ms(), None);
        assert_eq!(root.until_ms(), None);
        let expected = if blocked {
            Outcome::Partial
        } else {
            Outcome::Complete
        };
        assert_eq!(root.outcome(), Some(expected));
        Ok(())
    }

    fn assert_partial_cursor_fences<'a>(
        queue: &mut QueueState<'_>,
        lease: impl Fn() -> LeaseIdentity<'a>,
    ) -> Result<(), SweepError> {
        let before = queue.checkpoint_digest();
        assert_eq!(
            commit(
                queue,
                b"r",
                Page {
                    lease: lease(),
                    observed_at_ms: 2,
                    next_token: None,
                    continuation_digest: None,
                    done: false,
                    keep_ms: None,
                },
            ),
            Err(SweepError::Shape)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(
            settle_complete(queue, b"r", lease(), 2),
            Err(SweepError::Stale)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        for done in [true, false] {
            let page = Page {
                lease: lease(),
                observed_at_ms: 2,
                next_token: (!done).then(|| b"n".to_vec()),
                continuation_digest: (!done).then_some([2; 32]),
                done,
                keep_ms: None,
            };
            let child = Seed {
                identity: ScopeIdentity::new(b"c".to_vec(), Vec::new(), Vec::new())?,
                token: None,
            };
            assert_eq!(
                commit_with_children(queue, b"r", page, vec![child]),
                Err(SweepError::Stale)
            );
            assert_eq!(queue.checkpoint_digest(), before);
            assert!(queue.scope(b"c").is_none());
        }
        settle_partial(queue, b"r", lease(), 2)
    }

    fn duplicate_children(existing_token: &[u8]) -> Result<Vec<Seed>, SweepError> {
        let seed = |scope: &[u8], token: &[u8]| -> Result<Seed, SweepError> {
            Ok(Seed {
                identity: ScopeIdentity::new(scope.to_vec(), vec![1, 2], vec![3])?,
                token: Some(token.to_vec()),
            })
        };
        Ok(vec![
            seed(b"c", b"1")?,
            seed(b"c", b"2")?,
            seed(b"r", existing_token)?,
        ])
    }

    fn differing_metadata_children() -> Result<Vec<Seed>, SweepError> {
        Ok(vec![
            Seed {
                identity: ScopeIdentity::new(b"c".to_vec(), vec![1, 2], vec![3])?,
                token: Some(b"1".to_vec()),
            },
            Seed {
                identity: ScopeIdentity::new(b"c".to_vec(), vec![9, 2], vec![3])?,
                token: Some(b"2".to_vec()),
            },
            Seed {
                identity: ScopeIdentity::new(b"r".to_vec(), vec![1, 2], vec![3])?,
                token: Some(b"3".to_vec()),
            },
        ])
    }

    fn differing_metadata_retained_scope() -> Result<Vec<Seed>, SweepError> {
        Ok(vec![
            Seed {
                identity: ScopeIdentity::new(b"c".to_vec(), vec![8, 2], vec![3])?,
                token: Some(b"1".to_vec()),
            },
            Seed {
                identity: ScopeIdentity::new(b"r".to_vec(), vec![9, 2], vec![3])?,
                token: Some(b"3".to_vec()),
            },
        ])
    }

    fn claimed_root(max_bytes: usize) -> Result<(QueueState<'static>, i64), SweepError> {
        let mut queue = QueueState::new_with_byte_limit(b"s", QueueLimits::new(2, 1, max_bytes))?;
        queue.seed_scope(ScopeIdentity::new(b"r".to_vec(), vec![1, 2], vec![3])?)?;
        let lease = claim(&mut queue, b"r", 0, 10)?.ok_or(SweepError::Stale)?;
        Ok((queue, lease.generation))
    }

    fn root_page(generation: i64) -> Page<'static> {
        Page {
            lease: LeaseIdentity {
                sweep: b"s",
                scope: b"r",
                bindings: &[1, 2],
                context: &[3],
                generation,
                ..LeaseIdentity::default()
            },
            observed_at_ms: 1,
            next_token: Some(b"n".to_vec()),
            continuation_digest: Some([1; 32]),
            done: false,
            keep_ms: None,
        }
    }

    #[test]
    fn staged_duplicate_preserves_first_availability_in_both_orders() -> Result<(), SweepError> {
        for unavailable_first in [false, true] {
            let (mut duplicate, generation) = claimed_root(64)?;
            let (mut single, single_generation) = claimed_root(64)?;
            let first = availability_seed(unavailable_first)?;
            let retry = availability_seed(!unavailable_first)?;
            commit_with_children(
                &mut duplicate,
                b"r",
                root_page(generation),
                vec![first, retry],
            )?;
            commit_with_children(
                &mut single,
                b"r",
                root_page(single_generation),
                vec![availability_seed(unavailable_first)?],
            )?;
            assert_eq!(duplicate.checkpoint_digest(), single.checkpoint_digest());
            assert_eq!(duplicate.logical_bytes(), single.logical_bytes());
            let child = duplicate.scope(b"c").ok_or(SweepError::Stale)?;
            let retained = single.scope(b"c").ok_or(SweepError::Stale)?;
            assert_eq!(child.is_unavailable(), unavailable_first);
            assert_eq!(child.is_unavailable(), retained.is_unavailable());
            assert_eq!(child.token(), retained.token());
            assert_eq!(child.bindings(), retained.bindings());
            assert_eq!(child.history(), retained.history());
            assert_eq!(duplicate.history_len(), single.history_len());
        }
        Ok(())
    }

    #[test]
    fn duplicate_children_count_at_the_incoming_byte_boundary() -> Result<(), SweepError> {
        const INCOMING_BYTES: usize = 24;
        const RETAINED_BYTES: usize = 42;
        let (mut queue, generation) = claimed_root(RETAINED_BYTES)?;
        let before = queue.checkpoint_digest();
        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"r",
                root_page(generation),
                duplicate_children(b"34")?,
                INCOMING_BYTES,
            ),
            Err(SweepError::ByteLimit)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        assert_eq!(queue.logical_bytes(), 4);
        assert_eq!(queue.history_len(), 0);
        assert!(queue.scope(b"c").is_none());
        assert_eq!(
            commit_with_queue_input_limit(
                &mut queue,
                b"r",
                root_page(generation),
                duplicate_children(b"3")?,
                INCOMING_BYTES,
            )?,
            Committed {
                repeated: false,
                held_until_ms: None,
            }
        );
        assert_eq!(queue.logical_bytes(), RETAINED_BYTES);
        assert_eq!(queue.history_len(), 1);
        assert_eq!(
            queue.scope(b"c").ok_or(SweepError::Stale)?.token(),
            Some(b"1".as_slice())
        );
        Ok(())
    }

    #[test]
    fn staged_duplicate_metadata_retains_first_child_seed() -> Result<(), SweepError> {
        const RETAINED_BYTES: usize = 42;
        let (mut queue, generation) = claimed_root(RETAINED_BYTES)?;
        commit_with_queue_input_limit(
            &mut queue,
            b"r",
            root_page(generation),
            differing_metadata_children()?,
            24,
        )?;
        assert_eq!(queue.logical_bytes(), RETAINED_BYTES);
        assert_eq!(queue.history_len(), 1);
        let child = queue.scope(b"c").ok_or(SweepError::Stale)?;
        assert_eq!(child.bindings(), &[1, 2]);
        assert_eq!(child.context(), &[3]);
        assert_eq!(child.token(), Some(b"1".as_slice()));
        assert_eq!(
            queue.scope(b"r").ok_or(SweepError::Stale)?.token(),
            Some(b"n".as_slice())
        );
        Ok(())
    }

    #[test]
    fn retained_duplicate_metadata_keeps_original_child_state() -> Result<(), SweepError> {
        const RETAINED_BYTES: usize = 42;
        let mut queue =
            QueueState::new_with_byte_limit(b"s", QueueLimits::new(2, 1, RETAINED_BYTES))?;
        queue.seed_scope(ScopeIdentity::new(b"r".to_vec(), vec![1, 2], vec![3])?)?;
        queue.seed_with_token(
            ScopeIdentity::new(b"c".to_vec(), vec![1, 2], vec![3])?,
            Some(b"1".to_vec()),
        )?;
        let lease = claim(&mut queue, b"r", 0, 10)?.ok_or(SweepError::Stale)?;
        let before = queue.checkpoint_digest();
        commit_with_queue_input_limit(
            &mut queue,
            b"r",
            root_page(lease.generation),
            differing_metadata_retained_scope()?,
            24,
        )?;
        assert_ne!(queue.checkpoint_digest(), before);
        assert_eq!(queue.logical_bytes(), RETAINED_BYTES);
        assert_eq!(queue.history_len(), 1);
        let child = queue.scope(b"c").ok_or(SweepError::Stale)?;
        assert_eq!(child.bindings(), &[1, 2]);
        assert_eq!(child.context(), &[3]);
        assert_eq!(child.token(), Some(b"1".as_slice()));
        assert_eq!(
            queue.scope(b"r").ok_or(SweepError::Stale)?.token(),
            Some(b"n".as_slice())
        );
        Ok(())
    }

    fn availability_seed(unavailable: bool) -> Result<Seed, SweepError> {
        let seed = Seed {
            identity: ScopeIdentity::new(b"c".to_vec(), vec![1], Vec::new())?,
            token: Some(
                if unavailable {
                    &b"second"[..]
                } else {
                    &b"first"[..]
                }
                .to_vec(),
            ),
        };
        Ok(if unavailable {
            seed.unavailable()
        } else {
            seed
        })
    }
}

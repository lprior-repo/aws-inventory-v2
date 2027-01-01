use super::{
    Committed, D1, D2, Outcome, SCOPE, SWEEP, SweepError, TestResult, claim, commit, identity,
    page, restore_queue, scope_set, snapshot, state,
};
use inventory_assessment::snapshot::s13::{
    Claim, QueueState, Seed, commit_with_children, settle_complete, settle_partial,
};
use inventory_core::record::{FieldId, Key, Record, Value};
use std::collections::BTreeMap;

fn partial_sweep_cursor() -> TestResult<Vec<u8>> {
    let current = Record::from_bytes(vec![0xa0])?;
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(65_530)?), Value::Int(2)),
        (
            Key::Field(FieldId::new(65_532)?),
            Value::Bytes(current.into_bytes()),
        ),
        (Key::Field(FieldId::new(65_533)?), Value::Bool(true)),
    ])))?
    .into_bytes())
}

#[test]
fn child_limit_precedes_missing_continuation_shape_and_allows_retry() -> TestResult {
    let mut queue = super::queue(2, 4)?;
    claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected initial claim")?;
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(1, None, 1, Some(b"first"), Some(D1), false, None),
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );

    let next = claim(&mut queue, SCOPE, 100, 100)?.ok_or("expected continuation claim")?;
    assert_eq!(next.generation, 2);
    let children = (0..10_001_u32)
        .map(|index| {
            let scope = index.to_be_bytes();
            identity(&scope).map(|identity| Seed {
                identity,
                token: None,
            })
        })
        .collect::<Result<Vec<Seed>, _>>()?;
    let before = snapshot(state(&queue, SCOPE)?);
    let checkpoint_before = queue.checkpoint_digest();
    assert_eq!(
        commit_with_children(
            &mut queue,
            SCOPE,
            page(
                next.generation,
                Some(b"first"),
                101,
                None,
                None,
                false,
                None
            ),
            children,
        ),
        Err(SweepError::ChildLimit)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(100));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    assert!(queue.scope(&0_u32.to_be_bytes()).is_none());
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);

    assert_eq!(
        commit_with_children(
            &mut queue,
            SCOPE,
            page(
                next.generation,
                Some(b"first"),
                102,
                Some(b"retry-next"),
                Some(D2),
                false,
                None,
            ),
            vec![Seed {
                identity: identity(b"s13-child")?,
                token: None,
            }],
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(&b"retry-next"[..]));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1, D2]);
    assert!(queue.scope(b"s13-child").is_some());
    Ok(())
}

fn claimed_partial_cursor() -> TestResult<(QueueState<'static>, Vec<u8>, Claim)> {
    let cursor = partial_sweep_cursor()?;
    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_scope(identity(SCOPE)?)?;
    let first = claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected initial claim")?;
    assert_eq!(first.generation, 1);
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(
                first.generation,
                None,
                1,
                Some(&cursor),
                Some(D1),
                false,
                None,
            ),
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(cursor.as_slice()));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);

    let scopes = scope_set(&[SCOPE]);
    let mut resolved_queue = restore_queue(queue, 1, 1, &scopes)?;
    assert_eq!(
        state(&resolved_queue, SCOPE)?.token(),
        Some(cursor.as_slice())
    );
    assert_eq!(state(&resolved_queue, SCOPE)?.history(), &[D1]);
    let next =
        claim(&mut resolved_queue, SCOPE, 100, 100)?.ok_or("expected partial continuation")?;
    assert_eq!(
        next,
        Claim {
            generation: 2,
            until_ms: 200
        }
    );
    Ok((resolved_queue, cursor, next))
}

#[test]
fn malformed_map_marker_is_rejected_as_stale_without_mutation() -> TestResult {
    let mut queue = super::queue(1, 2)?;
    let first = claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected initial claim")?;
    let malformed_marker = [0xa1];
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(
                first.generation,
                None,
                1,
                Some(&malformed_marker),
                Some(D1),
                false,
                None,
            ),
        )?,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );

    let next = claim(&mut queue, SCOPE, 1, 100)?.ok_or("expected continuation claim")?;
    let before = snapshot(state(&queue, SCOPE)?);
    let checkpoint_before = queue.checkpoint_digest();
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(
                next.generation,
                Some(&malformed_marker),
                2,
                Some(b"next"),
                Some(D2),
                false,
                None,
            ),
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(1));
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);
    Ok(())
}

#[test]
fn full_history_partial_cursor_rejects_fresh_continuation_and_child() -> TestResult {
    let (mut queue, cursor, next) = claimed_partial_cursor()?;
    let before = snapshot(state(&queue, SCOPE)?);
    let checkpoint_before = queue.checkpoint_digest();
    let child = inventory_assessment::snapshot::s13::Seed {
        identity: identity(b"s13-child")?,
        token: None,
    };
    assert_eq!(queue.history_len(), 1);
    assert_eq!(
        inventory_assessment::snapshot::s13::commit_with_children(
            &mut queue,
            SCOPE,
            page(
                next.generation,
                Some(&cursor),
                101,
                Some(b"fresh-next"),
                Some([2; 32]),
                false,
                None,
            ),
            vec![child],
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(100));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    assert!(queue.scope(b"s13-child").is_none());
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);
    Ok(())
}

#[test]
fn partial_sweep_cursor_rejects_terminal_commit_without_mutation() -> TestResult {
    let (mut queue, cursor, next) = claimed_partial_cursor()?;
    let before = snapshot(state(&queue, SCOPE)?);
    let checkpoint_before = queue.checkpoint_digest();
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(next.generation, Some(&cursor), 101, None, None, true, None),
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(100));
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);
    Ok(())
}

#[test]
fn partial_sweep_cursor_rejects_complete_settlement_and_terminal_retry() -> TestResult {
    let (mut queue, cursor, next) = claimed_partial_cursor()?;
    let before = snapshot(state(&queue, SCOPE)?);
    let checkpoint_before = queue.checkpoint_digest();
    let terminal = || page(next.generation, Some(&cursor), 101, None, None, true, None);
    assert_eq!(
        settle_complete(&mut queue, SCOPE, terminal().lease, 101),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(100));
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);

    settle_partial(&mut queue, SCOPE, terminal().lease, 101)?;
    let partial = snapshot(state(&queue, SCOPE)?);
    let checkpoint_after_partial = queue.checkpoint_digest();
    assert_eq!(
        (
            partial.0,
            partial.1.as_deref(),
            partial.2,
            partial.3,
            partial.4
        ),
        (2, Some(cursor.as_slice()), None, 1, Some(Outcome::Partial))
    );
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), None);
    assert_eq!(
        settle_complete(&mut queue, SCOPE, terminal().lease, 101),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), partial);
    assert_eq!(
        commit(&mut queue, SCOPE, terminal()),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), partial);
    assert_eq!(queue.checkpoint_digest(), checkpoint_after_partial);
    assert_eq!(claim(&mut queue, SCOPE, 1_000, 100)?, None);
    Ok(())
}

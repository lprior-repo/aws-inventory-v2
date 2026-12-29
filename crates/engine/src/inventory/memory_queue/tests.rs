use super::*;
use inventory_core::inventory::{OperationId, Region, ScopeKey, ServiceId};

type TestResult = Result<(), StoreError>;

fn fixture(max_work: usize, max_tokens: usize, max_bytes: usize) -> Result<Queue, StoreError> {
    Queue::new(
        SweepId::new("memory-fixture".into())?,
        AccountId::parse("123456789012")?,
        max_work,
        max_tokens,
        max_bytes,
    )
}

fn work(queue: &Queue, operation: &str, token: Option<Vec<u8>>) -> Result<WorkSpec, StoreError> {
    WorkSpec::new(
        queue.sweep.clone(),
        ScopeKey::new(
            queue.account.clone(),
            Region::Global,
            ServiceId::parse("fixture")?,
            OperationId::parse(operation)?,
            None,
        )?,
        token,
        Vec::new(),
    )
}

fn claim_one(queue: &mut Queue, now: i64) -> Result<WorkLease, StoreError> {
    queue
        .claim(&queue.sweep.clone(), now, 20, 1, true)?
        .pop()
        .ok_or(StoreError::Invalid("fixture did not claim a scope"))
}

fn page(lease: WorkLease, at: i64, continuation: Option<u8>) -> PageCommit {
    PageCommit {
        lease,
        observations: Vec::new(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: continuation.map(|byte| vec![byte]),
        continuation_digest: continuation.map(|byte| [byte; 32]),
        children: Vec::new(),
        done: continuation.is_none(),
        observed_at_ms: at,
    }
}

fn check_expiry_index(queue: &Queue) {
    assert_eq!(
        queue.leased.len(),
        queue.by_expiry.len() + queue.expired.len()
    );
    assert!(queue.leased.iter().all(|(key, deadline)| {
        queue.by_expiry.contains(&(*deadline, Arc::clone(key)))
            || queue
                .expired
                .iter()
                .any(|(_, expired_key)| expired_key == key)
    }));
    assert!(
        queue
            .expired
            .iter()
            .all(|(_, key)| { !queue.ready.iter().any(|(_, ready)| ready == key) })
    );
    assert!(
        queue
            .expired
            .iter()
            .all(|(_, key)| queue.leased.contains_key(key))
    );
}

#[test]
fn claim_uses_canonical_selection_order_and_excludes_unavailable() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    let aa = work(&queue, "AA", None)?;
    let z = work(&queue, "Z", Some(vec![1]))?;
    let duplicate = work(&queue, "Z", Some(vec![2]))?;
    let mut unavailable = work(&queue, "A", None)?;
    unavailable.mark_region_unavailable();
    queue.seed(&[aa, unavailable, z, duplicate])?;
    let lease = claim_one(&mut queue, 1)?;
    assert_eq!(lease.scope().operation().as_str(), "Z"); // MD5 priority precedes scope bytes.
    assert_eq!(lease.token(), Some([1].as_slice()));
    assert_eq!(lease.pending_work(), Some(2));
    let both = queue.claim(&queue.sweep.clone(), 21, 20, 2, false)?;
    assert_eq!(both.len(), 2);
    let summary = queue.summary(&queue.sweep)?;
    assert_eq!(summary.unobserved_scopes, 0);
    assert_eq!(summary.work_pending, 2);
    Ok(())
}

#[test]
fn claim_batch_preserves_md5_priority_order_instead_of_scope_sorting() -> TestResult {
    let mut batch_queue = fixture(4, 10, 8_192)?;
    let works = [
        work(&batch_queue, "A", None)?,
        work(&batch_queue, "B", None)?,
        work(&batch_queue, "C", None)?,
    ];
    batch_queue.seed(&works)?;
    let batch = batch_queue.claim(&batch_queue.sweep.clone(), 1, 20, 3, false)?;

    let mut single_queue = fixture(4, 10, 8_192)?;
    let works = [
        work(&single_queue, "A", None)?,
        work(&single_queue, "B", None)?,
        work(&single_queue, "C", None)?,
    ];
    single_queue.seed(&works)?;
    let single_claims = (0..3)
        .map(|_| claim_one(&mut single_queue, 1))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        batch.iter().map(WorkLease::scope).collect::<Vec<_>>(),
        single_claims
            .iter()
            .map(WorkLease::scope)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        batch
            .first()
            .map(|lease| lease.scope().operation().as_str()),
        Some("B")
    );
    Ok(())
}

#[test]
fn old_generation_and_old_kept_deadline_are_fenced_then_a_cycle_finishes_partial() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    queue.seed(&[work(&queue, "Parent", None)?])?;
    let expired = claim_one(&mut queue, 0)?;
    let lease = claim_one(&mut queue, 20)?;
    check_expiry_index(&queue);
    assert!(matches!(
        queue.release(&expired),
        Err(StoreError::StaleLease)
    ));
    let mut first = page(lease.clone(), 21, Some(1));
    first.children.push(work(&queue, "Child", None)?);
    let (false, Some(kept)) = queue.advance(&first, Some(20))? else {
        return Err(StoreError::Invalid("fixture failed to keep lease"));
    };
    check_expiry_index(&queue);
    assert!(matches!(queue.release(&lease), Err(StoreError::StaleLease)));
    let (false, Some(kept)) = queue.advance(&page(kept, 22, Some(2)), Some(20))? else {
        return Err(StoreError::Invalid("fixture failed to keep lease"));
    };
    assert!(matches!(
        queue.advance(&page(kept, 23, Some(1)), None)?,
        (true, None)
    ));
    check_expiry_index(&queue);
    assert!(queue.by_expiry.is_empty());
    let child = claim_one(&mut queue, 24)?;
    queue.finish(&child, 25, ScopeOutcome::Unsupported, Some("fixture"))?;
    check_expiry_index(&queue);
    assert!(queue.by_expiry.is_empty());
    let summary = queue.summary(&queue.sweep)?;
    assert_eq!(summary.partial_scopes, 1);
    assert_eq!(summary.unsupported_scopes, 1);
    assert_eq!(summary.work_pending, 0);
    Ok(())
}

#[test]
fn rejected_seed_and_page_leave_fences_and_parent_state_unchanged() -> TestResult {
    let mut queue = fixture(1, 1, 8_192)?;
    let parent = work(&queue, "Parent", None)?;
    let child = work(&queue, "Child", None)?;
    assert!(queue.seed(&[parent.clone(), child.clone()]).is_err());
    assert_eq!(queue.summary(&queue.sweep)?.work_pending, 0);
    queue.seed(&[parent])?;
    let lease = claim_one(&mut queue, 0)?;
    check_expiry_index(&queue);
    let mut first = page(lease.clone(), 1, Some(1));
    first.children.push(child);
    assert!(queue.advance(&first, None).is_err());
    assert_eq!(queue.tokens, 0);
    first.children.clear();
    let (false, Some(kept)) = queue.advance(&first, Some(20))? else {
        return Err(StoreError::Invalid("fixture failed to keep lease"));
    };
    assert!(
        queue
            .advance(&page(kept.clone(), 2, Some(2)), None)
            .is_err()
    );
    queue.release(&kept)?;
    check_expiry_index(&queue);
    assert!(queue.by_expiry.is_empty());
    let next = claim_one(&mut queue, 3)?;
    assert_eq!(next.token(), Some([1].as_slice()));
    assert!(next.generation() > kept.generation());
    Ok(())
}

#[test]
fn payload_rejection_keeps_the_queue_empty() -> TestResult {
    let mut queue = fixture(2, 1, 1)?;
    assert!(queue.seed(&[work(&queue, "TooLarge", None)?]).is_err());
    assert_eq!(queue.summary(&queue.sweep)?.work_pending, 0);
    assert_eq!(queue.bytes, 0);
    Ok(())
}

#[test]
fn due_work_competes_with_ready_work_without_selecting_future_leases() -> TestResult {
    let mut queue = fixture(3, 10, 8_192)?;
    queue.seed(&[
        work(&queue, "A", None)?,
        work(&queue, "B", None)?,
        work(&queue, "C", None)?,
    ])?;
    let old_a = claim_one(&mut queue, 0)?;
    let b = claim_one(&mut queue, 10)?;
    check_expiry_index(&queue);
    let a = claim_one(&mut queue, 31)?; // A and B are due, C is ready.
    assert_eq!(a.scope(), old_a.scope());
    assert_eq!(a.pending_work(), Some(3));
    assert!(a.generation() > old_a.generation());
    assert!(matches!(queue.release(&old_a), Err(StoreError::StaleLease)));
    check_expiry_index(&queue);

    let c = claim_one(&mut queue, 19)?;
    assert_eq!(c.scope().operation().as_str(), "A");
    assert_eq!(c.pending_work(), Some(3));
    check_expiry_index(&queue);
    assert!(
        queue
            .claim(&queue.sweep.clone(), 19, 20, 1, false)?
            .is_empty()
    );
    queue.release(&b)?;
    check_expiry_index(&queue);
    let b_again = claim_one(&mut queue, 19)?;
    assert_eq!(b_again.scope(), b.scope());
    assert!(b_again.generation() > b.generation());
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn a_backward_clock_step_does_not_reclaim_promoted_future_expiry() -> TestResult {
    let mut queue = fixture(3, 10, 8_192)?;
    queue.seed(&[
        work(&queue, "A", None)?,
        work(&queue, "B", None)?,
        work(&queue, "C", None)?,
    ])?;
    let initial = queue.claim(&queue.sweep.clone(), 0, 20, 2, false)?;
    assert_eq!(
        initial
            .iter()
            .map(|lease| lease.scope().operation().as_str())
            .collect::<Vec<_>>(),
        ["B", "C"]
    );
    let due = queue.claim(&queue.sweep.clone(), 20, 20, 1, false)?;
    assert_eq!(
        due.first().map(|lease| lease.scope().operation().as_str()),
        Some("B")
    );
    let after_clock_step = queue.claim(&queue.sweep.clone(), 19, 20, 1, false)?;
    assert_eq!(
        after_clock_step
            .first()
            .map(|lease| lease.scope().operation().as_str()),
        Some("A")
    );
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn continuation_removes_old_expiry_and_nonkept_page_requeues() -> TestResult {
    let mut queue = fixture(1, 10, 8_192)?;
    queue.seed(&[work(&queue, "A", None)?])?;
    let old = claim_one(&mut queue, 0)?;
    let (false, Some(kept)) = queue.advance(&page(old.clone(), 10, Some(1)), Some(20))? else {
        return Err(StoreError::Invalid("fixture failed to keep lease"));
    };
    check_expiry_index(&queue);
    assert!(
        queue
            .claim(&queue.sweep.clone(), 20, 20, 1, false)?
            .is_empty()
    );
    assert!(matches!(queue.release(&old), Err(StoreError::StaleLease)));
    assert!(matches!(
        queue.advance(&page(kept.clone(), 19, Some(2)), None)?,
        (false, None)
    ));
    check_expiry_index(&queue);
    assert!(queue.by_expiry.is_empty());
    let next = claim_one(&mut queue, 19)?;
    assert_eq!(next.token(), Some([2].as_slice()));
    assert!(next.generation() > kept.generation());
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn terminal_page_does_not_extend_its_deadline() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    queue.seed(&[work(&queue, "Root", None)?])?;
    let lease = claim_one(&mut queue, i64::MAX.saturating_sub(20))?;
    let at = i64::MAX.saturating_sub(1);
    let (repeated, kept) = queue.advance(&page(lease, at, None), Some(20))?;
    assert!(!repeated);
    assert!(kept.is_none());
    assert_eq!(queue.summary(&queue.sweep)?.complete_scopes, 1);
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn renewal_uses_the_authoritative_deadline_and_cursor_fence() -> TestResult {
    let mut queue = fixture(2, 10, 8_192)?;
    queue.seed(&[work(&queue, "A", None)?])?;
    let old = claim_one(&mut queue, 0)?;
    queue.renew(&old, 10, 20)?;
    let (renewed, reclaim) = queue.current_lease(&old, 21, 0)?;
    assert!(reclaim.is_none());
    assert_eq!(renewed.lease_until_ms, 30);
    check_expiry_index(&queue);

    let (false, Some(kept)) = queue.advance(&page(old.clone(), 21, Some(1)), Some(20))? else {
        return Err(StoreError::Invalid("fixture failed to keep renewed lease"));
    };
    assert_eq!(kept.lease_until_ms, 41);
    assert!(matches!(
        queue.renew(&old, 22, 20),
        Err(StoreError::StaleLease)
    ));
    assert!(matches!(
        queue.advance(&page(old, 22, None), None),
        Err(StoreError::StaleLease)
    ));
    let (false, None) = queue.advance(&page(kept, 31, None), None)? else {
        return Err(StoreError::Invalid(
            "fixture failed to complete renewed cursor",
        ));
    };
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn expired_backlog_is_promoted_once_then_claimed_by_scope_priority() -> TestResult {
    let mut queue = fixture(8, 10, 8_192)?;
    let work_items: Vec<_> = (0..8)
        .map(|index| work(&queue, &format!("Operation{index}"), None))
        .collect::<Result<_, _>>()?;
    queue.seed(&work_items)?;
    for _ in 0..8 {
        claim_one(&mut queue, 0)?;
    }
    check_expiry_index(&queue);
    let first_key = queue
        .entries
        .iter()
        .min_by(|(left_key, left), (right_key, right)| {
            left.priority
                .cmp(&right.priority)
                .then_with(|| left_key.cmp(right_key))
        })
        .map(|(key, _)| Arc::clone(key))
        .ok_or(StoreError::Invalid("fixture queue was empty"))?;
    let first = queue.claim(&queue.sweep.clone(), 20, 20, 1, false)?;
    assert_eq!(first.len(), 1);
    let claimed = first
        .first()
        .ok_or(StoreError::Invalid("fixture claim was empty"))?;
    assert_eq!(
        encode_scope(claimed.scope())?.as_slice(),
        first_key.as_ref()
    );
    assert_eq!(queue.expired.len(), 7);
    let by_expiry_len = queue.by_expiry.len();
    let second = queue.claim(&queue.sweep.clone(), 20, 20, 1, false)?;
    assert_eq!(second.len(), 1);
    assert_eq!(queue.expired.len(), 6);
    assert_eq!(queue.by_expiry.len(), by_expiry_len + 1);
    check_expiry_index(&queue);
    Ok(())
}

#[test]
fn region_exclusions_drain_without_counting_as_incomplete() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    let mut preseed = work(&queue, "PreseedExcluded", None)?;
    preseed.mark_region_unavailable();
    queue.seed(&[preseed])?;

    assert_eq!(queue.summary(&queue.sweep)?.work_pending, 0);
    assert_eq!(queue.summary(&queue.sweep)?.unobserved_scopes, 0);
    assert!(
        queue
            .claim(&queue.sweep.clone(), 1, 20, 1, false)?
            .is_empty()
    );

    assert!(matches!(
        queue.seed(&[work(&queue, "LateExcluded", None)?]),
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    queue.seed(&[work(&queue, "PreseedExcluded", None)?])?;
    assert_eq!(queue.summary(&queue.sweep)?.work_pending, 0);
    Ok(())
}

#[test]
fn late_region_exclusion_does_not_count_as_incomplete() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    queue.seed(&[work(&queue, "LateExcluded", None)?])?;
    let late = claim_one(&mut queue, 2)?;
    assert_eq!(late.scope().operation().as_str(), "LateExcluded");
    queue.finish(
        &late,
        3,
        ScopeOutcome::Unobserved,
        Some(WorkSpec::REGION_UNAVAILABLE_DETAIL),
    )?;
    assert_eq!(queue.summary(&queue.sweep)?.work_pending, 0);
    assert_eq!(queue.summary(&queue.sweep)?.unobserved_scopes, 0);
    assert!(
        queue
            .claim(&queue.sweep.clone(), 4, 20, 1, false)?
            .is_empty()
    );

    Ok(())
}

#[test]
fn ordinary_unobserved_regions_count_as_incomplete() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    queue.seed(&[work(&queue, "OrdinaryUnobserved", None)?])?;
    let ordinary = claim_one(&mut queue, 5)?;
    assert_eq!(ordinary.scope().operation().as_str(), "OrdinaryUnobserved");
    queue.finish(
        &ordinary,
        6,
        ScopeOutcome::Unobserved,
        Some("AWS service endpoint does not exist in this Region (DNS NXDOMAIN)"),
    )?;
    let summary = queue.summary(&queue.sweep)?;
    assert_eq!((summary.work_pending, summary.unobserved_scopes), (0, 1));
    assert!(
        queue
            .claim(&queue.sweep.clone(), 7, 20, 1, false)?
            .is_empty()
    );
    Ok(())
}

#[test]
fn cold_chain_precedes_scope_order_in_a_claim_batch_and_after_expiry() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    let mut chain = work(&queue, "Z", None)?;
    chain.prioritize_cold_start();
    let ordinary = work(&queue, "AA", None)?;
    let mut unavailable = work(&queue, "A", None)?;
    unavailable.mark_region_unavailable();
    unavailable.prioritize_cold_start();
    queue.seed(&[ordinary.clone(), unavailable, chain.clone()])?;
    for now in [1, 21] {
        let batch = queue.claim(&queue.sweep.clone(), now, 20, 2, false)?;
        assert_eq!(batch.len(), 2);
        assert_eq!(batch.first().map(WorkLease::scope), Some(chain.scope()));
        assert_eq!(batch.get(1).map(WorkLease::scope), Some(ordinary.scope()));
    }
    Ok(())
}

#[test]
fn retained_reclaim_takes_precedence_over_renewal() {
    assert!(matches!(
        lease_change(2, 1, Some(10), 20),
        Some(LeaseChange::Reclaim {
            previous: 1,
            retained: true
        })
    ));
    assert!(lease_change(2, 1, None, 20).is_none());
    assert!(matches!(
        lease_change(1, 1, Some(10), 20),
        Some(LeaseChange::Renew {
            previous_until: 10,
            until: 20
        })
    ));
}

proptest::proptest! {
    #[test]
    fn claim_reclaims_at_deadline_only(start in 0i64..10000, elapsed in 0i64..41) {
        let run = || -> Result<bool, StoreError> {
            let mut queue = fixture(1, 1, 4096)?;
            queue.seed(&[work(&queue, "List", None)?])?;
            let first = claim_one(&mut queue, start)?;
            let now = start.saturating_add(elapsed);
            let live = queue.live(&first, Some(now)).is_ok();
            let claimed = queue.claim(&queue.sweep.clone(), now, 20, 1, false)?;
            Ok(live == (elapsed < 20) && claimed.is_empty() == live && claimed.iter().all(|lease| lease.generation() == 2))
        };
        proptest::prop_assert!(matches!(run(), Ok(true)));
    }
}

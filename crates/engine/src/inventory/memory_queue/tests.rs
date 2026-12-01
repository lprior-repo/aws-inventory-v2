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
    assert_eq!(queue.leased.len(), queue.by_expiry.len());
    assert!(
        queue
            .leased
            .iter()
            .all(|(key, deadline)| { queue.by_expiry.contains(&(*deadline, Arc::clone(key))) })
    );
}

#[test]
fn claim_uses_canonical_selection_then_typed_order_and_excludes_unavailable() -> TestResult {
    let mut queue = fixture(4, 10, 8_192)?;
    let aa = work(&queue, "AA", None)?;
    let z = work(&queue, "Z", Some(vec![1]))?;
    let duplicate = work(&queue, "Z", Some(vec![2]))?;
    let mut unavailable = work(&queue, "A", None)?;
    unavailable.mark_region_unavailable();
    queue.seed(&[aa, unavailable, z, duplicate])?;
    let lease = claim_one(&mut queue, 1)?;
    assert_eq!(lease.scope().operation().as_str(), "Z"); // Encoded length before text.
    assert_eq!(lease.token(), Some([1].as_slice()));
    assert_eq!(lease.pending_work(), Some(2));
    let both = queue.claim(&queue.sweep.clone(), 21, 20, 2, false)?;
    let mut leases = both.iter();
    assert_eq!(
        leases
            .next()
            .map(|lease| lease.scope().operation().as_str()),
        Some("AA")
    );
    assert_eq!(
        leases
            .next()
            .map(|lease| lease.scope().operation().as_str()),
        Some("Z")
    );
    assert!(leases.next().is_none());
    let summary = queue.summary(&queue.sweep)?;
    assert_eq!(summary.unobserved_scopes, 0);
    assert_eq!(summary.work_pending, 2);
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
    assert_eq!(c.scope().operation().as_str(), "C");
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

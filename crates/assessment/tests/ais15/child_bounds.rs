use super::{new_session, page, resource, scope, source};
use inventory_assessment::snapshot::s15::{
    ChildEvidence, ChildReadiness, ChildUpdate, MAX_EXPECTED_CHILDREN, PageProgress, SessionStatus,
    SnapshotError, SourceObservationKey,
};
use inventory_core::inventory::ScopeKey;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn expected_children_and_updates_enforce_exact_bounds() -> TestResult {
    const EXACT: usize = 4_096;
    assert_eq!(MAX_EXPECTED_CHILDREN, EXACT);
    let source = source(74)?;
    let parent = resource("bucket-child-bound")?;
    let mut children = (0..=EXACT)
        .map(|index| scope(&parent, format!("bound-{index:04}")))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(matches!(
        new_session(source.clone(), &children),
        Err(SnapshotError::TooManyChildren)
    ));
    let duplicate = children.first().ok_or("empty plan")?.clone();
    *children.last_mut().ok_or("missing extra child")? = duplicate;
    assert!(matches!(
        new_session(source.clone(), &children),
        Err(SnapshotError::TooManyChildren)
    ));
    let plan = children.get(..EXACT).ok_or("missing exact plan")?;
    let verified = |child| ChildUpdate {
        source: &source,
        child,
        evidence: ChildEvidence::Verified,
    };
    let first = plan.first().ok_or("empty plan")?;
    let mut updates: Vec<_> = plan.iter().map(verified).collect();
    updates.push(verified(first));
    for count in [4_095, EXACT] {
        let keys = plan.get(..count).ok_or("missing admitted plan")?;
        let batch = updates.get(..count).ok_or("missing admitted updates")?;
        assert_child_batch_admitted(&source, keys, batch, false)?;
        assert_child_batch_admitted(&source, keys, batch, true)?;
    }
    assert_child_batch_rejected(&source, plan, &updates, false)?;
    assert_child_batch_rejected(&source, plan, &updates, true)
}

#[test]
fn exact_child_batch_duplicate_does_not_replace_missing_expected_scope() -> TestResult {
    const EXACT: usize = 4_096;
    let source = source(75)?;
    let parent = resource("bucket-child-bound-duplicate")?;
    let children = (0..EXACT)
        .map(|index| scope(&parent, format!("dup-bound-{index:04}")))
        .collect::<Result<Vec<_>, _>>()?;
    let first = children.first().ok_or("empty child plan")?;
    let last = children.last().ok_or("missing last child")?;
    let verified = |child| ChildUpdate {
        source: &source,
        child,
        evidence: ChildEvidence::Verified,
    };
    let mut updates: Vec<_> = children.iter().map(verified).collect();
    updates.pop();
    updates.push(verified(first));
    let mut session = new_session(source.clone(), &children)?;
    assert_eq!(
        session.update_children(&source, &updates)?,
        SessionStatus::InProgress
    );
    assert_eq!(session.child_readiness(first), Some(ChildReadiness::Ready));
    assert_eq!(session.child_readiness(last), Some(ChildReadiness::Pending));
    assert_eq!(session.take_publication()?, None);
    assert_eq!(
        session.accept_page(page(&source, None, None, &[], true, true))?,
        PageProgress::WaitingForChildren { accepted_pages: 1 }
    );
    assert_eq!(session.take_publication()?, None);
    let missing = [ChildUpdate {
        source: &source,
        child: last,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.update_children(&source, &missing)?,
        SessionStatus::Complete
    );
    let publication = session
        .take_publication()?
        .ok_or("missing complete child publication")?;
    assert_eq!(publication.children().len(), EXACT);
    assert!(publication.children().iter().copied().eq(children.iter()));
    session.acknowledge_publication()?;
    assert_eq!(session.take_publication()?, None);
    Ok(())
}

fn assert_child_batch_admitted(
    source: &SourceObservationKey,
    keys: &[ScopeKey],
    updates: &[ChildUpdate<'_>],
    on_page: bool,
) -> TestResult {
    let mut session = new_session(source.clone(), keys)?;
    let final_page = if on_page {
        page(source, None, None, updates, true, true)
    } else {
        assert_eq!(
            session.update_children(source, updates)?,
            SessionStatus::InProgress
        );
        assert_eq!(session.take_publication()?, None);
        page(source, None, None, &[], true, true)
    };
    assert_eq!(
        session.accept_page(final_page)?,
        PageProgress::Complete { accepted_pages: 1 }
    );
    let published = session
        .take_publication()?
        .ok_or("missing exact child publication")?;
    assert!(published.children().iter().copied().eq(keys));
    session.acknowledge_publication()?;
    assert_eq!(session.take_publication()?, None);
    Ok(())
}

fn assert_child_batch_rejected(
    source: &SourceObservationKey,
    keys: &[ScopeKey],
    updates: &[ChildUpdate<'_>],
    on_page: bool,
) -> TestResult {
    let mut session = new_session(source.clone(), keys)?;
    if on_page {
        assert_eq!(
            session.accept_page(page(source, None, None, updates, true, true)),
            Err(SnapshotError::ChildLimit)
        );
    } else {
        assert_eq!(
            session.update_children(source, updates),
            Err(SnapshotError::ChildLimit)
        );
    }
    assert_eq!(session.accepted_pages(), 0);
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert!(
        keys.iter()
            .all(|key| session.child_readiness(key) == Some(ChildReadiness::Pending))
    );
    assert_eq!(session.take_publication()?, None);
    assert_eq!(
        session.accept_page(page(source, None, None, &[], true, true)),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(session.take_publication()?, None);
    Ok(())
}

use inventory_assessment::snapshot::s19::{
    AuthorityError, ComparableAuthority, CompletedSweepEvidence, MissError, MissState,
    MissTracker, MissTransition, ResourceObservation,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use std::error::Error;

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope() -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("s3")?,
        OperationId::parse("ListBuckets")?,
        None,
    )?)
}

fn authority(
    scope: ScopeKey,
    prefix: &str,
    generation: u64,
) -> Result<ComparableAuthority, AuthorityError> {
    ComparableAuthority::new(scope, vec![prefix.to_owned()], generation, generation)
}

fn completed<'a>(
    sweep_id: &'a str,
    sequence: u64,
    authority: &'a ComparableAuthority,
    observation: ResourceObservation,
) -> CompletedSweepEvidence<'a> {
    CompletedSweepEvidence::Authoritative {
        sweep_id,
        sequence,
        authority,
        observation,
    }
}

#[test]
fn two_distinct_comparable_complete_misses_reach_threshold_once() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "arn:aws:s3:::", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(tracker.observe(completed("sweep-1", 1, &authority, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(completed("sweep-1", 1, &authority, ResourceObservation::Missing))?, MissTransition::Replayed);
    assert_eq!(tracker.observe(completed("sweep-1", 2, &authority, ResourceObservation::Missing))?, MissTransition::Replayed);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(completed("sweep-2", 3, &authority, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.observe(completed("sweep-3", 4, &authority, ResourceObservation::Missing))?, MissTransition::AlreadyRetired);
    assert_eq!(tracker.state(), MissState::Retired);
    Ok(())
}

#[test]
fn failed_incomplete_noncomparable_and_wrong_scope_never_advance_misses() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "arn:aws:s3:::", 1)?;
    let other_scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("s3")?,
        OperationId::parse("ListObjects")?,
        None,
    )?;
    let other_authority = ComparableAuthority::new(
        other_scope,
        vec!["arn:aws:s3:::".to_owned()],
        1,
        1,
    )?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(tracker.observe(completed("first", 1, &authority, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    for evidence in [
        CompletedSweepEvidence::Failed { sweep_id: "failed", sequence: 2 },
        CompletedSweepEvidence::Incomplete { sweep_id: "partial", sequence: 3 },
        CompletedSweepEvidence::NonComparable { sweep_id: "unknown", sequence: 4 },
        completed("wrong-scope", 5, &other_authority, ResourceObservation::Missing),
    ] {
        assert_eq!(tracker.observe(evidence)?, MissTransition::Ignored);
        assert_eq!(tracker.state(), MissState::First);
    }
    assert_eq!(tracker.observe(completed("second", 6, &authority, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    Ok(())
}

#[test]
fn rejected_authority_generation_prefixes_and_stale_order_do_not_age() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let ordered = ComparableAuthority::new(
        scope.clone(),
        vec!["z".to_owned(), "a".to_owned()],
        1,
        1,
    )?;
    let reordered = ComparableAuthority::new(
        scope.clone(),
        vec!["a".to_owned(), "z".to_owned()],
        1,
        1,
    )?;
    assert_eq!(ordered, reordered);
    assert_eq!(ordered.selected_prefixes(), &["a".to_owned(), "z".to_owned()]);
    assert_eq!(ComparableAuthority::new(scope.clone(), vec!["p".to_owned()], 0, 0), Err(AuthorityError::Generation));
    assert_eq!(ComparableAuthority::new(scope.clone(), vec!["p".to_owned()], 1, 2), Err(AuthorityError::Generation));
    assert_eq!(ComparableAuthority::new(scope.clone(), Vec::new(), 1, 1), Err(AuthorityError::PrefixCount));
    assert_eq!(ComparableAuthority::new(scope.clone(), vec!["p".to_owned(), "p".to_owned()], 1, 1), Err(AuthorityError::DuplicatePrefix));

    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;
    assert_eq!(tracker.observe(completed("first", 5, &authority, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    assert_eq!(tracker.observe(completed("same-sequence", 5, &authority, ResourceObservation::Missing))?, MissTransition::Replayed);
    assert_eq!(tracker.observe(completed("stale", 4, &authority, ResourceObservation::Missing))?, MissTransition::Replayed);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(CompletedSweepEvidence::Failed { sweep_id: "second-failed", sequence: 6 })?, MissTransition::Ignored);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(completed("second", 7, &authority, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    Ok(())
}

#[test]
fn sightings_reset_and_changed_authority_requires_two_new_comparable_misses() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let initial = authority(scope.clone(), "p", 1)?;
    let changed = authority(scope.clone(), "q", 2)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope.clone())?;

    assert_eq!(tracker.observe(completed("miss-a", 1, &initial, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    assert_eq!(tracker.observe(completed("miss-b", 2, &initial, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.observe(completed("present", 3, &initial, ResourceObservation::Present))?, MissTransition::Recovered);
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.observe(completed("miss-c", 4, &initial, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(completed("miss-d", 5, &initial, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    assert_eq!(tracker.state(), MissState::Retired);
    assert_eq!(tracker.observe(completed("changed-authority", 6, &changed, ResourceObservation::Missing))?, MissTransition::RebasedFirstMiss);
    assert_eq!(tracker.state(), MissState::First);
    assert_eq!(tracker.observe(completed("changed-second", 7, &changed, ResourceObservation::Missing))?, MissTransition::ThresholdReached);
    let same_prefix_new_generation = authority(scope, "q", 3)?;
    assert_eq!(tracker.observe(completed("new-generation", 8, &same_prefix_new_generation, ResourceObservation::Missing))?, MissTransition::RebasedFirstMiss);
    assert_eq!(tracker.state(), MissState::First);
    Ok(())
}

#[test]
fn repeated_present_sightings_keep_clear_state() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;

    assert_eq!(tracker.observe(completed("present-1", 1, &authority, ResourceObservation::Present))?, MissTransition::Sighted);
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.observe(completed("present-2", 2, &authority, ResourceObservation::Present))?, MissTransition::Sighted);
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.observe(completed("miss-1", 3, &authority, ResourceObservation::Missing))?, MissTransition::FirstMiss);
    assert_eq!(tracker.state(), MissState::First);
    Ok(())
}

#[test]
fn invalid_sweep_id_and_sequence_leave_tracker_unchanged() -> Result<(), Box<dyn Error>> {
    let scope = scope()?;
    let authority = authority(scope.clone(), "p", 1)?;
    let mut tracker = MissTracker::new(resource("bucket-a")?, scope)?;
    assert_eq!(tracker.observe(completed("bad\n", 1, &authority, ResourceObservation::Missing)), Err(MissError::SweepIdentity));
    assert_eq!(tracker.observe(completed("hidden\u{0085}", 1, &authority, ResourceObservation::Missing)), Err(MissError::SweepIdentity));
    assert_eq!(tracker.observe(completed("zero", 0, &authority, ResourceObservation::Missing)), Err(MissError::SweepSequence));
    assert_eq!(tracker.state(), MissState::Clear);
    assert_eq!(tracker.last_sequence(), None);
    assert_eq!(tracker.completed_sweeps(), 0);
    Ok(())
}

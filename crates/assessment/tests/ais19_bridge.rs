use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s05::EndpointEvidence;
use inventory_assessment::snapshot::s06::{AuthorityCodecError, RecordOutcome};
use inventory_assessment::snapshot::s18::{
    CompleteInventory, MissScopeCompletion, MissScopeOutcome, SnapshotError,
};
use inventory_assessment::snapshot::s19::{MissState, MissTracker, MissTransition};
use inventory_core::inventory::miss_authority::{RETIREMENT_THRESHOLD, miss_count};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use std::error::Error;

#[path = "ais18_fixture.rs"]
mod fixture;

use fixture::{ACCOUNT, catalog_bytes, endpoint, entries, runtime_catalog};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn check_eq<T: std::fmt::Debug + PartialEq>(actual: T, expected: T) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("left {actual:?} != right {expected:?}").into())
    }
}

macro_rules! check_eq {
    ($actual:expr, $expected:expr $(,)?) => {
        check_eq($actual, $expected)?
    };
}

fn inventory<'a>(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    file: &'a [u8],
    evidence: &'a [EndpointEvidence<'a>],
) -> Result<CompleteInventory<'a>, SnapshotError> {
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    CompleteInventory::open(&expected, catalog, file, evidence)
}

fn miss_tracker() -> TestResult<MissTracker> {
    let resource = endpoint("payments")?.resource_key()?;
    let scope = ScopeKey::new(
        AccountId::parse(ACCOUNT)?,
        Region::parse("us-east-1")?,
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    Ok(MissTracker::new(resource, scope)?)
}

fn completed_outcome(sweep_id: &'static str, sequence: u64) -> MissScopeOutcome<'static> {
    MissScopeOutcome {
        sweep_id,
        sequence,
        completion: MissScopeCompletion::Completed,
    }
}

#[test]
fn miss_count_pins_the_two_miss_retirement_threshold() {
    assert_eq!(RETIREMENT_THRESHOLD, 2);
    assert_eq!(miss_count(MissState::Clear), 0);
    assert_eq!(miss_count(MissState::First), 1);
    assert_eq!(miss_count(MissState::Retired), RETIREMENT_THRESHOLD);
}

#[test]
fn committed_inventory_sightings_reset_misses_before_retirement() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let resource = endpoint("payments")?.resource_key()?;
    let scope = ScopeKey::new(
        AccountId::parse(ACCOUNT)?,
        Region::parse("us-east-1")?,
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    let mut tracker = MissTracker::new(resource, scope)?;
    let first_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "sighting-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let first_inventory = inventory(&catalog, &first_file, &evidence)?;
    let first = completed_outcome("sighting-1", 4);
    check_eq!(
        first_inventory.observe_miss_tracker(&mut tracker, first)?,
        MissTransition::FirstMiss
    );

    let observed = fixture::observations(&[endpoint("payments")?])?;
    let present_evidence = entries(&observed);
    let present_file = fixture::committed_miss_tracker_snapshot(
        &present_evidence,
        catalog.source_digest(),
        "sighting-2",
        5,
        ScopeOutcome::Complete,
    )?;
    let present_inventory = inventory(&catalog, &present_file, &present_evidence)?;
    let second = completed_outcome("sighting-2", 5);
    check_eq!(
        present_inventory.observe_miss_tracker(&mut tracker, second)?,
        MissTransition::Sighted
    );
    check_eq!(tracker.state(), MissState::Clear);

    let changed_file = fixture::committed_miss_tracker_snapshot_with_generation(
        &present_evidence,
        catalog.source_digest(),
        "sighting-3",
        6,
        ScopeOutcome::Complete,
        8,
    )?;
    let changed_inventory = inventory(&catalog, &changed_file, &present_evidence)?;
    let third = completed_outcome("sighting-3", 6);
    check_eq!(
        changed_inventory.observe_miss_tracker(&mut tracker, third)?,
        MissTransition::RebasedSighted
    );
    check_eq!(tracker.state(), MissState::Clear);
    Ok(())
}

#[test]
fn failed_scope_sequence_does_not_age_miss_and_replay_is_ignored() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);

    let first_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "complete-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let first_inventory = inventory(&catalog, &first_file, &evidence)?;
    let mut tracker = miss_tracker()?;
    let first = completed_outcome("complete-1", 4);
    check_eq!(
        first_inventory.observe_miss_tracker(&mut tracker, first)?,
        MissTransition::FirstMiss
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(miss_count(tracker.state()), 1);
    check_eq!(tracker.completed_sweeps(), 1);
    check_eq!(tracker.last_sequence(), Some(4));
    check_eq!(
        first_inventory.observe_miss_tracker(&mut tracker, first)?,
        MissTransition::Replayed
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(tracker.completed_sweeps(), 1);

    let failed_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "failed-1",
        5,
        ScopeOutcome::Failed,
    )?;
    let failed_inventory = inventory(&catalog, &failed_file, &evidence)?;
    let failed_outcome = MissScopeOutcome {
        sweep_id: "failed-1",
        sequence: 5,
        completion: MissScopeCompletion::Failed,
    };
    check_eq!(
        failed_inventory.observe_miss_tracker(&mut tracker, failed_outcome)?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(miss_count(tracker.state()), 1);
    check_eq!(tracker.completed_sweeps(), 1);
    check_eq!(tracker.last_sequence(), Some(4));
    check_eq!(
        failed_inventory.observe_miss_tracker(&mut tracker, failed_outcome)?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(tracker.completed_sweeps(), 1);
    check_eq!(tracker.last_sequence(), Some(4));

    let second_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "complete-2",
        6,
        ScopeOutcome::Complete,
    )?;
    let second_inventory = inventory(&catalog, &second_file, &evidence)?;
    let second = completed_outcome("complete-2", 6);
    check_eq!(
        second_inventory.observe_miss_tracker(&mut tracker, second)?,
        MissTransition::ThresholdReached
    );
    check_eq!(tracker.state(), MissState::Retired);
    check_eq!(miss_count(tracker.state()), RETIREMENT_THRESHOLD);
    check_eq!(tracker.completed_sweeps(), 2);
    check_eq!(tracker.last_sequence(), Some(6));
    check_eq!(
        second_inventory.observe_miss_tracker(&mut tracker, second)?,
        MissTransition::Replayed
    );
    check_eq!(tracker.state(), MissState::Retired);
    check_eq!(tracker.completed_sweeps(), 2);
    Ok(())
}

#[test]
fn a_failed_caller_claim_cannot_record_a_complete_snapshot_as_failure() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot_with_authority(
        &evidence,
        catalog.source_digest(),
        &fixture::MissTrackerClaim {
            sweep_id: "complete-1",
            sequence: 4,
            list_functions_outcome: ScopeOutcome::Complete,
            generation: 7,
            authority_outcome: inventory_assessment::snapshot::s06::RecordOutcome::Complete,
            authority_complete: true,
            authority_generation: 7,
        },
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(
            &mut tracker,
            MissScopeOutcome {
                sweep_id: "complete-1",
                sequence: 4,
                completion: MissScopeCompletion::Failed,
            },
        )?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);
    Ok(())
}

#[test]
fn a_stale_distinct_sweep_cannot_advance_the_miss_threshold() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let newer_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "complete-1",
        6,
        ScopeOutcome::Complete,
    )?;
    let older_file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "late-1",
        5,
        ScopeOutcome::Complete,
    )?;
    let newer = inventory(&catalog, &newer_file, &evidence)?;
    let older = inventory(&catalog, &older_file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        newer.observe_miss_tracker(&mut tracker, completed_outcome("complete-1", 6))?,
        MissTransition::FirstMiss
    );
    check_eq!(
        older.observe_miss_tracker(&mut tracker, completed_outcome("late-1", 5))?,
        MissTransition::Replayed
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(miss_count(tracker.state()), 1);
    check_eq!(tracker.completed_sweeps(), 1);
    check_eq!(tracker.last_sequence(), Some(6));
    Ok(())
}

#[test]
fn caller_sweep_identity_must_match_the_complete_snapshot() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "snapshot-sweep",
        4,
        ScopeOutcome::Complete,
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("miss2", 3))?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);
    Ok(())
}

#[test]
fn invalid_attempt_then_valid_replay_advances_exactly_once() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "complete-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(
            &mut tracker,
            MissScopeOutcome {
                sweep_id: "complete-1",
                sequence: 4,
                completion: MissScopeCompletion::Failed,
            },
        )?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);

    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("complete-1", 4))?,
        MissTransition::FirstMiss
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(tracker.completed_sweeps(), 1);
    check_eq!(tracker.last_sequence(), Some(4));
    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("complete-1", 4))?,
        MissTransition::Replayed
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(tracker.completed_sweeps(), 1);
    Ok(())
}

#[test]
fn mismatched_authority_sequence_cannot_age_the_tracker() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot(
        &evidence,
        catalog.source_digest(),
        "complete-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("complete-1", 5))?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);
    Ok(())
}

#[test]
fn partial_authority_outcome_cannot_age_the_tracker() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot_with_authority(
        &evidence,
        catalog.source_digest(),
        &fixture::MissTrackerClaim {
            sweep_id: "miss1",
            sequence: 2,
            list_functions_outcome: ScopeOutcome::Complete,
            generation: 7,
            authority_outcome: inventory_assessment::snapshot::s06::RecordOutcome::Partial,
            authority_complete: false,
            authority_generation: 7,
        },
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("miss1", 2))?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);
    Ok(())
}

#[test]
fn incomplete_authority_cannot_age_the_tracker() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let evidence = entries(&[]);
    let file = fixture::committed_miss_tracker_snapshot_with_authority(
        &evidence,
        catalog.source_digest(),
        &fixture::MissTrackerClaim {
            sweep_id: "miss1",
            sequence: 2,
            list_functions_outcome: ScopeOutcome::Complete,
            generation: 7,
            authority_outcome: inventory_assessment::snapshot::s06::RecordOutcome::Complete,
            authority_complete: false,
            authority_generation: 7,
        },
    )?;
    let snapshot = inventory(&catalog, &file, &evidence)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        snapshot.observe_miss_tracker(&mut tracker, completed_outcome("miss1", 2))?,
        MissTransition::Ignored
    );
    check_eq!(tracker.state(), MissState::Clear);
    check_eq!(tracker.completed_sweeps(), 0);
    check_eq!(tracker.last_sequence(), None);
    Ok(())
}

#[test]
fn changed_authority_rebases_missing_resources_and_retired_resources_recover() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let absent = entries(&[]);
    let first_file = fixture::committed_miss_tracker_snapshot(
        &absent,
        catalog.source_digest(),
        "complete-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let second_file = fixture::committed_miss_tracker_snapshot(
        &absent,
        catalog.source_digest(),
        "complete-2",
        5,
        ScopeOutcome::Complete,
    )?;
    let third_file = fixture::committed_miss_tracker_snapshot(
        &absent,
        catalog.source_digest(),
        "complete-3",
        6,
        ScopeOutcome::Complete,
    )?;
    let first_inventory = inventory(&catalog, &first_file, &absent)?;
    let second_inventory = inventory(&catalog, &second_file, &absent)?;
    let third_inventory = inventory(&catalog, &third_file, &absent)?;
    let mut tracker = miss_tracker()?;

    check_eq!(
        first_inventory.observe_miss_tracker(&mut tracker, completed_outcome("complete-1", 4))?,
        MissTransition::FirstMiss
    );
    check_eq!(
        second_inventory.observe_miss_tracker(&mut tracker, completed_outcome("complete-2", 5))?,
        MissTransition::ThresholdReached
    );
    check_eq!(
        third_inventory.observe_miss_tracker(&mut tracker, completed_outcome("complete-3", 6))?,
        MissTransition::AlreadyRetired
    );

    let observed = fixture::observations(&[endpoint("payments")?])?;
    let present = entries(&observed);
    let recovered_file = fixture::committed_miss_tracker_snapshot(
        &present,
        catalog.source_digest(),
        "complete-4",
        7,
        ScopeOutcome::Complete,
    )?;
    let recovered = inventory(&catalog, &recovered_file, &present)?;
    check_eq!(
        recovered.observe_miss_tracker(&mut tracker, completed_outcome("complete-4", 7))?,
        MissTransition::Recovered
    );
    check_eq!(tracker.state(), MissState::Clear);

    let rebased_file = fixture::committed_miss_tracker_snapshot_with_generation(
        &absent,
        catalog.source_digest(),
        "complete-5",
        8,
        ScopeOutcome::Complete,
        8,
    )?;
    let rebased = inventory(&catalog, &rebased_file, &absent)?;
    check_eq!(
        rebased.observe_miss_tracker(&mut tracker, completed_outcome("complete-5", 8))?,
        MissTransition::RebasedFirstMiss
    );
    check_eq!(tracker.state(), MissState::First);
    check_eq!(miss_count(tracker.state()), 1);

    let rebased_present_file = fixture::committed_miss_tracker_snapshot_with_generation(
        &present,
        catalog.source_digest(),
        "complete-6",
        9,
        ScopeOutcome::Complete,
        9,
    )?;
    let rebased_present = inventory(&catalog, &rebased_present_file, &present)?;
    check_eq!(
        rebased_present.observe_miss_tracker(&mut tracker, completed_outcome("complete-6", 9))?,
        MissTransition::RebasedSighted
    );
    check_eq!(tracker.state(), MissState::Clear);
    Ok(())
}

#[test]
fn zero_generation_complete_claim_is_rejected_at_authority_encode() -> TestResult {
    let encoded = complete_claim_encode_result(0, 0)?;
    assert_typed_encode_rejection(&encoded);
    Ok(())
}

#[test]
fn mismatched_generation_complete_claim_is_rejected_at_authority_encode() -> TestResult {
    let encoded = complete_claim_encode_result(7, 8)?;
    assert_typed_encode_rejection(&encoded);
    Ok(())
}

// The first representable boundary is AuthoritySnapshot::encode: an
// authority-complete claim with generation zero, or a generation differing
// from its authority generation, is not persistable, so the typed Invalid
// rejection happens here rather than in s18.
fn complete_claim_encode_result(
    generation: u64,
    authority_generation: u64,
) -> TestResult<Result<Vec<u8>, AuthorityCodecError>> {
    let authority = fixture::miss_tracker_authority(
        &[],
        &fixture::MissTrackerClaim {
            sweep_id: "miss1",
            sequence: 2,
            list_functions_outcome: ScopeOutcome::Complete,
            generation,
            authority_outcome: RecordOutcome::Complete,
            authority_complete: true,
            authority_generation,
        },
    )?;
    Ok(authority.encode())
}

fn assert_typed_encode_rejection(encoded: &Result<Vec<u8>, AuthorityCodecError>) {
    assert!(matches!(encoded, Err(AuthorityCodecError::Invalid(_))));
}

struct IndependentScopeFacts {
    own_transition: MissTransition,
    own_state: MissState,
    other_transition: MissTransition,
    other_state: MissState,
    other_completed_sweeps: usize,
    other_last_sequence: Option<u64>,
}

#[test]
fn independent_scopes_keep_their_own_sweep_evidence() -> TestResult {
    let facts = independent_scopes_observations()?;
    assert_independent_scope_facts(&facts);
    Ok(())
}

fn assert_independent_scope_facts(facts: &IndependentScopeFacts) {
    assert_eq!(facts.own_transition, MissTransition::FirstMiss);
    assert_eq!(facts.own_state, MissState::First);
    assert_eq!(facts.other_transition, MissTransition::Ignored);
    assert_eq!(facts.other_state, MissState::Clear);
    assert_eq!(facts.other_completed_sweeps, 0);
    assert_eq!(facts.other_last_sequence, None);
}

fn independent_scopes_observations() -> TestResult<IndependentScopeFacts> {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let other = inventory_assessment::snapshot::s05::Endpoint::new(
        "210987654321",
        fixture::REGION,
        fixture::KIND,
        "beta",
    )?;
    let observed = fixture::observations(&[endpoint("alpha")?, other])?;
    let entries = entries(&observed);
    let file = fixture::committed_miss_tracker_snapshot(
        &entries,
        catalog.source_digest(),
        "independent-1",
        4,
        ScopeOutcome::Complete,
    )?;
    let inventory = inventory(&catalog, &file, &entries)?;

    // Scope0 (the claimed account) advances on its own claim.
    let ghost = inventory_assessment::snapshot::s05::Endpoint::new(
        ACCOUNT,
        fixture::REGION,
        fixture::KIND,
        "ghost",
    )?;
    let scope = ScopeKey::new(
        AccountId::parse(ACCOUNT)?,
        Region::parse(fixture::REGION)?,
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    let mut tracker = MissTracker::new(ghost.resource_key()?, scope)?;
    let own_transition =
        inventory.observe_miss_tracker(&mut tracker, completed_outcome("independent-1", 4))?;

    // The independent account's scope never received the claim: a tracker
    // scoped to it cannot match any scope carrying "independent-1".
    let other_scope = ScopeKey::new(
        AccountId::parse("210987654321")?,
        Region::parse(fixture::REGION)?,
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    let mut other_tracker = MissTracker::new(other.resource_key()?, other_scope)?;
    let other_transition = inventory
        .observe_miss_tracker(&mut other_tracker, completed_outcome("independent-1", 4))?;
    Ok(IndependentScopeFacts {
        own_transition,
        own_state: tracker.state(),
        other_transition,
        other_state: other_tracker.state(),
        other_completed_sweeps: other_tracker.completed_sweeps(),
        other_last_sequence: other_tracker.last_sequence(),
    })
}

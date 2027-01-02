#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::snapshot::s13::{
    Outcome, QualifiedPage, QualifiedPageProgress, QualifiedScopeQueue, Seed, SweepError,
};
use inventory_assessment::snapshot::s15::{
    ChildEvidence, ChildPublication, ChildReadiness, ChildUpdate, ExpectedChildPlan,
    MAX_ACCEPTED_PAGES, MAX_CONTINUATION_BYTES, MAX_PAGE_RETRIES, PageProgress, SessionStatus,
    SnapshotCheckpoint, SnapshotCheckpointCodecError, SnapshotError, SnapshotSession,
    SourceObservationKey, SourcePage,
};
use inventory_core::catalog::runtime::{
    ItemPlan, PagePlan, TokenBinding, TokenPlacement, TokenSelection, TokenType,
};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[path = "ais15/child_bounds.rs"]
mod child_bounds;

#[path = "../../engine/tests/postgres_support/mod.rs"]
mod catalog;

#[path = "ais15/replay.rs"]
mod replay;

fn resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope(
    parent: &ResourceKey,
    branch: impl Into<String>,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        parent.account.clone(),
        parent.region.clone(),
        ServiceId::parse("s3")?,
        OperationId::parse("ListObjectsV2")?,
        Some(parent.clone()),
    )?
    .with_branch(branch.into())?)
}

struct Checkpoint {
    bytes: Vec<u8>,
    digest: [u8; 32],
}

impl Checkpoint {
    fn new(pages: u32, token: impl Into<String>) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_request(
            pages,
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(1)?),
                Value::Text(token.into()),
            )])),
        )
    }

    fn with_request(pages: u32, request: Value) -> Result<Self, Box<dyn std::error::Error>> {
        let resolved_request = Record::encode(&request)?;
        let digest = *resolved_request
            .content_hash(&Exclusions::none())?
            .as_bytes();
        let bytes = Record::encode(&Value::Map(BTreeMap::from([
            (
                Key::Field(FieldId::new(65_530)?),
                Value::Int(i64::from(pages)),
            ),
            (
                Key::Field(FieldId::new(65_532)?),
                Value::Bytes(resolved_request.into_bytes()),
            ),
            (Key::Field(FieldId::new(65_533)?), Value::Bool(false)),
        ])))?
        .into_bytes();
        Ok(Self { bytes, digest })
    }
}

fn planned_page_plan(value_type: TokenType) -> Result<PagePlan, Box<dyn std::error::Error>> {
    Ok(PagePlan {
        items: ItemPlan::Root,
        tokens: vec![TokenBinding {
            request_path: vec![FieldId::new(2)?, FieldId::new(7)?].into_boxed_slice(),
            response_path: vec![FieldId::new(1)?].into_boxed_slice(),
            value_type,
            request_placement: TokenPlacement::Query("token".to_owned()),
            response_placement: TokenPlacement::Body(vec![FieldId::new(1)?].into_boxed_slice()),
            optional: false,
            selection: TokenSelection::Value,
        }]
        .into_boxed_slice(),
        page_size: None,
        max_page_size: None,
        truncated_path: None,
    })
}

fn planned_checkpoint(pages: u32, token: Value) -> Result<Checkpoint, Box<dyn std::error::Error>> {
    Checkpoint::with_request(
        pages,
        Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(2)?),
            Value::Map(BTreeMap::from([(Key::Field(FieldId::new(7)?), token)])),
        )])),
    )
}

fn new_session(
    source: SourceObservationKey,
    expected_children: &[ScopeKey],
) -> Result<SnapshotSession, SnapshotError> {
    SnapshotSession::new(source, ExpectedChildPlan::Complete(expected_children))
}

fn checkpoint_digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn persisted_checkpoint(
    session: &SnapshotSession,
) -> Result<SnapshotCheckpoint, Box<dyn std::error::Error>> {
    let bytes = session.checkpoint()?.to_bytes()?;
    let expected_digest = checkpoint_digest(&bytes);
    Ok(SnapshotCheckpoint::decode(&bytes, &expected_digest)?)
}

fn source(record_value: i64) -> Result<SourceObservationKey, Box<dyn std::error::Error>> {
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::Int(record_value),
    )])))?;
    let observation = Observation::new(resource("source")?, record, &Exclusions::none(), None)?;
    Ok(SourceObservationKey::from_observation(&observation))
}

fn page<'a>(
    source: &'a SourceObservationKey,
    cursor: Option<&'a Checkpoint>,
    next: Option<&'a Checkpoint>,
    children: &'a [ChildUpdate<'a>],
    evidence_verified: bool,
    done: bool,
) -> SourcePage<'a> {
    SourcePage {
        source,
        cursor: cursor.map(|checkpoint| checkpoint.bytes.as_slice()),
        continuation_digest: cursor.map(|checkpoint| checkpoint.digest),
        next_cursor: next.map(|checkpoint| checkpoint.bytes.as_slice()),
        next_continuation_digest: next.map(|checkpoint| checkpoint.digest),
        children,
        evidence_verified,
        done,
    }
}

#[test]
fn unavailable_child_plan_cannot_be_published_as_empty() -> Result<(), Box<dyn std::error::Error>> {
    let source = source(0)?;
    assert!(matches!(
        SnapshotSession::new(source, ExpectedChildPlan::Unavailable),
        Err(SnapshotError::ChildPlanUnavailable)
    ));
    Ok(())
}

#[test]
fn same_parent_child_scopes_have_independent_readiness() -> Result<(), Box<dyn std::error::Error>> {
    let source = source(11)?;
    let parent = resource("bucket-shared-parent")?;
    let first = scope(&parent, "branch-first")?;
    let second = scope(&parent, "branch-second")?;
    let mut session = new_session(source.clone(), &[first.clone(), second.clone()])?;
    let update = [ChildUpdate {
        source: &source,
        child: &first,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.update_children(&source, &update)?,
        SessionStatus::InProgress
    );
    assert_eq!(session.child_readiness(&first), Some(ChildReadiness::Ready));
    assert_eq!(
        session.child_readiness(&second),
        Some(ChildReadiness::Pending)
    );
    Ok(())
}

#[test]
fn duplicate_expected_scope_is_idempotent() -> Result<(), Box<dyn std::error::Error>> {
    let source = source(12)?;
    let parent = resource("bucket-duplicate-scope")?;
    let child = scope(&parent, "branch-duplicate")?;
    let mut session = new_session(source.clone(), &[child.clone(), child.clone()])?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.update_children(&source, &update)?,
        SessionStatus::InProgress
    );
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Ready));
    assert_eq!(
        session.accept_page(page(&source, None, None, &[], true, true))?,
        PageProgress::Complete { accepted_pages: 1 }
    );
    assert!(session.take_publication()?.is_some());
    session.acknowledge_publication()?;
    Ok(())
}

#[test]
fn continuation_page_count_mismatch_is_rejected_before_page_mutation()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(82)?;
    let wrong_page_count = Checkpoint::new(2, "wrong-page-count")?;
    let parent = resource("bucket-wrong-page-count")?;
    let child = scope(&parent, "branch-wrong-page-count")?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), std::slice::from_ref(&child))?;

    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&wrong_page_count),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::InvalidCursor)
    );
    assert_eq!(session.accepted_pages(), 0);
    assert_eq!(
        session.child_readiness(&child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&wrong_page_count),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::Blocked)
    );
    Ok(())
}

#[test]
fn snapshot_checkpoint_bytes_reject_truncation_trailing_and_forged_progress()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(89)?;
    let cursor = Checkpoint::new(1, "persisted-page-two")?;
    let mut session = new_session(source.clone(), &[])?;
    assert_eq!(
        session.accept_page(page(&source, None, Some(&cursor), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let persisted = session.checkpoint()?.to_bytes()?;
    let persisted_digest = checkpoint_digest(&persisted);
    let restored = SnapshotCheckpoint::decode(&persisted, &persisted_digest)?;
    let restored_bytes = restored.to_bytes()?;
    assert_eq!(restored_bytes, persisted);
    let mut restarted = SnapshotSession::restore(
        &SnapshotCheckpoint::decode(&restored_bytes, &checkpoint_digest(&restored_bytes))?,
        &source,
        ExpectedChildPlan::Complete(&[]),
    )?;
    assert_eq!(restarted.accepted_pages(), 1);
    assert_eq!(
        restarted.accept_page(page(&source, Some(&cursor), None, &[], true, true))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert!(matches!(
        restarted.take_publication()?,
        Some(publication) if publication.children().is_empty()
    ));
    let terminal = restarted.checkpoint()?.to_bytes()?;
    let mut forged_terminal = terminal.clone();
    let mut decoder = minicbor::Decoder::new(&forged_terminal);
    assert_eq!(decoder.array()?, Some(10));
    decoder.u8()?;
    for _ in 0..8 {
        decoder.skip()?;
    }
    assert_eq!(decoder.array()?, Some(4));
    decoder.skip()?;
    let retries_offset = decoder.position();
    assert_eq!(forged_terminal.get(retries_offset), Some(&MAX_PAGE_RETRIES));
    let Some(retries_remaining) = forged_terminal.get_mut(retries_offset) else {
        return Err("missing encoded retry count".into());
    };
    *retries_remaining = MAX_PAGE_RETRIES - 1;
    assert!(
        SnapshotCheckpoint::decode(&forged_terminal, &checkpoint_digest(&forged_terminal)).is_err()
    );

    let truncated = &persisted[..persisted.len() - 1];
    assert!(SnapshotCheckpoint::decode(truncated, &checkpoint_digest(truncated)).is_err());
    let mut trailing = persisted.clone();
    trailing.push(0);
    assert!(SnapshotCheckpoint::decode(&trailing, &checkpoint_digest(&trailing)).is_err());

    let mut forged = persisted;
    let mut next_decoder = minicbor::Decoder::new(&forged);
    assert_eq!(next_decoder.array()?, Some(10));
    next_decoder.u8()?;
    for _ in 0..8 {
        next_decoder.skip()?;
    }
    assert_eq!(next_decoder.array()?, Some(4));
    let accepted_pages_offset = next_decoder.position();
    assert_eq!(forged.get(accepted_pages_offset), Some(&1));
    let Some(accepted_pages) = forged.get_mut(accepted_pages_offset) else {
        return Err("missing encoded accepted page count".into());
    };
    *accepted_pages = 2;
    assert!(SnapshotCheckpoint::decode(&forged, &checkpoint_digest(&forged)).is_err());
    Ok(())
}

#[test]
fn committed_checkpoint_rejects_forged_readiness_without_matching_durable_digest()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(90)?;
    let parent = resource("bucket-forged-readiness")?;
    let child = scope(&parent, "branch-unverified")?;
    let children = [child.clone()];
    let mut session = new_session(source.clone(), &children)?;
    assert_eq!(
        session.accept_page(page(&source, None, None, &[], true, true))?,
        PageProgress::WaitingForChildren { accepted_pages: 1 }
    );

    let persisted = session.checkpoint()?.to_bytes()?;
    let durable_digest = checkpoint_digest(&persisted);
    let restored = SnapshotCheckpoint::decode(&persisted, &durable_digest)?;
    let mut restored_session =
        SnapshotSession::restore(&restored, &source, ExpectedChildPlan::Complete(&children))?;
    assert_eq!(restored_session.status(), SessionStatus::WaitingForChildren);
    assert_eq!(restored_session.take_publication()?, None);

    let mut forged = persisted;
    let mut decoder = minicbor::Decoder::new(&forged);
    assert_eq!(decoder.array()?, Some(10));
    decoder.u8()?;
    decoder.skip()?;
    assert_eq!(decoder.array()?, Some(1));
    assert_eq!(decoder.array()?, Some(2));
    decoder.skip()?;
    let readiness_offset = decoder.position();
    assert_eq!(decoder.u8()?, 0);
    let Some(readiness) = forged.get_mut(readiness_offset) else {
        return Err("missing encoded child readiness".into());
    };
    *readiness = 3;
    assert_eq!(
        SnapshotCheckpoint::decode(&forged, &durable_digest).err(),
        Some(SnapshotCheckpointCodecError::DigestMismatch)
    );
    Ok(())
}

#[test]
fn committed_checkpoint_restores_page_two_and_child_readiness()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(83)?;
    let checkpoint = Checkpoint::new(1, "page-two")?;
    let parent = resource("bucket-restarted-session")?;
    let first_child = scope(&parent, "branch-ready-before-restart")?;
    let second_child = scope(&parent, "branch-ready-after-restart")?;
    let children = [first_child.clone(), second_child.clone()];
    let first_update = [ChildUpdate {
        source: &source,
        child: &first_child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), &children)?;

    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&checkpoint),
            &first_update,
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let committed = persisted_checkpoint(&session)?;
    let mut restarted =
        SnapshotSession::restore(&committed, &source, ExpectedChildPlan::Complete(&children))?;

    assert_eq!(restarted.accepted_pages(), 1);
    assert_eq!(
        restarted.child_readiness(&first_child),
        Some(ChildReadiness::Ready)
    );
    assert_eq!(
        restarted.child_readiness(&second_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(restarted.take_publication()?, None);
    let second_update = [ChildUpdate {
        source: &source,
        child: &second_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        restarted.accept_page(page(
            &source,
            Some(&checkpoint),
            None,
            &second_update,
            true,
            true,
        ))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert!(restarted.take_publication()?.is_some_and(|publication| {
        publication
            .children()
            .iter()
            .copied()
            .eq([&second_child, &first_child])
    }));
    restarted.acknowledge_publication()?;
    assert_eq!(restarted.take_publication()?, None);
    Ok(())
}

#[test]
fn committed_checkpoint_rejects_source_and_child_scope_mismatches()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(84)?;
    let checkpoint = Checkpoint::new(1, "scope-check")?;
    let parent = resource("bucket-checkpoint-scope")?;
    let expected_child = scope(&parent, "branch-expected")?;
    let other_child = scope(&parent, "branch-other")?;
    let children = [expected_child.clone()];
    let mut session = new_session(source.clone(), &children)?;
    assert_eq!(
        session.accept_page(page(&source, None, Some(&checkpoint), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let committed = persisted_checkpoint(&session)?;

    assert_eq!(
        SnapshotSession::restore(
            &committed,
            &self::source(85)?,
            ExpectedChildPlan::Complete(&children),
        )
        .err(),
        Some(SnapshotError::SourceMismatch)
    );
    assert_eq!(
        SnapshotSession::restore(
            &committed,
            &source,
            ExpectedChildPlan::Complete(std::slice::from_ref(&other_child)),
        )
        .err(),
        Some(SnapshotError::ChildMismatch)
    );
    Ok(())
}

#[test]
fn committed_checkpoint_preserves_replay_history_and_blocks_stale_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(86)?;
    let parent = resource("bucket-checkpoint-replay")?;
    let first_child = scope(&parent, "branch-ready")?;
    let second_child = scope(&parent, "branch-rejected-replay")?;
    let children = [first_child.clone(), second_child.clone()];
    let first_cursor = Checkpoint::new(1, "replay-first")?;
    let second_cursor = Checkpoint::new(2, "replay-second")?;
    let repeated_cursor = Checkpoint::new(3, "replay-first")?;
    assert_eq!(first_cursor.digest, repeated_cursor.digest);
    let first_update = [ChildUpdate {
        source: &source,
        child: &first_child,
        evidence: ChildEvidence::Verified,
    }];
    let second_update = [ChildUpdate {
        source: &source,
        child: &second_child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), &children)?;
    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&first_cursor),
            &first_update,
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&first_cursor),
            Some(&second_cursor),
            &[],
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 2 }
    );
    let committed = persisted_checkpoint(&session)?;
    let mut restarted =
        SnapshotSession::restore(&committed, &source, ExpectedChildPlan::Complete(&children))?;

    assert_eq!(
        restarted.accept_page(page(
            &source,
            Some(&second_cursor),
            Some(&repeated_cursor),
            &second_update,
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(restarted.accepted_pages(), 2);
    assert_eq!(restarted.status(), SessionStatus::Incomplete);
    assert_eq!(
        restarted.child_readiness(&first_child),
        Some(ChildReadiness::Ready)
    );
    assert_eq!(
        restarted.child_readiness(&second_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(restarted.take_publication()?, None);
    Ok(())
}

#[test]
fn committed_checkpoint_reoffers_publication_after_unacknowledged_delivery()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(87)?;
    let parent = resource("bucket-checkpoint-ack")?;
    let child = scope(&parent, "branch-delivery")?;
    let children = [child.clone()];
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), &children)?;
    assert_eq!(
        session.accept_page(page(&source, None, None, &update, true, true))?,
        PageProgress::Complete { accepted_pages: 1 }
    );
    assert_eq!(
        session.acknowledge_publication(),
        Err(SnapshotError::PublicationNotPending)
    );
    assert!(session.take_publication()?.is_some());
    let delivered_but_unacknowledged = persisted_checkpoint(&session)?;
    let mut restarted = SnapshotSession::restore(
        &delivered_but_unacknowledged,
        &source,
        ExpectedChildPlan::Complete(&children),
    )?;

    assert!(restarted.take_publication()?.is_some());
    restarted.acknowledge_publication()?;
    assert_eq!(restarted.take_publication()?, None);
    let acknowledged = persisted_checkpoint(&restarted)?;
    let mut restored_acknowledged = SnapshotSession::restore(
        &acknowledged,
        &source,
        ExpectedChildPlan::Complete(&children),
    )?;
    assert!(restored_acknowledged.take_publication()?.is_none());
    Ok(())
}

fn restored_ack_page(
    source: &SourceObservationKey,
    children: &[ScopeKey],
) -> TestResult<(SnapshotSession, Checkpoint)> {
    let mut session = new_session(source.clone(), children)?;
    let first_cursor = Checkpoint::new(1, "ack-page-one")?;
    assert_eq!(
        session.accept_page(page(source, None, Some(&first_cursor), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let first_checkpoint = persisted_checkpoint(&session)?;
    let next_session = SnapshotSession::restore(
        &first_checkpoint,
        source,
        ExpectedChildPlan::Complete(children),
    )?;
    Ok((next_session, first_cursor))
}

#[test]
fn failed_acknowledgement_replays_checkpointed_publication_idempotently() -> TestResult {
    let source = source(88)?;
    let child = scope(&resource("bucket-ack-replay")?, "ack-replay")?;
    let children = [child.clone()];
    let (mut next_session, first_cursor) = restored_ack_page(&source, &children)?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        next_session.accept_page(page(
            &source,
            Some(&first_cursor),
            None,
            &update,
            true,
            true
        ))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert_eq!(
        next_session.acknowledge_publication(),
        Err(SnapshotError::PublicationNotPending)
    );
    let committed = persisted_checkpoint(&next_session)?;
    let mut retry_session =
        SnapshotSession::restore(&committed, &source, ExpectedChildPlan::Complete(&children))?;
    let mut queue = QualifiedScopeQueue::new(b"ais15-source-bound-replay", 4, 4)?;
    let publication = retry_session
        .take_publication()?
        .ok_or("publication missing")?;
    queue.publish(&publication)?;
    drop(publication);
    let unacknowledged = persisted_checkpoint(&retry_session)?;
    let checkpoint = queue.checkpoint()?;
    let mut restarted_session = SnapshotSession::restore(
        &unacknowledged,
        &source,
        ExpectedChildPlan::Complete(&children),
    )?;
    let mut resolved_queue = QualifiedScopeQueue::reopen(&mut restarted_session, checkpoint)?;
    assert_eq!(resolved_queue.scope_count(), 1);
    assert!(restarted_session.take_publication()?.is_none());
    let claim = resolved_queue
        .claim_child(&source, &child, 0, 50)?
        .ok_or("source child was not claimable")?;
    let committed_page = QualifiedPage::new(
        claim.lease,
        &source,
        QualifiedPageProgress {
            observed_at_ms: 1,
            next_token: None,
            continuation_digest: None,
            done: true,
            keep_ms: None,
        },
    )?;
    resolved_queue.commit(committed_page, Vec::new())?;
    assert_eq!(
        resolved_queue.outcome(&source, &child)?,
        Some(Outcome::Complete)
    );
    let mut replay = new_session(source.clone(), &children)?;
    replay.accept_page(page(&source, None, None, &update, true, true))?;
    let duplicate = replay
        .take_publication()?
        .ok_or("duplicate publication missing")?;
    resolved_queue.publish(&duplicate)?;
    assert_eq!(resolved_queue.scope_count(), 1);
    assert_eq!(
        resolved_queue.outcome(&source, &child)?,
        Some(Outcome::Complete)
    );
    Ok(())
}

#[test]
fn one_child_scope_under_distinct_sources_retains_distinct_work_mapping() -> TestResult {
    let source_a = source(501)?;
    let source_b = source(502)?;
    let child = scope(
        &resource("bucket-shared-native-child")?,
        "shared-child-branch",
    )?;
    let mut queue = QualifiedScopeQueue::new(b"ais15-source-queue", 2, 2)?;
    let mut session_a = completed_child_session(&source_a, &child)?;
    let mut session_b = completed_child_session(&source_b, &child)?;
    assert!(queue.publish_session(&mut session_a)?);
    assert!(queue.publish_session(&mut session_b)?);
    assert_eq!(queue.scope_count(), 2);
    let resolved_queue = QualifiedScopeQueue::restore(queue.checkpoint()?)?;
    assert_source_pair_claim_commit(resolved_queue, &source_a, &source_b, &child)?;
    assert_parent_encoding_and_context_mismatch_are_safe(source_a, child)?;
    Ok(())
}

fn completed_child_session(
    source: &SourceObservationKey,
    child: &ScopeKey,
) -> TestResult<SnapshotSession> {
    let mut session = new_session(source.clone(), std::slice::from_ref(child))?;
    let update = [ChildUpdate {
        source,
        child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(source, None, None, &update, true, true))?,
        PageProgress::Complete { accepted_pages: 1 }
    );
    Ok(session)
}

fn assert_source_pair_claim_commit(
    mut queue: QualifiedScopeQueue<'_>,
    source_a: &SourceObservationKey,
    source_b: &SourceObservationKey,
    child: &ScopeKey,
) -> TestResult {
    let claim_a = queue
        .claim_child(source_a, child, 0, 50)?
        .ok_or("source A child was not claimable")?;
    let claim_b = queue
        .claim_child(source_b, child, 0, 50)?
        .ok_or("source B child was not claimable")?;
    assert_eq!(
        QualifiedPage::new(
            claim_a.lease.clone(),
            source_b,
            QualifiedPageProgress {
                observed_at_ms: 1,
                next_token: None,
                continuation_digest: None,
                done: true,
                keep_ms: None,
            },
        )
        .err(),
        Some(SweepError::Stale)
    );
    let page_a = QualifiedPage::new(
        claim_a.lease,
        source_a,
        QualifiedPageProgress {
            observed_at_ms: 1,
            next_token: None,
            continuation_digest: None,
            done: true,
            keep_ms: None,
        },
    )?;
    let page_b = QualifiedPage::new(
        claim_b.lease,
        source_b,
        QualifiedPageProgress {
            observed_at_ms: 1,
            next_token: None,
            continuation_digest: None,
            done: true,
            keep_ms: None,
        },
    )?;
    queue.commit(page_a, Vec::new())?;
    queue.commit(page_b, Vec::new())?;
    assert_eq!(queue.outcome(source_a, child)?, Some(Outcome::Complete));
    assert_eq!(queue.outcome(source_b, child)?, Some(Outcome::Complete));
    let restored = QualifiedScopeQueue::restore(queue.checkpoint()?)?;
    assert_eq!(restored.outcome(source_a, child)?, Some(Outcome::Complete));
    assert_eq!(restored.outcome(source_b, child)?, Some(Outcome::Complete));
    Ok(())
}

fn assert_parent_encoding_and_context_mismatch_are_safe(
    source: SourceObservationKey,
    child: ScopeKey,
) -> TestResult {
    let base = ScopeKey::new(
        child.account().clone(),
        child.region().clone(),
        child.service().clone(),
        child.operation().clone(),
        None,
    )?
    .with_branch(child.branch().ok_or("child branch missing")?.to_owned())?;
    let parented = ScopeKey::new(
        child.account().clone(),
        child.region().clone(),
        child.service().clone(),
        child.operation().clone(),
        Some(resource("bucket-shared-native-child")?),
    )?
    .with_branch(child.branch().ok_or("child branch missing")?.to_owned())?;
    let context_a = base
        .clone()
        .with_context(inventory_core::record::ContentHash::from_bytes([7; 32]));
    let context_b = base
        .clone()
        .with_context(inventory_core::record::ContentHash::from_bytes([8; 32]));
    let context_mismatch = base
        .clone()
        .with_context(inventory_core::record::ContentHash::from_bytes([9; 32]));
    let children = [
        base.clone(),
        parented.clone(),
        context_a.clone(),
        context_b.clone(),
    ];
    let mut session = new_session(source.clone(), &children)?;
    let updates: Vec<_> = children
        .iter()
        .map(|item_child| ChildUpdate {
            source: &source,
            child: item_child,
            evidence: ChildEvidence::Verified,
        })
        .collect();
    session.accept_page(page(&source, None, None, &updates, true, true))?;
    let publication = session
        .take_publication()?
        .ok_or("missing parent/context publication")?;
    assert_context_publication_identities(
        &publication,
        &source,
        &base,
        &parented,
        &context_a,
        &context_b,
        &context_mismatch,
    )?;
    Ok(())
}

fn assert_context_publication_identities(
    publication: &ChildPublication<'_>,
    source: &SourceObservationKey,
    base: &ScopeKey,
    parented: &ScopeKey,
    context_a: &ScopeKey,
    context_b: &ScopeKey,
    context_mismatch: &ScopeKey,
) -> TestResult {
    let base_scope = Seed::for_publication(publication, base)?
        .identity
        .scope()
        .to_vec();
    let parent_scope = Seed::for_publication(publication, parented)?
        .identity
        .scope()
        .to_vec();
    let context_a_scope = Seed::for_publication(publication, context_a)?
        .identity
        .scope()
        .to_vec();
    let context_b_scope = Seed::for_publication(publication, context_b)?
        .identity
        .scope()
        .to_vec();
    let context_a_bytes = context_a
        .context()
        .ok_or("context A missing")?
        .as_bytes()
        .to_vec();
    let context_b_bytes = context_b
        .context()
        .ok_or("context B missing")?
        .as_bytes()
        .to_vec();
    assert_ne!(base_scope, parent_scope);
    assert_ne!(base_scope, context_a_scope);
    assert_ne!(base_scope, context_b_scope);
    assert_ne!(context_a_scope, context_b_scope);
    let native_a = inventory_engine::inventory::ownership_scope_bytes(context_a, &[])?;
    let native_b = inventory_engine::inventory::ownership_scope_bytes(context_b, &[])?;
    assert!(context_a_scope.ends_with(&context_a_bytes));
    assert!(context_b_scope.ends_with(&context_b_bytes));
    assert!(
        context_a_scope
            .windows(native_a.len())
            .any(|window| window == native_a)
    );
    assert!(
        context_b_scope
            .windows(native_b.len())
            .any(|window| window == native_b)
    );
    assert!(Seed::for_publication(publication, context_mismatch).is_err());
    assert_context_variants_survive_s13(
        publication,
        source.clone(),
        &base,
        &parented,
        &context_a,
        &context_b,
    )?;
    Ok(())
}

fn assert_context_variants_survive_s13(
    publication: &ChildPublication<'_>,
    source: SourceObservationKey,
    base: &ScopeKey,
    parented: &ScopeKey,
    context_a: &ScopeKey,
    context_b: &ScopeKey,
) -> TestResult {
    let mut queue = QualifiedScopeQueue::new(b"ais15-context-source-queue", 4, 4)?;
    queue.publish(publication)?;
    assert_eq!(queue.scope_count(), 4);
    let mut resolved_queue = QualifiedScopeQueue::restore(queue.checkpoint()?)?;
    assert_context_publication_outcomes(
        &mut resolved_queue,
        &source,
        base,
        parented,
        context_a,
        context_b,
    )?;
    let checkpoint = resolved_queue.checkpoint()?;
    let restored = QualifiedScopeQueue::restore(checkpoint)?;
    assert_context_completed_outcomes(&restored, &source, base, parented, context_a, context_b)
}

fn assert_context_publication_outcomes(
    queue: &mut QualifiedScopeQueue<'_>,
    source: &SourceObservationKey,
    base: &ScopeKey,
    parented: &ScopeKey,
    context_a: &ScopeKey,
    context_b: &ScopeKey,
) -> TestResult {
    for (label, child) in [
        ("base", base),
        ("parented", parented),
        ("context A", context_a),
        ("context B", context_b),
    ] {
        let claim = queue.claim_child(source, child, 0, 50)?.ok_or_else(|| {
            format!("{label} qualified context child was not independently claimable")
        })?;
        let page = QualifiedPage::new(
            claim.lease,
            source,
            QualifiedPageProgress {
                observed_at_ms: 1,
                next_token: None,
                continuation_digest: None,
                done: true,
                keep_ms: None,
            },
        )?;
        queue.commit(page, Vec::new())?;
        assert_eq!(queue.outcome(source, child)?, Some(Outcome::Complete));
    }
    Ok(())
}

fn assert_context_completed_outcomes(
    queue: &QualifiedScopeQueue<'_>,
    source: &SourceObservationKey,
    base: &ScopeKey,
    parented: &ScopeKey,
    context_a: &ScopeKey,
    context_b: &ScopeKey,
) -> TestResult {
    for (label, child) in [
        ("base", base),
        ("parented", parented),
        ("context A", context_a),
        ("context B", context_b),
    ] {
        if queue.outcome(source, child)? != Some(Outcome::Complete) {
            return Err(
                format!("{label} qualified context outcome did not survive restore").into(),
            );
        }
    }
    Ok(())
}

#[test]
fn same_source_and_child_publication_is_idempotent_in_local_queue() -> TestResult {
    let source = source(503)?;
    let child = scope(&resource("bucket-repeat-child")?, "repeat-branch")?;
    let mut queue = QualifiedScopeQueue::new(b"ais15-repeat-source", 1, 1)?;
    let mut first = completed_child_session(&source, &child)?;
    let mut repeated = completed_child_session(&source, &child)?;
    assert!(queue.publish_session(&mut first)?);
    let retained_bytes = queue.logical_bytes();
    assert!(queue.publish_session(&mut repeated)?);
    assert_eq!(queue.scope_count(), 1);
    assert_eq!(queue.logical_bytes(), retained_bytes);
    assert_eq!(queue.outcome(&source, &child)?, None);
    Ok(())
}

fn accept_duplicate_child_page(
    session: &mut SnapshotSession,
    source: &SourceObservationKey,
    first_child: &ScopeKey,
    second_child: &ScopeKey,
    checkpoint: &Checkpoint,
) -> TestResult {
    let duplicate_updates = [
        ChildUpdate {
            source,
            child: first_child,
            evidence: ChildEvidence::Verified,
        },
        ChildUpdate {
            source,
            child: first_child,
            evidence: ChildEvidence::Verified,
        },
    ];
    assert_eq!(session.status(), SessionStatus::InProgress);
    assert_eq!(
        session.child_readiness(first_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(
        session.accept_page(page(
            source,
            None,
            Some(checkpoint),
            &duplicate_updates,
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(
        session.child_readiness(first_child),
        Some(ChildReadiness::Ready)
    );
    assert_eq!(
        session.child_readiness(second_child),
        Some(ChildReadiness::Pending)
    );
    assert!(session.take_publication()?.is_none());
    Ok(())
}

fn publish_and_complete_both_children(
    session: &mut SnapshotSession,
    source: &SourceObservationKey,
    first_child: &ScopeKey,
    second_child: &ScopeKey,
) -> TestResult {
    let mut queue = QualifiedScopeQueue::new(b"ais15-two-page-publish", 2, 2)?;
    assert!(queue.publish_session(session)?);
    assert_eq!(queue.scope_count(), 2);
    assert_eq!(queue.outcome(source, first_child)?, None);
    assert_eq!(queue.outcome(source, second_child)?, None);
    assert_eq!(
        session.acknowledge_publication(),
        Err(SnapshotError::PublicationNotPending)
    );
    assert_eq!(session.accepted_pages(), 2);
    assert_eq!(session.status(), SessionStatus::Complete);
    assert!(session.take_publication()?.is_none());
    for child in [first_child, second_child] {
        let claim = queue
            .claim_child(source, child, 0, 50)?
            .ok_or("published child was not claimable")?;
        let completion = QualifiedPage::new(
            claim.lease,
            source,
            QualifiedPageProgress {
                observed_at_ms: 1,
                next_token: None,
                continuation_digest: None,
                done: true,
                keep_ms: None,
            },
        )?;
        queue.commit(completion, Vec::new())?;
        assert_eq!(queue.outcome(source, child)?, Some(Outcome::Complete));
    }
    Ok(())
}

#[test]
fn two_pages_and_duplicate_child_observation_complete_once()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(1)?;
    let checkpoint = Checkpoint::new(1, "page-2")?;
    let parent = resource("bucket-parent")?;
    let first_child = scope(&parent, "branch-a")?;
    let second_child = scope(&parent, "branch-b")?;
    let expected = [
        second_child.clone(),
        first_child.clone(),
        first_child.clone(),
    ];
    let mut session = new_session(source.clone(), &expected)?;
    accept_duplicate_child_page(
        &mut session,
        &source,
        &first_child,
        &second_child,
        &checkpoint,
    )?;
    let second_updates = [ChildUpdate {
        source: &source,
        child: &second_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint),
            None,
            &second_updates,
            true,
            true,
        ))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert_eq!(session.status(), SessionStatus::Complete);
    publish_and_complete_both_children(&mut session, &source, &first_child, &second_child)?;
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint),
            None,
            &second_updates,
            true,
            true,
        )),
        Err(SnapshotError::AlreadyFinished)
    );
    assert_eq!(session.status(), SessionStatus::Complete);
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint),
            Some(&checkpoint),
            &[],
            true,
            false,
        )),
        Err(SnapshotError::AlreadyFinished)
    );
    assert_eq!(session.status(), SessionStatus::Complete);
    assert!(session.take_publication()?.is_none());
    Ok(())
}

#[test]
fn three_page_session_recovers_nonterminal_page_c_and_publishes_once() -> TestResult {
    let source = source(3)?;
    let checkpoint_a = Checkpoint::new(1, "page-b")?;
    let checkpoint_b = Checkpoint::new(2, "page-c")?;
    let parent = resource("bucket-three-page-recovery")?;
    let first_child = scope(&parent, "branch-a")?;
    let second_child = scope(&parent, "branch-b")?;
    let expected = [first_child.clone(), second_child.clone()];
    let mut session = new_session(source.clone(), &expected)?;
    let first_update = [ChildUpdate {
        source: &source,
        child: &first_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&checkpoint_a),
            &first_update,
            true,
            false
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let second_update = [ChildUpdate {
        source: &source,
        child: &second_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint_a),
            Some(&checkpoint_b),
            &second_update,
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 2 }
    );
    let persisted = persisted_checkpoint(&session)?;
    let mut restarted =
        SnapshotSession::restore(&persisted, &source, ExpectedChildPlan::Complete(&expected))?;
    assert_eq!(
        restarted.current_cursor(),
        Some(checkpoint_b.bytes.as_slice())
    );
    assert_eq!(
        restarted.current_continuation_digest(),
        Some(checkpoint_b.digest)
    );
    assert_eq!(
        restarted.accept_page(page(&source, Some(&checkpoint_b), None, &[], true, true))?,
        PageProgress::Complete { accepted_pages: 3 }
    );
    let mut queue = QualifiedScopeQueue::new(b"ais15-three-page-publish", 2, 3)?;
    assert!(queue.publish_session(&mut restarted)?);
    for child in [&first_child, &second_child] {
        let claim = queue
            .claim_child(&source, child, 0, 50)?
            .ok_or("published child was not claimable")?;
        let completion = QualifiedPage::new(
            claim.lease,
            &source,
            QualifiedPageProgress {
                observed_at_ms: 1,
                next_token: None,
                continuation_digest: None,
                done: true,
                keep_ms: None,
            },
        )?;
        queue.commit(completion, Vec::new())?;
        assert_eq!(queue.outcome(&source, child)?, Some(Outcome::Complete));
    }
    assert_eq!(restarted.status(), SessionStatus::Complete);
    assert!(restarted.take_publication()?.is_none());
    Ok(())
}

#[test]
fn cursor_loop_after_a_valid_page_cannot_publish_success() -> Result<(), Box<dyn std::error::Error>>
{
    let source = source(2)?;
    let checkpoint = Checkpoint::new(1, "cursor-a")?;
    let parent = resource("bucket-cursor-loop-parent")?;
    let child = scope(&parent, "branch-cursor-loop")?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), &[child.clone()])?;
    assert_eq!(
        session.accept_page(page(&source, None, Some(&checkpoint), &update, true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Ready));
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint),
            Some(&checkpoint),
            &[],
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert_eq!(session.child_readiness(&child), Some(ChildReadiness::Ready));
    assert_eq!(session.accepted_pages(), 1);
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(&source, Some(&checkpoint), None, &[], true, true,)),
        Err(SnapshotError::Blocked)
    );
    assert!(session.take_publication()?.is_none());
    Ok(())
}

#[test]
fn empty_sweep_token_checkpoint_is_rejected_without_partial_progress()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(74)?;
    let valid_checkpoint = Checkpoint::new(1, "valid-token")?;
    let empty_token_checkpoint = Checkpoint::new(2, "")?;
    let parent = resource("bucket-empty-token")?;
    let child = scope(&parent, "branch-empty-token")?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    let mut session = new_session(source.clone(), std::slice::from_ref(&child))?;

    assert_eq!(
        session.accept_page(page(
            &source,
            None,
            Some(&valid_checkpoint),
            &[],
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&valid_checkpoint),
            Some(&empty_token_checkpoint),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::InvalidCursor)
    );
    assert_eq!(session.accepted_pages(), 1);
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert_eq!(
        session.child_readiness(&child),
        Some(ChildReadiness::Pending)
    );
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&valid_checkpoint),
            None,
            &update,
            true,
            true,
        )),
        Err(SnapshotError::Blocked)
    );
    assert!(session.take_publication()?.is_none());
    Ok(())
}

#[test]
fn non_field_one_integer_and_boolean_tokens_are_valid_checkpoints()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(75)?;
    let integer_checkpoint = Checkpoint::with_request(
        1,
        Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(3)?),
                Value::Int(0),
            )])),
        )])),
    )?;
    let boolean_checkpoint = Checkpoint::with_request(
        1,
        Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(9)?),
            Value::Bool(false),
        )])),
    )?;

    for checkpoint in [&integer_checkpoint, &boolean_checkpoint] {
        let mut session = new_session(source.clone(), &[])?;
        assert_eq!(
            session.accept_page(page(&source, None, Some(checkpoint), &[], true, false))?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        assert_eq!(
            session.accept_page(page(&source, Some(checkpoint), None, &[], true, true,))?,
            PageProgress::Complete { accepted_pages: 2 }
        );
        let publication = session.take_publication()?;
        assert!(matches!(
            publication,
            Some(present_publication) if present_publication.children().is_empty()
        ));
        session.acknowledge_publication()?;
    }
    Ok(())
}

fn restored_integer_page(
    source: &SourceObservationKey,
    child: &ScopeKey,
    plan: &PagePlan,
    integer_checkpoint: &Checkpoint,
) -> TestResult<SnapshotSession> {
    let mut positive =
        SnapshotSession::new_with_page_plan(source.clone(), std::slice::from_ref(child), plan)?;
    assert_eq!(
        positive.accept_page(page(
            source,
            None,
            Some(integer_checkpoint),
            &[],
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    let persisted = persisted_checkpoint(&positive)?;
    let next_positive = SnapshotSession::restore(
        &persisted,
        source,
        ExpectedChildPlan::Complete(std::slice::from_ref(child)),
    )?;
    Ok(next_positive)
}

#[test]
fn planned_integer_token_rejects_same_spelling_text_without_advancing_or_publishing()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(81)?;
    let parent = resource("bucket-planned-integer-token")?;
    let child = scope(&parent, "branch-planned-integer-token")?;
    let plan = planned_page_plan(TokenType::Integer)?;
    let integer_checkpoint = planned_checkpoint(1, Value::Int(7))?;
    let text_checkpoint = planned_checkpoint(2, Value::Text("7".to_owned()))?;
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];

    let mut next_positive = restored_integer_page(&source, &child, &plan, &integer_checkpoint)?;
    assert_eq!(
        next_positive.accept_page(page(
            &source,
            Some(&integer_checkpoint),
            None,
            &update,
            true,
            true,
        ))?,
        PageProgress::Complete { accepted_pages: 2 }
    );
    assert!(next_positive.take_publication()?.is_some());
    next_positive.acknowledge_publication()?;

    let mut next_negative = restored_integer_page(&source, &child, &plan, &integer_checkpoint)?;
    assert_eq!(next_negative.take_publication()?, None);
    assert_eq!(
        next_negative.accept_page(page(
            &source,
            Some(&integer_checkpoint),
            Some(&text_checkpoint),
            &update,
            true,
            false,
        )),
        Err(SnapshotError::InvalidCursor)
    );
    assert_eq!(next_negative.accepted_pages(), 1);
    assert_eq!(next_negative.status(), SessionStatus::Incomplete);
    assert_eq!(
        next_negative.child_readiness(&child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(next_negative.take_publication()?, None);
    assert_eq!(
        next_negative.accept_page(page(
            &source,
            Some(&integer_checkpoint),
            None,
            &update,
            true,
            true,
        )),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(next_negative.accepted_pages(), 1);
    assert_eq!(next_negative.take_publication()?, None);
    Ok(())
}

fn assert_immediate_cursor_loop(resolved_child: &ScopeKey) -> TestResult {
    let loop_source = self::source(72)?;
    let checkpoint = Checkpoint::new(1, "loop-token")?;
    let mut loop_session = new_session(loop_source.clone(), std::slice::from_ref(resolved_child))?;
    loop_session.accept_page(page(
        &loop_source,
        None,
        Some(&checkpoint),
        &[],
        true,
        false,
    ))?;
    let rejected_update = [ChildUpdate {
        source: &loop_source,
        child: resolved_child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        loop_session.accept_page(page(
            &loop_source,
            Some(&checkpoint),
            Some(&checkpoint),
            &rejected_update,
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(
        loop_session.child_readiness(resolved_child),
        Some(ChildReadiness::Pending)
    );
    assert_eq!(loop_session.status(), SessionStatus::Incomplete);
    assert_eq!(loop_session.take_publication()?, None);
    Ok(())
}

fn assert_finished_then_loop_rejected() -> TestResult {
    let valid_source = self::source(71)?;
    let unexpected = Checkpoint::new(1, "unexpected")?;
    let resolved_parent = resource("bucket-valid-then-loop")?;
    let resolved_child = scope(&resolved_parent, "branch-valid-then-loop")?;
    let mut sequential = new_session(valid_source.clone(), std::slice::from_ref(&resolved_child))?;
    let completion_update = [ChildUpdate {
        source: &valid_source,
        child: &resolved_child,
        evidence: ChildEvidence::Verified,
    }];
    let accepted = sequential.accept_page(page(
        &valid_source,
        None,
        None,
        &completion_update,
        true,
        true,
    ))?;
    assert_eq!(accepted, PageProgress::Complete { accepted_pages: 1 });
    assert!(sequential.take_publication()?.is_some());
    sequential.acknowledge_publication()?;
    assert_eq!(
        sequential.accept_page(page(
            &valid_source,
            None,
            Some(&unexpected),
            &[],
            true,
            false,
        )),
        Err(SnapshotError::AlreadyFinished)
    );
    assert_eq!(sequential.status(), SessionStatus::Complete);
    assert_eq!(sequential.take_publication()?, None);
    assert_immediate_cursor_loop(&resolved_child)?;
    Ok(())
}

#[test]
fn different_checkpoints_with_repeated_continuation_digest_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(7)?;
    let parent = resource("bucket-loop-parent")?;
    let child = scope(&parent, "branch-loop")?;
    let expected = [child.clone()];
    let checkpoint_a = Checkpoint::new(1, "request-token-a")?;
    let checkpoint_b = Checkpoint::new(2, "request-token-b")?;
    let checkpoint_c = Checkpoint::new(3, "request-token-a")?;
    assert_ne!(checkpoint_a.bytes, checkpoint_c.bytes);
    assert_eq!(checkpoint_a.digest, checkpoint_c.digest);
    let mut session = new_session(source.clone(), &expected)?;
    assert_eq!(
        session.accept_page(page(&source, None, Some(&checkpoint_a), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint_a),
            Some(&checkpoint_b),
            &[],
            true,
            false,
        ))?,
        PageProgress::Advanced { accepted_pages: 2 }
    );
    assert_eq!(
        session.accept_page(page(
            &source,
            Some(&checkpoint_b),
            Some(&checkpoint_c),
            &[ChildUpdate {
                source: &source,
                child: &child,
                evidence: ChildEvidence::Verified,
            }],
            true,
            false,
        )),
        Err(SnapshotError::CursorLoop)
    );
    assert_eq!(session.accepted_pages(), 2);
    assert_eq!(session.status(), SessionStatus::Incomplete);
    assert_eq!(
        session.child_readiness(&child),
        Some(ChildReadiness::Pending)
    );
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(&source, Some(&checkpoint_b), None, &[], true, true)),
        Err(SnapshotError::Blocked)
    );
    assert!(session.take_publication()?.is_none());
    assert_finished_then_loop_rejected()?;
    Ok(())
}

#[test]
fn identical_checkpoint_with_a_different_digest_cannot_publish()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(73)?;
    let child = scope(source.resource(), "branch-mismatched-digest")?;
    let checkpoint = Checkpoint::new(1, "request-a")?;
    let other = Checkpoint::new(1, "request-b")?;
    assert_ne!(checkpoint.digest, other.digest);
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    for mismatch_is_next in [false, true] {
        let mut session = new_session(source.clone(), std::slice::from_ref(&child))?;
        assert_eq!(
            session.accept_page(page(&source, None, Some(&checkpoint), &[], true, false))?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        let final_page = || page(&source, Some(&checkpoint), None, &update, true, true);
        let (bad_page, expected) = if mismatch_is_next {
            (
                SourcePage {
                    next_continuation_digest: Some(other.digest),
                    ..page(
                        &source,
                        Some(&checkpoint),
                        Some(&checkpoint),
                        &update,
                        true,
                        false,
                    )
                },
                SnapshotError::InvalidCursor,
            )
        } else {
            (
                SourcePage {
                    continuation_digest: Some(other.digest),
                    ..final_page()
                },
                SnapshotError::CursorMismatch,
            )
        };
        assert_eq!(session.accept_page(bad_page), Err(expected));
        assert_eq!(session.accepted_pages(), 1);
        assert_eq!(
            session.child_readiness(&child),
            Some(ChildReadiness::Pending)
        );
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert!(session.take_publication()?.is_none());
        assert_eq!(
            session.accept_page(final_page()),
            Err(SnapshotError::Blocked)
        );
        assert!(session.take_publication()?.is_none());
    }
    Ok(())
}

#[test]
fn late_child_readiness_is_published_once() -> Result<(), Box<dyn std::error::Error>> {
    let source = source(8)?;
    let parent = resource("bucket-late-parent")?;
    let child = scope(&parent, "branch-late")?;
    let mut session = new_session(source.clone(), std::slice::from_ref(&child))?;
    assert_eq!(
        session.accept_page(page(&source, None, None, &[], true, true))?,
        PageProgress::WaitingForChildren { accepted_pages: 1 }
    );
    assert!(session.take_publication()?.is_none());
    assert_eq!(
        session.accept_page(page(&source, None, None, &[], true, true)),
        Err(SnapshotError::AlreadyFinished)
    );
    assert_eq!(session.status(), SessionStatus::WaitingForChildren);
    let update = [ChildUpdate {
        source: &source,
        child: &child,
        evidence: ChildEvidence::Verified,
    }];
    assert_eq!(
        session.update_children(&source, &update)?,
        SessionStatus::Complete
    );
    assert!(session.take_publication()?.is_some());
    session.acknowledge_publication()?;
    assert!(session.take_publication()?.is_none());
    Ok(())
}

#[test]
fn retry_budget_is_bounded_and_a_valid_retry_advances() -> Result<(), Box<dyn std::error::Error>> {
    let source = source(3)?;
    let checkpoint = Checkpoint::new(1, "retry")?;
    let mut valid_retry = new_session(source.clone(), &[])?;
    assert_eq!(
        valid_retry.accept_page(page(&source, None, Some(&checkpoint), &[], false, false))?,
        PageProgress::Retry {
            retries_remaining: MAX_PAGE_RETRIES
                .checked_sub(1)
                .ok_or("empty retry budget")?,
        }
    );
    assert_eq!(
        valid_retry.accept_page(page(&source, None, Some(&checkpoint), &[], true, false))?,
        PageProgress::Advanced { accepted_pages: 1 }
    );
    assert_eq!(valid_retry.retries_remaining(), MAX_PAGE_RETRIES);

    let mut session = new_session(source.clone(), &[])?;
    for remaining in (0..MAX_PAGE_RETRIES).rev() {
        assert_eq!(
            session.accept_page(page(&source, None, Some(&checkpoint), &[], false, false))?,
            PageProgress::Retry {
                retries_remaining: remaining,
            }
        );
        assert_eq!(session.accepted_pages(), 0);
    }
    let consumed = persisted_checkpoint(&session)?;
    let mut restarted =
        SnapshotSession::restore(&consumed, &source, ExpectedChildPlan::Complete(&[]))?;
    assert_eq!(restarted.retries_remaining(), 0);
    assert_eq!(
        restarted.accept_page(page(&source, None, Some(&checkpoint), &[], false, false)),
        Err(SnapshotError::RetryExhausted)
    );
    assert_eq!(restarted.accepted_pages(), 0);
    assert_eq!(restarted.status(), SessionStatus::Incomplete);
    assert_eq!(restarted.take_publication()?, None);
    assert_eq!(
        restarted.accept_page(page(&source, None, Some(&checkpoint), &[], true, false)),
        Err(SnapshotError::Blocked)
    );
    assert_eq!(restarted.take_publication()?, None);
    Ok(())
}

#[test]
fn exact_request_limit_is_admitted_but_oversized_request_or_checkpoint_is_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(4)?;
    let exact_request = Checkpoint::new(1, "a".repeat(64_995))?;
    let mut invalid = Checkpoint::new(2, "b".repeat(64_996))?;
    let overlong = MAX_CONTINUATION_BYTES
        .checked_add(1)
        .ok_or("cursor bound overflow")?;
    for len in [invalid.bytes.len(), MAX_CONTINUATION_BYTES, overlong] {
        invalid.bytes.resize(len, 0);
        let mut cursor_session = new_session(source.clone(), &[])?;
        assert_eq!(
            cursor_session.accept_page(page(
                &source,
                None,
                Some(&exact_request),
                &[],
                true,
                false,
            ))?,
            PageProgress::Advanced { accepted_pages: 1 }
        );
        assert_eq!(
            cursor_session.accept_page(page(
                &source,
                Some(&exact_request),
                Some(&invalid),
                &[],
                true,
                false,
            )),
            Err(SnapshotError::InvalidCursor)
        );
        assert_eq!(cursor_session.accepted_pages(), 1);
        assert_eq!(cursor_session.status(), SessionStatus::Incomplete);
        assert_eq!(cursor_session.take_publication()?, None);
    }
    Ok(())
}

#[test]
fn exact_page_limit_is_admitted_but_requires_a_terminal_page()
-> Result<(), Box<dyn std::error::Error>> {
    let source = source(4)?;
    let mut pages = new_session(source.clone(), &[])?;
    let mut cursor = None;
    let preceding_pages = MAX_ACCEPTED_PAGES
        .checked_sub(1)
        .ok_or("empty page bound")?;
    for page_number in 1..=preceding_pages {
        let next = Checkpoint::new(u32::try_from(page_number)?, page_number.to_string())?;
        let result = pages.accept_page(page(
            &source,
            cursor.as_ref(),
            Some(&next),
            &[],
            true,
            false,
        ))?;
        assert_eq!(
            result,
            PageProgress::Advanced {
                accepted_pages: page_number,
            }
        );
        cursor = Some(next);
    }
    let current = cursor.as_ref().ok_or("missing continuation")?;
    let last = Checkpoint::new(u32::try_from(MAX_ACCEPTED_PAGES)?, "last")?;
    assert_eq!(
        pages.accept_page(page(&source, Some(current), Some(&last), &[], true, false)),
        Err(SnapshotError::PageLimit)
    );
    assert_eq!(pages.accepted_pages(), preceding_pages);
    assert_eq!(pages.status(), SessionStatus::Incomplete);
    assert_eq!(pages.take_publication()?, None);
    assert_eq!(pages.status(), SessionStatus::Incomplete);
    assert_eq!(pages.take_publication()?, None);

    let mut final_page = new_session(source.clone(), &[])?;
    let mut next_cursor_2 = None;
    for page_number in 1..=preceding_pages {
        let next = Checkpoint::new(u32::try_from(page_number)?, page_number.to_string())?;
        final_page.accept_page(page(
            &source,
            next_cursor_2.as_ref(),
            Some(&next),
            &[],
            true,
            false,
        ))?;
        next_cursor_2 = Some(next);
    }
    assert_eq!(
        final_page.accept_page(page(&source, next_cursor_2.as_ref(), None, &[], true, true))?,
        PageProgress::Complete {
            accepted_pages: MAX_ACCEPTED_PAGES,
        }
    );
    assert!(matches!(
        final_page.take_publication()?,
        Some(publication) if publication.children().is_empty()
    ));
    final_page.acknowledge_publication()?;
    Ok(())
}

#[test]
fn source_observation_key_mismatch_rejects_child_evidence() -> Result<(), Box<dyn std::error::Error>>
{
    let other_source = source(6)?;
    let source = source(5)?;
    let parent = resource("bucket-c")?;
    let children = [scope(&parent, "branch-a")?, scope(&parent, "branch-b")?];
    let [first, second] = &children;
    let updates = [
        ChildUpdate {
            source: &source,
            child: first,
            evidence: ChildEvidence::Verified,
        },
        ChildUpdate {
            source: &other_source,
            child: second,
            evidence: ChildEvidence::Verified,
        },
    ];
    for on_page in [false, true] {
        let mut session = new_session(source.clone(), &children)?;
        if on_page {
            assert_eq!(
                session.accept_page(page(&source, None, None, &updates, true, true)),
                Err(SnapshotError::ChildMismatch)
            );
        } else {
            assert_eq!(
                session.update_children(&source, &updates),
                Err(SnapshotError::ChildMismatch)
            );
        }
        for child in &children {
            assert_eq!(
                session.child_readiness(child),
                Some(ChildReadiness::Pending),
                "child {child:?}, on_page={on_page}"
            );
        }
        assert_eq!(session.accepted_pages(), 0);
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert!(session.take_publication()?.is_none());
    }
    Ok(())
}

#[test]
fn adjacent_child_updates_are_rejected_atomically() -> Result<(), Box<dyn std::error::Error>> {
    let source_key = source(76)?;
    let other_source = source(77)?;
    let parent = resource("bucket-atomic-child-batch")?;
    let children = [
        scope(&parent, "branch-valid-first")?,
        scope(&parent, "branch-invalid-second")?,
    ];
    let updates = [
        ChildUpdate {
            source: &source_key,
            child: &children[0],
            evidence: ChildEvidence::Verified,
        },
        ChildUpdate {
            source: &other_source,
            child: &children[1],
            evidence: ChildEvidence::Verified,
        },
    ];

    for on_page in [false, true] {
        let mut session = new_session(source_key.clone(), &children)?;
        let result = if on_page {
            session
                .accept_page(page(&source_key, None, None, &updates, true, true))
                .map(|_| ())
        } else {
            session.update_children(&source_key, &updates).map(|_| ())
        };
        assert_eq!(result, Err(SnapshotError::ChildMismatch));
        for child in &children {
            assert_eq!(
                session.child_readiness(child),
                Some(ChildReadiness::Pending)
            );
        }
        assert_eq!(session.accepted_pages(), 0);
        assert_eq!(session.status(), SessionStatus::Incomplete);
        assert!(session.take_publication()?.is_none());
    }
    Ok(())
}

proptest! {
    #[test]
    fn verified_children_complete_but_unknown_or_partial_never_do(
        first_code in 0u8..3,
        second_code in 0u8..3,
        duplicate in any::<bool>(),
        reverse_updates in any::<bool>(),
    ) {
        let source = source(10).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parent = resource("bucket-prop-parent").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first_child = scope(&parent, "branch-a").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let second_child = scope(&parent, "branch-b").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let mut session = new_session(source.clone(), &[first_child.clone(), second_child.clone()])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let evidence = |code| match code {
            0 => ChildEvidence::Unknown,
            1 => ChildEvidence::Partial,
            _ => ChildEvidence::Verified,
        };
        let first_verified = first_code == 2;
        let second_verified = second_code == 2;
        let first = || ChildUpdate {
            source: &source,
            child: &first_child,
            evidence: evidence(first_code),
        };
        let second = || ChildUpdate {
            source: &source,
            child: &second_child,
            evidence: evidence(second_code),
        };
        let updates = if reverse_updates { [second(), first()] } else { [first(), second()] };
        let repeated = if reverse_updates { [second(), second()] } else { [first(), first()] };
        let first_updates = if duplicate {
            repeated.as_slice()
        } else {
            updates.get(..1).ok_or_else(|| TestCaseError::fail("missing first update"))?
        };
        let checkpoint = Checkpoint::new(1, "next")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first_page = session.accept_page(page(&source, None, Some(&checkpoint), first_updates, true, false));
        prop_assert_eq!(first_page, Ok(PageProgress::Advanced { accepted_pages: 1 }));
        let second_page = session.accept_page(page(&source, Some(&checkpoint), None, &updates, true, true));
        if first_verified && second_verified {
            prop_assert_eq!(second_page, Ok(PageProgress::Complete { accepted_pages: 2 }));
            prop_assert_eq!(session.status(), SessionStatus::Complete);
            let publication = session.take_publication();
            let mut expected_publication = vec![&first_child, &second_child];
            expected_publication.sort_unstable();
            let actual_publication = publication.as_ref().ok().and_then(Option::as_ref);
            prop_assert_eq!(
                actual_publication.map(|item_publication| item_publication.children()),
                Some(expected_publication.as_slice())
            );
            prop_assert_eq!(session.acknowledge_publication(), Ok(()));
            prop_assert_eq!(session.take_publication(), Ok(None));
        } else {
            prop_assert_eq!(second_page, Ok(PageProgress::WaitingForChildren { accepted_pages: 2 }));
            prop_assert_eq!(session.status(), SessionStatus::WaitingForChildren);
            prop_assert_eq!(session.take_publication(), Ok(None));
        }
        prop_assert_eq!(session.accepted_pages(), 2);
    }
}

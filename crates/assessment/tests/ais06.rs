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

use inventory_assessment::snapshot::s06::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, EdgeRetirement, ParentLink,
    RecordOutcome, ResourceScope, ScopeMember, SweepEvidence, SweepOutcome,
};
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

#[path = "ais06/cuts.rs"]
mod cuts;
#[path = "ais06/restore.rs"]
mod restore;
#[path = "ais06/wire.rs"]
mod wire;

const FOREIGN_CHILD: &[u8] =
    b"\0\0\0\x0c123456789013\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";

const ROOT_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
const CHILD_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";
const EMPTY_COMPLETE_V6: &[u8] = &[
    0x85, 0x06, 0x00, 0x81, 0x84, 0x58, 0x29, 0x00, 0x00, 0x00, 0x0c, b'1', b'2', b'3', b'4', b'5',
    b'6', b'7', b'8', b'9', b'0', b'1', b'2', 0x00, 0x00, 0x00, 0x06, b'g', b'l', b'o', b'b', b'a',
    b'l', 0x00, 0x00, 0x00, 0x02, b's', b'3', 0x00, 0x00, 0x00, 0x04, b'L', b'i', b's', b't', 0x00,
    0x81, 0x87, 0x62, b's', b'1', 0x00, 0xf5, 0x81, 0x61, b'p', 0x11, 0x11, 0x01, 0x80, 0x80, 0x80,
    0x80,
];

fn complete_sweep(
    sequence: u64,
    id: &'static str,
    prefixes: Vec<&'static str>,
) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id: id,
        sequence,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: prefixes,
        generation: 17,
        authority_generation: 17,
    }
}

fn failed_sweep(sequence: u64, id: &'static str) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id: id,
        sequence,
        outcome: RecordOutcome::Failed,
        authority_complete: false,
        selected_prefixes: Vec::new(),
        generation: 18,
        authority_generation: 17,
    }
}

fn fixture() -> Result<AuthoritySnapshot<'static>, AuthorityCodecError> {
    let observed = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    let missed = SweepEvidence {
        observed_sweep: "complete-previous",
        completed_sweeps: vec!["first-miss"],
        missing_complete: 1,
    };
    let snapshot = AuthoritySnapshot {
        resource_count: 3,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![
                    complete_sweep(1, "complete-previous", vec!["arn:aws:s3:::bucket/"]),
                    failed_sweep(2, "failed-current"),
                    complete_sweep(3, "first-miss", vec!["arn:aws:s3:::bucket/"]),
                ],
                retired_members: Vec::new(),
                members: vec![
                    ScopeMember {
                        child_scope: 1,
                        member_id: "seen",
                        activated_sweep: "failed-current",
                        evidence: observed.clone(),
                    },
                    ScopeMember {
                        child_scope: 1,
                        member_id: "missed",
                        activated_sweep: "complete-previous",
                        evidence: missed.clone(),
                    },
                ],
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![
                    SweepOutcome {
                        sweep_id: "complete-previous",
                        sequence: 1,
                        outcome: RecordOutcome::Partial,
                        authority_complete: false,
                        selected_prefixes: vec!["arn:aws:ec2:::"],
                        generation: 18,
                        authority_generation: 17,
                    },
                    failed_sweep(2, "failed-current"),
                    failed_sweep(4, "z-observed"),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![
            ResourceScope {
                scope: 0,
                resource: 0,
                last_seen: 15,
                evidence: observed,
                edge_retirement: None,
                parent_identity: None,
            },
            ResourceScope {
                scope: 0,
                resource: 1,
                last_seen: 17,
                evidence: missed,
                edge_retirement: None,
                parent_identity: None,
            },
        ],
    };
    snapshot.validate()?;
    Ok(snapshot)
}

fn fixture_bytes() -> Result<Vec<u8>, AuthorityCodecError> {
    fixture()?.encode()
}

fn require(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(IoError::new(ErrorKind::InvalidData, message).into())
    }
}

#[test]
fn independently_encoded_v6_empty_completion_rejects_legacy_wire() -> Result<(), Box<dyn Error>> {
    let snapshot = AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: ROOT_KEY,
            sweeps: vec![complete_sweep(1, "s1", vec!["p"])],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    assert_eq!(snapshot.encode()?, EMPTY_COMPLETE_V6);
    assert_eq!(AuthoritySnapshot::decode(EMPTY_COMPLETE_V6)?, snapshot);
    let mut legacy = EMPTY_COMPLETE_V6.to_vec();
    legacy[1] = 5;
    assert_eq!(
        AuthoritySnapshot::decode(&legacy),
        Err(AuthorityCodecError::Invalid("unsupported version"))
    );
    Ok(())
}

#[test]
fn activation_must_not_follow_the_last_observation() -> Result<(), Box<dyn Error>> {
    let mut snapshot = fixture()?;
    snapshot.scopes[0].members[0].activated_sweep = "complete-previous";
    assert_eq!(AuthoritySnapshot::decode(&snapshot.encode()?)?, snapshot);
    snapshot.scopes[0].members[0].activated_sweep = "first-miss";
    assert_eq!(
        snapshot.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    Ok(())
}

#[test]
fn authority_roundtrip_preserves_sweep_provenance_and_parent_links() -> Result<(), Box<dyn Error>> {
    let original = fixture()?;
    let encoded = original.encode()?;
    let decoded = AuthoritySnapshot::decode(&encoded)?;
    assert_eq!(decoded, original);
    let [source, child] = decoded.scopes.as_slice() else {
        return Err("wrong scopes".into());
    };
    assert_eq!((source.key, child.key), (ROOT_KEY, CHILD_KEY));
    assert_eq!(source.sweeps[0].sweep_id, "complete-previous");
    assert_eq!(source.sweeps[0].outcome, RecordOutcome::Complete);
    assert_eq!(source.sweeps[1].sweep_id, "failed-current");
    assert_eq!(source.sweeps[1].outcome, RecordOutcome::Failed);
    assert_eq!(
        decoded.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1
        }]
    );
    let [seen, missed] = source.members.as_slice() else {
        return Err("wrong members".into());
    };
    assert_eq!(seen.evidence.missing_complete, 0);
    assert_eq!(missed.evidence.observed_sweep, "complete-previous");
    assert_eq!(missed.evidence.completed_sweeps, ["first-miss"]);
    assert_eq!(missed.evidence.missing_complete, 1);
    assert!(matches!(decoded.retirement_members.as_slice(), [a, b]
        if a.resource == 0 && a.evidence == seen.evidence
            && b.resource == 1 && b.last_seen == 17 && b.evidence == missed.evidence));
    Ok(())
}

#[test]
fn outcome_is_bound_to_sweep_and_failed_empty_differs_from_completed_empty()
-> Result<(), Box<dyn Error>> {
    let original = fixture()?;
    let bytes = original.encode()?;
    let decoded = AuthoritySnapshot::decode(&bytes)?;
    let source = decoded.scopes.first().ok_or("missing scope")?;
    assert_eq!(source.sweeps[0].sweep_id, "complete-previous");
    assert_eq!(source.sweeps[0].outcome, RecordOutcome::Complete);
    assert_eq!(source.sweeps[1].sweep_id, "failed-current");
    assert_eq!(source.sweeps[1].outcome, RecordOutcome::Failed);

    let mut failed = original;
    failed.resource_count = 0;
    failed.retirement_members.clear();
    failed.parent_links.clear();
    failed.scopes.truncate(1);
    failed.scopes[0].members.clear();
    let failed_bytes = failed.encode()?;
    let mut completed = failed;
    let current = completed
        .scopes
        .first_mut()
        .and_then(|scope| scope.sweeps.get_mut(1))
        .ok_or("missing current outcome")?;
    current.outcome = RecordOutcome::Complete;
    current.authority_complete = true;
    current.generation = current.authority_generation;
    current.selected_prefixes = vec!["arn:aws:s3:::bucket/"];
    let completed_bytes = completed.encode()?;
    assert_ne!(failed_bytes, completed_bytes);
    let failed_decoded = AuthoritySnapshot::decode(&failed_bytes)?;
    let complete_decoded = AuthoritySnapshot::decode(&completed_bytes)?;
    assert_eq!(
        failed_decoded.scopes[0].sweeps[1].outcome,
        RecordOutcome::Failed
    );
    assert_eq!(
        complete_decoded.scopes[0].sweeps[1].outcome,
        RecordOutcome::Complete
    );
    Ok(())
}

#[test]
fn shortest_native_scope_roundtrips_without_trailing_padding() -> Result<(), Box<dyn Error>> {
    let snapshot = AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: b"\0\0\0\x0c123456789012\0\0\0\x03a-1\0\0\0\x01s\0\0\0\x01L\0",
            sweeps: vec![SweepOutcome {
                generation: 0,
                authority_generation: 0,
                ..failed_sweep(1, "x")
            }],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    let bytes = snapshot.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&bytes)?, snapshot);
    Ok(())
}

#[test]
fn inherited_retirement_uses_parent_membership_authority_without_child_authority()
-> Result<(), Box<dyn Error>> {
    let mut snapshot = fixture()?;
    snapshot.scopes[0].sweeps.extend([
        complete_sweep(4, "z-observed", vec!["p"]),
        complete_sweep(5, "b-first-miss", vec!["p"]),
        complete_sweep(6, "a-second-miss", vec!["p"]),
    ]);
    let evidence = SweepEvidence {
        observed_sweep: "z-observed",
        completed_sweeps: vec!["b-first-miss", "a-second-miss"],
        missing_complete: 2,
    };
    for member in &mut snapshot.scopes[0].members {
        member.evidence = evidence.clone();
    }
    snapshot.scopes[0].members.push(ScopeMember {
        child_scope: 1,
        member_id: "vanished-child-membership",
        activated_sweep: "z-observed",
        evidence: evidence.clone(),
    });
    snapshot.retirement_members.push(ResourceScope {
        scope: 1,
        resource: 2,
        last_seen: 19,
        evidence: evidence.clone(),
        edge_retirement: None,
        parent_identity: None,
    });
    assert!(snapshot.scopes[1].sweeps.iter().all(|sweep| {
        sweep.sweep_id != "b-first-miss" && sweep.sweep_id != "a-second-miss"
            || !sweep.authority_complete
    }));
    let encoded = snapshot.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&encoded)?, snapshot);

    let mut observed = snapshot.clone();
    observed.scopes[0]
        .sweeps
        .push(complete_sweep(7, "post-drain-alt", vec!["p"]));
    observed.scopes[1].sweeps.extend([
        failed_sweep(6, "a-second-miss"),
        failed_sweep(7, "post-drain-alt"),
    ]);
    let invalid_resource = || AuthorityCodecError::Invalid("invalid resource scope evidence");
    for sweep in ["a-second-miss", "post-drain-alt"] {
        observed
            .retirement_members
            .last_mut()
            .ok_or("missing inherited row")?
            .evidence
            .observed_sweep = sweep;
        assert_eq!(observed.encode(), Err(invalid_resource()));
    }
    let row = observed
        .retirement_members
        .last_mut()
        .ok_or("missing inherited row")?;
    row.evidence.missing_complete = 0;
    row.evidence.completed_sweeps = vec!["a-second-miss"];
    observed.scopes[0].members.push(ScopeMember {
        child_scope: 1,
        member_id: "later-member",
        activated_sweep: "post-drain-alt",
        evidence: SweepEvidence {
            observed_sweep: "post-drain-alt",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });
    let mut recovered = observed.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&recovered)?, observed);

    let earlier = "failed-current";
    observed
        .scopes
        .first_mut()
        .and_then(|parent| parent.members.last_mut())
        .ok_or("missing alternative membership")?
        .activated_sweep = earlier;
    assert_eq!(observed.encode(), Err(invalid_resource()));

    let prefix = b"\x6clater-member\x6e";
    let locator = b"\x6clater-member\x6epost-drain-alt";
    let start = recovered
        .windows(locator.len())
        .position(|window| window == locator)
        .and_then(|offset| offset.checked_add(prefix.len()))
        .ok_or("missing alternative observation on wire")?;
    recovered
        .get_mut(start..)
        .and_then(|suffix| suffix.get_mut(..earlier.len()))
        .ok_or("missing alternative observation bytes")?
        .copy_from_slice(earlier.as_bytes());
    assert_eq!(
        AuthoritySnapshot::decode(&recovered),
        Err(invalid_resource())
    );

    let mut singleton = snapshot.clone();
    singleton
        .retirement_members
        .last_mut()
        .ok_or("missing inherited row")?
        .evidence
        .completed_sweeps = vec!["a-second-miss"];
    let resolved_encoded = singleton.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&resolved_encoded)?, singleton);

    let mut live = singleton.clone();
    live.scopes[0].members[0].evidence = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    assert_eq!(
        live.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let mut inherited_nonfinal_completion = snapshot.clone();
    inherited_nonfinal_completion
        .retirement_members
        .last_mut()
        .ok_or("missing inherited retirement row")?
        .evidence
        .completed_sweeps = vec!["b-first-miss"];
    assert_eq!(
        inherited_nonfinal_completion.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let mut with_later_membership = snapshot.clone();
    with_later_membership.scopes[0]
        .sweeps
        .push(complete_sweep(7, "z-later-membership", vec!["p"]));
    with_later_membership.scopes[0].members.push(ScopeMember {
        child_scope: 1,
        member_id: "later-member",
        activated_sweep: "z-later-membership",
        evidence: SweepEvidence {
            observed_sweep: "z-later-membership",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });
    let bytes = with_later_membership.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&bytes)?, with_later_membership);

    with_later_membership.scopes[0]
        .members
        .last_mut()
        .ok_or("missing later membership")?
        .activated_sweep = "a-second-miss";
    assert_eq!(with_later_membership.encode(), Err(invalid_resource()));

    let mut unrelated_scope_history = snapshot.clone();
    unrelated_scope_history.scopes[0]
        .sweeps
        .push(failed_sweep(7, "shared-timeline-anchor"));
    unrelated_scope_history.scopes[1].sweeps.extend([
        failed_sweep(7, "shared-timeline-anchor"),
        failed_sweep(8, "child-reobservation"),
    ]);
    unrelated_scope_history
        .retirement_members
        .last_mut()
        .ok_or("missing inherited retirement row")?
        .evidence = SweepEvidence {
        observed_sweep: "child-reobservation",
        completed_sweeps: vec!["a-second-miss"],
        missing_complete: 0,
    };
    let resolved_bytes = unrelated_scope_history.encode()?;
    assert_eq!(
        AuthoritySnapshot::decode(&resolved_bytes)?,
        unrelated_scope_history
    );

    let mut unordered_scope_histories = unrelated_scope_history.clone();
    unordered_scope_histories.scopes[0]
        .sweeps
        .retain(|sweep| sweep.sweep_id != "shared-timeline-anchor");
    let resolved_bytes = unordered_scope_histories.encode()?;
    assert_eq!(
        AuthoritySnapshot::decode(&resolved_bytes)?,
        unordered_scope_histories
    );
    let mut collision = unordered_scope_histories.clone();
    collision.scopes[1]
        .sweeps
        .last_mut()
        .ok_or("missing recovery")?
        .sequence = 6;
    assert_eq!(
        collision.validate(),
        Err(AuthorityCodecError::Invalid("inconsistent sweep sequence"))
    );
    unrelated_scope_history.scopes[0]
        .sweeps
        .last_mut()
        .ok_or("missing anchor")?
        .sequence = 9;
    assert_eq!(
        unrelated_scope_history.validate(),
        Err(AuthorityCodecError::Invalid("inconsistent sweep sequence"))
    );

    let mut drained = snapshot.clone();
    let parent = &mut drained.scopes[0];
    parent.retired_members = std::mem::take(&mut parent.members);
    drained.retirement_members.push(ResourceScope {
        scope: 0,
        resource: 2,
        last_seen: 19,
        evidence: SweepEvidence {
            observed_sweep: "a-second-miss",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
        edge_retirement: None,
        parent_identity: None,
    });
    let resolved_bytes = drained.encode()?;
    let reopened = AuthoritySnapshot::decode(&resolved_bytes)?;
    assert!(reopened.scopes[0].members.is_empty());
    assert_eq!(
        reopened.scopes[0].retired_members,
        snapshot.scopes[0].members
    );
    assert_eq!(reopened.retirement_members, drained.retirement_members);
    let mut missing_link = drained.clone();
    missing_link.parent_links.clear();
    assert_eq!(
        missing_link.encode(),
        Err(AuthorityCodecError::Invalid("invalid drained membership"))
    );
    let mut invalid_drained_membership = drained.clone();
    invalid_drained_membership.scopes[1].key = FOREIGN_CHILD;
    assert_eq!(
        invalid_drained_membership.encode(),
        Err(AuthorityCodecError::Invalid("cross-account parent link"))
    );
    drained.scopes[0].retired_members.clear();
    assert_eq!(
        drained.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let mut without_parent_membership = snapshot.clone();
    without_parent_membership.scopes[0].members.clear();
    assert_eq!(
        without_parent_membership.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    let mut without_parent_link = snapshot.clone();
    without_parent_link.parent_links.clear();
    assert_eq!(
        without_parent_link.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let mut unlinked_retirement = snapshot;
    unlinked_retirement.scopes[0].members.clear();
    unlinked_retirement.scopes[0].retired_members.clear();
    unlinked_retirement.parent_links.clear();
    let unlinked_sweeps = unlinked_retirement.scopes[0].sweeps.clone();
    unlinked_retirement.scopes.push(AuthorityScope {
        key: b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x05List2\0",
        sweeps: unlinked_sweeps,
        members: Vec::new(),
        retired_members: vec![ScopeMember {
            child_scope: 1,
            member_id: "unlinked-retired-membership",
            activated_sweep: "z-observed",
            evidence: SweepEvidence {
                observed_sweep: "z-observed",
                completed_sweeps: vec!["b-first-miss", "a-second-miss"],
                missing_complete: 2,
            },
        }],
    });
    assert_eq!(
        unlinked_retirement.encode(),
        Err(AuthorityCodecError::Invalid("invalid drained membership"))
    );
    let mut linked_historical_retirement = unlinked_retirement.clone();
    linked_historical_retirement.parent_links = vec![ParentLink {
        parent_scope: 2,
        child_scope: 1,
    }];
    let mut live_membership = linked_historical_retirement.clone();
    let mut membership = live_membership.scopes[2]
        .retired_members
        .pop()
        .ok_or("missing unlinked retired membership")?;
    membership.activated_sweep = "failed-current";
    membership.evidence = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    live_membership.scopes[2].members.push(membership);
    assert_eq!(
        live_membership.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    live_membership.parent_links.clear();
    assert_eq!(
        live_membership.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    let resolved_bytes = linked_historical_retirement.encode()?;
    assert_eq!(
        AuthoritySnapshot::decode(&resolved_bytes)?,
        linked_historical_retirement
    );

    Ok(())
}

#[test]
fn retirement_preserves_native_misses_and_reobservation() -> Result<(), Box<dyn Error>> {
    let mut snapshot = fixture()?;
    snapshot.scopes[0]
        .sweeps
        .push(complete_sweep(5, "second-miss", vec!["p"]));
    snapshot.scopes[0]
        .sweeps
        .push(complete_sweep(6, "seen-again", vec!["p"]));
    for (observed, completed, count) in [
        ("complete-previous", vec!["first-miss"], 1),
        ("complete-previous", vec!["first-miss", "second-miss"], 2),
        ("seen-again", vec!["second-miss"], 0),
    ] {
        let evidence = SweepEvidence {
            observed_sweep: observed,
            completed_sweeps: completed,
            missing_complete: count,
        };
        snapshot.scopes[0].members[1].evidence = evidence.clone();
        snapshot.retirement_members[1].evidence = evidence;
        let bytes = snapshot.encode()?;
        assert_eq!(AuthoritySnapshot::decode(&bytes)?, snapshot);
    }
    for (observed, completed, count) in [
        ("seen-again", vec!["second-miss"], 1),
        ("complete-previous", vec!["first-miss"], 2),
        ("complete-previous", vec!["second-miss"], 2),
        ("complete-previous", vec!["first-miss"], 0),
        ("complete-previous", vec!["second-miss", "first-miss"], 2),
        ("complete-previous", vec!["second-miss", "second-miss"], 2),
        ("first-miss", vec!["first-miss"], 1),
    ] {
        let evidence = SweepEvidence {
            observed_sweep: observed,
            completed_sweeps: completed,
            missing_complete: count,
        };
        let mut bad_member = snapshot.clone();
        bad_member.scopes[0].members[1].evidence = evidence.clone();
        assert_eq!(
            bad_member.encode(),
            Err(AuthorityCodecError::Invalid("invalid scope evidence"))
        );
        let mut bad_resource = snapshot.clone();
        bad_resource.retirement_members[1].evidence = evidence;
        assert_eq!(
            bad_resource.encode(),
            Err(AuthorityCodecError::Invalid(
                "invalid resource scope evidence"
            ))
        );
    }
    Ok(())
}

#[test]
fn inherited_retirement_checks_historical_alternative_lifetimes() -> Result<(), Box<dyn Error>> {
    let mut snapshot = fixture()?;
    let target_evidence = SweepEvidence {
        observed_sweep: "shared-observation",
        completed_sweeps: vec!["target-miss-one", "target-drain-six"],
        missing_complete: 2,
    };
    let alternative_evidence = SweepEvidence {
        observed_sweep: "shared-observation",
        completed_sweeps: vec!["alternative-miss-seven", "alternative-retire-eight"],
        missing_complete: 2,
    };
    snapshot.scopes[0].sweeps.extend([
        complete_sweep(4, "shared-observation", vec!["p"]),
        complete_sweep(5, "target-miss-one", vec!["p"]),
        complete_sweep(6, "target-drain-six", vec!["p"]),
        complete_sweep(7, "alternative-miss-seven", vec!["p"]),
        complete_sweep(8, "alternative-retire-eight", vec!["p"]),
    ]);
    snapshot.scopes[1]
        .sweeps
        .retain(|sweep| sweep.sweep_id != "z-observed");
    snapshot.scopes[1].sweeps.extend([
        failed_sweep(4, "shared-observation"),
        failed_sweep(5, "target-miss-one"),
        failed_sweep(6, "target-drain-six"),
        failed_sweep(7, "alternative-miss-seven"),
        failed_sweep(8, "alternative-retire-eight"),
    ]);
    snapshot.scopes[0].members.clear();
    snapshot.scopes[0].retired_members = vec![
        ScopeMember {
            child_scope: 1,
            member_id: "target-membership",
            activated_sweep: "shared-observation",
            evidence: target_evidence.clone(),
        },
        ScopeMember {
            child_scope: 1,
            member_id: "alternative-membership",
            activated_sweep: "shared-observation",
            evidence: alternative_evidence,
        },
    ];
    snapshot.retirement_members = vec![ResourceScope {
        scope: 1,
        resource: 2,
        last_seen: 19,
        evidence: target_evidence,
        edge_retirement: None,
        parent_identity: None,
    }];

    assert_eq!(
        snapshot.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    let invalid = Err(AuthorityCodecError::Invalid(
        "invalid resource scope evidence",
    ));
    assert_eq!(snapshot.encode(), invalid);
    snapshot.retirement_members[0].evidence = SweepEvidence {
        observed_sweep: "alternative-retire-eight",
        completed_sweeps: vec!["target-drain-six"],
        missing_complete: 0,
    };
    assert_eq!(snapshot.encode(), invalid);
    Ok(())
}

#[test]
fn prior_retirement_and_fresh_reobservation_roundtrip_with_parent_links()
-> Result<(), Box<dyn Error>> {
    let target_evidence = SweepEvidence {
        observed_sweep: "target-observation",
        completed_sweeps: vec!["target-miss-one", "target-drain-six"],
        missing_complete: 2,
    };
    let alternative_evidence = SweepEvidence {
        observed_sweep: "alternative-observation",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    let mut snapshot = fixture()?;
    snapshot.scopes[0].sweeps.extend([
        complete_sweep(4, "target-observation", vec!["p"]),
        complete_sweep(5, "target-miss-one", vec!["p"]),
        complete_sweep(6, "target-drain-six", vec!["p"]),
        complete_sweep(7, "alternative-observation", vec!["p"]),
    ]);
    snapshot.scopes[1]
        .sweeps
        .retain(|sweep| sweep.sweep_id != "z-observed");
    snapshot.scopes[1].sweeps.extend([
        failed_sweep(4, "target-observation"),
        failed_sweep(5, "target-miss-one"),
        failed_sweep(6, "target-drain-six"),
        failed_sweep(7, "alternative-observation"),
    ]);
    snapshot.scopes[0].members = vec![ScopeMember {
        child_scope: 1,
        member_id: "alternative-membership",
        activated_sweep: "alternative-observation",
        evidence: alternative_evidence,
    }];
    snapshot.scopes[0].retired_members = vec![ScopeMember {
        child_scope: 1,
        member_id: "target-membership",
        activated_sweep: "target-observation",
        evidence: target_evidence.clone(),
    }];
    snapshot.retirement_members = vec![ResourceScope {
        scope: 1,
        resource: 2,
        last_seen: 19,
        evidence: target_evidence,
        edge_retirement: None,
        parent_identity: None,
    }];

    let prior_bytes = snapshot.encode()?;
    let prior = AuthoritySnapshot::decode(&prior_bytes)?;
    assert_eq!(prior, snapshot);
    assert_eq!(
        prior.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    assert_eq!(
        prior.scopes[0].members[0].member_id,
        "alternative-membership"
    );
    assert_eq!(
        prior.scopes[0].retired_members[0].member_id,
        "target-membership"
    );
    assert_eq!(prior.retirement_members[0].resource, 2);
    assert_eq!(prior.retirement_members[0].evidence.missing_complete, 2);

    let mut recovered = prior;
    recovered.scopes[0]
        .sweeps
        .push(complete_sweep(9, "fresh-observation", vec!["p"]));
    recovered.scopes[1]
        .sweeps
        .push(failed_sweep(9, "fresh-observation"));
    let mut target = recovered.scopes[0]
        .retired_members
        .first()
        .ok_or("missing previously retired membership")?
        .clone();
    target.evidence = SweepEvidence {
        observed_sweep: "fresh-observation",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    target.activated_sweep = "fresh-observation";
    recovered.scopes[0].members.push(target);
    recovered.retirement_members[0].evidence = SweepEvidence {
        observed_sweep: "fresh-observation",
        completed_sweeps: vec!["target-drain-six"],
        missing_complete: 0,
    };

    let recovered_bytes = recovered.encode()?;
    let reopened = AuthoritySnapshot::decode(&recovered_bytes)?;
    assert_eq!(reopened, recovered);
    assert_eq!(
        reopened.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    assert_eq!(reopened.scopes[0].retired_members.len(), 1);
    assert_eq!(
        reopened.scopes[0].retired_members[0].member_id,
        "target-membership"
    );
    assert_eq!(reopened.scopes[0].members.len(), 2);
    assert_eq!(
        reopened.scopes[0].members[0].member_id,
        "alternative-membership"
    );
    assert_eq!(reopened.scopes[0].members[1].member_id, "target-membership");
    assert_eq!(reopened.retirement_members[0].scope, 1);
    assert_eq!(reopened.retirement_members[0].resource, 2);
    assert_eq!(
        reopened.retirement_members[0].evidence.observed_sweep,
        "fresh-observation"
    );
    Ok(())
}

#[test]
fn unverified_or_missing_completion_cannot_advance_missing_evidence() -> Result<(), Box<dyn Error>>
{
    for completed_sweeps in [vec!["failed-current"], vec!["unknown-sweep"], Vec::new()] {
        let mut snapshot = fixture()?;
        snapshot.scopes[0].members[1].evidence.completed_sweeps = completed_sweeps;
        assert_eq!(
            snapshot.validate(),
            Err(AuthorityCodecError::Invalid("invalid scope evidence"))
        );
    }
    let mut non_authoritative = fixture()?;
    non_authoritative.scopes[0].sweeps[2].authority_complete = false;
    assert_eq!(
        non_authoritative.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    let mut missing_observation = fixture()?;
    missing_observation.scopes[0].members[1]
        .evidence
        .observed_sweep = "unknown-sweep";
    assert_eq!(
        missing_observation.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    Ok(())
}

#[test]
fn invalid_persisted_scope_key_with_valid_indices_is_rejected_after_valid_decode()
-> Result<(), Box<dyn Error>> {
    let valid = fixture_bytes()?;
    assert!(AuthoritySnapshot::decode(&valid).is_ok());
    let mut invalid = valid.clone();
    let key_offset = invalid
        .windows(ROOT_KEY.len())
        .position(|window| window == ROOT_KEY)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "root key missing from wire"))?;
    let service_offset = key_offset
        .checked_add(30)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "service offset overflow"))?;
    *invalid
        .get_mut(service_offset)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "service key byte missing"))? = b'S';
    assert_eq!(
        AuthoritySnapshot::decode(&invalid),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    assert_eq!(AuthoritySnapshot::decode(&valid)?, fixture()?);
    Ok(())
}

#[test]
fn invalid_scope_link_after_valid_decode_is_rejected_without_stale_success()
-> Result<(), Box<dyn Error>> {
    let valid = fixture_bytes()?;
    require(
        AuthoritySnapshot::decode(&valid).is_ok(),
        "valid authority fixture did not decode",
    )?;
    let locator = [0x81, 0x82, 0, 1];

    let mut invalid_child_bytes = valid.clone();
    let child_offset = invalid_child_bytes
        .windows(locator.len())
        .position(|window| *window == locator)
        .and_then(|offset| offset.checked_add(3))
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "child link offset missing"))?;
    *invalid_child_bytes
        .get_mut(child_offset)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "child index byte missing"))? = 2;
    assert_eq!(
        AuthoritySnapshot::decode(&invalid_child_bytes),
        Err(AuthorityCodecError::Invalid(
            "parent link scope index out of range"
        ))
    );

    let mut invalid_parent_bytes = valid.clone();
    let parent_offset = invalid_parent_bytes
        .windows(locator.len())
        .position(|window| *window == locator)
        .and_then(|offset| offset.checked_add(2))
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "parent link offset missing"))?;
    *invalid_parent_bytes
        .get_mut(parent_offset)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "parent index byte missing"))? = 2;
    assert_eq!(
        AuthoritySnapshot::decode(&invalid_parent_bytes),
        Err(AuthorityCodecError::Invalid(
            "parent link scope index out of range"
        ))
    );
    assert!(AuthoritySnapshot::decode(&valid).is_ok());
    Ok(())
}

#[test]
fn invalid_member_and_conflicting_evidence_are_rejected() -> Result<(), Box<dyn Error>> {
    let mut foreign = fixture()?;
    foreign.scopes[1].key = FOREIGN_CHILD;
    foreign.parent_links.clear();
    assert_eq!(
        foreign.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    foreign.scopes[0].members.clear();
    foreign.parent_links.push(ParentLink {
        parent_scope: 0,
        child_scope: 1,
    });
    assert_eq!(
        foreign.validate(),
        Err(AuthorityCodecError::Invalid("cross-account parent link"))
    );
    foreign.scopes[1].key =
        b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x08Describe\0";
    assert_eq!(AuthoritySnapshot::decode(&foreign.encode()?)?, foreign);
    let mut invalid_member = fixture()?;
    invalid_member.scopes[0].members[0].child_scope = 2;
    assert_eq!(
        invalid_member.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let mut duplicate_member = fixture()?;
    duplicate_member.scopes[0].members[1].member_id = "seen";
    assert_eq!(
        duplicate_member.encode(),
        Err(AuthorityCodecError::Invalid("duplicate authority key"))
    );
    let mut dangling_resource = fixture()?;
    dangling_resource.retirement_members[0].resource = dangling_resource.resource_count;
    assert_eq!(
        dangling_resource.encode(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    Ok(())
}

#[test]
fn encoded_budget_is_preflighted_before_validation_and_encoding() -> Result<(), Box<dyn Error>> {
    let ids: Vec<String> = (0..256)
        .map(|index| format!("{index:03}{}", "x".repeat(4_093)))
        .collect();
    let snapshot = AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: ROOT_KEY,
            sweeps: vec![failed_sweep(2, "failed-current")],
            retired_members: Vec::new(),
            members: ids
                .iter()
                .map(|member_id| ScopeMember {
                    child_scope: 0,
                    member_id,
                    activated_sweep: "failed-current",
                    evidence: SweepEvidence {
                        observed_sweep: "failed-current",
                        completed_sweeps: Vec::new(),
                        missing_complete: 0,
                    },
                })
                .collect(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    assert_eq!(
        snapshot.validate(),
        Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"))
    );
    Ok(())
}

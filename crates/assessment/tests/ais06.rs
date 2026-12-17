use inventory_assessment::snapshot::s06::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
    ResourceScope, ScopeMember, SweepEvidence, SweepOutcome,
};
use proptest::prelude::*;
use std::error::Error;
use std::io::{Error as IoError, ErrorKind};

const ROOT_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
const CHILD_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";
const EMPTY_COMPLETE_V4: &[u8] = &[
    0x85, 0x04, 0x00, 0x81, 0x84, 0x58, 0x29, 0x00, 0x00, 0x00, 0x0c, b'1', b'2', b'3', b'4', b'5',
    b'6', b'7', b'8', b'9', b'0', b'1', b'2', 0x00, 0x00, 0x00, 0x06, b'g', b'l', b'o', b'b', b'a',
    b'l', 0x00, 0x00, 0x00, 0x02, b's', b'3', 0x00, 0x00, 0x00, 0x04, b'L', b'i', b's', b't', 0x00,
    0x81, 0x86, 0x62, b's', b'1', 0x00, 0xf5, 0x81, 0x61, b'p', 0x11, 0x11, 0x80, 0x80, 0x80, 0x80,
];

fn complete_sweep(id: &'static str, prefixes: Vec<&'static str>) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id: id,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: prefixes,
        generation: 17,
        authority_generation: 17,
    }
}

fn failed_sweep(id: &'static str) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id: id,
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
                    complete_sweep("complete-previous", vec!["arn:aws:s3:::bucket/"]),
                    failed_sweep("failed-current"),
                    complete_sweep("first-miss", vec!["arn:aws:s3:::bucket/"]),
                ],
                retired_members: Vec::new(),
                members: vec![
                    ScopeMember {
                        child_scope: 1,
                        member_id: "seen",
                        evidence: observed.clone(),
                    },
                    ScopeMember {
                        child_scope: 1,
                        member_id: "missed",
                        evidence: missed.clone(),
                    },
                ],
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![
                    SweepOutcome {
                        sweep_id: "complete-previous",
                        outcome: RecordOutcome::Partial,
                        authority_complete: false,
                        selected_prefixes: vec!["arn:aws:ec2:::"],
                        generation: 18,
                        authority_generation: 17,
                    },
                    failed_sweep("failed-current"),
                    failed_sweep("z-observed"),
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
            },
            ResourceScope {
                scope: 0,
                resource: 1,
                last_seen: 17,
                evidence: missed,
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
fn independently_encoded_v4_empty_completion_wire_is_stable() -> Result<(), Box<dyn Error>> {
    let snapshot = AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: ROOT_KEY,
            sweeps: vec![complete_sweep("s1", vec!["p"])],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    assert_eq!(snapshot.encode()?, EMPTY_COMPLETE_V4);
    assert_eq!(AuthoritySnapshot::decode(EMPTY_COMPLETE_V4)?, snapshot);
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

    let mut failed = original.clone();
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
                ..failed_sweep("x")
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
        complete_sweep("z-observed", vec!["p"]),
        complete_sweep("b-first-miss", vec!["p"]),
        complete_sweep("a-second-miss", vec!["p"]),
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
        evidence: evidence.clone(),
    });
    snapshot.retirement_members.push(ResourceScope {
        scope: 1,
        resource: 2,
        last_seen: 19,
        evidence: evidence.clone(),
    });
    assert!(snapshot.scopes[1].sweeps.iter().all(|sweep| {
        sweep.sweep_id != "b-first-miss" && sweep.sweep_id != "a-second-miss"
            || !sweep.authority_complete
    }));
    let encoded = snapshot.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&encoded)?, snapshot);

    let mut observed = snapshot.clone();
    observed.scopes[1].sweeps.extend([
        failed_sweep("a-second-miss"),
        failed_sweep("after-retirement"),
    ]);
    let row = observed
        .retirement_members
        .last_mut()
        .ok_or("missing inherited row")?;
    row.evidence.observed_sweep = "a-second-miss";
    assert!(matches!(
        observed.encode(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    ));
    let row = observed
        .retirement_members
        .last_mut()
        .ok_or("missing inherited row")?;
    row.evidence.observed_sweep = "after-retirement";
    assert!(matches!(
        observed.encode(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    ));
    let row = observed
        .retirement_members
        .last_mut()
        .ok_or("missing inherited row")?;
    row.evidence.missing_complete = 0;
    row.evidence.completed_sweeps = vec!["a-second-miss"];
    observed.scopes[0].members[0].evidence = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    let recovered = observed.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&recovered)?, observed);

    let mut mismatched_membership_evidence = snapshot.clone();
    mismatched_membership_evidence
        .retirement_members
        .last_mut()
        .ok_or("missing inherited retirement row")?
        .evidence
        .completed_sweeps = vec!["a-second-miss"];
    assert_eq!(
        mismatched_membership_evidence.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let mut with_live_alternate_membership = snapshot.clone();
    with_live_alternate_membership.scopes[0].members[0].evidence = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    assert_eq!(
        with_live_alternate_membership.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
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
    });
    let bytes = drained.encode()?;
    let reopened = AuthoritySnapshot::decode(&bytes)?;
    assert!(reopened.scopes[0].members.is_empty());
    assert_eq!(
        reopened.scopes[0].retired_members,
        snapshot.scopes[0].members
    );
    assert_eq!(reopened.retirement_members, drained.retirement_members);
    let mut unlinked = drained.clone();
    unlinked.scopes.push(AuthorityScope {
        key: b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x05List2\0",
        sweeps: vec![failed_sweep("failed-current")],
        members: vec![ScopeMember {
            child_scope: 1,
            member_id: "unlinked",
            evidence: SweepEvidence {
                observed_sweep: "failed-current",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
        }],
        retired_members: Vec::new(),
    });
    assert_eq!(
        unlinked.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    let mut missing_link = drained.clone();
    missing_link.parent_links.clear();
    assert_eq!(
        missing_link.validate(),
        Err(AuthorityCodecError::Invalid("invalid drained membership"))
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
    let mut without_parent_link = snapshot;
    without_parent_link.parent_links.clear();
    assert_eq!(
        without_parent_link.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    Ok(())
}

#[test]
fn retirement_preserves_native_misses_and_reobservation() -> Result<(), Box<dyn Error>> {
    let mut snapshot = fixture()?;
    snapshot.scopes[0]
        .sweeps
        .push(complete_sweep("second-miss", vec!["p"]));
    snapshot.scopes[0]
        .sweeps
        .push(complete_sweep("seen-again", vec!["p"]));
    for (observed, completed, count) in [
        ("complete-previous", vec!["first-miss"], 1),
        ("complete-previous", vec!["first-miss", "second-miss"], 2),
        ("complete-previous", vec!["second-miss"], 2),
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
            sweeps: vec![failed_sweep("failed-current")],
            retired_members: Vec::new(),
            members: ids
                .iter()
                .map(|member_id| ScopeMember {
                    child_scope: 0,
                    member_id,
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

#[test]
fn decoder_rejects_trailing_and_wrong_version_data() -> Result<(), Box<dyn Error>> {
    let mut encoded = fixture_bytes()?;
    encoded.push(0);
    assert_eq!(
        AuthoritySnapshot::decode(&encoded),
        Err(AuthorityCodecError::TrailingBytes)
    );
    assert_eq!(
        AuthoritySnapshot::decode(&[0x85, 0x01, 0, 0x80, 0x80, 0x80]),
        Err(AuthorityCodecError::Invalid("unsupported version"))
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_truncation_and_varied_invalid_scope_indices_are_rejected(
        endpoint in 0usize..2,
        invalid_index in 2u8..24,
    ) {
        let encoded = fixture_bytes()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        if encoded.is_empty() {
            return Err(TestCaseError::fail("encoded fixture unexpectedly empty"));
        }
        for end in 0..encoded.len() {
            let Some(prefix) = encoded.get(..end) else {
                return Err(TestCaseError::fail("truncation range invalid"));
            };
            if AuthoritySnapshot::decode(prefix).is_ok() {
                return Err(TestCaseError::fail("truncated fixture decoded successfully"));
            }
        }

        let mut invalid = encoded;
        let locator = [0x81, 0x82, 0, 1];
        let occurrences = invalid
            .windows(locator.len())
            .filter(|window| *window == locator)
            .count();
        if occurrences != 1 {
            return Err(TestCaseError::fail("parent-child locator was not unique"));
        }
        let link_offset = invalid
            .windows(locator.len())
            .position(|window| *window == locator)
            .ok_or_else(|| TestCaseError::fail("parent-child locator missing"))?;
        let index_offset = link_offset
            .checked_add(2)
            .and_then(|offset| offset.checked_add(endpoint))
            .ok_or_else(|| TestCaseError::fail("scope index offset overflow"))?;
        let scope_index = invalid
            .get_mut(index_offset)
            .ok_or_else(|| TestCaseError::fail("scope index byte missing"))?;
        *scope_index = invalid_index;
        if AuthoritySnapshot::decode(&invalid)
            != Err(AuthorityCodecError::Invalid("parent link scope index out of range"))
        {
            return Err(TestCaseError::fail("decoder accepted an invalid scope index"));
        }
    }
}

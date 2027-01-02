use inventory_core::inventory::{AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey};
use minicbor::Decoder;

use super::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, EdgeOwnerCensus, EdgeRetirement,
    ParentLink, ParentResourceIdentity, RecordOutcome, ResourceScope, ScopeMember, SweepEvidence,
    SweepOutcome, decision, decode_outcome_record, decode_parent_link, decode_scope, outcome_code,
    restore::{AuthoritySlot, NativeAuthoritySlot, restore_into, restore_native_into},
};

const ROOT_SCOPE_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
const CHILD_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";
const EDGE_NATIVE_SOURCES: [(u32, &[u8]); 4] = [
    (0, EDGE_SCOPE_KEY),
    (0, SURVIVOR_SCOPE_KEY),
    (1, ROOT_SCOPE_KEY),
    (2, ROOT_SCOPE_KEY),
];

fn edge_native_resources() -> Result<[ResourceKey; 3], InventoryError> {
    let resource = |id| -> Result<ResourceKey, InventoryError> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("global")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse(id)?,
        })
    };
    Ok([resource("child")?, resource("parent")?, resource("second")?])
}

#[kani::proof]
#[kani::unwind(40)]
fn low_level_parent_link_decoder_checks_symbolic_indices() {
    let parent: u32 = kani::any();
    let child: u32 = kani::any();
    let [parent_0, parent_1, parent_2, parent_3] = parent.to_be_bytes();
    let [child_0, child_1, child_2, child_3] = child.to_be_bytes();
    let bytes = [
        0x82, 0x1a, parent_0, parent_1, parent_2, parent_3, 0x1a, child_0, child_1, child_2,
        child_3,
    ];
    let mut decoder = Decoder::new(&bytes);
    let result = decode_parent_link(&mut decoder, 2);

    if parent < 2 && child < 2 {
        assert_eq!(
            result,
            Ok(ParentLink {
                parent_scope: parent,
                child_scope: child
            })
        );
        assert_eq!(decoder.position(), 11);
        kani::cover!(
            parent == 0 && child == 1,
            "adjacent valid parent-child link"
        );
    } else {
        assert_eq!(
            result,
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range"
            ))
        );
        kani::cover!(parent == 2 && child == 1, "invalid parent only");
        kani::cover!(parent == 0 && child == 2, "invalid child only");
        kani::cover!(
            parent == u32::MAX && child == u32::MAX,
            "max invalid endpoints"
        );
    }
}

#[kani::proof]
#[kani::unwind(40)]
fn low_level_outcome_decoder_checks_every_symbolic_code() {
    let code: u8 = kani::any();
    let [code_0, code_1, code_2, code_3] = u32::from(code).to_be_bytes();
    let bytes = [0x1a, code_0, code_1, code_2, code_3];
    let mut decoder = Decoder::new(&bytes);
    let result = decode_outcome_record(&mut decoder);
    assert_eq!(decoder.position(), 5);

    if code <= 5 {
        assert!(result.is_ok());
        if let Ok(outcome) = result {
            assert_eq!(outcome_code(outcome), code);
            assert_eq!(outcome == RecordOutcome::Complete, code == 0);
            assert_eq!(outcome == RecordOutcome::Failed, code == 4);
            kani::cover!(
                code == 0 && outcome == RecordOutcome::Complete,
                "complete outcome"
            );
            kani::cover!(
                code == 1 && outcome == RecordOutcome::Partial,
                "partial outcome"
            );
            kani::cover!(
                code == 2 && outcome == RecordOutcome::Inaccessible,
                "inaccessible outcome"
            );
            kani::cover!(
                code == 3 && outcome == RecordOutcome::Unsupported,
                "unsupported outcome"
            );
            kani::cover!(
                code == 4 && outcome == RecordOutcome::Failed,
                "failed outcome"
            );
            kani::cover!(
                code == 5 && outcome == RecordOutcome::Unobserved,
                "unobserved outcome"
            );
        }
    } else {
        assert_eq!(
            result,
            Err(AuthorityCodecError::Invalid("unknown record outcome"))
        );
        kani::cover!(code == 6, "first invalid outcome code");
        kani::cover!(code == u8::MAX, "maximum invalid outcome code");
    }
}

#[kani::proof]
fn production_index_predicates_reject_dangling_endpoints() {
    let count: u32 = kani::any();
    let parent: u32 = kani::any();
    let child: u32 = kani::any();
    let link = decision::scope_indices_valid(parent, child, count);
    let member = decision::resource_index_valid(child, count);
    assert_eq!(link, parent < count && child < count);
    assert_eq!(member, child < count);
    kani::cover!(count == 0 && !member && !link, "empty inventory");
    kani::cover!(
        count == 2 && parent == 0 && child == 1 && link,
        "adjacent child"
    );
    kani::cover!(
        count == 2 && parent == 2 && child == 1 && !link && member,
        "invalid parent only"
    );
    kani::cover!(
        count == 2 && parent == 0 && child == 2 && !link && !member,
        "invalid child and member"
    );
}

fn snapshot_with_outcome(outcome: RecordOutcome) -> AuthoritySnapshot<'static> {
    let complete = outcome == RecordOutcome::Complete;
    AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: ROOT_SCOPE_KEY,
            sweeps: vec![SweepOutcome {
                sweep_id: "current",
                sequence: 1,
                outcome,
                authority_complete: complete,
                selected_prefixes: if complete { vec!["p"] } else { Vec::new() },
                generation: if complete { 17 } else { 18 },
                authority_generation: 17,
            }],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
}

fn check_empty_outcome_roundtrip(outcome: RecordOutcome) -> bool {
    let expected = snapshot_with_outcome(outcome);
    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return false;
    };
    let decoded = AuthoritySnapshot::decode(&bytes);
    assert_eq!(decoded.as_ref(), Ok(&expected));
    decoded.is_ok()
}

fn check_unknown_outcome_code(code: u8) {
    let encoded = snapshot_with_outcome(RecordOutcome::Failed).encode();
    assert!(encoded.is_ok());
    let Ok(mut bytes) = encoded else {
        return;
    };
    let mut decoder = Decoder::new(&bytes);
    assert!(matches!(decoder.array(), Ok(Some(5))));
    assert!(matches!(decoder.u8(), Ok(6)));
    assert!(matches!(decoder.u32(), Ok(0)));
    assert!(matches!(decoder.array(), Ok(Some(1))));
    assert!(matches!(decoder.array(), Ok(Some(4))));
    assert!(decoder.bytes().is_ok());
    assert!(matches!(decoder.array(), Ok(Some(1))));
    assert!(matches!(decoder.array(), Ok(Some(7))));
    assert!(matches!(decoder.str(), Ok("current")));
    let outcome_offset = decoder.position();
    let encoded_code = bytes.get_mut(outcome_offset);
    assert_eq!(encoded_code.as_deref(), Some(&4));
    let Some(encoded_code) = encoded_code else {
        return;
    };
    *encoded_code = code;
    if code > 23 {
        bytes.insert(outcome_offset, 0x18);
    }
    let result = AuthoritySnapshot::decode(&bytes);
    assert_eq!(
        result,
        Err(AuthorityCodecError::Invalid("unknown record outcome"))
    );
    let rejected = result.is_err();
    kani::cover!(code == 6 && rejected, "full codec first invalid outcome");
    kani::cover!(
        code == 23 && rejected,
        "full codec final one-byte invalid outcome"
    );
    kani::cover!(
        code == 24 && rejected,
        "full codec first two-byte invalid outcome"
    );
    kani::cover!(
        code == u8::MAX && rejected,
        "full codec maximum invalid outcome"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_full_decode_distinguishes_empty_outcomes_and_rejects_invalid_codes() {
    let code: u8 = kani::any();
    let preserved = match code {
        0 => check_empty_outcome_roundtrip(RecordOutcome::Complete),
        1 => check_empty_outcome_roundtrip(RecordOutcome::Partial),
        2 => check_empty_outcome_roundtrip(RecordOutcome::Inaccessible),
        3 => check_empty_outcome_roundtrip(RecordOutcome::Unsupported),
        4 => check_empty_outcome_roundtrip(RecordOutcome::Failed),
        5 => check_empty_outcome_roundtrip(RecordOutcome::Unobserved),
        _ => {
            check_unknown_outcome_code(code);
            return;
        }
    };
    kani::cover!(code == 0 && preserved, "full codec completed empty scope");
    kani::cover!(code == 4 && preserved, "full codec failed empty scope");
}

fn roundtrip_fixture() -> AuthoritySnapshot<'static> {
    let evidence = SweepEvidence {
        observed_sweep: "b",
        completed_sweeps: vec!["a"],
        missing_complete: 0,
    };
    AuthoritySnapshot {
        resource_count: 1,
        scopes: vec![
            AuthorityScope {
                key: ROOT_SCOPE_KEY,
                sweeps: vec![
                    SweepOutcome {
                        sweep_id: "a",
                        sequence: 1,
                        outcome: RecordOutcome::Complete,
                        authority_complete: true,
                        selected_prefixes: vec!["p"],
                        generation: 17,
                        authority_generation: 17,
                    },
                    SweepOutcome {
                        sweep_id: "b",
                        sequence: 2,
                        outcome: RecordOutcome::Failed,
                        authority_complete: false,
                        selected_prefixes: Vec::new(),
                        generation: 18,
                        authority_generation: 17,
                    },
                ],
                retired_members: Vec::new(),
                members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "member",
                    activated_sweep: "a",
                    evidence: evidence.clone(),
                }],
            },
            AuthorityScope {
                key: CHILD_SCOPE_KEY,
                sweeps: vec![SweepOutcome {
                    sweep_id: "b",
                    sequence: 2,
                    outcome: RecordOutcome::Failed,
                    authority_complete: false,
                    selected_prefixes: Vec::new(),
                    generation: 18,
                    authority_generation: 17,
                }],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![ResourceScope {
            scope: 0,
            resource: 0,
            last_seen: 7,
            evidence,
            edge_retirement: None,
            parent_identity: None,
        }],
    }
}

fn current_member_completion_fixture() -> AuthoritySnapshot<'static> {
    let mut snapshot = roundtrip_fixture();
    let root = &mut snapshot.scopes[0];
    root.sweeps[1].outcome = RecordOutcome::Complete;
    root.sweeps[1].authority_complete = true;
    root.sweeps[1].selected_prefixes = vec!["p"];
    root.sweeps[1].generation = 17;
    root.sweeps[1].authority_generation = 17;
    root.sweeps.push(SweepOutcome {
        sweep_id: "c",
        sequence: 3,
        outcome: RecordOutcome::Failed,
        authority_complete: false,
        selected_prefixes: Vec::new(),
        generation: 18,
        authority_generation: 17,
    });
    root.members[0].evidence = SweepEvidence {
        observed_sweep: "c",
        completed_sweeps: vec!["b"],
        missing_complete: 0,
    };
    snapshot
}

fn current_member_activation_offset(bytes: &[u8]) -> Option<usize> {
    let mut decoder = Decoder::new(bytes);
    if decoder.array().ok()? != Some(5) {
        return None;
    }
    decoder.u8().ok()?;
    decoder.u32().ok()?;
    if decoder.array().ok()? != Some(2) || decoder.array().ok()? != Some(4) {
        return None;
    }
    decoder.bytes().ok()?;
    let sweep_count = decoder.array().ok()?.filter(|count| *count == 3)?;
    for _ in 0..sweep_count {
        if decoder.array().ok()? != Some(7) {
            return None;
        }
        decoder.str().ok()?;
        decoder.u8().ok()?;
        decoder.bool().ok()?;
        let prefix_count = decoder.array().ok()??;
        for _ in 0..prefix_count {
            decoder.str().ok()?;
        }
        decoder.u64().ok()?;
        decoder.u64().ok()?;
        decoder.u64().ok()?;
    }
    if decoder.array().ok()? != Some(1) || decoder.array().ok()? != Some(6) {
        return None;
    }
    decoder.u32().ok()?;
    decoder.str().ok()?;
    let header = decoder.position();
    if decoder.str().ok()? != "a" {
        return None;
    }
    header.checked_add(1)
}

fn check_invalid_membership_lifetime_restore() -> bool {
    const INVALID_MEMBERSHIP: AuthorityCodecError =
        AuthorityCodecError::Invalid("invalid scope evidence");

    let mut expected = current_member_completion_fixture();
    assert_eq!(expected.validate(), Ok(()));
    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return false;
    };
    let mut malformed = bytes.clone();
    let activation = current_member_activation_offset(&malformed);
    assert!(activation.is_some());
    let Some(activation) = activation else {
        return false;
    };
    assert_eq!(malformed.get(activation), Some(&b'a'));
    let byte = malformed.get_mut(activation);
    assert!(byte.is_some());
    let Some(byte) = byte else {
        return false;
    };
    *byte = b'c';

    let mut destination = AuthoritySlot::default();
    assert_eq!(restore_into(&bytes, &mut destination), Ok(()));
    assert_eq!(destination.as_ref(), Some(&expected));
    let rejected = restore_into(&malformed, &mut destination);
    assert_eq!(rejected, Err(INVALID_MEMBERSHIP));
    let unchanged = destination.as_ref() == Some(&expected);
    assert!(unchanged);

    expected.scopes[0].members[0].activated_sweep = "c";
    assert_eq!(expected.validate(), Err(INVALID_MEMBERSHIP));
    assert_eq!(expected.encode(), Err(INVALID_MEMBERSHIP));
    rejected.is_err() && unchanged
}

#[kani::proof]
#[kani::unwind(64)]
fn production_accepted_membership_survives_invalid_lifetime_restore() {
    let preserved = check_invalid_membership_lifetime_restore();
    assert!(preserved);
    kani::cover!(
        preserved,
        "accepted membership remains after rejecting a later invalid lifetime"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_current_member_completion_must_follow_activation() {
    let mut snapshot = current_member_completion_fixture();
    assert_eq!(snapshot.scopes[0].sweeps[1].sequence, 2);
    assert_eq!(snapshot.scopes[0].sweeps[2].sequence, 3);
    assert_eq!(snapshot.validate(), Ok(()));
    kani::cover!(
        snapshot.scopes[0].members[0].activated_sweep == "a"
            && snapshot.scopes[0].members[0].evidence.completed_sweeps == ["b"],
        "member completion follows activation"
    );

    snapshot.scopes[0].members[0].activated_sweep = "c";
    assert_eq!(
        snapshot.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    assert_eq!(
        snapshot.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    kani::cover!(
        snapshot.scopes[0].members[0].activated_sweep == "c"
            && snapshot.scopes[0].members[0].evidence.completed_sweeps == ["b"],
        "member completion precedes activation and is rejected"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_authority_roundtrip_preserves_parent_links_and_sweep_evidence() {
    let snapshot = roundtrip_fixture();
    assert!(snapshot.validate().is_ok());
    let encoded = snapshot.encode();
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = AuthoritySnapshot::decode(&bytes);
        assert!(decoded.is_ok());
        if let Ok(roundtripped) = decoded {
            assert_eq!(roundtripped, snapshot);
            assert_eq!(
                roundtripped.parent_links,
                vec![ParentLink {
                    parent_scope: 0,
                    child_scope: 1,
                }]
            );
            assert_eq!(roundtripped.scopes[0].sweeps[0].sweep_id, "a");
            assert_eq!(roundtripped.scopes[0].sweeps[1].sweep_id, "b");
            assert!(matches!(
                roundtripped.retirement_members.as_slice(),
                [row] if row.evidence.completed_sweeps == ["a"]
                    && row.evidence.observed_sweep == "b"
                    && row.last_seen == 7
            ));
            kani::cover!(
                roundtripped.parent_links.len() == 1 && roundtripped.retirement_members.len() == 1,
                "links and historical sweep evidence survive roundtrip"
            );
        }
    }
}

fn check_invalid_scope_link_restore(parent: u8, child: u8) -> bool {
    const INVALID_LINK: AuthorityCodecError =
        AuthorityCodecError::Invalid("parent link scope index out of range");

    let mut expected = roundtrip_fixture();
    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return false;
    };
    let mut malformed = bytes.clone();
    let wire_link = match malformed.split_last_chunk_mut::<11>() {
        Some(([.., 0x81, 0x82, wire_parent @ 0, wire_child @ 1], retirement))
            if retirement == b"\x81\x86\0\0\x07\x61b\x81\x61a\0" =>
        {
            Some((wire_parent, wire_child))
        }
        _ => None,
    };
    assert!(wire_link.is_some());
    let Some((wire_parent, wire_child)) = wire_link else {
        return false;
    };
    *wire_parent = parent;
    *wire_child = child;

    let mut destination = AuthoritySlot::default();
    let admitted = restore_into(&bytes, &mut destination);
    assert_eq!(admitted, Ok(()));
    assert_eq!(destination.as_ref(), Some(&expected));
    let rejected = restore_into(&malformed, &mut destination);
    assert_eq!(rejected, Err(INVALID_LINK));
    let unchanged = destination.as_ref() == Some(&expected);
    assert!(unchanged);

    let link = expected.parent_links.first_mut();
    assert!(link.is_some());
    let Some(link) = link else {
        return false;
    };
    *link = ParentLink {
        parent_scope: u32::from(parent),
        child_scope: u32::from(child),
    };
    assert_eq!(expected.encode(), Err(INVALID_LINK));
    let invalid = expected.validate();
    assert_eq!(invalid, Err(INVALID_LINK));
    admitted.is_ok() && rejected.is_err() && unchanged && invalid.is_err()
}

#[kani::proof]
#[kani::unwind(64)]
fn production_authority_rejects_invalid_scope_links_without_stale_success() {
    if kani::any::<bool>() {
        let unchanged = check_invalid_scope_link_restore(2, 1);
        kani::cover!(
            unchanged,
            "invalid parent rejected without replacing destination"
        );
    } else {
        let unchanged = check_invalid_scope_link_restore(0, 2);
        kani::cover!(
            unchanged,
            "invalid child rejected without replacing destination"
        );
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn production_scope_evidence_requires_anchored_complete_authority() {
    let valid = roundtrip_fixture();
    assert!(valid.validate().is_ok());
    let mut invalid = valid.clone();
    invalid.scopes[0].sweeps[0].outcome = RecordOutcome::Failed;
    assert_eq!(
        invalid.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    invalid = valid.clone();
    invalid.scopes[0].sweeps[0].generation = 18;
    assert_eq!(
        invalid.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    invalid = valid.clone();
    invalid.scopes[0].sweeps[0].selected_prefixes = vec![""];
    assert_eq!(
        invalid.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    invalid = valid.clone();
    invalid.scopes[0].sweeps.remove(0);
    assert_eq!(
        invalid.validate(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    kani::cover!(
        invalid.validate().is_err(),
        "unanchored completion evidence rejected"
    );
}

fn inherited_reobservation_fixture(
    alternative_observed: &'static str,
) -> AuthoritySnapshot<'static> {
    let sweep = |sweep_id, sequence, complete| SweepOutcome {
        sweep_id,
        sequence,
        outcome: if complete {
            RecordOutcome::Complete
        } else {
            RecordOutcome::Failed
        },
        authority_complete: complete,
        selected_prefixes: if complete { vec!["p"] } else { Vec::new() },
        generation: 1,
        authority_generation: 1,
    };
    AuthoritySnapshot {
        resource_count: 1,
        scopes: vec![
            AuthorityScope {
                key: ROOT_SCOPE_KEY,
                sweeps: vec![
                    sweep("a", 2, false),
                    sweep("b", 4, true),
                    sweep("c", 5, true),
                    sweep("d", 6, true),
                    sweep("e", 7, true),
                ],
                members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "alternative",
                    activated_sweep: alternative_observed,
                    evidence: SweepEvidence {
                        observed_sweep: alternative_observed,
                        completed_sweeps: Vec::new(),
                        missing_complete: 0,
                    },
                }],
                retired_members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "target",
                    activated_sweep: "b",
                    evidence: SweepEvidence {
                        observed_sweep: "b",
                        completed_sweeps: vec!["c", "d"],
                        missing_complete: 2,
                    },
                }],
            },
            AuthorityScope {
                key: CHILD_SCOPE_KEY,
                sweeps: vec![sweep("d", 6, false), sweep("e", 7, false)],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![ResourceScope {
            scope: 1,
            resource: 0,
            last_seen: 7,
            evidence: SweepEvidence {
                observed_sweep: "e",
                completed_sweeps: vec!["d"],
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        }],
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn production_inherited_reobservation_checks_drain_time_alternatives() {
    let choice: [bool; 2] = kani::any();
    let (sequence, alternative_observed) = match choice {
        [false, false] => (2, "a"),
        [false, true] => (5, "c"),
        [true, false] => (6, "d"),
        [true, true] => (7, "e"),
    };
    let mut snapshot = inherited_reobservation_fixture(alternative_observed);
    assert_eq!(
        snapshot.parent_links,
        vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    let parent_drain = snapshot.scopes[0]
        .sweeps
        .iter()
        .find(|sweep| sweep.sweep_id == "d")
        .map(|sweep| (sweep.sequence, sweep.is_authoritative_completion("d")));
    let child_drain = snapshot.scopes[1]
        .sweeps
        .iter()
        .find(|sweep| sweep.sweep_id == "d")
        .map(|sweep| (sweep.sequence, sweep.outcome));
    assert_eq!(parent_drain, Some((6, true)));
    assert_eq!(child_drain, Some((6, RecordOutcome::Failed)));

    let decision = snapshot.validate();
    let blocked = Err(AuthorityCodecError::Invalid(
        "invalid resource scope evidence",
    ));
    assert_eq!(decision, if sequence <= 6 { blocked } else { Ok(()) });
    if sequence == 7 {
        snapshot.parent_links.clear();
        assert_eq!(
            snapshot.validate(),
            Err(AuthorityCodecError::Invalid("invalid scope evidence"))
        );
        snapshot.parent_links = vec![ParentLink {
            parent_scope: 2,
            child_scope: 1,
        }];
        assert_eq!(
            snapshot.validate(),
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            ))
        );
    }
    kani::cover!(
        sequence == 2 && decision.is_err(),
        "live alternative observed at sequence two"
    );
    kani::cover!(
        sequence == 5 && decision.is_err(),
        "alternative observed just before drain"
    );
    kani::cover!(
        sequence == 6 && decision.is_err(),
        "alternative observed on drain"
    );
    kani::cover!(
        sequence == 7 && decision.is_ok(),
        "linked inherited authority survives child failure at parent drain and reobservation"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_overlapping_membership_alone_blocks_inherited_retirement() {
    let overlaps_at_drain: bool = kani::any();
    let alternative_observed = if overlaps_at_drain { "c" } else { "e" };
    let snapshot = inherited_reobservation_fixture(alternative_observed);
    let result = snapshot.validate();
    let expected = if overlaps_at_drain {
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence",
        ))
    } else {
        Ok(())
    };
    assert_eq!(result, expected);
    kani::cover!(
        overlaps_at_drain && result.is_err(),
        "membership overlaps the inherited retirement drain"
    );
    kani::cover!(
        !overlaps_at_drain && result.is_ok(),
        "otherwise identical membership begins after the retirement drain"
    );
}

const INVALID_RESOURCE_EVIDENCE: AuthorityCodecError =
    AuthorityCodecError::Invalid("invalid resource scope evidence");
const EDGE_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x08Describe\x01\
    \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06parent";
const SURVIVOR_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";
const PARENTED_SURVIVOR_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\x01\
    \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06second";

fn edge_identity(id: &'static str) -> ParentResourceIdentity<'static> {
    ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id,
    }
}

fn edge_evidence(
    observed_sweep: &'static str,
    completed_sweeps: Vec<&'static str>,
    missing_complete: u8,
) -> SweepEvidence<'static> {
    SweepEvidence {
        observed_sweep,
        completed_sweeps,
        missing_complete,
    }
}

fn edge_rows() -> Vec<ResourceScope<'static>> {
    let parent = edge_identity("parent");
    let child = edge_identity("child");
    let native = |scope, resource, identity, evidence| ResourceScope {
        scope,
        resource,
        last_seen: 3,
        evidence,
        edge_retirement: None,
        parent_identity: Some(identity),
    };
    vec![
        native(0, 1, parent, edge_evidence("a", vec!["b", "c"], 2)),
        native(
            0,
            2,
            edge_identity("second"),
            edge_evidence("a", vec!["b", "c"], 2),
        ),
        native(2, 0, child, edge_evidence("c", Vec::new(), 0)),
        ResourceScope {
            edge_retirement: Some(EdgeRetirement {
                parent_scope: 0,
                parent_region: parent.region,
                parent_kind: parent.kind,
                parent_id: parent.id,
                parent_observed_sweep: "a",
                parent_first_miss: "b",
                owner_census: EdgeOwnerCensus {
                    parent_account: parent.account,
                    parent_region: parent.region,
                    parent_kind: parent.kind,
                    parent_id: parent.id,
                    drain_sweep: "c",
                    parent_resource: 1,
                    child_scope: 1,
                    child_resource: 0,
                    parent_source_count: 1,
                    live_alternate_owners: 0,
                    complete_at_drain: true,
                },
            }),
            ..native(1, 0, child, edge_evidence("a", vec!["c"], 2))
        },
    ]
}

fn edge_sweep(sweep_id: &'static str, sequence: u64) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id,
        sequence,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: vec!["p"],
        generation: 1,
        authority_generation: 1,
    }
}

fn exclusive_edge_fixture() -> AuthoritySnapshot<'static> {
    let scope = |key, sweeps| AuthorityScope {
        key,
        sweeps,
        members: Vec::new(),
        retired_members: Vec::new(),
    };
    let mut root = scope(
        ROOT_SCOPE_KEY,
        vec![
            edge_sweep("a", 1),
            edge_sweep("b", 2),
            edge_sweep("c", 3),
            edge_sweep("d", 4),
        ],
    );
    root.members.push(ScopeMember {
        child_scope: 1,
        member_id: "sibling",
        activated_sweep: "d",
        evidence: edge_evidence("d", Vec::new(), 0),
    });
    root.retired_members.push(ScopeMember {
        child_scope: 1,
        member_id: "owner",
        activated_sweep: "a",
        evidence: edge_evidence("a", vec!["b", "c"], 2),
    });
    AuthoritySnapshot {
        resource_count: 3,
        scopes: vec![
            root,
            scope(EDGE_SCOPE_KEY, vec![edge_sweep("a", 1), edge_sweep("c", 3)]),
            scope(SURVIVOR_SCOPE_KEY, vec![edge_sweep("c", 3)]),
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: edge_rows(),
    }
}

const EDGE_CHILD_IDENTITY: &[u8] = b"\x84\x6c123456789012\x66global\x6fAWS::S3::Bucket\x65child";

fn replace_edge_parent_ordinal(bytes: &mut [u8]) -> Option<()> {
    let ([.., 0x61, b'c', parent @ 1, 1, 0, 1, 0, 0xf5], identity) =
        bytes.split_last_chunk_mut::<{ EDGE_CHILD_IDENTITY.len() }>()?
    else {
        return None;
    };
    if identity.as_slice() != EDGE_CHILD_IDENTITY {
        return None;
    }
    *parent = 2;
    Some(())
}

fn native_identity_id_offset(
    bytes: &[u8],
    end: usize,
    identity: &ParentResourceIdentity<'_>,
) -> Option<usize> {
    let start = end.checked_sub(identity.id.len())?;
    let header = start.checked_sub(1)?;
    let encoded_length = u8::try_from(identity.id.len()).ok()?.checked_add(0x60)?;
    if bytes.get(header) != Some(&encoded_length)
        || bytes.get(start..end)? != identity.id.as_bytes()
    {
        return None;
    }
    Some(start)
}

fn edge_fixture_scopes(bytes: &[u8]) -> Option<Decoder<'_>> {
    let mut decoder = Decoder::new(bytes);
    if decoder.array().ok()? != Some(5)
        || decoder.u8().ok()? != 6
        || decoder.u32().ok()? != 3
        || decoder.array().ok()? != Some(3)
    {
        return None;
    }
    Some(decoder)
}

fn edge_fixture_rows(bytes: &[u8]) -> Option<Decoder<'_>> {
    let mut decoder = edge_fixture_scopes(bytes)?;
    for _ in 0..3 {
        decode_scope(&mut decoder).ok()?;
    }
    if decoder.array().ok()? != Some(1)
        || decoder.array().ok()? != Some(2)
        || decoder.u32().ok()? != 0
        || decoder.u32().ok()? != 1
        || decoder.array().ok()? != Some(4)
    {
        return None;
    }
    Some(decoder)
}

fn native_edge_completion_offset(
    bytes: &[u8],
    target_scope: u32,
    target_resource: u32,
    target_ordinal: usize,
    completion: &str,
) -> Option<usize> {
    let mut decoder = edge_fixture_rows(bytes)?;
    let mut offset = None;
    for _ in 0..4 {
        let Some(fields @ 6..=8) = decoder.array().ok()? else {
            return None;
        };
        let scope = decoder.u32().ok()?;
        let resource = decoder.u32().ok()?;
        decoder.i64().ok()?;
        if decoder.array().ok()? != Some(3) {
            return None;
        }
        decoder.str().ok()?;
        let count = usize::try_from(decoder.array().ok()??).ok()?;
        scan_completion_offsets(
            &mut decoder,
            count,
            scope == target_scope && resource == target_resource,
            target_ordinal,
            completion,
            &mut offset,
        )?;
        decoder.u8().ok()?;
        decode_edge_fields(&mut decoder, fields)?;
    }
    (decoder.position() == bytes.len()).then_some(offset?)
}

fn scan_completion_offsets(
    decoder: &mut Decoder<'_>,
    count: usize,
    targeted: bool,
    target_ordinal: usize,
    completion: &str,
    offset: &mut Option<usize>,
) -> Option<()> {
    for ordinal in 0..count {
        let start = decoder.position();
        let sweep = decoder.str().ok()?;
        if targeted && ordinal == target_ordinal && sweep == completion {
            record_completion_offset(offset, start)?;
        }
    }
    Some(())
}

fn record_completion_offset(offset: &mut Option<usize>, start: usize) -> Option<()> {
    let recorded = start.checked_add(1)?;
    if offset.replace(recorded).is_some() {
        return None;
    }
    Some(())
}

fn decode_edge_fields(decoder: &mut Decoder<'_>, fields: u64) -> Option<()> {
    match fields {
        6 => {}
        7 => {
            EdgeRetirement::decode(decoder).ok()?;
        }
        8 => {
            if decoder.datatype().ok()? == minicbor::data::Type::Null {
                decoder.null().ok()?;
            } else {
                EdgeRetirement::decode(decoder).ok()?;
            }
            ParentResourceIdentity::decode(decoder).ok()?;
        }
        _ => return None,
    }
    Some(())
}

fn native_early_sweep_offsets(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut decoder = edge_fixture_scopes(bytes)?;
    for scope_ordinal in 0..3 {
        if decoder.array().ok()? != Some(4) {
            return None;
        }
        decoder.bytes().ok()?;
        let sweep_count = usize::try_from(decoder.array().ok()??).ok()?;
        if let Some(offsets) = scan_early_sweeps(&mut decoder, sweep_count, scope_ordinal == 2)? {
            return Some(offsets);
        }
        for _ in 0..2 {
            skip_scope_members(&mut decoder)?;
        }
    }
    None
}

fn skip_scope_members(decoder: &mut Decoder<'_>) -> Option<()> {
    let member_count = usize::try_from(decoder.array().ok()??).ok()?;
    for _ in 0..member_count {
        ScopeMember::decode(decoder).ok()?;
    }
    Some(())
}

fn scan_early_sweeps(
    decoder: &mut Decoder<'_>,
    sweep_count: usize,
    targeted: bool,
) -> Option<Option<(usize, usize)>> {
    for _ in 0..sweep_count {
        if let Some(offsets) = scan_early_sweep(decoder, targeted)? {
            return Some(Some(offsets));
        }
    }
    Some(None)
}

fn scan_early_sweep(decoder: &mut Decoder<'_>, targeted: bool) -> Option<Option<(usize, usize)>> {
    if decoder.array().ok()? != Some(7) {
        return None;
    }
    let sweep_id = decoder.str().ok()?;
    let outcome = decoder.position();
    decoder.u8().ok()?;
    let authority = decoder.position();
    decoder.bool().ok()?;
    let prefix_count = usize::try_from(decoder.array().ok()??).ok()?;
    for _ in 0..prefix_count {
        decoder.str().ok()?;
    }
    decoder.u64().ok()?;
    decoder.u64().ok()?;
    decoder.u64().ok()?;
    Some((targeted && sweep_id == "x").then_some((outcome, authority)))
}

fn roll_native_edge_completion(bytes: &mut Vec<u8>) -> Option<()> {
    let (seen_offset, count_offset, insertion_offset) = {
        let mut decoder = edge_fixture_rows(bytes)?;
        let mut target = None;
        for _ in 0..4 {
            let Some(fields @ 6..=8) = decoder.array().ok()? else {
                return None;
            };
            let scope = decoder.u32().ok()?;
            let resource = decoder.u32().ok()?;
            let seen_offset = decoder.position();
            decoder.i64().ok()?;
            if decoder.array().ok()? != Some(3) {
                return None;
            }
            decoder.str().ok()?;
            let count_offset = decoder.position();
            let count = usize::try_from(decoder.array().ok()??).ok()?;
            let mut insertion_offset = None;
            for _ in 0..count {
                insertion_offset = Some(decoder.position());
                decoder.str().ok()?;
            }
            decoder.u8().ok()?;
            decode_edge_fields(&mut decoder, fields)?;
            if scope == 1 && resource == 0 {
                record_roll_target(
                    &mut target,
                    count,
                    (seen_offset, count_offset, insertion_offset?),
                )?;
            }
        }
        if decoder.position() != bytes.len() {
            return None;
        }
        target?
    };
    if bytes.get(seen_offset) != Some(&3) || bytes.get(count_offset) != Some(&0x81) {
        return None;
    }
    bytes[count_offset] = 0x82;
    bytes[seen_offset] = 5;
    bytes.splice(insertion_offset..insertion_offset, [0x61, b'd']);
    Some(())
}

fn record_roll_target(
    target: &mut Option<(usize, usize, usize)>,
    count: usize,
    offsets: (usize, usize, usize),
) -> Option<()> {
    if count != 1 || target.is_some() {
        return None;
    }
    *target = Some(offsets);
    Some(())
}

fn native_owner_id_offsets(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut decoder = edge_fixture_rows(bytes)?;
    let mut parent_id = None;
    let mut unrelated_id = None;
    for _ in 0..4 {
        let row = ResourceScope::decode(&mut decoder).ok()?;
        match (row.scope, row.resource, row.parent_identity.as_ref()) {
            (0, 1, Some(identity)) if identity.id == "parent" => {
                parent_id = Some(native_identity_id_offset(
                    bytes,
                    decoder.position(),
                    identity,
                )?);
            }
            (0, 2, Some(identity)) if identity.id == "second" => {
                unrelated_id = Some(native_identity_id_offset(
                    bytes,
                    decoder.position(),
                    identity,
                )?);
            }
            _ => {}
        }
    }
    (decoder.position() == bytes.len()).then_some((parent_id?, unrelated_id?))
}

fn edge_owner_source_count_offset(bytes: &[u8]) -> Option<usize> {
    let mut decoder = edge_fixture_rows(bytes)?;
    for _ in 0..3 {
        ResourceScope::decode(&mut decoder).ok()?;
    }
    if decoder.array().ok()? != Some(8) || decoder.u32().ok()? != 1 || decoder.u32().ok()? != 0 {
        return None;
    }
    decoder.i64().ok()?;
    decoder.str().ok()?;
    if decoder.array().ok()? != Some(1) {
        return None;
    }
    decoder.str().ok()?;
    decoder.u8().ok()?;
    if decoder.array().ok()? != Some(7) {
        return None;
    }
    decoder.u32().ok()?;
    for _ in 0..5 {
        decoder.str().ok()?;
    }
    if decoder.array().ok()? != Some(11) {
        return None;
    }
    for _ in 0..5 {
        decoder.str().ok()?;
    }
    for _ in 0..3 {
        decoder.u32().ok()?;
    }
    let offset = decoder.position();
    let (census_tail, identity) = bytes
        .get(offset..)?
        .split_last_chunk::<{ EDGE_CHILD_IDENTITY.len() }>()?;
    (census_tail == [1, 0, 0xf5] && identity.as_slice() == EDGE_CHILD_IDENTITY).then_some(offset)
}

fn alter_edge_owner_source_count(bytes: &mut [u8]) -> Option<()> {
    let offset = edge_owner_source_count_offset(bytes)?;
    *bytes.get_mut(offset)? = 2;
    Some(())
}

fn swap_native_owner_identities(bytes: &mut [u8]) -> Option<()> {
    let (parent_id, unrelated_id) = native_owner_id_offsets(bytes)?;
    let parent_end = parent_id.checked_add("parent".len())?;
    let gap = unrelated_id.checked_sub(parent_end)?;
    let (_, parent_and_after) = bytes.split_at_mut(parent_id);
    let (parent, after_parent) = parent_and_after.split_at_mut("parent".len());
    let (_, after_gap) = after_parent.split_at_mut(gap);
    let unrelated = after_gap.get_mut(.."second".len())?;
    parent.swap_with_slice(unrelated);
    Some(())
}

#[kani::proof]
#[kani::unwind(64)]
fn production_restore_binds_edge_parent_and_checks_live_membership_at_drain() {
    let mut expected = exclusive_edge_fixture();
    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(image) = encoded else { return };
    let choice: [bool; 2] = kani::any();
    let mut candidate;
    let mut slot = AuthoritySlot::default();
    assert_eq!(restore_into(&image, &mut slot), Ok(()));
    assert_eq!(slot.as_ref(), Some(&expected));

    let input = match choice {
        [false, false] => image.as_slice(),
        [false, true] => {
            candidate = image.clone();
            assert_eq!(replace_edge_parent_ordinal(&mut candidate), Some(()));
            candidate.as_slice()
        }
        [true, archived] => {
            let root = &mut expected.scopes[0];
            if archived {
                root.retired_members[0].evidence.completed_sweeps[1] = "d";
            } else {
                root.members[0].activated_sweep = "c";
            }
            let encoded = expected.encode();
            assert!(encoded.is_ok());
            let Ok(changed) = encoded else { return };
            candidate = changed;
            candidate.as_slice()
        }
    };
    let decision = restore_into(input, &mut slot);
    let expected_decision = if choice == [false, true] {
        Err(INVALID_RESOURCE_EVIDENCE)
    } else {
        Ok(())
    };
    assert_eq!(decision, expected_decision);
    let matches_expected = slot.as_ref() == Some(&expected);
    assert!(matches_expected);
    let accepted = decision.is_ok() && matches_expected;
    kani::cover!(
        choice == [false, false] && accepted,
        "unchanged edge restores"
    );
    kani::cover!(
        choice == [false, true] && decision == Err(INVALID_RESOURCE_EVIDENCE) && matches_expected,
        "same-scope ordinal with identical retirement history but a different key is rejected"
    );
    kani::cover!(
        choice == [true, false] && accepted,
        "sibling membership starts at the cut without changing the resource edge"
    );
    kani::cover!(
        choice == [true, true] && accepted,
        "archived membership remains live at the cut without changing the resource edge"
    );
}

fn reassign_survivor_parent(bytes: &mut [u8]) -> Option<()> {
    let mut decoder = edge_fixture_scopes(bytes)?;
    for _ in 0..2 {
        decode_scope(&mut decoder).ok()?;
    }
    if decoder.array().ok()? != Some(4) || decoder.bytes().ok()? != PARENTED_SURVIVOR_SCOPE_KEY {
        return None;
    }
    let end = decoder.position();
    *bytes.get_mut(..end)?.last_chunk_mut::<6>()? = *b"parent";
    Some(())
}

#[kani::proof]
#[kani::unwind(64)]
fn production_restore_rejects_reassigning_the_surviving_edge_to_a_retiring_parent() {
    let mut expected = exclusive_edge_fixture();
    expected.scopes[0].members[0].activated_sweep = "c";
    expected.scopes[2].key = PARENTED_SURVIVOR_SCOPE_KEY;
    expected.scopes[2].sweeps.insert(0, edge_sweep("a", 1));
    expected.parent_links.push(ParentLink {
        parent_scope: 0,
        child_scope: 2,
    });
    expected.retirement_members[1].evidence = edge_evidence("c", Vec::new(), 0);
    expected.retirement_members[2].evidence = edge_evidence("a", vec!["c"], 1);

    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(image) = encoded else { return };
    let mut reassigned = image.clone();
    assert_eq!(reassign_survivor_parent(&mut reassigned), Some(()));

    let mut slot = AuthoritySlot::default();
    let admitted = restore_into(&image, &mut slot);
    assert_eq!(admitted, Ok(()));
    assert_eq!(slot.as_ref(), Some(&expected));
    kani::cover!(
        admitted.is_ok() && slot.as_ref() == Some(&expected),
        "older complete source survives the cut through its live parent"
    );

    let rejected = restore_into(&reassigned, &mut slot);
    assert_eq!(rejected, Err(INVALID_RESOURCE_EVIDENCE));
    assert_eq!(slot.as_ref(), Some(&expected));
    kani::cover!(
        rejected == Err(INVALID_RESOURCE_EVIDENCE) && slot.as_ref() == Some(&expected),
        "reassigning only the source edge to a retiring parent removes the survivor"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_native_rows_enforce_identity_binding_without_an_edge() {
    let [same_ordinal, same_key]: [bool; 2] = kani::any();
    let mut snapshot = roundtrip_fixture();
    snapshot.resource_count = 2;
    let first = snapshot.retirement_members.first_mut();
    assert!(first.is_some());
    let Some(first) = first else { return };
    first.parent_identity = Some(edge_identity("parent"));
    snapshot.retirement_members.push(ResourceScope {
        scope: 1,
        resource: u32::from(!same_ordinal),
        last_seen: 7,
        evidence: edge_evidence("b", Vec::new(), 0),
        edge_retirement: None,
        parent_identity: Some(edge_identity(if same_key { "parent" } else { "second" })),
    });
    let decision = snapshot.validate();
    let expected = if same_ordinal == same_key {
        Ok(())
    } else {
        Err(INVALID_RESOURCE_EVIDENCE)
    };
    assert_eq!(decision, expected);
    let accepted = decision.is_ok();
    let rejected = decision == Err(INVALID_RESOURCE_EVIDENCE);
    kani::cover!(
        same_ordinal && same_key && accepted,
        "shared ordinal and key"
    );
    kani::cover!(
        !same_ordinal && !same_key && accepted,
        "distinct ordinals and keys"
    );
    kani::cover!(
        same_ordinal && !same_key && rejected,
        "ordinal aliases two keys"
    );
    kani::cover!(
        !same_ordinal && same_key && rejected,
        "key aliases two ordinals"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_restore_binds_native_owner_and_excludes_unrelated_source() {
    let expected = exclusive_edge_fixture();
    let encoded = expected.encode();
    assert!(encoded.is_ok());
    let Ok(image) = encoded else { return };
    let [bad_census, bad_owner_binding]: [bool; 2] = kani::any();
    let invalid = bad_census || bad_owner_binding;
    let mut conflicting;
    let mut slot = AuthoritySlot::default();
    let admitted = restore_into(&image, &mut slot);
    assert_eq!(admitted, Ok(()));
    assert_eq!(slot.as_ref(), Some(&expected));
    kani::cover!(
        admitted.is_ok() && slot.as_ref() == Some(&expected),
        "valid parent sources are admitted before a later restore"
    );

    let input = if invalid {
        conflicting = image.clone();
        if bad_census {
            assert_eq!(alter_edge_owner_source_count(&mut conflicting), Some(()));
        }
        if bad_owner_binding {
            assert_eq!(swap_native_owner_identities(&mut conflicting), Some(()));
        }
        conflicting.as_slice()
    } else {
        image.as_slice()
    };
    let rejected = restore_into(input, &mut slot);
    assert_eq!(
        rejected,
        if invalid {
            Err(INVALID_RESOURCE_EVIDENCE)
        } else {
            Ok(())
        }
    );
    assert_eq!(slot.as_ref(), Some(&expected));
    kani::cover!(
        !invalid && rejected.is_ok() && slot.as_ref() == Some(&expected),
        "unchanged source evidence remains admissible"
    );
    kani::cover!(
        bad_census
            && !bad_owner_binding
            && rejected == Err(INVALID_RESOURCE_EVIDENCE)
            && slot.as_ref() == Some(&expected),
        "incorrect edge census count is rejected without replacing admitted state"
    );
    kani::cover!(
        !bad_census
            && bad_owner_binding
            && rejected == Err(INVALID_RESOURCE_EVIDENCE)
            && slot.as_ref() == Some(&expected),
        "swapped native owner evidence is rejected without replacing admitted state"
    );
    kani::cover!(
        bad_census
            && bad_owner_binding
            && rejected == Err(INVALID_RESOURCE_EVIDENCE)
            && slot.as_ref() == Some(&expected),
        "mixed malformed census and native-source evidence preserve admitted state"
    );
}

fn native_chronology_fixture() -> Option<AuthoritySnapshot<'static>> {
    let mut snapshot = exclusive_edge_fixture();
    for sweep in snapshot
        .scopes
        .iter_mut()
        .flat_map(|scope| &mut scope.sweeps)
    {
        match sweep.sweep_id {
            "c" => sweep.sequence = 4,
            "d" => sweep.sequence = 5,
            _ => {}
        }
    }
    let [_, _, alternate] = snapshot.scopes.as_mut_slice() else {
        return None;
    };
    alternate.sweeps.clear();
    let mut early = edge_sweep("x", 3);
    early.outcome = RecordOutcome::Partial;
    early.authority_complete = false;
    alternate.sweeps.extend([
        edge_sweep("a", 1),
        edge_sweep("b", 2),
        early,
        edge_sweep("d", 5),
    ]);
    let [parent, unrelated, survivor, _] = snapshot.retirement_members.as_mut_slice() else {
        return None;
    };
    for owner in [parent, unrelated] {
        owner.evidence.completed_sweeps = vec!["b", "d"];
    }
    survivor.evidence = edge_evidence("a", vec!["b", "d"], 2);
    Some(snapshot)
}

#[kani::proof]
#[kani::unwind(64)]
fn production_native_chronology_derives_first_two_misses() {
    let [early_authoritative, skipped_first]: [bool; 2] = kani::any();
    let admitted_snapshot = native_chronology_fixture();
    assert!(admitted_snapshot.is_some());
    let Some(admitted_snapshot) = admitted_snapshot else {
        return;
    };
    let resources = edge_native_resources();
    assert!(resources.is_ok());
    let Ok(resources) = resources else { return };
    let admitted_image = admitted_snapshot.encode();
    assert!(admitted_image.is_ok());
    let Ok(admitted_image) = admitted_image else {
        return;
    };
    let mut slot = NativeAuthoritySlot::default();
    let admitted =
        restore_native_into(&admitted_image, &resources, &EDGE_NATIVE_SOURCES, &mut slot);
    assert_eq!(admitted, Ok(()));
    assert_eq!(slot.as_ref(), Some(&admitted_snapshot));
    kani::cover!(
        admitted.is_ok(),
        "partial early sweep leaves the survivor live through the cut"
    );
    let initial_evidence = slot
        .as_ref()
        .and_then(|verified| verified.retirement_members.get(2))
        .map(|row| row.evidence.clone());
    assert!(initial_evidence.is_some());
    let Some(initial_evidence) = initial_evidence else {
        return;
    };

    let sweep_offsets = native_early_sweep_offsets(&admitted_image);
    let first_miss = native_edge_completion_offset(&admitted_image, 2, 0, 0, "b");
    assert!(sweep_offsets.is_some() && first_miss.is_some());
    let (Some((outcome_offset, authority_offset)), Some(first_miss_offset)) =
        (sweep_offsets, first_miss)
    else {
        return;
    };
    let mut candidate_image = admitted_image;
    if early_authoritative {
        assert_eq!(candidate_image.get(outcome_offset), Some(&1));
        assert_eq!(candidate_image.get(authority_offset), Some(&0xf4));
        candidate_image[outcome_offset] = 0;
        candidate_image[authority_offset] = 0xf5;
    }
    if skipped_first {
        assert_eq!(candidate_image.get(first_miss_offset), Some(&b'b'));
        candidate_image[first_miss_offset] = b'x';
    }
    let result = restore_native_into(
        &candidate_image,
        &resources,
        &EDGE_NATIVE_SOURCES,
        &mut slot,
    );
    let accepted = !early_authoritative && !skipped_first;
    assert_eq!(
        result,
        if accepted {
            Ok(())
        } else {
            Err(INVALID_RESOURCE_EVIDENCE)
        }
    );
    assert_eq!(slot.as_ref(), Some(&admitted_snapshot));
    kani::cover!(
        early_authoritative && !skipped_first && result == Err(INVALID_RESOURCE_EVIDENCE),
        "the historical second authoritative miss retires the survivor before the cut"
    );
    kani::cover!(
        early_authoritative && skipped_first && result == Err(INVALID_RESOURCE_EVIDENCE),
        "claiming the later miss as the first is rejected without replacing admitted state"
    );
    kani::cover!(
        !early_authoritative && skipped_first && result == Err(INVALID_RESOURCE_EVIDENCE),
        "a partial early sweep cannot be claimed as the first miss"
    );
    kani::cover!(
        !early_authoritative && !skipped_first && result.is_ok(),
        "unchanged first and second native misses remain admissible"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_native_restore_preserves_edge_cut_with_rolled_completion() {
    let mut snapshot = exclusive_edge_fixture();
    let Some(parent) = snapshot
        .retirement_members
        .iter_mut()
        .find(|row| row.scope == 0 && row.resource == 1)
    else {
        return;
    };
    parent.evidence.completed_sweeps = vec!["b", "d"];

    let Some(detached) = snapshot
        .retirement_members
        .iter_mut()
        .find(|row| row.edge_retirement.is_some())
    else {
        return;
    };
    detached.last_seen = 5;
    detached.evidence.completed_sweeps = vec!["c", "d"];
    assert_eq!(
        detached
            .edge_retirement
            .as_ref()
            .map(|edge| edge.owner_census.drain_sweep),
        Some("c")
    );

    let resources = edge_native_resources();
    assert!(resources.is_ok());
    let Ok(resources) = resources else { return };
    let encoded = snapshot.encode();
    assert!(encoded.is_ok());
    let Ok(image) = encoded else { return };
    let mut slot = NativeAuthoritySlot::default();
    let admitted = restore_native_into(&image, &resources, &EDGE_NATIVE_SOURCES, &mut slot);
    assert_eq!(admitted, Ok(()));
    assert_eq!(slot.as_ref(), Some(&snapshot));

    let restored_parent = slot.as_ref().and_then(|verified| {
        verified
            .retirement_members
            .iter()
            .find(|row| row.scope == 0 && row.resource == 1)
    });
    assert!(restored_parent.is_some());
    let Some(restored_parent) = restored_parent else {
        return;
    };
    assert_eq!(restored_parent.evidence.completed_sweeps, ["b", "d"]);

    let restored_edge = slot.as_ref().and_then(|verified| {
        verified
            .retirement_members
            .iter()
            .find(|row| row.edge_retirement.is_some())
    });
    assert!(restored_edge.is_some());
    let Some(restored_edge) = restored_edge else {
        return;
    };
    assert_eq!(restored_edge.evidence.completed_sweeps, ["c", "d"]);
    assert_eq!(
        restored_edge
            .edge_retirement
            .as_ref()
            .map(|edge| edge.owner_census.drain_sweep),
        Some("c")
    );
    kani::cover!(
        admitted.is_ok()
            && restored_parent.evidence.completed_sweeps.last().copied() == Some("d")
            && restored_edge.evidence.completed_sweeps.as_slice() == ["c", "d"]
            && restored_edge
                .edge_retirement
                .as_ref()
                .is_some_and(|edge| edge.owner_census.drain_sweep == "c"),
        "native restore preserves the immutable edge cut while source completions roll forward"
    );

    let completion_offset = native_edge_completion_offset(&image, 1, 0, 1, "d");
    assert!(completion_offset.is_some());
    let Some(completion_offset) = completion_offset else {
        return;
    };
    let mut stale_image = image.clone();
    assert_eq!(stale_image.get(completion_offset), Some(&b'd'));
    stale_image[completion_offset] = b'c';
    let stale = restore_native_into(&stale_image, &resources, &EDGE_NATIVE_SOURCES, &mut slot);
    assert_eq!(stale, Err(INVALID_RESOURCE_EVIDENCE));
    assert_eq!(slot.as_ref(), Some(&snapshot));
    kani::cover!(
        stale == Err(INVALID_RESOURCE_EVIDENCE) && slot.as_ref() == Some(&snapshot),
        "duplicate historical cut in place of rolled completion is rejected without replacing restored state"
    );

    let substitute_parent_source: bool = kani::any();
    let mut sources = EDGE_NATIVE_SOURCES;
    let [_, _, parent_source, _] = &mut sources;
    if substitute_parent_source {
        *parent_source = (1, SURVIVOR_SCOPE_KEY);
    }
    let result = restore_native_into(&image, &resources, &sources, &mut slot);
    let expected = if substitute_parent_source {
        Err(INVALID_RESOURCE_EVIDENCE)
    } else {
        Ok(())
    };
    assert_eq!(result, expected);
    assert_eq!(slot.as_ref(), Some(&snapshot));
    kani::cover!(
        !substitute_parent_source && result.is_ok() && slot.as_ref() == Some(&snapshot),
        "the unchanged native source mapping retains both completion and cut"
    );
    kani::cover!(
        substitute_parent_source
            && result == Err(INVALID_RESOURCE_EVIDENCE)
            && slot.as_ref() == Some(&snapshot),
        "a substituted native parent source is rejected without replacing admitted chronology"
    );
}

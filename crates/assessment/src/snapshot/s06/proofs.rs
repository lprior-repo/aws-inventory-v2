use minicbor::Decoder;

use super::{
    AuthorityCodecError, AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
    ResourceScope, ScopeMember, SweepEvidence, SweepOutcome, decision, decode_outcome,
    decode_outcome_record, decode_parent_link, outcome_code,
};

const ROOT_SCOPE_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
const CHILD_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";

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
                outcome,
                authority_complete: complete,
                selected_prefixes: if complete { vec!["p"] } else { Vec::new() },
                generation: 1,
                authority_generation: 1,
            }],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn production_full_decode_distinguishes_empty_outcomes_and_rejects_invalid_codes() {
    let code: u8 = kani::any();
    let outcome = decode_outcome(code);
    if let Ok(outcome) = outcome {
        let snapshot = snapshot_with_outcome(outcome);
        let encoded = snapshot.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            let decoded = AuthoritySnapshot::decode(&bytes);
            assert!(decoded.is_ok());
            if let Ok(decoded) = decoded {
                assert_eq!(decoded.scopes[0].sweeps[0].outcome, outcome);
                assert!(decoded.scopes[0].members.is_empty());
                kani::cover!(
                    outcome == RecordOutcome::Complete,
                    "full codec completed empty scope"
                );
                kani::cover!(
                    outcome == RecordOutcome::Failed,
                    "full codec failed empty scope"
                );
            }
        }
    } else {
        let encoded = snapshot_with_outcome(RecordOutcome::Failed).encode();
        assert!(encoded.is_ok());
        if let Ok(mut bytes) = encoded {
            let mut decoder = Decoder::new(&bytes);
            assert_eq!(decoder.array(), Ok(Some(5)));
            assert_eq!(decoder.u8(), Ok(4));
            assert_eq!(decoder.u32(), Ok(0));
            assert_eq!(decoder.array(), Ok(Some(1)));
            assert_eq!(decoder.array(), Ok(Some(4)));
            assert!(decoder.bytes().is_ok());
            assert_eq!(decoder.array(), Ok(Some(1)));
            assert_eq!(decoder.array(), Ok(Some(6)));
            assert_eq!(decoder.str(), Ok("current"));
            let outcome_offset = decoder.position();
            drop(decoder);
            if code <= 23 {
                if let Some(encoded_code) = bytes.get_mut(outcome_offset) {
                    *encoded_code = code;
                } else {
                    assert!(false);
                }
            } else {
                bytes.insert(outcome_offset, 0x18);
                if let Some(encoded_code) = bytes.get_mut(outcome_offset.saturating_add(1)) {
                    *encoded_code = code;
                } else {
                    assert!(false);
                }
            }
            assert_eq!(
                AuthoritySnapshot::decode(&bytes),
                Err(AuthorityCodecError::Invalid("unknown record outcome"))
            );
            kani::cover!(code == 6, "full codec first invalid outcome");
            kani::cover!(code == 23, "full codec final one-byte invalid outcome");
            kani::cover!(code == 24, "full codec first two-byte invalid outcome");
            kani::cover!(code == u8::MAX, "full codec maximum invalid outcome");
        }
    }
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
                        outcome: RecordOutcome::Complete,
                        authority_complete: true,
                        selected_prefixes: vec!["p"],
                        generation: 17,
                        authority_generation: 17,
                    },
                    SweepOutcome {
                        sweep_id: "b",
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
                    evidence: evidence.clone(),
                }],
            },
            AuthorityScope {
                key: CHILD_SCOPE_KEY,
                sweeps: vec![SweepOutcome {
                    sweep_id: "b",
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
        }],
    }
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

#[kani::proof]
#[kani::unwind(64)]
fn production_authority_rejects_invalid_scope_links_without_stale_success() {
    let valid = roundtrip_fixture();
    let valid_bytes = valid.encode();
    assert!(valid_bytes.is_ok());
    if let Ok(bytes) = valid_bytes {
        assert_eq!(AuthoritySnapshot::decode(&bytes), Ok(valid.clone()));
        let invalid_child = AuthoritySnapshot {
            parent_links: vec![ParentLink {
                parent_scope: 0,
                child_scope: 2,
            }],
            ..valid.clone()
        };
        assert_eq!(
            invalid_child.encode(),
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range"
            ))
        );
        let invalid_parent = AuthoritySnapshot {
            parent_links: vec![ParentLink {
                parent_scope: 2,
                child_scope: 1,
            }],
            ..valid.clone()
        };
        assert_eq!(
            invalid_parent.encode(),
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range"
            ))
        );
        assert_eq!(AuthoritySnapshot::decode(&bytes), Ok(valid));
        kani::cover!(
            invalid_child.validate().is_err() && invalid_parent.validate().is_err(),
            "invalid candidates rejected without stale success"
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

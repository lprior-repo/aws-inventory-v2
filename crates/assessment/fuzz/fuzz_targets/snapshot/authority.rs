use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, MAX_AUTHORITY_BYTES, MAX_RESOURCE_COUNT, ParentLink,
    RecordOutcome, ResourceScope, ScopeMember, SweepEvidence, SweepOutcome,
};

const ROOT_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
const CHILD_KEY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0";

fn sweep(id: &'static str, sequence: u64) -> SweepOutcome<'static> {
    SweepOutcome {
        sweep_id: id,
        sequence,
        outcome: RecordOutcome::Complete,
        authority_complete: true,
        selected_prefixes: vec!["p"],
        generation: 1,
        authority_generation: 1,
    }
}

fn seed() -> AuthoritySnapshot<'static> {
    let evidence = SweepEvidence {
        observed_sweep: "observed",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    AuthoritySnapshot {
        resource_count: 1,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![sweep("observed", 1), sweep("complete", 2)],
                members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "child-resource",
                    activated_sweep: "observed",
                    evidence,
                }],
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![sweep("observed", 1), sweep("complete", 2)],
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
            last_seen: 0,
            evidence: SweepEvidence {
                observed_sweep: "observed",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        }],
    }
}

fn check_roundtrip(snapshot: &AuthoritySnapshot<'_>) {
    let encoded = snapshot.encode();
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        assert_eq!(AuthoritySnapshot::decode(&bytes).as_ref(), Ok(snapshot));
    }
}

fn mutate(snapshot: &mut AuthoritySnapshot<'_>, mutation: u8) -> bool {
    match mutation {
        0 => {
            if let Some(link) = snapshot.parent_links.first_mut() {
                link.parent_scope = u32::MAX;
            }
            false
        }
        1 => {
            if let Some(member) = snapshot
                .scopes
                .first_mut()
                .and_then(|scope| scope.members.first_mut())
            {
                member.child_scope = u32::MAX;
            }
            false
        }
        2 => {
            snapshot.parent_links.clear();
            false
        }
        3 => {
            for sweep in snapshot
                .scopes
                .iter_mut()
                .flat_map(|scope| scope.sweeps.iter_mut())
                .filter(|sweep| sweep.sweep_id == "complete")
            {
                sweep.sequence = u64::MAX;
            }
            true
        }
        4 => {
            for sweep in snapshot
                .scopes
                .iter_mut()
                .flat_map(|scope| scope.sweeps.iter_mut())
                .filter(|sweep| sweep.sweep_id == "complete")
            {
                sweep.generation = u64::MAX;
                sweep.authority_generation = u64::MAX;
            }
            true
        }
        5 => {
            if let Some(row) = snapshot.retirement_members.first_mut() {
                row.last_seen = i64::MAX;
            }
            true
        }
        6 => {
            snapshot.resource_count = MAX_RESOURCE_COUNT;
            true
        }
        _ => {
            snapshot.resource_count = MAX_RESOURCE_COUNT.saturating_add(1);
            false
        }
    }
}

fn mutate_and_check(mut snapshot: AuthoritySnapshot<'_>, mutation: u8) {
    let expected_valid = mutate(&mut snapshot, mutation);
    let validation = snapshot.validate();
    let encoded = snapshot.encode();
    assert_eq!(validation.is_ok(), expected_valid);
    assert_eq!(encoded.is_ok(), expected_valid);
    if expected_valid {
        check_roundtrip(&snapshot);
    }
}

pub(super) fn exercise(input: &[u8]) {
    let original = seed();
    assert!(original.validate().is_ok());
    assert_eq!(
        original.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    check_roundtrip(&original);
    for mutation in 0..8 {
        mutate_and_check(seed(), mutation);
    }
    if input.len() > MAX_AUTHORITY_BYTES {
        assert_eq!(
            AuthoritySnapshot::decode(input),
            Err(
                inventory_assessment::snapshot::s06::AuthorityCodecError::Invalid(
                    "encoded bytes exceed limit",
                )
            ),
        );
        return;
    }
    if let Ok(snapshot) = AuthoritySnapshot::decode(input) {
        check_roundtrip(&snapshot);
        mutate_and_check(snapshot, 7);
    }
}

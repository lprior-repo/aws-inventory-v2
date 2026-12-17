use super::*;
use inventory_assessment::snapshot::s06::restore::restore_into;

#[test]
fn restore_preserves_links_and_replaces_only_after_success() -> Result<(), Box<dyn Error>> {
    let expected = fixture()?;
    let valid = expected.encode()?;
    let mut invalid = expected.encode()?;
    let locator = [0x81, 0x82, 0, 1];
    let child_offset = invalid
        .windows(locator.len())
        .position(|window| *window == locator)
        .and_then(|offset| offset.checked_add(3))
        .ok_or("missing parent link on wire")?;
    *invalid
        .get_mut(child_offset)
        .ok_or("missing child scope index on wire")? = u8::try_from(expected.scopes.len())?;

    let mut next = fixture()?;
    next.resource_count = 4;
    let recovery = next.encode()?;
    let mut restored = None;
    for _ in 0..2 {
        restore_into(&valid, &mut restored)?;
        let snapshot = restored.as_ref().ok_or("snapshot was not restored")?;
        let [parent, child] = snapshot.scopes.as_slice() else {
            return Err("wrong restored scopes".into());
        };
        assert_eq!((parent.key, child.key), (ROOT_KEY, CHILD_KEY));
        assert_eq!(
            snapshot.parent_links,
            [ParentLink {
                parent_scope: 0,
                child_scope: 1,
            }]
        );
        assert_eq!(snapshot, &expected);
    }
    assert_eq!(
        restore_into(&invalid, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "parent link scope index out of range"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));

    restore_into(&recovery, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&next));
    Ok(())
}

fn observation_fixture() -> AuthoritySnapshot<'static> {
    AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![
                    failed_sweep(1, "activation"),
                    failed_sweep(2, "parent-seen"),
                    failed_sweep(3, "native-seen"),
                    complete_sweep(5, "first-miss", vec!["p"]),
                    complete_sweep(6, "drain", vec!["p"]),
                ],
                members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "child-member",
                    activated_sweep: "activation",
                    evidence: SweepEvidence {
                        observed_sweep: "parent-seen",
                        completed_sweeps: vec!["first-miss", "drain"],
                        missing_complete: 2,
                    },
                }],
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![failed_sweep(4, "child-seen")],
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
                last_seen: 18,
                evidence: SweepEvidence {
                    observed_sweep: "native-seen",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
            },
            ResourceScope {
                scope: 1,
                resource: 1,
                last_seen: 19,
                evidence: SweepEvidence {
                    observed_sweep: "child-seen",
                    completed_sweeps: vec!["drain"],
                    missing_complete: 2,
                },
            },
        ],
    }
}

fn wire_field_index(bytes: &[u8], locator: &[u8], offset: usize) -> Result<usize, Box<dyn Error>> {
    let mut matches = bytes
        .windows(locator.len())
        .enumerate()
        .filter_map(|(index, window)| (window == locator).then_some(index));
    let start = matches.next().ok_or("wire field locator missing")?;
    require(matches.next().is_none(), "wire field locator is ambiguous")?;
    start
        .checked_add(offset)
        .ok_or_else(|| "wire field offset overflow".into())
}

#[test]
fn restore_rejects_cross_account_links_and_unobserved_evidence() -> Result<(), Box<dyn Error>> {
    let expected = observation_fixture();
    let valid = expected.encode()?;
    let mut invalid = expected.encode()?;
    let next = AuthoritySnapshot {
        resource_count: 3,
        ..observation_fixture()
    };
    let recovery = next.encode()?;
    const UNOBSERVED: u8 = 5;
    let cases = [
        (
            "child account",
            CHILD_KEY,
            15,
            b'3',
            "cross-account parent link",
        ),
        (
            "member activation sweep",
            b"\x87\x6aactivation\x04",
            12,
            UNOBSERVED,
            "invalid scope evidence",
        ),
        (
            "resource last-seen sweep",
            b"\x87\x6bnative-seen\x04",
            13,
            UNOBSERVED,
            "invalid resource scope evidence",
        ),
        (
            "inherited retirement observation",
            b"\x87\x6achild-seen\x04",
            12,
            UNOBSERVED,
            "invalid resource scope evidence",
        ),
    ];

    for (case, locator, offset, replacement, reason) in cases {
        let mut restored = None;
        restore_into(&valid, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected), "{case}");

        let index = wire_field_index(&invalid, locator, offset)?;
        let original = std::mem::replace(
            invalid.get_mut(index).ok_or("wire field missing")?,
            replacement,
        );
        assert_eq!(
            restore_into(&invalid, &mut restored),
            Err(AuthorityCodecError::Invalid(reason)),
            "{case}"
        );
        assert_eq!(restored.as_ref(), Some(&expected), "{case}");

        restore_into(&recovery, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&next), "{case}");
        drop(restored);
        *invalid.get_mut(index).ok_or("wire field missing")? = original;
    }
    Ok(())
}

#[test]
fn restore_distinguishes_failed_empty_from_completed_empty() -> Result<(), Box<dyn Error>> {
    for sweep in [failed_sweep(1, "s1"), complete_sweep(1, "s1", vec!["p"])] {
        let expected = AuthoritySnapshot {
            resource_count: 0,
            scopes: vec![AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![sweep],
                members: Vec::new(),
                retired_members: Vec::new(),
            }],
            parent_links: Vec::new(),
            retirement_members: Vec::new(),
        };
        let bytes = expected.encode()?;
        let mut restored = None;
        restore_into(&bytes, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
    }
    Ok(())
}

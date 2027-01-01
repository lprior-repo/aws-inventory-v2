use super::*;
use inventory_assessment::snapshot::s06::restore::{
    AuthoritySlot, NativeAuthoritySlot, restore_into, restore_native_into,
};
use inventory_assessment::snapshot::s06::{EdgeOwnerCensus, ParentResourceIdentity};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

#[path = "inherited_overlap.rs"]
mod inherited_overlap;

#[test]
fn restore_preserves_links_and_replaces_only_after_success() -> Result<(), Box<dyn Error>> {
    let expected = fixture()?;
    let valid = expected.encode()?;
    let locator = [0x81, 0x82, 0, 1];
    let invalid_indices = [(2, 2), (2, 23), (3, 2), (3, 23)];
    let link_start = valid
        .windows(locator.len())
        .position(|window| *window == locator)
        .ok_or("missing parent link on wire")?;
    let mut invalid_images = Vec::with_capacity(invalid_indices.len());
    for (index_offset, invalid_index) in invalid_indices {
        let index = link_start
            .checked_add(index_offset)
            .ok_or("parent link scope index offset overflow")?;
        let mut invalid = valid.clone();
        *invalid
            .get_mut(index)
            .ok_or("parent link scope index missing")? = invalid_index;
        invalid_images.push(invalid);
    }

    let mut next = fixture()?;
    next.resource_count = 4;
    let recovery = next.encode()?;
    let mut restored = AuthoritySlot::default();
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
    for invalid in &invalid_images {
        let mut next_restored = AuthoritySlot::default();
        restore_into(&valid, &mut next_restored)?;
        assert_eq!(next_restored.as_ref(), Some(&expected));
        assert_eq!(
            restore_into(invalid, &mut next_restored),
            Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range"
            ))
        );
        assert_eq!(next_restored.as_ref(), Some(&expected));
        restore_into(&valid, &mut next_restored)?;
        assert_eq!(next_restored.as_ref(), Some(&expected));
    }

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
                edge_retirement: None,
                parent_identity: None,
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
                edge_retirement: None,
                parent_identity: None,
            },
        ],
    }
}

fn inherited_drain_fixture() -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    let mut snapshot = observation_fixture();
    let parent = snapshot.scopes.get_mut(0).ok_or("missing parent scope")?;
    let parent_drain = parent.sweeps.get_mut(4).ok_or("missing parent drain")?;
    parent_drain.sweep_id = "parent-drain";
    parent_drain.sequence = 7;
    parent
        .sweeps
        .push(complete_sweep(8, "native-later", vec!["p"]));
    let mut retired = parent.members.pop().ok_or("missing membership to drain")?;
    *retired
        .evidence
        .completed_sweeps
        .get_mut(1)
        .ok_or("missing second inherited completion")? = "parent-drain";
    parent.retired_members.push(retired);
    parent.members.push(ScopeMember {
        child_scope: 1,
        member_id: "child-member",
        activated_sweep: "native-later",
        evidence: SweepEvidence {
            observed_sweep: "native-later",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });

    let child = snapshot.scopes.get_mut(1).ok_or("missing child scope")?;
    child
        .sweeps
        .push(complete_sweep(6, "child-native-miss", vec!["p"]));
    child.sweeps.push(failed_sweep(7, "parent-drain"));

    let native = snapshot
        .retirement_members
        .get_mut(0)
        .ok_or("missing native retirement")?;
    native.evidence.completed_sweeps = vec!["parent-drain", "native-later"];
    native.evidence.missing_complete = 2;
    let inherited = snapshot
        .retirement_members
        .get_mut(1)
        .ok_or("missing inherited retirement")?;
    inherited.resource = 0;
    inherited.evidence.completed_sweeps = vec!["child-native-miss", "parent-drain"];
    Ok(snapshot)
}

const EDGE_CHILD_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\x01\
    \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06parent\
    \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
const ALTERNATE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";
const INHERITED_SOURCE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\x01\
    \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06second\
    \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
const LATER_SOURCE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04Scan\0";

fn mixed_edge_census_fixture() -> AuthoritySnapshot<'static> {
    let parent = ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id: "parent",
    };
    let child = ParentResourceIdentity {
        id: "child",
        ..parent
    };
    let resource_row = |scope,
                        resource,
                        observed_sweep,
                        completed_sweeps,
                        missing_complete,
                        parent_identity,
                        edge_retirement| ResourceScope {
        scope,
        resource,
        last_seen: 3,
        evidence: SweepEvidence {
            observed_sweep,
            completed_sweeps,
            missing_complete,
        },
        edge_retirement,
        parent_identity: Some(parent_identity),
    };
    let sweeps = || {
        vec![
            complete_sweep(1, "seen", vec!["p"]),
            complete_sweep(2, "first", vec!["p"]),
            complete_sweep(3, "cut", vec!["p"]),
            complete_sweep(4, "later", vec!["p"]),
        ]
    };
    AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: sweeps(),
                members: Vec::new(),
                retired_members: vec![ScopeMember {
                    child_scope: 3,
                    member_id: "second",
                    activated_sweep: "seen",
                    evidence: SweepEvidence {
                        observed_sweep: "seen",
                        completed_sweeps: vec!["first", "cut"],
                        missing_complete: 2,
                    },
                }],
            },
            AuthorityScope {
                key: EDGE_CHILD_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(3, "cut", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: ALTERNATE_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(2, "first", vec!["p"]),
                    complete_sweep(3, "cut", vec!["p"]),
                    complete_sweep(4, "later", vec!["p"]),
                    complete_sweep(5, "latest", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: INHERITED_SOURCE_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(4, "later", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: LATER_SOURCE_KEY,
                sweeps: vec![complete_sweep(6, "after", vec!["p"])],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: vec![
            ParentLink {
                parent_scope: 0,
                child_scope: 1,
            },
            ParentLink {
                parent_scope: 0,
                child_scope: 3,
            },
        ],
        retirement_members: vec![
            resource_row(
                1,
                0,
                "seen",
                vec!["cut"],
                2,
                child,
                Some(EdgeRetirement {
                    parent_scope: 0,
                    parent_region: parent.region,
                    parent_kind: parent.kind,
                    parent_id: parent.id,
                    parent_observed_sweep: "seen",
                    parent_first_miss: "first",
                    owner_census: EdgeOwnerCensus {
                        parent_account: parent.account,
                        parent_region: parent.region,
                        parent_kind: parent.kind,
                        parent_id: parent.id,
                        drain_sweep: "cut",
                        parent_resource: 1,
                        child_scope: 1,
                        child_resource: 0,
                        parent_source_count: 2,
                        live_alternate_owners: 0,
                        complete_at_drain: true,
                    },
                }),
            ),
            resource_row(0, 1, "seen", vec!["first", "cut"], 2, parent, None),
            resource_row(3, 1, "seen", vec!["cut"], 2, parent, None),
            resource_row(2, 0, "cut", vec!["later", "latest"], 2, child, None),
            resource_row(4, 0, "after", Vec::new(), 0, child, None),
        ],
    }
}

#[test]
fn restore_native_accepts_mixed_drain_census_and_cut_survivor_chronology()
-> Result<(), Box<dyn Error>> {
    let expected = mixed_edge_census_fixture();
    let bytes = expected.encode()?;
    let resource = |id| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("global")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse(id)?,
        })
    };
    let resources = [resource("child")?, resource("parent")?];
    let sources: [(u32, &[u8]); 5] = [
        (0, LATER_SOURCE_KEY),
        (0, ALTERNATE_KEY),
        (0, EDGE_CHILD_KEY),
        (1, ROOT_KEY),
        (1, INHERITED_SOURCE_KEY),
    ];
    let mut restored = NativeAuthoritySlot::default();
    restore_native_into(&bytes, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let census = expected
        .retirement_members
        .first()
        .and_then(|row| row.edge_retirement.as_ref())
        .ok_or("missing edge owner census")?;
    assert_eq!(census.owner_census.parent_source_count, 2);
    let inherited = expected
        .retirement_members
        .iter()
        .find(|row| row.scope == 3)
        .ok_or("missing inherited parent source")?;
    assert_eq!(inherited.evidence.completed_sweeps, ["cut"]);
    let cut_survivor = expected
        .retirement_members
        .iter()
        .find(|row| row.scope == 2)
        .ok_or("missing cut survivor")?;
    assert_eq!(cut_survivor.evidence.observed_sweep, "cut");
    assert_eq!(cut_survivor.evidence.completed_sweeps, ["later", "latest"]);
    let later_source = expected
        .retirement_members
        .iter()
        .find(|row| row.scope == 4)
        .ok_or("missing later surviving source")?;
    assert_eq!(later_source.evidence.observed_sweep, "after");

    let adverse_sources: [(u32, &[u8]); 5] = [
        (0, LATER_SOURCE_KEY),
        (0, ALTERNATE_KEY),
        (0, EDGE_CHILD_KEY),
        (1, ROOT_KEY),
        (1, LATER_SOURCE_KEY),
    ];
    assert_eq!(
        restore_native_into(&bytes, &resources, &adverse_sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&bytes, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

mod public_native_mixed_census {
    use super::*;

    fn fixture(
        membership_drain: &'static str,
    ) -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
        let mut snapshot = mixed_edge_census_fixture();
        let parent = snapshot.scopes.get_mut(0).ok_or("missing parent scope")?;
        parent.sweeps.push(complete_sweep(5, "latest", vec!["p"]));
        parent.retired_members.push(ScopeMember {
            child_scope: 2,
            member_id: "alternate-member",
            activated_sweep: "seen",
            evidence: SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec!["first", membership_drain],
                missing_complete: 2,
            },
        });
        snapshot.parent_links.push(ParentLink {
            parent_scope: 0,
            child_scope: 2,
        });
        let alternate = snapshot
            .scopes
            .get_mut(2)
            .ok_or("missing alternate scope")?;
        let cut = alternate
            .sweeps
            .iter_mut()
            .find(|sweep| sweep.sweep_id == "cut")
            .ok_or("missing alternate cut sweep")?;
        cut.outcome = RecordOutcome::Failed;
        cut.authority_complete = false;
        let source = snapshot
            .retirement_members
            .iter_mut()
            .find(|row| row.scope == 2)
            .ok_or("missing alternate source")?;
        source.evidence = SweepEvidence {
            observed_sweep: "seen",
            completed_sweeps: vec!["first", "latest"],
            missing_complete: 2,
        };
        Ok(snapshot)
    }

    #[test]
    fn native_restore_uses_intervening_membership_drain_for_mixed_census()
    -> Result<(), Box<dyn Error>> {
        let expected = fixture("latest")?;
        let valid = expected.encode()?;
        let invalid = AuthorityCodecError::Invalid("invalid resource scope evidence");
        assert_eq!(fixture("cut")?.encode().as_ref(), Err(&invalid));
        let prefix = b"alternate-member\x64seen\x64seen\x82\x65first";
        let offset = wire_field_index(&valid, prefix, prefix.len())?;
        let mut early_drain = valid.clone();
        assert_eq!(
            early_drain.get(offset..offset + 7),
            Some(&b"\x66latest"[..])
        );
        early_drain.splice(offset..offset + 7, *b"\x63cut");
        let resource = |id| -> Result<ResourceKey, Box<dyn Error>> {
            Ok(ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse("global")?,
                kind: Kind::parse("AWS::S3::Bucket")?,
                id: ResourceId::parse(id)?,
            })
        };
        let resources = [resource("child")?, resource("parent")?];
        let sources: [(u32, &[u8]); 5] = [
            (0, LATER_SOURCE_KEY),
            (0, ALTERNATE_KEY),
            (0, EDGE_CHILD_KEY),
            (1, ROOT_KEY),
            (1, INHERITED_SOURCE_KEY),
        ];
        let mut restored = NativeAuthoritySlot::default();
        restore_native_into(&valid, &resources, &sources, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));

        let alternate = expected
            .retirement_members
            .iter()
            .find(|row| row.scope == 2)
            .ok_or("missing alternate source")?;
        assert_eq!(alternate.evidence.observed_sweep, "seen");
        assert_eq!(alternate.evidence.completed_sweeps, ["first", "latest"]);
        assert_eq!(alternate.evidence.missing_complete, 2);
        let alternate_scope = expected.scopes.get(2).ok_or("missing alternate scope")?;
        assert_eq!(
            alternate_scope
                .sweeps
                .iter()
                .find(|sweep| sweep.sweep_id == "first")
                .map(|sweep| sweep.sequence),
            Some(2)
        );
        assert_eq!(
            alternate_scope
                .sweeps
                .iter()
                .find(|sweep| sweep.sweep_id == "cut")
                .map(|sweep| sweep.sequence),
            Some(3)
        );
        assert!(
            alternate_scope
                .sweeps
                .iter()
                .find(|sweep| sweep.sweep_id == "cut")
                .is_some_and(|sweep| sweep.outcome == RecordOutcome::Failed)
        );
        assert_eq!(
            alternate_scope
                .sweeps
                .iter()
                .find(|sweep| sweep.sweep_id == "latest")
                .map(|sweep| sweep.sequence),
            Some(5)
        );
        let archived_alternate = expected
            .scopes
            .first()
            .and_then(|scope| {
                scope.retired_members.iter().find(|member| {
                    member.child_scope == 2 && member.member_id == "alternate-member"
                })
            })
            .ok_or("missing archived alternate membership")?;
        assert_eq!(
            archived_alternate.evidence.completed_sweeps,
            ["first", "latest"]
        );
        assert_eq!(
            restore_native_into(&early_drain, &resources, &sources, &mut restored),
            Err(invalid)
        );
        assert_eq!(restored.as_ref(), Some(&expected));
        restore_native_into(&valid, &resources, &sources, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
        Ok(())
    }
}

#[test]
fn restore_accepts_disjoint_membership_lifetimes_in_both_orders() -> Result<(), Box<dyn Error>> {
    let archived_first = disjoint_membership_wire(true, false)?;
    let current_first = disjoint_membership_wire(false, false)?;
    let expected_archived_first = AuthoritySnapshot::decode(&archived_first)?;
    let expected_current_first = AuthoritySnapshot::decode(&current_first)?;
    let [parent, _] = expected_archived_first.scopes.as_slice() else {
        return Err("wrong restored scopes".into());
    };
    assert_eq!(
        parent.retired_members[0].activated_sweep,
        "archive-activation"
    );
    assert_eq!(parent.retired_members[0].evidence.missing_complete, 2);
    assert_eq!(parent.members[0].activated_sweep, "current-activation");
    assert_eq!(parent.members[0].evidence.missing_complete, 2);
    let [reversed_parent, _] = expected_current_first.scopes.as_slice() else {
        return Err("wrong restored scopes".into());
    };
    assert_eq!(
        reversed_parent.retired_members[0].activated_sweep,
        "archive-activation"
    );
    assert_eq!(
        reversed_parent.members[0].activated_sweep,
        "current-activation"
    );

    let mut restored = AuthoritySlot::default();
    restore_into(&archived_first, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected_archived_first));
    restore_into(&current_first, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected_current_first));
    restore_into(&archived_first, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected_archived_first));
    Ok(())
}

#[test]
fn restore_rejects_retained_archive_completion_after_new_activation_atomically()
-> Result<(), Box<dyn Error>> {
    let valid = disjoint_membership_wire(true, false)?;
    let invalid = disjoint_membership_wire(true, true)?;
    let expected = AuthoritySnapshot::decode(&valid)?;
    let [parent, _] = expected.scopes.as_slice() else {
        return Err("wrong restored scopes".into());
    };
    assert_eq!(
        parent.retired_members[0].activated_sweep,
        "archive-activation"
    );
    assert_eq!(
        parent.retired_members[0].evidence.completed_sweeps,
        ["archive-miss", "archive-drain"]
    );
    assert_eq!(parent.members[0].activated_sweep, "current-activation");
    assert_eq!(
        parent.members[0].evidence.completed_sweeps,
        ["current-miss", "current-drain"]
    );
    assert_eq!(parent.members[0].evidence.missing_complete, 2);

    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        restore_into(&invalid, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn restore_rejects_overlapping_membership_lifetimes_without_stale_state()
-> Result<(), Box<dyn Error>> {
    let valid = disjoint_membership_wire(true, false)?;
    let expected = AuthoritySnapshot::decode(&valid)?;
    let reversed = disjoint_membership_wire(false, false)?;
    let reversed_expected = AuthoritySnapshot::decode(&reversed)?;
    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let overlaps = [
        disjoint_membership_wire_with_activation(true, false, "archive-miss")?,
        disjoint_membership_wire_with_activation(true, false, "archive-drain")?,
    ];
    for invalid in &overlaps {
        assert_eq!(
            restore_into(invalid, &mut restored),
            Err(AuthorityCodecError::Invalid("invalid membership lifetime"))
        );
        assert_eq!(restored.as_ref(), Some(&expected));
        restore_into(&valid, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
    }
    restore_into(&reversed, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&reversed_expected));
    let reverse_overlap = disjoint_membership_wire_with_activation(false, false, "current-drain")?;
    assert_eq!(
        restore_into(&reverse_overlap, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid membership lifetime"))
    );
    assert_eq!(restored.as_ref(), Some(&reversed_expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn restore_accepts_unrelated_live_owner_and_rejects_false_edge_owners() -> Result<(), Box<dyn Error>>
{
    const EDGE_CHILD_KEY: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x08Describe\x01\
        \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06parent\
        \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
    const ALTERNATE_KEY: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";
    let child = ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id: "child",
    };
    let snapshot = AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![
                    complete_sweep(1, "parent-seen", vec!["p"]),
                    complete_sweep(2, "first-miss", vec!["p"]),
                    complete_sweep(3, "child-drain", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: EDGE_CHILD_KEY,
                sweeps: vec![
                    complete_sweep(1, "parent-seen", vec!["p"]),
                    complete_sweep(3, "child-drain", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: ALTERNATE_KEY,
                sweeps: vec![
                    complete_sweep(2, "first-miss", vec!["p"]),
                    complete_sweep(4, "other-miss", vec!["p"]),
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
                scope: 1,
                resource: 0,
                last_seen: 3,
                evidence: SweepEvidence {
                    observed_sweep: "parent-seen",
                    completed_sweeps: vec!["child-drain"],
                    missing_complete: 2,
                },
                parent_identity: Some(child),
                edge_retirement: Some(EdgeRetirement {
                    parent_scope: 0,
                    parent_region: "global",
                    parent_kind: "AWS::S3::Bucket",
                    parent_id: "parent",
                    parent_observed_sweep: "parent-seen",
                    parent_first_miss: "first-miss",
                    owner_census: EdgeOwnerCensus {
                        parent_account: "123456789012",
                        parent_region: "global",
                        parent_kind: "AWS::S3::Bucket",
                        parent_id: "parent",
                        drain_sweep: "child-drain",
                        parent_resource: 1,
                        child_scope: 1,
                        child_resource: 0,
                        parent_source_count: 1,
                        live_alternate_owners: 0,
                        complete_at_drain: true,
                    },
                }),
            },
            ResourceScope {
                scope: 2,
                resource: 0,
                last_seen: 3,
                evidence: SweepEvidence {
                    observed_sweep: "first-miss",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: Some(child),
            },
            ResourceScope {
                scope: 0,
                resource: 1,
                last_seen: 3,
                evidence: SweepEvidence {
                    observed_sweep: "parent-seen",
                    completed_sweeps: vec!["first-miss", "child-drain"],
                    missing_complete: 2,
                },
                edge_retirement: None,
                parent_identity: Some(ParentResourceIdentity {
                    id: "parent",
                    ..child
                }),
            },
        ],
    };
    let valid = snapshot.encode()?;
    let expected = AuthoritySnapshot::decode(&valid)?;
    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        expected.retirement_members[0].edge_retirement,
        snapshot.retirement_members[0].edge_retirement
    );

    let owner = b"\x88\x02\x00\x03\x6afirst-miss\x80\x00";
    let mut substituted = valid.clone();
    let owner_scope = wire_field_index(&substituted, owner, 1)?;
    *substituted
        .get_mut(owner_scope)
        .ok_or("missing owner scope")? = 0;
    assert_eq!(
        restore_into(&substituted, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    let mut absent_owner = valid.clone();
    let owner_start = wire_field_index(&absent_owner, owner, 5)?;
    absent_owner
        .get_mut(owner_start..owner_start + 10)
        .ok_or("alternate-owner observation bytes missing")?
        .copy_from_slice(b"other-miss");
    assert_eq!(
        restore_into(&absent_owner, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let identity = b"\x66global\x6fAWS::S3::Bucket\x66parent\x6bparent-seen\x6afirst-miss";
    let mut false_identity = valid.clone();
    let parent_id_start = wire_field_index(
        &false_identity,
        identity,
        b"\x66global\x6fAWS::S3::Bucket\x66".len(),
    )?;
    false_identity
        .get_mut(parent_id_start..parent_id_start + b"parent".len())
        .ok_or("edge parent identity bytes missing")?
        .copy_from_slice(b"absent");
    assert_eq!(
        restore_into(&false_identity, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let mut alternate_owner = snapshot.clone();
    alternate_owner.parent_links.push(ParentLink {
        parent_scope: 2,
        child_scope: 1,
    });
    let next_owner_scope = alternate_owner
        .scopes
        .get_mut(2)
        .ok_or("missing alternate owner scope")?;
    next_owner_scope.sweeps = vec![
        complete_sweep(2, "first-miss", vec!["p"]),
        complete_sweep(3, "child-drain", vec!["p"]),
        complete_sweep(4, "owner-later", vec!["p"]),
    ];
    next_owner_scope.members.push(ScopeMember {
        child_scope: 1,
        member_id: "unrelated",
        activated_sweep: "owner-later",
        evidence: SweepEvidence {
            observed_sweep: "owner-later",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });
    assert_eq!(
        alternate_owner.validate(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    alternate_owner.retirement_members[1]
        .evidence
        .observed_sweep = "child-drain";
    let owner_valid = alternate_owner.encode()?;
    let owner_expected = AuthoritySnapshot::decode(&owner_valid)?;
    let mut live_owner = owner_valid.clone();
    let owner_member = b"\x86\x01\x69unrelated\x6bowner-later\x6bowner-later\x80\x00";
    let activation_offset = b"\x86\x01\x69unrelated\x6b".len();
    let observation_offset = activation_offset
        .checked_add(b"owner-later\x6b".len())
        .ok_or("owner observation offset overflow")?;
    let activation_index = wire_field_index(&live_owner, owner_member, activation_offset)?;
    let observation_index = wire_field_index(&live_owner, owner_member, observation_offset)?;
    live_owner
        .get_mut(activation_index..activation_index + b"child-drain".len())
        .ok_or("owner activation bytes missing")?
        .copy_from_slice(b"child-drain");
    live_owner
        .get_mut(observation_index..observation_index + b"child-drain".len())
        .ok_or("owner observation bytes missing")?
        .copy_from_slice(b"child-drain");
    let mut live_owner_expected = owner_expected.clone();
    let unrelated_owner = live_owner_expected
        .scopes
        .get_mut(2)
        .and_then(|scope| scope.members.get_mut(0))
        .ok_or("missing unrelated owner membership")?;
    unrelated_owner.activated_sweep = "child-drain";
    unrelated_owner.evidence.observed_sweep = "child-drain";
    restore_into(&owner_valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&owner_expected));
    restore_into(&live_owner, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&live_owner_expected));
    restore_into(&owner_valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&owner_expected));
    Ok(())
}

fn native_identity_fixture() -> AuthoritySnapshot<'static> {
    let first = ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id: "parent-a",
    };
    let second = ParentResourceIdentity {
        id: "parent-b",
        ..first
    };
    let row = |scope, resource, observed_sweep, parent_identity| ResourceScope {
        scope,
        resource,
        last_seen: 1,
        evidence: SweepEvidence {
            observed_sweep,
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
        edge_retirement: None,
        parent_identity: Some(parent_identity),
    };
    AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![failed_sweep(1, "native-00"), failed_sweep(2, "native-01")],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![failed_sweep(3, "native-10"), failed_sweep(4, "native-11")],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: Vec::new(),
        retirement_members: vec![
            row(0, 0, "native-00", first),
            row(0, 1, "native-01", second),
            row(1, 0, "native-10", first),
            row(1, 1, "native-11", second),
        ],
    }
}

fn duplicate_scope_resource_snapshot<'a>(
    snapshot: &AuthoritySnapshot<'a>,
) -> Result<AuthoritySnapshot<'a>, Box<dyn Error>> {
    let mut duplicate = snapshot.clone();
    let row = duplicate
        .retirement_members
        .iter_mut()
        .find(|row| row.scope == 0 && row.resource == 1)
        .ok_or("missing resource row to duplicate")?;
    row.resource = 0;
    Ok(duplicate)
}

fn duplicate_scope_resource_wire(
    bytes: &[u8],
    observed_sweep: &str,
    has_parent_identity: bool,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .array(if has_parent_identity { 8 } else { 6 })
        .map_err(|_| "resource row locator encoding failed")?
        .u32(0)
        .map_err(|_| "resource row locator encoding failed")?;
    let mut prefix = encoder.into_writer();
    let resource_offset = prefix.len();
    let mut next_encoder = minicbor::Encoder::new(prefix);
    next_encoder
        .u32(1)
        .map_err(|_| "resource row locator encoding failed")?
        .i64(1)
        .map_err(|_| "resource row locator encoding failed")?
        .str(observed_sweep)
        .map_err(|_| "resource row locator encoding failed")?
        .array(0)
        .map_err(|_| "resource row locator encoding failed")?
        .u8(0)
        .map_err(|_| "resource row locator encoding failed")?;
    if has_parent_identity {
        next_encoder
            .null()
            .map_err(|_| "resource row locator encoding failed")?;
    }
    prefix = next_encoder.into_writer();
    let resource_index = wire_field_index(bytes, &prefix, resource_offset)?;
    let mut duplicate = bytes.to_vec();
    let resource = duplicate
        .get_mut(resource_index)
        .ok_or("resource row key missing")?;
    if *resource != 1 {
        return Err("resource row key has unexpected encoding".into());
    }
    *resource = 0;
    Ok(duplicate)
}

#[test]
fn restore_rejects_duplicate_scope_resource_keys_with_and_without_parent_identity()
-> Result<(), Box<dyn Error>> {
    let resource = |id| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("global")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse(id)?,
        })
    };
    let resources = [resource("parent-a")?, resource("parent-b")?];
    let sources = [(0, ROOT_KEY), (0, CHILD_KEY), (1, ROOT_KEY), (1, CHILD_KEY)];
    for has_parent_identity in [true, false] {
        let mut expected = native_identity_fixture();
        if !has_parent_identity {
            for row in &mut expected.retirement_members {
                row.parent_identity = None;
            }
        }
        expected.validate()?;
        let valid = expected.encode()?;
        let duplicate = duplicate_scope_resource_snapshot(&expected)?;
        let invalid = duplicate_scope_resource_wire(&valid, "native-01", has_parent_identity)?;
        let duplicate_error = Err(AuthorityCodecError::Invalid("duplicate authority key"));

        assert_eq!(duplicate.validate(), duplicate_error);
        assert_eq!(
            AuthoritySnapshot::decode(&invalid).map(drop),
            duplicate_error
        );
        assert_eq!(
            AuthoritySnapshot::decode_native(&invalid, &resources, &sources).map(drop),
            duplicate_error
        );

        let mut restored = NativeAuthoritySlot::default();
        restore_native_into(&valid, &resources, &sources, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
        assert_eq!(
            restore_native_into(&invalid, &resources, &sources, &mut restored),
            duplicate_error
        );
        assert_eq!(restored.as_ref(), Some(&expected));
        restore_native_into(&valid, &resources, &sources, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
    }
    Ok(())
}

fn native_identity_locator(
    observed_sweep: &str,
    identity: ParentResourceIdentity<'_>,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .str(observed_sweep)
        .map_err(|_| "identity locator encoding failed")?
        .array(0)
        .map_err(|_| "identity locator encoding failed")?
        .u8(0)
        .map_err(|_| "identity locator encoding failed")?
        .null()
        .map_err(|_| "identity locator encoding failed")?;
    let mut locator = encoder.into_writer();
    let identity_offset = locator.len();
    let mut next_encoder = minicbor::Encoder::new(locator);
    next_encoder
        .array(4)
        .map_err(|_| "identity locator encoding failed")?
        .str(identity.account)
        .map_err(|_| "identity locator encoding failed")?
        .str(identity.region)
        .map_err(|_| "identity locator encoding failed")?
        .str(identity.kind)
        .map_err(|_| "identity locator encoding failed")?
        .str(identity.id)
        .map_err(|_| "identity locator encoding failed")?;
    locator = next_encoder.into_writer();
    Ok((locator, identity_offset))
}

fn replace_native_identity_id(
    bytes: &mut [u8],
    observed_sweep: &str,
    identity: ParentResourceIdentity<'_>,
    replacement: &str,
) -> Result<(), Box<dyn Error>> {
    if identity.id.len() != replacement.len() {
        return Err("identity replacement changes encoded length".into());
    }
    let (locator, identity_offset) = native_identity_locator(observed_sweep, identity)?;
    let offset = identity_offset
        .checked_add(5)
        .and_then(|offset| offset.checked_add(identity.account.len()))
        .and_then(|offset| offset.checked_add(identity.region.len()))
        .and_then(|offset| offset.checked_add(identity.kind.len()))
        .ok_or("identity ID offset overflow")?;
    let start = wire_field_index(bytes, &locator, offset)?;
    let end = start
        .checked_add(replacement.len())
        .ok_or("identity ID range overflow")?;
    bytes
        .get_mut(start..end)
        .ok_or("identity ID bytes missing")?
        .copy_from_slice(replacement.as_bytes());
    Ok(())
}

fn replace_native_identity_account(
    bytes: &mut [u8],
    observed_sweep: &str,
    identity: ParentResourceIdentity<'_>,
    replacement: &str,
) -> Result<(), Box<dyn Error>> {
    if identity.account.len() != replacement.len() {
        return Err("identity account replacement changes encoded length".into());
    }
    let (locator, identity_offset) = native_identity_locator(observed_sweep, identity)?;
    let offset = identity_offset
        .checked_add(2)
        .ok_or("identity account offset overflow")?;
    let start = wire_field_index(bytes, &locator, offset)?;
    let end = start
        .checked_add(replacement.len())
        .ok_or("identity account range overflow")?;
    bytes
        .get_mut(start..end)
        .ok_or("identity account bytes missing")?
        .copy_from_slice(replacement.as_bytes());
    Ok(())
}

#[test]
fn restore_rejects_native_identity_swaps_and_recovers() -> Result<(), Box<dyn Error>> {
    let expected = native_identity_fixture();
    let valid = expected.encode()?;
    let first = ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id: "parent-a",
    };
    let second = ParentResourceIdentity {
        id: "parent-b",
        ..first
    };
    let mut same_ordinal = valid.clone();
    replace_native_identity_id(&mut same_ordinal, "native-10", first, second.id)?;
    let mut both_ordinals = valid.clone();
    replace_native_identity_id(&mut both_ordinals, "native-10", first, second.id)?;
    replace_native_identity_id(&mut both_ordinals, "native-11", second, first.id)?;
    assert_eq!(
        (
            expected.resource_count,
            expected.scopes.len(),
            expected.retirement_members.len(),
        ),
        (2, 2, 4)
    );
    let mut all_native_identities_swapped = valid.clone();
    replace_native_identity_id(
        &mut all_native_identities_swapped,
        "native-00",
        first,
        second.id,
    )?;
    replace_native_identity_id(
        &mut all_native_identities_swapped,
        "native-01",
        second,
        first.id,
    )?;
    replace_native_identity_id(
        &mut all_native_identities_swapped,
        "native-10",
        first,
        second.id,
    )?;
    replace_native_identity_id(
        &mut all_native_identities_swapped,
        "native-11",
        second,
        first.id,
    )?;
    let mut shared_identity = valid.clone();
    for observed_sweep in ["native-01", "native-11"] {
        replace_native_identity_id(&mut shared_identity, observed_sweep, second, first.id)?;
    }
    assert_eq!(all_native_identities_swapped.len(), valid.len());
    assert_eq!(all_native_identities_swapped.get(..3), valid.get(..3));

    let mut restored = AuthoritySlot::default();
    for invalid in [
        &same_ordinal,
        &both_ordinals,
        &all_native_identities_swapped,
        &shared_identity,
    ] {
        restore_into(&valid, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
        assert_eq!(
            restore_into(invalid, &mut restored),
            Err(AuthorityCodecError::Invalid(
                "invalid resource scope evidence"
            ))
        );
        assert_eq!(restored.as_ref(), Some(&expected));
        restore_into(&valid, &mut restored)?;
        assert_eq!(restored.as_ref(), Some(&expected));
    }
    Ok(())
}

#[test]
fn restore_rejects_native_identity_from_another_account_and_recovers() -> Result<(), Box<dyn Error>>
{
    let expected = native_identity_fixture();
    let valid = expected.encode()?;
    let identity = ParentResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: "AWS::S3::Bucket",
        id: "parent-a",
    };
    let mut cross_account = valid.clone();
    replace_native_identity_account(&mut cross_account, "native-10", identity, "123456789013")?;

    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        restore_into(&cross_account, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

fn disjoint_membership_wire(
    archive_first: bool,
    retain_archive_completion: bool,
) -> Result<Vec<u8>, Box<dyn Error>> {
    disjoint_membership_wire_with_activation(
        archive_first,
        retain_archive_completion,
        "current-activation",
    )
}

fn disjoint_membership_wire_with_activation(
    archive_first: bool,
    retain_archive_completion: bool,
    current_activation: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .array(5)
        .map_err(|_| "authority fixture encoding failed")?
        .u8(6)
        .map_err(|_| "authority fixture encoding failed")?
        .u32(0)
        .map_err(|_| "authority fixture encoding failed")?
        .array(2)
        .map_err(|_| "authority fixture encoding failed")?;

    encoder
        .array(4)
        .map_err(|_| "scope fixture encoding failed")?
        .bytes(ROOT_KEY)
        .map_err(|_| "scope fixture encoding failed")?
        .array(8)
        .map_err(|_| "scope fixture encoding failed")?;
    let sweeps = if archive_first {
        [
            ("archive-activation", 1, false),
            ("archive-seen", 2, false),
            ("archive-miss", 3, true),
            ("archive-drain", 4, true),
            ("current-activation", 5, false),
            ("current-seen", 6, false),
            ("current-miss", 7, true),
            ("current-drain", 8, true),
        ]
    } else {
        [
            ("current-activation", 1, false),
            ("current-seen", 2, false),
            ("current-miss", 3, true),
            ("current-drain", 4, true),
            ("archive-activation", 5, false),
            ("archive-seen", 6, false),
            ("archive-miss", 7, true),
            ("archive-drain", 8, true),
        ]
    };
    for (id, sequence, complete) in sweeps {
        encode_membership_sweep(&mut encoder, id, sequence, complete)?;
    }
    encoder
        .array(1)
        .map_err(|_| "membership fixture encoding failed")?;
    encode_membership_evidence(
        &mut encoder,
        false,
        retain_archive_completion,
        if archive_first {
            current_activation
        } else {
            "current-activation"
        },
    )?;
    encoder
        .array(1)
        .map_err(|_| "archive fixture encoding failed")?;
    let archive_activation = if archive_first || current_activation == "current-activation" {
        "archive-activation"
    } else {
        current_activation
    };
    encode_membership_evidence(&mut encoder, true, false, archive_activation)?;

    encoder
        .array(4)
        .map_err(|_| "scope fixture encoding failed")?
        .bytes(CHILD_KEY)
        .map_err(|_| "scope fixture encoding failed")?
        .array(1)
        .map_err(|_| "scope fixture encoding failed")?;
    encode_membership_sweep(&mut encoder, "child-seen", 9, false)?;
    encoder
        .array(0)
        .map_err(|_| "scope fixture encoding failed")?
        .array(0)
        .map_err(|_| "scope fixture encoding failed")?
        .array(1)
        .map_err(|_| "link fixture encoding failed")?
        .array(2)
        .map_err(|_| "link fixture encoding failed")?
        .u32(0)
        .map_err(|_| "link fixture encoding failed")?
        .u32(1)
        .map_err(|_| "link fixture encoding failed")?
        .array(0)
        .map_err(|_| "retirement fixture encoding failed")?;
    Ok(encoder.into_writer())
}

fn encode_membership_sweep(
    encoder: &mut minicbor::Encoder<Vec<u8>>,
    id: &str,
    sequence: u64,
    complete: bool,
) -> Result<(), Box<dyn Error>> {
    encoder
        .array(7)
        .map_err(|_| "sweep fixture encoding failed")?
        .str(id)
        .map_err(|_| "sweep fixture encoding failed")?
        .u8(if complete { 0 } else { 4 })
        .map_err(|_| "sweep fixture encoding failed")?
        .bool(complete)
        .map_err(|_| "sweep fixture encoding failed")?;
    if complete {
        encoder
            .array(1)
            .map_err(|_| "sweep fixture encoding failed")?
            .str("p")
            .map_err(|_| "sweep fixture encoding failed")?;
    } else {
        encoder
            .array(0)
            .map_err(|_| "sweep fixture encoding failed")?;
    }
    encoder
        .u64(if complete { 17 } else { 18 })
        .map_err(|_| "sweep fixture encoding failed")?
        .u64(17)
        .map_err(|_| "sweep fixture encoding failed")?
        .u64(sequence)
        .map_err(|_| "sweep fixture encoding failed")?;
    Ok(())
}

fn encode_membership_evidence(
    encoder: &mut minicbor::Encoder<Vec<u8>>,
    archive: bool,
    retain_archive_completion: bool,
    current_activation: &str,
) -> Result<(), Box<dyn Error>> {
    let (activation, seen, completions, completion_count, missing_complete) = if archive {
        (
            current_activation,
            "archive-seen",
            ["archive-miss", "archive-drain"],
            2,
            2,
        )
    } else if retain_archive_completion {
        (
            current_activation,
            "current-seen",
            ["archive-drain", ""],
            1,
            0,
        )
    } else {
        (
            current_activation,
            "current-seen",
            ["current-miss", "current-drain"],
            2,
            2,
        )
    };
    encoder
        .array(6)
        .map_err(|_| "membership fixture encoding failed")?
        .u32(1)
        .map_err(|_| "membership fixture encoding failed")?
        .str("child-member")
        .map_err(|_| "membership fixture encoding failed")?
        .str(activation)
        .map_err(|_| "membership fixture encoding failed")?
        .str(seen)
        .map_err(|_| "membership fixture encoding failed")?
        .array(u64::try_from(completion_count)?)
        .map_err(|_| "membership fixture encoding failed")?
        .str(completions[0])
        .map_err(|_| "membership fixture encoding failed")?;
    if completion_count == 2 {
        encoder
            .str(completions[1])
            .map_err(|_| "membership fixture encoding failed")?;
    }
    encoder
        .u8(missing_complete)
        .map_err(|_| "membership fixture encoding failed")?;
    Ok(())
}

#[test]
fn restore_preserves_inherited_drain_and_later_native_completion() -> Result<(), Box<dyn Error>> {
    let expected = inherited_drain_fixture()?;
    assert_eq!(
        expected.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    let bytes = expected.encode()?;
    let mut restored = AuthoritySlot::default();

    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let [parent, child] = expected.scopes.as_slice() else {
        return Err("wrong restored scopes".into());
    };
    assert_eq!(
        parent.sweeps.get(4).map(|sweep| sweep.sweep_id),
        Some("parent-drain")
    );
    assert_eq!(
        child.sweeps.get(1),
        Some(&complete_sweep(6, "child-native-miss", vec!["p"]))
    );
    assert_eq!(child.sweeps.get(2), Some(&failed_sweep(7, "parent-drain")));
    assert_eq!(
        parent.sweeps.get(5),
        Some(&complete_sweep(8, "native-later", vec!["p"]))
    );
    let [native, inherited] = expected.retirement_members.as_slice() else {
        return Err("wrong retirement evidence".into());
    };
    assert_eq!((native.scope, native.resource), (0, 0));
    assert_eq!(
        native.evidence.completed_sweeps,
        ["parent-drain", "native-later"]
    );
    assert_eq!(native.evidence.missing_complete, 2);
    assert_eq!((inherited.scope, inherited.resource), (1, 0));
    assert_eq!(
        inherited.evidence.completed_sweeps,
        ["child-native-miss", "parent-drain"]
    );
    assert_eq!(inherited.evidence.missing_complete, 2);
    assert_eq!(child.sweeps[1].outcome, RecordOutcome::Complete);
    Ok(())
}

#[test]
fn restore_marks_two_misses_after_last_child_member_drains() -> Result<(), Box<dyn Error>> {
    let mut expected = inherited_drain_fixture()?;
    let child = expected
        .retirement_members
        .get_mut(1)
        .ok_or("missing child retirement evidence")?;
    child.resource = 0;
    child.evidence = SweepEvidence {
        observed_sweep: "child-seen",
        completed_sweeps: vec!["child-native-miss", "parent-drain"],
        missing_complete: 2,
    };
    let bytes = expected.encode()?;
    let mut restored = AuthoritySlot::default();

    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    let [parent, child_scope] = restored
        .as_ref()
        .ok_or("snapshot was not restored")?
        .scopes
        .as_slice()
    else {
        return Err("wrong restored scopes".into());
    };
    assert_eq!(
        parent
            .retired_members
            .first()
            .map(|member| member.member_id),
        Some("child-member")
    );
    assert_eq!(
        restored
            .as_ref()
            .ok_or("snapshot was not restored")?
            .parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );
    assert_eq!(parent.retired_members.len(), 1);
    assert_eq!(parent.retired_members[0].member_id, "child-member");
    assert_eq!(parent.retired_members[0].evidence.missing_complete, 2);
    assert_eq!(parent.members.len(), 1);
    assert_eq!(parent.members[0].activated_sweep, "native-later");
    assert_eq!(
        child_scope.sweeps.get(1),
        Some(&complete_sweep(6, "child-native-miss", vec!["p"]))
    );
    assert_eq!(
        child_scope.sweeps.get(2),
        Some(&failed_sweep(7, "parent-drain"))
    );
    let row = restored
        .as_ref()
        .and_then(|snapshot| snapshot.retirement_members.get(1))
        .ok_or("surviving child evidence was not restored")?;
    assert_eq!((row.scope, row.resource), (1, 0));
    assert_eq!(row.evidence.observed_sweep, "child-seen");
    assert_eq!(
        row.evidence.completed_sweeps,
        ["child-native-miss", "parent-drain"]
    );
    assert_eq!(row.evidence.missing_complete, 2);
    Ok(())
}

#[test]
fn restore_preserves_one_miss_while_another_child_member_remains_live() -> Result<(), Box<dyn Error>>
{
    let mut expected = inherited_drain_fixture()?;
    let parent_scope = expected.scopes.get_mut(0).ok_or("missing parent scope")?;
    parent_scope.members.push(ScopeMember {
        child_scope: 1,
        member_id: "surviving-member",
        activated_sweep: "activation",
        evidence: SweepEvidence {
            observed_sweep: "parent-seen",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });
    let child = expected
        .retirement_members
        .get_mut(1)
        .ok_or("missing child retirement evidence")?;
    child.resource = 0;
    child.evidence = SweepEvidence {
        observed_sweep: "child-seen",
        completed_sweeps: vec!["child-native-miss"],
        missing_complete: 1,
    };
    let bytes = expected.encode()?;
    let mut restored = AuthoritySlot::default();

    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    let row = restored
        .as_ref()
        .and_then(|snapshot| snapshot.retirement_members.get(1))
        .ok_or("surviving child evidence was not restored")?;
    assert_eq!(row.evidence.completed_sweeps, ["child-native-miss"]);
    assert_eq!(row.evidence.missing_complete, 1);
    Ok(())
}

fn parent_sweep_sequence(
    snapshot: &AuthoritySnapshot<'_>,
    sweep_id: &str,
) -> Result<u64, Box<dyn Error>> {
    snapshot
        .scopes
        .first()
        .and_then(|scope| scope.sweeps.iter().find(|sweep| sweep.sweep_id == sweep_id))
        .map(|sweep| sweep.sequence)
        .ok_or_else(|| "missing parent sweep sequence".into())
}

fn restore_roundtrip(snapshot: &AuthoritySnapshot<'_>) -> Result<(), Box<dyn Error>> {
    let bytes = snapshot.encode()?;
    let mut restored = AuthoritySlot::default();
    restore_into(&bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(snapshot));
    Ok(())
}

fn reject_lifetime_after_valid_restore(
    valid: &[u8],
    expected: &AuthoritySnapshot<'_>,
    invalid: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut restored = AuthoritySlot::default();
    restore_into(valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(expected));
    assert_eq!(
        restore_into(invalid, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid membership lifetime"))
    );
    assert_eq!(restored.as_ref(), Some(expected));
    Ok(())
}

fn permute_membership_sweeps<'a>(
    source: &AuthoritySnapshot<'a>,
    order: [usize; 8],
    sequences: [u64; 8],
    child_sequence: u64,
) -> Result<AuthoritySnapshot<'a>, Box<dyn Error>> {
    let [source_parent, _] = source.scopes.as_slice() else {
        return Err("wrong source scopes".into());
    };
    let mut candidate = source.clone();
    let parent = candidate.scopes.first_mut().ok_or("missing parent scope")?;
    let reordered = order
        .into_iter()
        .map(|index| {
            let mut sweep = parent
                .sweeps
                .get(index)
                .cloned()
                .ok_or("invalid sweep permutation")?;
            let source_index = source_parent
                .sweeps
                .iter()
                .position(|item_source| item_source.sweep_id == sweep.sweep_id)
                .ok_or("permuted sweep missing from source")?;
            sweep.sequence = *sequences
                .get(source_index)
                .ok_or("sequence permutation index missing")?;
            Ok(sweep)
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    parent.sweeps = reordered;
    candidate
        .scopes
        .get_mut(1)
        .and_then(|child| child.sweeps.first_mut())
        .ok_or("missing child sweep")?
        .sequence = child_sequence;
    Ok(candidate)
}

#[test]
fn restore_accepts_deterministic_lifetime_permutations_and_rejects_overlap()
-> Result<(), Box<dyn Error>> {
    let source_bytes = disjoint_membership_wire(true, false)?;
    let source = AuthoritySnapshot::decode(&source_bytes)?;
    let [source_parent, _] = source.scopes.as_slice() else {
        return Err("wrong source scopes".into());
    };
    let lifetime_sequences =
        ["archive-activation", "archive-drain", "current-activation"].map(|id| {
            source_parent
                .sweeps
                .iter()
                .find(|sweep| sweep.sweep_id == id)
                .map(|sweep| sweep.sequence)
        });
    assert_eq!(lifetime_sequences, [Some(1), Some(4), Some(5)]);
    let schedules = [
        (
            [0, 1, 2, 3, 4, 5, 6, 7],
            [10, 20, 30, 40, 50, 60, 70, 80],
            5,
        ),
        (
            [7, 6, 5, 4, 3, 2, 1, 0],
            [10, 20, 30, 40, 50, 60, 70, 80],
            15,
        ),
        (
            [0, 4, 1, 5, 2, 6, 3, 7],
            [10, 20, 30, 40, 50, 60, 70, 80],
            45,
        ),
        (
            [3, 0, 5, 2, 7, 4, 1, 6],
            [10, 20, 30, 40, 50, 60, 70, 80],
            85,
        ),
    ];
    let mut accepted = None;
    for (order, sequences, child_sequence) in schedules {
        let candidate = permute_membership_sweeps(&source, order, sequences, child_sequence)?;
        assert!(
            parent_sweep_sequence(&candidate, "archive-activation")?
                < parent_sweep_sequence(&candidate, "archive-drain")?
                && parent_sweep_sequence(&candidate, "archive-drain")?
                    < parent_sweep_sequence(&candidate, "current-activation")?
        );
        restore_roundtrip(&candidate)?;
        accepted = Some(candidate);
    }

    let expected = accepted.ok_or("no valid lifetime permutation")?;
    let valid = expected.encode()?;
    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    for activation in ["archive-miss", "archive-drain"] {
        assert!(
            parent_sweep_sequence(&source, activation)?
                <= parent_sweep_sequence(&source, "archive-drain")?
        );
        let invalid = disjoint_membership_wire_with_activation(true, false, activation)?;
        reject_lifetime_after_valid_restore(&valid, &expected, &invalid)?;
    }

    let reversed_overlap = disjoint_membership_wire_with_activation(false, false, "current-miss")?;
    reject_lifetime_after_valid_restore(&valid, &expected, &reversed_overlap)?;
    Ok(())
}

#[test]
fn restore_accepts_native_completion_after_inherited_drain_and_rejects_reverse_order()
-> Result<(), Box<dyn Error>> {
    let mut expected = inherited_drain_fixture()?;
    expected
        .scopes
        .get_mut(1)
        .ok_or("missing child scope")?
        .sweeps
        .push(complete_sweep(8, "native-later", vec!["p"]));
    expected
        .retirement_members
        .get_mut(1)
        .ok_or("missing inherited retirement")?
        .evidence
        .completed_sweeps = vec!["parent-drain", "native-later"];

    let valid = expected.encode()?;
    let mut reversed = valid.clone();
    let ordered_evidence = b"\x86\x01\x00\x13\x6achild-seen\x82\x6cparent-drain\x6cnative-later";
    let evidence_index = wire_field_index(&reversed, ordered_evidence, 0)?;
    let reverse_offset = ordered_evidence
        .len()
        .checked_sub(b"parent-drain\x6cnative-later".len())
        .ok_or("completion evidence locator is too short")?;
    let reverse_index = evidence_index
        .checked_add(reverse_offset)
        .ok_or("completion evidence offset overflow")?;
    let reverse_end = reverse_index
        .checked_add(b"native-later\x6cparent-drain".len())
        .ok_or("completion evidence range overflow")?;
    reversed
        .get_mut(reverse_index..reverse_end)
        .ok_or("completion evidence missing")?
        .copy_from_slice(b"native-later\x6cparent-drain");

    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        expected
            .retirement_members
            .get(1)
            .map(|row| row.evidence.completed_sweeps.as_slice()),
        Some(["parent-drain", "native-later"].as_slice())
    );
    assert_eq!(
        restore_into(&reversed, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn restore_rejects_activation_at_drain_and_accepts_the_next_sweep() -> Result<(), Box<dyn Error>> {
    let expected = inherited_drain_fixture()?;
    let valid = expected.encode()?;
    let mut at_drain = expected.encode()?;
    let activation = b"\x86\x01\x6cchild-member\x6cnative-later";
    let activation_offset = activation
        .len()
        .checked_sub(b"native-later".len())
        .ok_or("activation locator is shorter than its field")?;
    let activation_index = wire_field_index(&at_drain, activation, activation_offset)?;
    let activation_end = activation_index
        .checked_add(b"parent-drain".len())
        .ok_or("activation field offset overflow")?;
    at_drain
        .get_mut(activation_index..activation_end)
        .ok_or("activation field missing")?
        .copy_from_slice(b"parent-drain");

    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        restore_into(&at_drain, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid membership lifetime"))
    );
    assert_eq!(restored.as_ref(), Some(&expected));

    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn open_sibling_blocks_inherited_retirement_only_from_its_activation() -> Result<(), Box<dyn Error>>
{
    let mut snapshot = inherited_drain_fixture()?;
    let parent = snapshot.scopes.first_mut().ok_or("missing parent scope")?;
    parent.members.push(ScopeMember {
        child_scope: 1,
        member_id: "sibling",
        activated_sweep: "native-later",
        evidence: SweepEvidence {
            observed_sweep: "native-later",
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        },
    });
    let valid = snapshot.encode()?;
    let mut invalid = valid.clone();
    let activation = b"\x86\x01\x67sibling\x6cnative-later";
    let activation_offset = activation
        .len()
        .checked_sub(b"native-later".len())
        .ok_or("activation locator is shorter than its field")?;
    let activation_index = wire_field_index(&invalid, activation, activation_offset)?;
    let activation_end = activation_index
        .checked_add(b"parent-drain".len())
        .ok_or("activation field offset overflow")?;
    invalid
        .get_mut(activation_index..activation_end)
        .ok_or("activation field missing")?
        .copy_from_slice(b"parent-drain");

    let mut restored = AuthoritySlot::default();
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&snapshot));
    assert_eq!(
        restore_into(&invalid, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&snapshot));
    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&snapshot));
    Ok(())
}

#[test]
fn restore_rejects_missing_current_parent_link_without_replacing_destination()
-> Result<(), Box<dyn Error>> {
    let expected = fixture()?;
    let linked = expected.encode()?;
    let unlinked = without_parent_link(&linked)?;
    let mut restored = AuthoritySlot::default();

    restore_into(&linked, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        restore_into(&unlinked, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&linked, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn restore_rejects_archived_membership_without_parent_link() -> Result<(), Box<dyn Error>> {
    let mut expected = inherited_drain_fixture()?;
    expected
        .scopes
        .get_mut(0)
        .ok_or("missing parent scope")?
        .members
        .clear();
    assert_eq!(
        expected.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }]
    );

    let linked = expected.encode()?;
    let mut restored = AuthoritySlot::default();
    restore_into(&linked, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let mut unlinked_snapshot = expected.clone();
    unlinked_snapshot.parent_links.clear();
    assert_eq!(
        unlinked_snapshot.validate(),
        Err(AuthorityCodecError::Invalid("invalid drained membership"))
    );

    let unlinked = without_parent_link(&linked)?;
    assert_eq!(
        restore_into(&unlinked, &mut restored),
        Err(AuthorityCodecError::Invalid("invalid drained membership"))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_into(&linked, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

fn without_parent_link(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut unlinked = bytes.to_vec();
    let locator = [0x81, 0x82, 0, 1];
    let link_start = wire_field_index(&unlinked, &locator, 0)?;
    let link_end = link_start
        .checked_add(locator.len())
        .ok_or("parent link wire range overflow")?;
    let replacement_end = link_start
        .checked_add(1)
        .ok_or("parent link replacement offset overflow")?;
    let removed = locator
        .len()
        .checked_sub(1)
        .ok_or("parent link wire range is empty")?;
    let new_len = unlinked
        .len()
        .checked_sub(removed)
        .ok_or("parent link wire length underflow")?;
    unlinked.copy_within(link_end.., replacement_end);
    unlinked.truncate(new_len);
    *unlinked
        .get_mut(link_start)
        .ok_or("parent link wire field missing")? = 0x80;
    Ok(unlinked)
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
    let mut expected = observation_fixture();
    expected
        .scopes
        .get_mut(1)
        .ok_or("missing child scope")?
        .sweeps
        .push(complete_sweep(6, "drain", vec!["p"]));
    expected
        .retirement_members
        .get_mut(1)
        .ok_or("missing child retirement evidence")?
        .evidence
        .missing_complete = 1;
    let parent_membership = expected
        .scopes
        .get_mut(0)
        .ok_or("missing parent scope")?
        .members
        .get_mut(0)
        .ok_or("missing parent membership")?;
    parent_membership.evidence.completed_sweeps = vec!["drain"];
    parent_membership.evidence.missing_complete = 1;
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
        (
            "negative native timestamp",
            b"\x86\x00\x00\x12\x6bnative-seen",
            3,
            0x20,
            "invalid resource scope evidence",
        ),
        (
            "negative inherited timestamp",
            b"\x86\x01\x01\x13\x6achild-seen",
            3,
            0x20,
            "invalid resource scope evidence",
        ),
    ];

    for (case, locator, offset, replacement, reason) in cases {
        let mut restored = AuthoritySlot::default();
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
    let failed = AuthoritySnapshot {
        resource_count: 0,
        scopes: vec![AuthorityScope {
            key: ROOT_KEY,
            sweeps: vec![failed_sweep(1, "s1")],
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    let mut completed = failed.clone();
    completed.scopes[0].sweeps[0] = complete_sweep(1, "s1", vec!["p"]);
    let failed_bytes = failed.encode()?;
    let completed_bytes = completed.encode()?;
    assert_ne!(failed, completed);
    assert_ne!(failed_bytes, completed_bytes);

    let mut restored = AuthoritySlot::default();
    restore_into(&failed_bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&failed));
    assert_eq!(
        restored.as_ref().map(|snapshot| snapshot.resource_count),
        Some(0)
    );
    assert!(
        restored
            .as_ref()
            .is_some_and(|snapshot| snapshot.retirement_members.is_empty())
    );
    let failed_sweep = restored
        .as_ref()
        .and_then(|snapshot| snapshot.scopes.first())
        .and_then(|scope| scope.sweeps.first())
        .ok_or("failed empty sweep was not restored")?;
    assert_eq!(failed_sweep.outcome, RecordOutcome::Failed);
    assert!(!failed_sweep.authority_complete);
    assert!(failed_sweep.selected_prefixes.is_empty());

    restore_into(&completed_bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&completed));
    let completed_sweep = restored
        .as_ref()
        .and_then(|snapshot| snapshot.scopes.first())
        .and_then(|scope| scope.sweeps.first())
        .ok_or("completed empty sweep was not restored")?;
    assert_eq!(completed_sweep.outcome, RecordOutcome::Complete);
    assert!(completed_sweep.authority_complete);
    assert_eq!(completed_sweep.selected_prefixes, ["p"]);

    restore_into(&failed_bytes, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&failed));
    Ok(())
}

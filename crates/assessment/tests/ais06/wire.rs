use super::*;
use inventory_assessment::snapshot::s06::restore::{NativeAuthoritySlot, restore_native_into};
use inventory_assessment::snapshot::s06::{
    EdgeOwnerCensus, ParentResourceIdentity, ResourceScope, SweepEvidence,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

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

fn native_restore_fixture() -> Result<
    (
        AuthoritySnapshot<'static>,
        Vec<ResourceKey>,
        Vec<(u32, &'static [u8])>,
    ),
    Box<dyn Error>,
> {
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
    let snapshot = AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![failed_sweep(1, "native-root")],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![failed_sweep(2, "native-child")],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
        ],
        parent_links: Vec::new(),
        retirement_members: vec![
            ResourceScope {
                scope: 0,
                resource: 0,
                last_seen: 1,
                evidence: SweepEvidence {
                    observed_sweep: "native-root",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: Some(first),
            },
            ResourceScope {
                scope: 1,
                resource: 1,
                last_seen: 2,
                evidence: SweepEvidence {
                    observed_sweep: "native-child",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: Some(second),
            },
        ],
    };
    snapshot.validate()?;
    let key = |id| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::Global,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse(id)?,
        })
    };
    Ok((
        snapshot,
        vec![key("parent-a")?, key("parent-b")?],
        vec![(0, ROOT_KEY), (1, CHILD_KEY)],
    ))
}

#[test]
fn native_restore_rejects_swapped_keys_and_sources_without_replacing_slot()
-> Result<(), Box<dyn Error>> {
    let (expected, resources, sources) = native_restore_fixture()?;
    let valid = expected.encode()?;
    let mut restored = NativeAuthoritySlot::default();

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
    let mut swapped_identities = expected.clone();
    for row in &mut swapped_identities.retirement_members {
        row.parent_identity = Some(if row.resource == 0 { second } else { first });
    }
    let invalid_identity = || AuthorityCodecError::Invalid("invalid resource scope evidence");
    assert_eq!(swapped_identities.encode(), Err(invalid_identity()));
    let mut swapped_wire = valid.clone();
    let suffix_offset = |id: &str| {
        valid
            .windows(id.len())
            .position(|bytes| bytes == id.as_bytes())
            .map(|start| start + id.len() - 1)
            .ok_or("missing parent identity in authority image")
    };
    swapped_wire.swap(suffix_offset(first.id)?, suffix_offset(second.id)?);
    assert_eq!(
        AuthoritySnapshot::decode(&swapped_wire),
        Err(invalid_identity())
    );

    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        restore_native_into(&swapped_wire, &resources, &sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let mut swapped_resources = resources.clone();
    swapped_resources.swap(0, 1);
    assert_eq!(
        restore_native_into(&valid, &swapped_resources, &sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let mut mismatched_resources = resources.clone();
    let mut replacement = mismatched_resources
        .get(1)
        .cloned()
        .ok_or("second native resource key missing")?;
    replacement.id = ResourceId::parse("parent-c")?;
    *mismatched_resources
        .get_mut(1)
        .ok_or("second native resource key missing")? = replacement;
    assert_eq!(
        restore_native_into(&valid, &mismatched_resources, &sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let reassigned_sources = [(0, CHILD_KEY), (1, ROOT_KEY)];
    assert_eq!(
        restore_native_into(&valid, &resources, &reassigned_sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

#[test]
fn native_wire_rejects_displaced_earliest_completion_and_recovers_original()
-> Result<(), Box<dyn Error>> {
    let (mut expected, resources, sources) = native_edge_census_fixture()?;
    expected
        .scopes
        .get_mut(0)
        .ok_or("missing native parent scope")?
        .sweeps = vec![
        complete_sweep(1, "seen", vec!["p"]),
        complete_sweep(2, "prior", vec!["p"]),
        complete_sweep(3, "first", vec!["p"]),
        complete_sweep(4, "final", vec!["p"]),
    ];
    expected
        .scopes
        .get_mut(1)
        .ok_or("missing edge child scope")?
        .sweeps = vec![
        complete_sweep(1, "seen", vec!["p"]),
        complete_sweep(3, "first", vec!["p"]),
    ];
    expected
        .scopes
        .get_mut(2)
        .ok_or("missing alternate-owner census scope")?
        .sweeps = vec![
        complete_sweep(1, "seen", vec!["p"]),
        complete_sweep(2, "prior", vec!["p"]),
        complete_sweep(3, "first", vec!["p"]),
        complete_sweep(4, "final", vec!["p"]),
    ];
    let edge_row = expected
        .retirement_members
        .get_mut(0)
        .ok_or("missing edge retirement")?;
    edge_row.evidence.completed_sweeps = vec!["first"];
    let edge = edge_row
        .edge_retirement
        .as_mut()
        .ok_or("missing edge retirement evidence")?;
    edge.parent_first_miss = "prior";
    edge.owner_census.drain_sweep = "first";
    expected
        .retirement_members
        .get_mut(1)
        .ok_or("missing native parent retirement")?
        .evidence
        .completed_sweeps = vec!["prior", "first"];
    expected
        .retirement_members
        .get_mut(2)
        .ok_or("missing alternate-owner retirement")?
        .evidence
        .observed_sweep = "first";

    let valid = expected.encode()?;
    let mut restored = NativeAuthoritySlot::default();
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));

    let evidence = b"\x64seen\x82\x65prior\x65first\x02";
    let mut matches = valid
        .windows(evidence.len())
        .enumerate()
        .filter_map(|(offset, window)| (window == evidence).then_some(offset));
    let evidence_start = matches.next().ok_or("native miss evidence not found")?;
    require(
        matches.next().is_none(),
        "native miss evidence is ambiguous",
    )?;
    let completion_start = evidence_start
        .checked_add(b"\x64seen\x82".len())
        .ok_or("completion wire offset overflow")?;
    let completion_end = completion_start
        .checked_add(b"\x65prior\x65first".len())
        .ok_or("completion wire range overflow")?;
    let mut displaced_earliest = valid.clone();
    displaced_earliest
        .get_mut(completion_start..completion_end)
        .ok_or("completion wire values missing")?
        .copy_from_slice(b"\x65first\x65final");

    assert_eq!(
        restore_native_into(&displaced_earliest, &resources, &sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

fn nested_handoff_fixture() -> AuthoritySnapshot<'static> {
    AuthoritySnapshot {
        resource_count: 1,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![
                    complete_sweep(1, "activation", vec!["p"]),
                    failed_sweep(2, "parent-seen"),
                    complete_sweep(5, "first-miss", vec!["p"]),
                    complete_sweep(7, "drain", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: vec![ScopeMember {
                    child_scope: 1,
                    member_id: "child-member",
                    activated_sweep: "activation",
                    evidence: SweepEvidence {
                        observed_sweep: "parent-seen",
                        completed_sweeps: vec!["first-miss", "drain"],
                        missing_complete: 2,
                    },
                }],
            },
            AuthorityScope {
                key: CHILD_KEY,
                sweeps: vec![
                    failed_sweep(4, "child-seen"),
                    complete_sweep(6, "early", vec!["p"]),
                    failed_sweep(7, "drain"),
                    complete_sweep(8, "child-miss-one", vec!["p"]),
                    complete_sweep(9, "child-miss-two", vec!["p"]),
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
                last_seen: 18,
                evidence: SweepEvidence {
                    observed_sweep: "parent-seen",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: None,
            },
            ResourceScope {
                scope: 1,
                resource: 0,
                last_seen: 19,
                evidence: SweepEvidence {
                    observed_sweep: "child-seen",
                    completed_sweeps: vec!["drain", "child-miss-one"],
                    missing_complete: 2,
                },
                edge_retirement: None,
                parent_identity: None,
            },
        ],
    }
}

#[test]
fn public_wire_roundtrip_enforces_nested_handoff_cut_and_earliest_native_completion()
-> Result<(), Box<dyn Error>> {
    let expected = nested_handoff_fixture();
    let valid = expected.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&valid)?, expected);

    let mut pre_cut = expected.clone();
    pre_cut
        .retirement_members
        .get_mut(1)
        .ok_or("missing inherited retirement")?
        .evidence
        .completed_sweeps[0] = "early";
    assert_eq!(
        pre_cut.encode(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let mut displaced = expected.clone();
    displaced
        .retirement_members
        .get_mut(1)
        .ok_or("missing inherited retirement")?
        .evidence
        .completed_sweeps[1] = "child-miss-two";
    assert_eq!(
        displaced.encode(),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );

    let replace = |old: &[u8], new: &[u8]| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut matches = valid
            .windows(old.len())
            .enumerate()
            .filter_map(|(offset, window)| (window == old).then_some(offset));
        let start = matches.next().ok_or("nested handoff evidence not found")?;
        require(
            matches.next().is_none(),
            "nested handoff evidence is ambiguous",
        )?;
        let end = start
            .checked_add(old.len())
            .ok_or("nested handoff evidence range overflow")?;
        let mut bytes = valid.clone();
        bytes
            .get_mut(start..end)
            .ok_or("nested handoff evidence missing")?
            .copy_from_slice(new);
        Ok(bytes)
    };
    let pre_cut_wire = replace(
        b"\x82\x65drain\x6echild-miss-one",
        b"\x82\x65early\x6echild-miss-one",
    )?;
    let displaced_wire = replace(
        b"\x82\x65drain\x6echild-miss-one",
        b"\x82\x65drain\x6echild-miss-two",
    )?;
    for invalid in [&pre_cut_wire, &displaced_wire] {
        assert_eq!(
            AuthoritySnapshot::decode(invalid),
            Err(AuthorityCodecError::Invalid(
                "invalid resource scope evidence"
            ))
        );
    }
    Ok(())
}

const EDGE_CHILD_CENSUS_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\x01\
    \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06parent\
    \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
const ALTERNATE_OWNER_CENSUS_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";

fn native_edge_census_fixture() -> Result<
    (
        AuthoritySnapshot<'static>,
        Vec<ResourceKey>,
        Vec<(u32, &'static [u8])>,
    ),
    Box<dyn Error>,
> {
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
    let expected = AuthoritySnapshot {
        resource_count: 2,
        scopes: vec![
            AuthorityScope {
                key: ROOT_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(2, "first", vec!["p"]),
                    complete_sweep(3, "cut", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: EDGE_CHILD_CENSUS_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(3, "cut", vec!["p"]),
                ],
                members: Vec::new(),
                retired_members: Vec::new(),
            },
            AuthorityScope {
                key: ALTERNATE_OWNER_CENSUS_KEY,
                sweeps: vec![
                    complete_sweep(1, "seen", vec!["p"]),
                    complete_sweep(2, "first", vec!["p"]),
                    complete_sweep(3, "cut", vec!["p"]),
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
                        parent_source_count: 1,
                        live_alternate_owners: 0,
                        complete_at_drain: true,
                    },
                }),
            ),
            resource_row(0, 1, "seen", vec!["first", "cut"], 2, parent, None),
            resource_row(2, 0, "cut", Vec::new(), 0, child, None),
        ],
    };
    let key = |id| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("global")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse(id)?,
        })
    };
    Ok((
        expected,
        vec![key("child")?, key("parent")?],
        vec![
            (0, ALTERNATE_OWNER_CENSUS_KEY),
            (0, EDGE_CHILD_CENSUS_KEY),
            (1, ROOT_KEY),
        ],
    ))
}

#[test]
fn native_wire_rejects_nonzero_live_alternate_owner_census_and_restores_original()
-> Result<(), Box<dyn Error>> {
    let (expected, resources, sources) = native_edge_census_fixture()?;
    let valid = expected.encode()?;
    let mut restored = NativeAuthoritySlot::default();
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    assert_eq!(
        expected.retirement_members[0]
            .edge_retirement
            .as_ref()
            .ok_or("missing edge retirement")?
            .owner_census
            .live_alternate_owners,
        0
    );

    let census_tail = b"\x63cut\x01\x01\x00\x01\x00\xf5";
    let mut matches = valid
        .windows(census_tail.len())
        .enumerate()
        .filter_map(|(offset, window)| (window == census_tail).then_some(offset));
    let census_start = matches.next().ok_or("owner census wire field missing")?;
    require(
        matches.next().is_none(),
        "owner census wire field is ambiguous",
    )?;
    let live_count_offset = census_start
        .checked_add(8)
        .ok_or("owner census count offset overflow")?;
    let mut nonzero_census = valid.clone();
    let live_count = nonzero_census
        .get_mut(live_count_offset)
        .ok_or("owner census count missing")?;
    require(*live_count == 0, "owner census count was not zero")?;
    *live_count = 1;

    assert_eq!(
        restore_native_into(&nonzero_census, &resources, &sources, &mut restored),
        Err(AuthorityCodecError::Invalid(
            "invalid resource scope evidence"
        ))
    );
    assert_eq!(restored.as_ref(), Some(&expected));
    restore_native_into(&valid, &resources, &sources, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    Ok(())
}

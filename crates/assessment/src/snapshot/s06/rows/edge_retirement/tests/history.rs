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

use super::{
    AuthorityCodecError, AuthoritySlot, AuthoritySnapshot, CHILD, INVALID, OTHER, OTHER_CHILD,
    PARENT, ParentLink, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome, fixture,
    fixture_edge, identity, observed, replace, restore_into, retired_parent, scope, sweep,
};
use crate::snapshot::s06::ScopeMember;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

#[test]
fn matching_live_membership_contradicts_zero_census() -> Result<(), AuthorityCodecError> {
    for archived in [false, true] {
        let mut snapshot = fixture();
        snapshot.parent_links.push(ParentLink {
            parent_scope: 2,
            child_scope: 1,
        });
        let owner = snapshot.scopes.last_mut().ok_or(INVALID)?;
        owner
            .sweeps
            .extend([sweep("seen", 1), sweep("first", 2), sweep("new", 5)]);
        let initial = if archived { "seen" } else { "new" };
        let mut member = ScopeMember {
            child_scope: 1,
            member_id: "child",
            activated_sweep: initial,
            evidence: observed(initial),
        };
        if archived {
            member.evidence.completed_sweeps = vec!["first", "cut"];
            member.evidence.missing_complete = 2;
            owner.retired_members.push(member);
        } else {
            owner.members.push(member);
        }
        let image = snapshot.encode()?;
        let mut live = snapshot.encode()?;
        if archived {
            replace(&mut live, b"\x65first\x63cut\x02", b"\x65first\x63new\x02")?;
        } else {
            replace(
                &mut live,
                b"\x65child\x63new\x63new",
                b"\x65child\x63cut\x63new",
            )?;
        }
        let mut slot = AuthoritySlot::default();
        restore_into(&image, &mut slot)?;
        assert_eq!(restore_into(&live, &mut slot), Err(INVALID));
        assert_eq!(slot.as_ref(), Some(&snapshot));
        restore_into(&image, &mut slot)?;
    }
    Ok(())
}

#[test]
fn scope_completions_do_not_prove_parent_retirement() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    let parent = snapshot.retirement_members.first_mut().ok_or(INVALID)?;
    parent.evidence.completed_sweeps.truncate(1);
    parent.evidence.missing_complete = 1;
    assert_eq!(snapshot.encode(), Err(INVALID));

    let mut next_snapshot = fixture();
    fixture_edge(&mut next_snapshot)?
        .owner_census
        .parent_source_count = 2;
    next_snapshot.retirement_members.push(ResourceScope {
        scope: 2,
        evidence: observed("cut"),
        ..retired_parent(1, "parent")
    });
    assert_eq!(next_snapshot.encode(), Err(INVALID));
    Ok(())
}

#[test]
fn latest_parent_observation_cannot_prove_late_activation() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    snapshot.retirement_members.push(ResourceScope {
        scope: 2,
        evidence: observed("later"),
        ..retired_parent(2, "second")
    });
    let image = snapshot.encode()?;
    let mut invalid = snapshot.encode()?;
    replace(
        &mut invalid,
        b"\x88\x02\x02\x03\x65later",
        b"\x88\x02\x01\x03\x65later",
    )?;
    replace(&mut invalid, b"\x66second", b"\x66parent")?;
    let mut overcounted = invalid.clone();
    replace(
        &mut overcounted,
        b"\x66parent\x63cut\x01\x01\x00\x01\x00\xf5",
        b"\x66parent\x63cut\x01\x01\x00\x02\x00\xf5",
    )?;

    let mut slot = AuthoritySlot::default();
    restore_into(&image, &mut slot)?;
    for current_invalid in [&invalid, &overcounted] {
        assert_eq!(restore_into(current_invalid, &mut slot), Err(INVALID));
        assert_eq!(slot.as_ref(), Some(&snapshot));
    }
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));
    Ok(())
}

#[test]
fn intervening_inherited_drain_rejects_an_earlier_survivor() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    snapshot.parent_links.push(ParentLink {
        parent_scope: 0,
        child_scope: 2,
    });
    snapshot.scopes.first_mut().ok_or(INVALID)?.sweeps = vec![
        sweep("pre", 0),
        sweep("seen", 1),
        sweep("first", 2),
        sweep("cut", 4),
    ];
    snapshot.scopes.get_mut(1).ok_or(INVALID)?.sweeps = vec![sweep("seen", 1), sweep("cut", 4)];
    snapshot.scopes.get_mut(2).ok_or(INVALID)?.sweeps = vec![
        sweep("seen", 1),
        sweep("first", 2),
        sweep("then", 3),
        sweep("cut", 4),
        sweep("later", 5),
    ];
    snapshot
        .retirement_members
        .get_mut(2)
        .ok_or(INVALID)?
        .evidence = SweepEvidence {
        observed_sweep: "then",
        completed_sweeps: vec!["cut", "later"],
        missing_complete: 2,
    };
    snapshot
        .scopes
        .first_mut()
        .ok_or(INVALID)?
        .retired_members
        .push(ScopeMember {
            child_scope: 2,
            member_id: "child",
            activated_sweep: "pre",
            evidence: SweepEvidence {
                observed_sweep: "pre",
                completed_sweeps: vec!["seen", "first"],
                missing_complete: 2,
            },
        });

    let image = snapshot.encode()?;
    let mut invalid = image.clone();
    replace(
        &mut invalid,
        b"\x64then\x82\x63cut\x65later\x02",
        b"\x64seen\x82\x63cut\x65later\x02",
    )?;
    let mut slot = AuthoritySlot::default();
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));
    assert_eq!(restore_into(&invalid, &mut slot), Err(INVALID));
    assert_eq!(slot.as_ref(), Some(&snapshot));
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));
    Ok(())
}

#[test]
fn edge_restore_uses_survivor_chronology_at_the_cut() -> Result<(), AuthorityCodecError> {
    const LATER_SOURCE: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04Scan\0";
    let mut snapshot = fixture();
    snapshot.scopes.get_mut(2).ok_or(INVALID)?.sweeps.extend([
        sweep("seen", 1),
        sweep("first", 2),
        sweep("latest", 5),
    ]);
    snapshot
        .scopes
        .push(scope(LATER_SOURCE, vec![sweep("after", 6)]));
    let survivor = snapshot.retirement_members.get_mut(2).ok_or(INVALID)?;
    survivor.evidence.completed_sweeps = vec!["later", "latest"];
    survivor.evidence.missing_complete = 2;
    snapshot.retirement_members.push(ResourceScope {
        scope: 3,
        resource: 0,
        last_seen: 6,
        evidence: observed("after"),
        edge_retirement: None,
        parent_identity: Some(identity("child")),
    });
    let image = snapshot.encode()?;
    let mut slot = AuthoritySlot::default();
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));

    let resolved_survivor = snapshot.retirement_members.get_mut(2).ok_or(INVALID)?;
    resolved_survivor.evidence.observed_sweep = "seen";
    resolved_survivor.evidence.completed_sweeps = vec!["cut", "later"];
    assert_eq!(snapshot.validate(), Err(INVALID));
    let resolved_survivor = snapshot.retirement_members.get_mut(2).ok_or(INVALID)?;
    resolved_survivor.evidence.completed_sweeps = vec!["first", "cut"];
    assert_eq!(snapshot.validate(), Err(INVALID));
    let resolved_survivor = snapshot.retirement_members.get_mut(2).ok_or(INVALID)?;
    resolved_survivor.evidence.observed_sweep = "first";
    resolved_survivor.evidence.completed_sweeps = vec!["cut", "later"];
    assert_eq!(snapshot.validate(), Ok(()));
    Ok(())
}

#[test]
fn edge_restore_rejects_native_retirement_before_the_cut() -> Result<(), AuthorityCodecError> {
    let failed = |id, sequence| SweepOutcome {
        outcome: RecordOutcome::Failed,
        authority_complete: false,
        ..sweep(id, sequence)
    };
    let mut snapshot = fixture();
    let [parent, child, alternate] = snapshot.scopes.as_mut_slice() else {
        return Err(INVALID);
    };
    parent.sweeps = vec![sweep("seen", 1), sweep("first", 2), sweep("cut", 4)];
    child.sweeps = vec![sweep("seen", 1), sweep("cut", 4)];
    alternate.sweeps = vec![
        sweep("seen", 1),
        sweep("first", 2),
        failed("then", 3),
        sweep("latest", 5),
    ];
    let [next_parent, detached, survivor] = snapshot.retirement_members.as_mut_slice() else {
        return Err(INVALID);
    };
    next_parent.last_seen = 4;
    detached.last_seen = 4;
    survivor.last_seen = 5;
    survivor.evidence = SweepEvidence {
        observed_sweep: "seen",
        completed_sweeps: vec!["first", "latest"],
        missing_complete: 2,
    };

    let mut without_cut = snapshot.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&without_cut)?, snapshot);
    snapshot
        .scopes
        .last_mut()
        .ok_or(INVALID)?
        .sweeps
        .insert(3, failed("cut", 4));
    let failed_cut = snapshot.encode()?;
    let mut slot = AuthoritySlot::default();
    restore_into(&failed_cut, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));

    replace(
        &mut without_cut,
        b"\x87\x64then\x04\xf4\x81\x61p\x01\x01\x03",
        b"\x87\x64then\x00\xf5\x81\x61p\x01\x01\x03",
    )?;
    assert_eq!(restore_into(&without_cut, &mut slot), Err(INVALID));
    assert_eq!(slot.as_ref(), Some(&snapshot));
    restore_into(&failed_cut, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));
    Ok(())
}

#[test]
fn edge_restore_counts_native_and_inherited_parent_retirements() -> Result<(), AuthorityCodecError>
{
    let mut snapshot = fixture();
    snapshot.scopes.push(scope(
        OTHER_CHILD,
        vec![sweep("seen", 1), sweep("later", 4)],
    ));
    snapshot.parent_links.push(ParentLink {
        parent_scope: 0,
        child_scope: 3,
    });
    let owner = snapshot.scopes.first_mut().ok_or(INVALID)?;
    owner.sweeps.push(sweep("later", 4));
    owner.retired_members.push(ScopeMember {
        child_scope: 3,
        member_id: "second",
        activated_sweep: "seen",
        evidence: retired_parent(1, "parent").evidence,
    });
    fixture_edge(&mut snapshot)?
        .owner_census
        .parent_source_count = 2;
    snapshot.retirement_members.push(ResourceScope {
        scope: 3,
        evidence: SweepEvidence {
            observed_sweep: "seen",
            completed_sweeps: vec!["cut"],
            missing_complete: 2,
        },
        ..retired_parent(1, "parent")
    });

    for completions in [vec!["cut"], vec!["cut", "later"]] {
        let inherited = snapshot.retirement_members.last_mut().ok_or(INVALID)?;
        inherited.evidence.completed_sweeps = completions;
        let image = snapshot.encode()?;
        let mut slot = AuthoritySlot::default();
        restore_into(&image, &mut slot)?;
        assert_eq!(slot.as_ref(), Some(&snapshot));
    }

    let resolved_owner = snapshot.scopes.first_mut().ok_or(INVALID)?;
    let membership = resolved_owner.retired_members.first_mut().ok_or(INVALID)?;
    membership.evidence.completed_sweeps = vec!["first", "later"];
    let inherited = snapshot.retirement_members.last_mut().ok_or(INVALID)?;
    inherited.evidence.completed_sweeps = vec!["later"];
    assert_eq!(snapshot.validate(), Err(INVALID));
    Ok(())
}

#[test]
fn named_parent_can_close_by_inherited_drain_at_the_cut() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    snapshot.scopes.push(scope(
        OTHER_CHILD,
        vec![sweep("seen", 1), sweep("first", 2), sweep("later", 4)],
    ));
    snapshot
        .parent_links
        .first_mut()
        .ok_or(INVALID)?
        .parent_scope = 3;
    snapshot.parent_links.push(ParentLink {
        parent_scope: 0,
        child_scope: 3,
    });
    snapshot
        .scopes
        .first_mut()
        .ok_or(INVALID)?
        .retired_members
        .push(ScopeMember {
            child_scope: 3,
            member_id: "second",
            activated_sweep: "seen",
            evidence: retired_parent(1, "parent").evidence,
        });
    fixture_edge(&mut snapshot)?.parent_scope = 3;
    snapshot
        .retirement_members
        .first_mut()
        .ok_or(INVALID)?
        .scope = 3;

    for (completions, first) in [
        (vec!["cut"], ""),
        (vec!["first", "cut"], "first"),
        (vec!["cut", "later"], ""),
    ] {
        fixture_edge(&mut snapshot)?.parent_first_miss = first;
        snapshot
            .retirement_members
            .first_mut()
            .ok_or(INVALID)?
            .evidence
            .completed_sweeps = completions;
        let image = snapshot.encode()?;
        let mut slot = AuthoritySlot::default();
        restore_into(&image, &mut slot)?;
        assert_eq!(slot.as_ref(), Some(&snapshot));

        fixture_edge(&mut snapshot)?.parent_first_miss =
            if first.is_empty() { "first" } else { "" };
        assert_eq!(snapshot.validate(), Err(INVALID));
    }

    fixture_edge(&mut snapshot)?.parent_first_miss = "";
    snapshot
        .scopes
        .last_mut()
        .ok_or(INVALID)?
        .sweeps
        .push(sweep("cut", 3));
    assert_eq!(snapshot.validate(), Ok(()));
    snapshot
        .scopes
        .first_mut()
        .ok_or(INVALID)?
        .retired_members
        .clear();
    assert_eq!(snapshot.validate(), Err(INVALID));
    Ok(())
}

#[test]
fn older_parented_survivor_does_not_require_a_cut_outcome() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    snapshot.scopes.last_mut().ok_or(INVALID)?.sweeps = vec![sweep("seen", 1)];
    snapshot
        .retirement_members
        .last_mut()
        .ok_or(INVALID)?
        .evidence = observed("seen");
    assert_eq!(snapshot.validate(), Ok(()));

    snapshot.scopes.last_mut().ok_or(INVALID)?.key = OTHER_CHILD;
    snapshot
        .retirement_members
        .push(retired_parent(2, "second"));
    let image = snapshot.encode()?;
    let mut slot = AuthoritySlot::default();
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));

    let alternate = snapshot.scopes.last_mut().ok_or(INVALID)?;
    alternate.sweeps.push(SweepOutcome {
        outcome: RecordOutcome::Unobserved,
        authority_complete: false,
        selected_prefixes: Vec::new(),
        ..sweep("cut", 3)
    });
    assert_eq!(AuthoritySnapshot::decode(&snapshot.encode()?)?, snapshot);

    let resolved_alternate = snapshot.scopes.last_mut().ok_or(INVALID)?;
    *resolved_alternate.sweeps.last_mut().ok_or(INVALID)? = SweepOutcome {
        outcome: RecordOutcome::Partial,
        authority_complete: false,
        ..sweep("cut", 3)
    };
    let resolved_image = snapshot.encode()?;
    let mut authoritative = snapshot.encode()?;
    replace(
        &mut authoritative,
        b"\x87\x63cut\x01\xf4\x81\x61p\x01\x01\x03",
        b"\x87\x63cut\x00\xf5\x81\x61p\x01\x01\x03",
    )?;
    restore_into(&resolved_image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));
    assert_eq!(restore_into(&authoritative, &mut slot), Err(INVALID));
    assert_eq!(slot.as_ref(), Some(&snapshot));
    Ok(())
}

#[test]
fn older_parented_misses_require_a_live_seed_at_the_cut() -> Result<(), AuthorityCodecError> {
    const RELAY: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x03Get\x01\
        \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x05third";
    let mut snapshot = fixture();
    let history = || vec![sweep("seen", 1), sweep("cut", 3)];
    let one_miss = || SweepEvidence {
        observed_sweep: "seen",
        completed_sweeps: vec!["cut"],
        missing_complete: 1,
    };
    *snapshot.scopes.last_mut().ok_or(INVALID)? = scope(OTHER_CHILD, history());
    snapshot
        .retirement_members
        .last_mut()
        .ok_or(INVALID)?
        .evidence = one_miss();
    snapshot
        .retirement_members
        .push(retired_parent(2, "second"));
    assert_eq!(snapshot.validate(), Err(INVALID));
    snapshot.scopes.last_mut().ok_or(INVALID)?.key = OTHER;
    assert_eq!(snapshot.validate(), Ok(()));
    snapshot.scopes.last_mut().ok_or(INVALID)?.key = OTHER_CHILD;
    snapshot
        .retirement_members
        .last_mut()
        .ok_or(INVALID)?
        .evidence = observed("cut");
    assert_eq!(snapshot.validate(), Ok(()));

    snapshot.resource_count = 4;
    snapshot.scopes.push(scope(RELAY, history()));
    *snapshot.retirement_members.last_mut().ok_or(INVALID)? = ResourceScope {
        scope: 3,
        evidence: one_miss(),
        ..retired_parent(2, "second")
    };
    snapshot.retirement_members.push(ResourceScope {
        evidence: observed("cut"),
        ..retired_parent(3, "third")
    });
    let image = snapshot.encode()?;
    let mut slot = AuthoritySlot::default();
    restore_into(&image, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&snapshot));

    let mut cycle = snapshot.encode()?;
    replace(&mut cycle, b"\0\0\0\x05third", b"\0\0\0\x05child")?;
    assert_eq!(restore_into(&cycle, &mut slot), Err(INVALID));
    assert_eq!(slot.as_ref(), Some(&snapshot));

    *snapshot.retirement_members.last_mut().ok_or(INVALID)? = retired_parent(3, "third");
    assert_eq!(snapshot.encode(), Err(INVALID));
    Ok(())
}

#[test]
fn native_restore_checks_keys_and_source_census() -> Result<(), AuthorityCodecError> {
    let snapshot = fixture();
    let key = |id: &str| -> Result<_, AuthorityCodecError> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012").map_err(|_| INVALID)?,
            region: Region::Global,
            kind: Kind::parse("AWS::S3::Bucket").map_err(|_| INVALID)?,
            id: ResourceId::parse(id).map_err(|_| INVALID)?,
        })
    };
    let mut keys = [key("child")?, key("parent")?, key("second")?];
    let mut sources = [(0, OTHER), (0, CHILD), (1, PARENT)];
    let image = snapshot.encode()?;
    assert_eq!(
        AuthoritySnapshot::decode_native(&image, &keys, &sources)?,
        snapshot,
    );
    let omitted = [(0, OTHER), (0, CHILD), (1, PARENT), (1, OTHER)];
    let substituted = [(0, OTHER), (0, CHILD), (1, OTHER)];
    for census in [omitted.as_slice(), substituted.as_slice()] {
        assert_eq!(
            AuthoritySnapshot::decode_native(&image, &keys, census),
            Err(INVALID)
        );
    }
    sources.swap(0, 1);
    assert_eq!(snapshot.validate_native(&keys, &sources), Err(INVALID));
    sources.swap(0, 1);
    keys.swap(0, 1);
    assert_eq!(snapshot.validate_native(&keys, &sources), Err(INVALID));
    keys.swap(0, 1);
    *keys.get_mut(1).ok_or(INVALID)? = key("qqqqqq")?;
    assert_eq!(snapshot.validate_native(&keys, &sources), Err(INVALID));
    Ok(())
}

#[test]
fn edge_drain_requires_its_link_and_both_authorities() -> Result<(), AuthorityCodecError> {
    let mut snapshot = fixture();
    snapshot.parent_links.clear();
    assert_eq!(snapshot.validate(), Err(INVALID));

    for (scope, sweep_id) in [(0, "first"), (0, "cut"), (1, "cut")] {
        let mut next_snapshot = fixture();
        let resolved_scope = next_snapshot.scopes.get_mut(scope).ok_or(INVALID)?;
        let outcome = resolved_scope
            .sweeps
            .iter_mut()
            .find(|sweep| sweep.sweep_id == sweep_id);
        let resolved_outcome = outcome.ok_or(INVALID)?;
        resolved_outcome.authority_complete = false;
        assert_eq!(next_snapshot.validate(), Err(INVALID));
    }

    for (observed, first) in [("seen", "cut"), ("first", "first"), ("cut", "first")] {
        let mut next_snapshot = fixture();
        let edge = fixture_edge(&mut next_snapshot)?;
        edge.parent_observed_sweep = observed;
        edge.parent_first_miss = first;
        assert_eq!(next_snapshot.validate(), Err(INVALID));
    }
    Ok(())
}

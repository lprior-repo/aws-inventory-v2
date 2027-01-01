use super::*;
use inventory_assessment::snapshot::s06::restore::{AuthoritySlot, restore_into};

fn handoff_fixture() -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    let mut snapshot = inherited_drain_fixture()?;
    let child = snapshot.scopes.get_mut(1).ok_or("missing child scope")?;
    child
        .sweeps
        .push(complete_sweep(9, "child-miss-one", vec!["p"]));
    child
        .sweeps
        .push(complete_sweep(10, "child-miss-two", vec!["p"]));
    let inherited = snapshot
        .retirement_members
        .get_mut(1)
        .ok_or("missing inherited retirement")?;
    inherited.evidence.completed_sweeps = vec!["parent-drain", "child-miss-one"];
    Ok(snapshot)
}

fn encoded_completions(first: &str, second: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .array(2)
        .map_err(|_| "handoff evidence encoding failed")?
        .str(first)
        .map_err(|_| "handoff evidence encoding failed")?
        .str(second)
        .map_err(|_| "handoff evidence encoding failed")?;
    Ok(encoder.into_writer())
}

fn replace_handoff_completions(
    bytes: &[u8],
    previous: (&str, &str),
    replacement: (&str, &str),
) -> Result<Vec<u8>, Box<dyn Error>> {
    let resolved_previous = encoded_completions(previous.0, previous.1)?;
    let resolved_replacement = encoded_completions(replacement.0, replacement.1)?;
    let mut matches = bytes
        .windows(resolved_previous.len())
        .enumerate()
        .filter_map(|(offset, window)| (window == resolved_previous).then_some(offset));
    let offset = matches.next().ok_or("handoff evidence not found")?;
    require(matches.next().is_none(), "handoff evidence is ambiguous")?;
    let end = offset
        .checked_add(resolved_previous.len())
        .ok_or("handoff evidence range overflow")?;
    let mut changed = bytes.to_vec();
    changed.splice(offset..end, resolved_replacement);
    Ok(changed)
}

#[test]
fn inherited_handoff_requires_earliest_post_drain_native_miss_and_recovers()
-> Result<(), Box<dyn Error>> {
    let expected = handoff_fixture()?;
    let valid = expected.encode()?;
    let mut restored = AuthoritySlot::default();

    restore_into(&valid, &mut restored)?;
    assert_eq!(restored.as_ref(), Some(&expected));
    let inherited = restored
        .as_ref()
        .and_then(|snapshot| snapshot.retirement_members.get(1))
        .ok_or("inherited retirement was not restored")?;
    assert_eq!(
        inherited.evidence.completed_sweeps,
        ["parent-drain", "child-miss-one"]
    );
    let [parent, child] = restored
        .as_ref()
        .ok_or("snapshot was not restored")?
        .scopes
        .as_slice()
    else {
        return Err("wrong restored scopes".into());
    };
    let sequence = |sweeps: &[SweepOutcome<'_>], id: &str| {
        sweeps
            .iter()
            .find(|sweep| sweep.sweep_id == id)
            .map(|sweep| sweep.sequence)
    };
    assert_eq!(sequence(&parent.sweeps, "first-miss"), Some(5));
    assert_eq!(sequence(&parent.sweeps, "parent-drain"), Some(7));
    assert_eq!(sequence(&child.sweeps, "child-native-miss"), Some(6));
    assert_eq!(sequence(&child.sweeps, "child-miss-one"), Some(9));
    assert_eq!(sequence(&child.sweeps, "child-miss-two"), Some(10));
    assert!(
        sequence(&child.sweeps, "child-native-miss") < sequence(&parent.sweeps, "parent-drain")
    );
    assert!(sequence(&parent.sweeps, "parent-drain") < sequence(&child.sweeps, "child-miss-one"));
    assert!(
        child
            .sweeps
            .iter()
            .find(|sweep| sweep.sweep_id == "child-native-miss")
            .is_some_and(|sweep| {
                sweep.outcome == RecordOutcome::Complete
                    && sweep.authority_complete
                    && !sweep.selected_prefixes.is_empty()
                    && sweep.generation == sweep.authority_generation
            })
    );
    assert!(
        child
            .sweeps
            .iter()
            .find(|sweep| sweep.sweep_id == "parent-drain")
            .is_some_and(|sweep| {
                sweep.outcome != RecordOutcome::Complete || !sweep.authority_complete
            })
    );

    let skipped = replace_handoff_completions(
        &valid,
        ("parent-drain", "child-miss-one"),
        ("parent-drain", "child-miss-two"),
    )?;
    let pre_handoff = replace_handoff_completions(
        &valid,
        ("parent-drain", "child-miss-one"),
        ("child-native-miss", "child-miss-one"),
    )?;
    let invalid = || AuthorityCodecError::Invalid("invalid resource scope evidence");
    for (case, bytes) in [
        ("skipped first post-drain completion", skipped.as_slice()),
        (
            "pre-drain completion bypasses inherited drain evidence",
            pre_handoff.as_slice(),
        ),
    ] {
        assert_eq!(
            restore_into(bytes, &mut restored),
            Err(invalid()),
            "{case}: invalid evidence was accepted"
        );
        assert_eq!(
            restored.as_ref(),
            Some(&expected),
            "{case}: failed restore changed the prior snapshot"
        );
        restore_into(&valid, &mut restored)?;
        assert_eq!(
            restored.as_ref(),
            Some(&expected),
            "{case}: valid evidence did not recover"
        );
    }
    Ok(())
}

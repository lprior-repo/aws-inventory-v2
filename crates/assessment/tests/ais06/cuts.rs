use super::*;
use inventory_assessment::snapshot::s06::restore::{AuthoritySlot, restore_into};

fn distinct_image(
    snapshot: &AuthoritySnapshot<'static>,
) -> Result<AuthoritySnapshot<'static>, AuthorityCodecError> {
    let mut next = snapshot.clone();
    next.resource_count = 4;
    next.validate()?;
    Ok(next)
}

#[test]
fn restore_reconstructs_supplied_prior_image_after_slot_drop() -> Result<(), Box<dyn Error>> {
    let old = fixture()?;
    let committed = old.encode()?;

    let mut volatile = AuthoritySlot::default();
    restore_into(&committed, &mut volatile)?;
    assert_eq!(volatile.as_ref(), Some(&old));
    drop(volatile);

    let mut recovered = AuthoritySlot::default();
    restore_into(&committed, &mut recovered)?;
    assert_eq!(recovered.as_ref(), Some(&old));
    Ok(())
}

#[test]
fn restore_reconstructs_distinct_supplied_image_after_slot_drop() -> Result<(), Box<dyn Error>> {
    let old = fixture()?;
    let old_committed = old.encode()?;
    let new = distinct_image(&old)?;
    let new_committed = new.encode()?;
    assert_ne!(old_committed, new_committed);

    let mut volatile = AuthoritySlot::default();
    restore_into(&old_committed, &mut volatile)?;
    assert_eq!(volatile.as_ref(), Some(&old));
    drop(volatile);

    let mut recovered = AuthoritySlot::default();
    restore_into(&new_committed, &mut recovered)?;
    assert_eq!(recovered.as_ref(), Some(&new));
    let snapshot = recovered
        .as_ref()
        .ok_or("committed snapshot was not restored")?;
    assert_eq!(snapshot.parent_links, old.parent_links);
    assert_eq!(snapshot.scopes, old.scopes);
    assert_eq!(snapshot.retirement_members, old.retirement_members);
    Ok(())
}

#[test]
fn partial_image_is_rejected_without_replacing_verified_state() -> Result<(), Box<dyn Error>> {
    let verified = fixture()?;
    let candidate = distinct_image(&verified)?;
    let partial_bytes = candidate.encode()?;
    let partial = partial_bytes
        .get(..partial_bytes.len() / 2)
        .ok_or("could not form partial image")?;

    let mut slot = AuthoritySlot::default();
    let verified_bytes = verified.encode()?;
    restore_into(&verified_bytes, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&verified));
    assert!(restore_into(partial, &mut slot).is_err());
    assert_eq!(slot.as_ref(), Some(&verified));
    Ok(())
}

#[test]
fn activation_before_and_at_observation_roundtrip_but_after_is_rejected()
-> Result<(), Box<dyn Error>> {
    let mut base = fixture()?;
    base.scopes
        .first_mut()
        .ok_or("missing parent scope")?
        .sweeps
        .push(complete_sweep(
            5,
            "future-current",
            vec!["arn:aws:s3:::bucket/"],
        ));

    let mut before_observation = base.clone();
    before_observation
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership activation")?
        .activated_sweep = "complete-previous";
    let before_bytes = before_observation.encode()?;
    assert_eq!(
        AuthoritySnapshot::decode(&before_bytes)?,
        before_observation
    );

    let mut at_observation = base.clone();
    at_observation
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership activation")?
        .activated_sweep = "failed-current";
    let at_bytes = at_observation.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&at_bytes)?, at_observation);

    let mut after_observation = at_observation.clone();
    after_observation
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership activation")?
        .activated_sweep = "future-current";
    assert_eq!(
        after_observation.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let locator = b"\x86\x01\x64seen\x6efailed-current";
    let mut invalid_bytes = at_bytes.clone();
    let mut matches = invalid_bytes
        .windows(locator.len())
        .enumerate()
        .filter_map(|(index, window)| (window == locator).then_some(index));
    let member_start = matches
        .next()
        .ok_or("membership activation wire field missing")?;
    require(
        matches.next().is_none(),
        "membership activation wire field is ambiguous",
    )?;
    let activation_offset = locator
        .len()
        .checked_sub(b"failed-current".len())
        .ok_or("activation wire field is shorter than its value")?;
    let activation_start = member_start
        .checked_add(activation_offset)
        .ok_or("activation wire offset overflow")?;
    let activation_end = activation_start
        .checked_add(b"future-current".len())
        .ok_or("activation wire range overflow")?;
    invalid_bytes
        .get_mut(activation_start..activation_end)
        .ok_or("membership activation wire value missing")?
        .copy_from_slice(b"future-current");
    assert_eq!(
        AuthoritySnapshot::decode(&invalid_bytes),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let mut slot = AuthoritySlot::default();
    restore_into(&before_bytes, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&before_observation));
    restore_into(&at_bytes, &mut slot)?;
    assert_eq!(slot.as_ref(), Some(&at_observation));
    assert_eq!(
        restore_into(&invalid_bytes, &mut slot),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    assert_eq!(slot.as_ref(), Some(&at_observation));
    Ok(())
}

#[test]
fn zero_miss_completion_may_equal_activation_but_must_precede_observation()
-> Result<(), Box<dyn Error>> {
    let original = fixture()?;
    let mut activated_and_completed = original.clone();
    let member = activated_and_completed
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership evidence")?;
    member.activated_sweep = "complete-previous";
    member.evidence = SweepEvidence {
        observed_sweep: "failed-current",
        completed_sweeps: vec!["complete-previous"],
        missing_complete: 0,
    };
    let bytes = activated_and_completed.encode()?;
    assert_eq!(AuthoritySnapshot::decode(&bytes)?, activated_and_completed);

    let mut completion_predates_activation = activated_and_completed.clone();
    let next_member = completion_predates_activation
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership evidence")?;
    next_member.activated_sweep = "failed-current";
    next_member.evidence.observed_sweep = "first-miss";
    assert_eq!(
        completion_predates_activation.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );

    let mut completion_equals_observation = activated_and_completed;
    let observed_scope = completion_equals_observation
        .scopes
        .first_mut()
        .and_then(|scope| scope.members.first_mut())
        .ok_or("missing membership evidence")?;
    observed_scope.evidence.observed_sweep = "complete-previous";
    assert_eq!(
        completion_equals_observation.encode(),
        Err(AuthorityCodecError::Invalid("invalid scope evidence"))
    );
    Ok(())
}

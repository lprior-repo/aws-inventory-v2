//! Kani harnesses for the model invariants the pure kernels own
//! (`specs/tla/client_report/README.md`, *Invariants*). They use only the
//! dependency-free `decision` module, so they run in
//! `verification/client-report-kani`.

use super::*;

const ITEMS: usize = 5;

/// `EstateConservation`: deployed + excluded + unknown + unreadable equals
/// the selection, and each count is exactly its disposition's resources.
#[kani::proof]
#[kani::unwind(7)]
fn estate_counts_conserve_the_selection() {
    let items: [Disposition; ITEMS] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= ITEMS);
    let selection = &items[..len];
    let Some(counts) = count(selection.iter().copied()) else {
        panic!("five resources cannot overflow");
    };
    let of = |wanted: Disposition| selection.iter().filter(|item| **item == wanted).count();
    assert!(counts.deployed == of(Disposition::Deployed));
    assert!(counts.excluded == of(Disposition::Excluded));
    assert!(counts.unknown == of(Disposition::Unknown));
    assert!(counts.unreadable == of(Disposition::Unreadable));
    assert!(counts.deployed + counts.excluded + counts.unknown + counts.unreadable == len);
    // Unknown and unreadable never enter the view as classified.
    for item in selection {
        assert!(
            (coverage(*item) == Coverage::Unknown)
                == matches!(item, Disposition::Unknown | Disposition::Unreadable)
        );
    }
}

/// `CoverageHonest`, status half: complete iff every resource is classified
/// and every scope (at least one) is complete; a gap or orphan is never
/// complete.
#[kani::proof]
fn section_status_follows_the_rule() {
    let counts: Counts = kani::any();
    let scopes: usize = kani::any();
    let complete: usize = kani::any();
    kani::assume(complete <= scopes);
    let expected = counts.unknown.checked_add(counts.unreadable) == Some(0)
        && scopes > 0
        && complete == scopes;
    assert!(section_complete(counts, scopes, complete) == expected);
    let stored: Option<u8> = kani::any();
    let unobserved: u8 = kani::any();
    let state = scope_state(stored, unobserved);
    match stored {
        Some(folded) => assert!(state == folded),
        None => assert!(state == unobserved),
    }
}

/// `NoTruncation`: every bound refuses one past its limit, in the model's
/// order, and nothing over a bound is ever admitted.
#[kani::proof]
fn caps_refuse_never_truncate() {
    let resources: usize = kani::any();
    let scopes: usize = kani::any();
    match selection_refusal(resources, scopes) {
        Some(Reason::EmptySelection) => assert!(resources == 0 && scopes == 0),
        Some(Reason::SectionTooLarge) => {
            assert!(resources > MAX_SECTION_RESOURCES || scopes > MAX_SCOPES);
            assert!(resources > 0 || scopes > 0);
        }
        Some(_) => panic!("selection refuses only empty_selection or section_too_large"),
        None => {
            assert!(resources > 0 || scopes > 0);
            assert!(resources <= MAX_SECTION_RESOURCES && scopes <= MAX_SCOPES);
        }
    }
    let records: usize = kani::any();
    let bytes: usize = kani::any();
    let charge: usize = kani::any();
    match read_step(records, bytes, charge) {
        Ok((next, total)) => {
            assert!(records < MAX_SOURCE_RECORDS && next == records + 1);
            assert!(bytes.checked_add(charge) == Some(total) && total <= MAX_SOURCE_BYTES);
        }
        Err(reason) => {
            assert!(reason == Reason::SourceTooLarge);
            assert!(
                records >= MAX_SOURCE_RECORDS
                    || bytes
                        .checked_add(charge)
                        .is_none_or(|total| total > MAX_SOURCE_BYTES)
            );
        }
    }
}

/// `QueryHonest`: withheld reasons in the query command's order, an answer
/// only after the gate, the capture and a complete run, and only the
/// environment (time) refuses the report.
#[kani::proof]
fn query_withholding_follows_the_commands_order() {
    let gate: Option<Gate> = kani::any();
    let fits: bool = kani::any();
    let run: Option<RunOutcome> = kani::any();
    let entry = query_entry(gate, fits, run);
    match gate {
        Some(Gate::NotSwept) => assert!(entry == Entry::Withhold(Withheld::NotSwept)),
        Some(Gate::CoverageIncomplete) => {
            assert!(entry == Entry::Withhold(Withheld::CoverageIncomplete));
        }
        None if !fits => assert!(entry == Entry::Withhold(Withheld::TooLarge)),
        None => {}
    }
    if entry == Entry::Answer {
        assert!(gate.is_none() && fits && run == Some(RunOutcome::Complete));
    }
    if let Entry::Refuse(reason) = entry {
        assert!(reason == Reason::QueryTimeout && run == Some(RunOutcome::Timeout));
    }
    if entry == Entry::Withhold(Withheld::ResultTooLarge) {
        assert!(gate.is_none() && fits && run == Some(RunOutcome::ResultTooLarge));
    }
}

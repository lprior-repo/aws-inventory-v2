#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
pub(crate) fn coverage_result_is_complete(
    has_matching_scope: bool,
    all_matching_complete: bool,
) -> bool {
    has_matching_scope && all_matching_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (subject_matches && account_matches && region_matches),
))]
pub(crate) fn coverage_scope_matches(
    subject_matches: bool,
    account_matches: bool,
    region_matches: bool,
) -> bool {
    subject_matches && account_matches && region_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == (has_matching_scope || scope_matches),
    result.1 == (all_matching_complete && (!scope_matches || scope_complete)),
))]
pub(crate) fn coverage_scope_step(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope_matches: bool,
    scope_complete: bool,
) -> (bool, bool) {
    if scope_matches {
        (true, all_matching_complete && scope_complete)
    } else {
        (has_matching_scope, all_matching_complete)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
pub(crate) fn coverage_scope_result(has_matching_scope: bool, all_matching_complete: bool) -> bool {
    coverage_result_is_complete(has_matching_scope, all_matching_complete)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (native_kind@ == expected_kind@),))]
pub(crate) fn native_kind_equality(native_kind: &[u8], expected_kind: &[u8]) -> bool {
    if native_kind.len() != expected_kind.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            native_kind.len() == expected_kind.len(),
            index <= native_kind.len(),
            forall|i: int| 0 <= i < index ==> native_kind@[i] == expected_kind@[i],
        decreases native_kind.len() - index,
    ))]
    while index < native_kind.len() {
        if native_kind.get(index) != expected_kind.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(native_kind@ =~= expected_kind@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(consistent => ensures
    consistent == (!same_identity || same_payload),
))]
#[cfg_attr(flux, flux::sig(fn(same_identity: bool, same_payload: bool) -> bool[!same_identity || same_payload]))]
pub fn identity_repeat_is_consistent(same_identity: bool, same_payload: bool) -> bool {
    !same_identity || same_payload
}

/// One dedupe decision over a sorted captured resource sequence: a repeat of
/// the previous identity is skipped only when its payload is equal, and a
/// conflicting repeat is an error rather than a second row.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(step => ensures
    step.0 == (same_identity && same_payload),
    step.1 == !same_identity,
    step.2 == (same_identity && !same_payload),
))]
pub fn identity_step(same_identity: bool, same_payload: bool) -> (bool, bool, bool) {
    (
        same_identity && same_payload,
        !same_identity,
        same_identity && !same_payload,
    )
}

#[cfg(inventory_verus)]
verus! {

    /// Inductive meaning of the production coverage fold over the captured
    /// coverage scopes: after folding the first `consumed`
    /// `(scope_matches, scope_complete)` facts into
    /// `(has_matching_scope, all_matching_complete)`, the acceptance result
    /// equals the conjunction computed by continuing `coverage_scope_step`
    /// applications over the remaining facts. Uncovered scopes are absent,
    /// never zero: only a matching scope sets `has_matching_scope`, and only
    /// matching, complete scopes keep `all_matching_complete` true.
    pub open spec fn coverage_fold_spec(
        consumed: int,
        matches: &[bool],
        completes: &[bool],
        has_matching_scope: bool,
        all_matching_complete: bool,
    ) -> bool
        recommends
            consumed >= 0,
            matches.len() == completes.len(),
            consumed <= matches.len(),
    {
        if consumed >= matches.len() {
            coverage_scope_result(has_matching_scope, all_matching_complete)
        } else {
            let step = coverage_scope_step(
                has_matching_scope,
                all_matching_complete,
                matches[consumed],
                completes[consumed],
            );
            coverage_fold_spec(consumed + 1, matches, completes, step.0, step.1)
        }
    }

    /// Folding one more fact preserves the inductive acceptance result: the
    /// specification is exactly the production loop's step relation.
    proof fn coverage_fold_preserved(
        consumed: int,
        matches: &[bool],
        completes: &[bool],
        has_matching_scope: bool,
        all_matching_complete: bool,
    )
        requires
            0 <= consumed,
            consumed < matches.len(),
            matches.len() == completes.len(),
        ensures coverage_fold_spec(
            consumed,
            matches,
            completes,
            has_matching_scope,
            all_matching_complete,
        ) == coverage_fold_spec(
            consumed + 1,
            matches,
            completes,
            coverage_scope_step(
                has_matching_scope,
                all_matching_complete,
                matches[consumed],
                completes[consumed],
            ).0,
            coverage_scope_step(
                has_matching_scope,
                all_matching_complete,
                matches[consumed],
                completes[consumed],
            ).1,
        ),
    {
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(safe => ensures
    safe == (subject_match && contract_valid && coverage_complete
        && identity_consistent && detail_supported),
))]
#[cfg_attr(flux, flux::sig(fn(subject_match: bool, contract_valid: bool, coverage_complete: bool, identity_consistent: bool, detail_supported: bool) -> bool[subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported]))]
pub fn projection_is_safe(
    subject_match: bool,
    contract_valid: bool,
    coverage_complete: bool,
    identity_consistent: bool,
    detail_supported: bool,
) -> bool {
    subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported
}

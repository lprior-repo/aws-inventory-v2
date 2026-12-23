#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn production_step(
        matched: bool,
        complete_all: bool,
        scope: production::CoverageScope<'_>,
        subject_kind: &[u8],
        account: Option<&[u8]>,
        region: Option<&[u8]>,
        scope_complete: bool,
    ) -> (result: (bool, bool))
        ensures
            result.0 == (matched || production::coverage_scope_match_spec(scope, subject_kind, account, region)),
            result.1 == (complete_all && (!production::coverage_scope_match_spec(scope, subject_kind, account, region) || scope_complete)),
    {
        production::coverage_scope_step_bytes(
            matched, complete_all, scope, subject_kind, account, region, scope_complete,
        )
    }

    fn production_result(matched: bool, all_complete: bool) -> (result: bool)
        ensures result == (matched && all_complete),
    {
        production::coverage_scope_result(matched, all_complete)
    }

    pub fn scope_step_is_exact(has: bool, all: bool, matches: bool, complete: bool) -> (exact: bool)
        ensures exact == true,
    {
        let result = production::coverage_scope_step(has, all, matches, complete);
        result.0 == (has || matches) && result.1 == (all && (!matches || complete))
    }

    pub fn nonmatching_scope_preserves_fold(has: bool, all: bool, complete: bool) -> (exact: bool)
        ensures exact == true,
    {
        let result = production::coverage_scope_step(has, all, false, complete);
        result.0 == has && result.1 == all
    }

    fn production_fold_two(
        first_matches: bool,
        first_complete: bool,
        second_matches: bool,
        second_complete: bool,
    ) -> (accepted: bool)
        ensures accepted == ((first_matches || second_matches)
            && (!first_matches || first_complete)
            && (!second_matches || second_complete)),
    {
        let first = production::coverage_scope_step(false, true, first_matches, first_complete);
        let second = production::coverage_scope_step(first.0, first.1, second_matches, second_complete);
        production::coverage_scope_result(second.0, second.1)
    }

    pub fn fold_order_is_invariant(
        first_matches: bool,
        first_complete: bool,
        second_matches: bool,
        second_complete: bool,
    ) -> (same: bool)
        ensures same == true,
    {
        let first = production::coverage_scope_step(false, true, first_matches, first_complete);
        let forward = production::coverage_scope_step(first.0, first.1, second_matches, second_complete);
        let second = production::coverage_scope_step(false, true, second_matches, second_complete);
        let reverse = production::coverage_scope_step(second.0, second.1, first_matches, first_complete);
        production::coverage_scope_result(forward.0, forward.1)
            == production::coverage_scope_result(reverse.0, reverse.1)
    }

    pub fn identity_repeat_is_exact(same_identity: bool, same_payload: bool) -> (exact: bool)
        ensures exact == true,
    {
        let classification = production::classify_identity_repeat(
            same_identity,
            same_payload,
        );
        if !same_identity {
            assert(classification == production::IdentityRepeat::New);
            match classification {
                production::IdentityRepeat::New => true,
                production::IdentityRepeat::Duplicate => false,
                production::IdentityRepeat::Conflict => false,
            }
        } else if same_payload {
            assert(classification == production::IdentityRepeat::Duplicate);
            match classification {
                production::IdentityRepeat::New => false,
                production::IdentityRepeat::Duplicate => true,
                production::IdentityRepeat::Conflict => false,
            }
        } else {
            assert(classification == production::IdentityRepeat::Conflict);
            match classification {
                production::IdentityRepeat::New => false,
                production::IdentityRepeat::Duplicate => false,
                production::IdentityRepeat::Conflict => true,
            }
        }
    }

    pub fn projection_safety_is_exact_conjunction(
        subject_match: bool,
        contract_valid: bool,
        coverage_complete: bool,
        identity_consistent: bool,
        detail_supported: bool,
    ) -> (exact: bool)
        ensures exact == true,
    {
        let gate = production::projection_is_safe(
            subject_match, contract_valid, coverage_complete, identity_consistent, detail_supported,
        );
        gate == (subject_match && contract_valid && coverage_complete
            && identity_consistent && detail_supported)
    }

    pub fn partial_scope_filtering_and_fold() -> (ok: bool)
        ensures ok,
    {
        let kind = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 86, 111, 108, 117, 109, 101];
        let other_kind = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101];
        let account_a = [49u8; 12];
        let account_b = [50u8; 13];
        let account_c = [51u8; 12];
        let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
        let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
        let a = production::new_coverage_scope(&kind, &account_a, &east);
        let b = production::new_coverage_scope(&kind, &account_b, &west);
        let wrong = production::new_coverage_scope(&other_kind, &account_c, &east);
        assert(a.account@.len() != b.account@.len());
        assert(a.kind@.len() != wrong.kind@.len());
        assert(production::coverage_scope_match_spec(a, a.kind, Some(a.account), None));
        assert(production::coverage_scope_match_spec(b, b.kind, Some(b.account), None));
        assert(!production::coverage_scope_match_spec(a, a.kind, Some(b.account), None));
        assert(!production::coverage_scope_match_spec(wrong, a.kind, None, None));
        let unfiltered_a = production_step(false, true, a, a.kind, None, None, true);
        let unfiltered_b = production_step(unfiltered_a.0, unfiltered_a.1, b, b.kind, None, None, false);
        let unfiltered = production_result(unfiltered_b.0, unfiltered_b.1);

        let b_filter_a = production_step(false, true, a, a.kind, Some(b.account), None, true);
        let b_filter_b = production_step(b_filter_a.0, b_filter_a.1, b, b.kind, Some(b.account), None, false);
        let b_filtered = production_result(b_filter_b.0, b_filter_b.1);

        let a_filter_a = production_step(false, true, a, a.kind, Some(a.account), None, true);
        let a_filter_b = production_step(a_filter_a.0, a_filter_a.1, b, a.kind, Some(a.account), None, false);
        let a_filtered = production_result(a_filter_b.0, a_filter_b.1);

        let wrong_kind_a = production_step(false, true, wrong, a.kind, None, None, false);
        let wrong_kind_b = production_step(wrong_kind_a.0, wrong_kind_a.1, a, wrong.kind, None, None, true);
        let wrong_kind_result = production_result(wrong_kind_b.0, wrong_kind_b.1);

        assert(!unfiltered);
        assert(!b_filtered);
        assert(a_filtered);
        assert(!wrong_kind_result);
        true
    }

    pub fn account_region_selection_is_exact() -> (ok: bool)
        ensures ok,
    {
        let kind = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 86, 111, 108, 117, 109, 101];
        let account_a = [49u8; 12];
        let account_b = [50u8; 13];
        let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
        let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
        let short_west = [119u8];
        let a = production::new_coverage_scope(&kind, &account_a, &east);
        let b = production::new_coverage_scope(&kind, &account_b, &west);
        let short_region = production::new_coverage_scope(&kind, &account_a, &short_west);

        let east_a = production_step(false, true, a, a.kind, Some(a.account), Some(a.region), true);
        let east_b = production_step(east_a.0, east_a.1, b, a.kind, Some(a.account), Some(a.region), true);
        let east_result = production_result(east_b.0, east_b.1);
        let west_a = production_step(false, true, b, b.kind, Some(b.account), Some(b.region), true);
        let west_b = production_step(west_a.0, west_a.1, a, b.kind, Some(b.account), Some(b.region), true);
        let west_result = production_result(west_b.0, west_b.1);
        let crossed_a = production_step(false, true, a, a.kind, Some(a.account), Some(short_region.region), true);
        let crossed_b = production_step(crossed_a.0, crossed_a.1, b, a.kind, Some(a.account), Some(short_region.region), true);
        let crossed_result = production_result(crossed_b.0, crossed_b.1);

        assert(east_result);
        assert(west_result);
        assert(!crossed_result);
        true
    }
}

fn main() {}

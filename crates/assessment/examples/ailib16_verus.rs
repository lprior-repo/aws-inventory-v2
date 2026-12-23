//! Verus witnesses for the ailib16 log-group query core.
#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../src/query/library/decision_core.rs"]
mod production;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

    fn scope<'a>(account: &'a [u8], region: &'a [u8], _complete: bool)
        -> (scope: production::CoverageScope<'a>)
        ensures
            scope.kind@ == production::LOG_GROUP_CATALOG_KIND.as_bytes()@,
            scope.account@ == account@,
            scope.region@ == region@,
    {
        production::CoverageScope {
            kind: production::LOG_GROUP_CATALOG_KIND.as_bytes(),
            account,
            region,
        }
    }

    fn coverage_step<'a>(
        found: bool,
        complete_all: bool,
        scope: production::CoverageScope<'a>,
        account: Option<&'a [u8]>,
        region: Option<&'a [u8]>,
        scope_complete: bool,
    ) -> (result: (bool, bool))
        ensures
            result.0 == (found || production::coverage_scope_match_spec(
                scope, production::LOG_GROUP_CATALOG_KIND.as_bytes(), account, region,
            )),
            result.1 == (complete_all && (!production::coverage_scope_match_spec(
                scope, production::LOG_GROUP_CATALOG_KIND.as_bytes(), account, region,
            ) || scope_complete)),
    {
        production::coverage_scope_step_bytes(
            found, complete_all, scope, production::LOG_GROUP_CATALOG_KIND.as_bytes(), account, region, scope_complete,
        )
    }

    fn coverage_result(found: bool, complete_all: bool) -> (admitted: bool)
        ensures admitted == (found && complete_all),
    {
        production::coverage_scope_result(found, complete_all)
    }

    // Subject::LogGroups uses this shared production constant for its catalog
    // kind; the witness checks its concrete binding with the production byte
    // equality routine used by subject_kind_matches.
    pub fn log_group_kind_binding() -> (ok: bool)
        ensures ok,
    {
        let log_group = production::LOG_GROUP_CATALOG_KIND.as_bytes();
        let other_kind = production::EC2_INSTANCE_CATALOG_KIND.as_bytes();
        assert(production::LOG_GROUP_CATALOG_KIND == "AWS::Logs::LogGroup");
        assert(production::EC2_INSTANCE_CATALOG_KIND == "AWS::EC2::Instance");
        let matches_log_group = production::native_kind_equality(log_group, log_group);
        let rejects_other_kind = !production::native_kind_equality(other_kind, log_group);
        assert(matches_log_group);
        assert(rejects_other_kind);
        true
    }

    // Question IDs derive from the production Question ordinals and the shared
    // pack number consumed by Subject::LogGroups.
    pub fn log_group_question_ids() -> (ok: bool)
        ensures ok,
    {
        let pack = production::LOG_GROUP_PACK_NUMBER as u32;
        assert(pack == 16);
        assert(production::Question::Identifiers.ordinal() == 1);
        assert(production::Question::CountByAccount.ordinal() == 2);
        assert(production::Question::CountByRegion.ordinal() == 3);
        assert(production::Question::ByState.ordinal() == 4);
        assert(production::Question::MissingDetails.ordinal() == 5);
        let base = pack * 10;
        let first_id = base + production::Question::Identifiers.ordinal();
        let second_id = base + production::Question::CountByAccount.ordinal();
        let third_id = base + production::Question::CountByRegion.ordinal();
        let fourth_id = base + production::Question::ByState.ordinal();
        let fifth_id = base + production::Question::MissingDetails.ordinal();
        assert(first_id == 161);
        assert(second_id == 162);
        assert(third_id == 163);
        assert(fourth_id == 164);
        assert(fifth_id == 165);
        true
    }

    // A complete east scope plus an adverse west scope must not grant either
    // unfiltered or west-filtered coverage; the exact complete east filter is
    // allowed. Inputs are scope records and matching is performed by the same
    // production scope-step function used by coverage_complete_by_scopes.
    pub fn adverse_scope_is_never_admitted() -> (ok: bool)
        ensures ok,
    {
        let account_a = [49u8; 12];
        let account_b = [50u8; 13];
        let east = [117u8, 115, 45, 101, 97, 115, 116, 45, 49];
        let west = [117u8, 115, 45, 119, 101, 115, 116, 45, 50];
        let a = scope(&account_a, &east, true);
        let b = scope(&account_b, &west, false);
        let all_a = coverage_step(false, true, a, None, None, true);
        let all_b = coverage_step(all_a.0, all_a.1, b, None, None, false);
        let all = coverage_result(all_b.0, all_b.1);
        let west_a = coverage_step(false, true, a, Some(b.account), None, true);
        let west_b = coverage_step(west_a.0, west_a.1, b, Some(b.account), None, false);
        let west_only = coverage_result(west_b.0, west_b.1);
        let east_a = coverage_step(false, true, a, Some(a.account), Some(a.region), true);
        let east_b = coverage_step(east_a.0, east_a.1, b, Some(a.account), Some(a.region), false);
        let east_only = coverage_result(east_b.0, east_b.1);

        assert(!all);
        assert(!west_only);
        assert(east_only);
        true
    }

    pub fn identity_repeat_and_projection_safety() -> (ok: bool)
        ensures ok,
    {
        let duplicate = production::classify_identity_repeat(true, true);
        let conflict = production::classify_identity_repeat(true, false);
        assert(duplicate == production::IdentityRepeat::Duplicate);
        assert(conflict == production::IdentityRepeat::Conflict);
        let all_safe = production::projection_is_safe(true, true, true, true, true);
        let incomplete = production::projection_is_safe(true, true, false, true, true);
        assert(all_safe);
        assert(!incomplete);
        true
    }
}

fn main() {}

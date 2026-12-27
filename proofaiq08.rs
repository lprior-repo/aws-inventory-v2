#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;
#[macro_use]
#[path = "crates/assessment/src/query/q08/lookup.rs"]
mod lookup;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == sample_entry_id(*entry)))]
fn sample_entry_id_of(entry: &u32) -> u32 {
    *entry
}

define_find_position!(
    find_id_position,
    u32,
    sample_entry_id_of,
    find_id_contract,
    find_id_prefix
);

#[cfg(flux)]
#[flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11])]
fn flux_query_id_length_is_bounded(length: usize) -> bool {
    decision::query_id_length_is_bounded(length)
}

#[cfg(flux)]
#[flux::sig(fn(name_known: bool, is_id_selector: bool) -> bool[name_known || is_id_selector])]
fn flux_selector_branch_is_resolvable(name_known: bool, is_id_selector: bool) -> bool {
    decision::selector_branch_is_resolvable(name_known, is_id_selector)
}

#[cfg(flux)]
#[flux::sig(fn(found: bool) -> bool[!found])]
fn flux_id_is_unknown(found: bool) -> bool {
    decision::id_is_unknown(found)
}

#[cfg(flux)]
#[flux::sig(fn(first_byte: u8) -> bool[first_byte == 81])]
fn flux_query_prefix_matches(first_byte: u8) -> bool {
    decision::starts_with_query_prefix(first_byte)
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn sample_entry_id(entry: u32) -> u32 {
    entry
}

pub open spec fn find_id_contract(entries: &[u32], result: Option<usize>, wanted: u32) -> bool {
    match result {
        Some(position) => position < entries.len() && sample_entry_id(
            #[trigger] entries@[position as int],
        ) == wanted && forall|prior: int|
            0 <= prior < position as int ==> #[trigger] sample_entry_id(entries@[prior]) != wanted,
        None => forall|index: int|
            0 <= index < entries.len() ==> #[trigger] sample_entry_id(entries@[index as int])
                != wanted,
    }
}

pub open spec fn find_id_prefix(entries: &[u32], limit: usize, wanted: u32) -> bool {
    forall|index: int|
        0 <= index < limit as int ==> #[trigger] sample_entry_id(entries@[index as int]) != wanted
}

fn production_query_id_length_guard(length: usize) {
    let accepted = decision::query_id_length_is_bounded(length);
    assert(accepted == (length >= 2 && length <= 11));
}

fn production_query_prefix_decision(first_byte: u8) {
    let matches = decision::starts_with_query_prefix(first_byte);
    assert(matches == (first_byte == 81));
}

fn named_sample_name_match_is_resolvable(name_known: bool, is_id_selector: bool) {
    let resolvable = decision::selector_branch_is_resolvable(name_known, is_id_selector);
    assert(resolvable == (name_known || is_id_selector));
    assert(name_known ==> resolvable);
}

fn unmatched_selector_without_query_prefix_is_unknown(name_known: bool) {
    let resolvable = decision::selector_branch_is_resolvable(
        name_known,
        decision::starts_with_query_prefix(90),
    );
    assert(!name_known ==> !resolvable);
    assert(name_known ==> resolvable);
}

pub enum ResolverPath {
    Found(u32),
    UnknownId(u32),
}

pub enum RunPath {
    RunValidated(u32),
    RunRejected(u32),
}

pub open spec fn resolve_production_path_for(ids: Seq<u32>, id: u32) -> ResolverPath {
    if decision::id_is_unknown_spec(lookup::find_id_found_spec(ids, id)) {
        ResolverPath::UnknownId(id)
    } else {
        ResolverPath::Found(id)
    }
}

pub open spec fn run_production_path_for(ids: Seq<u32>, id: u32) -> RunPath {
    if decision::id_is_unknown_spec(lookup::find_id_found_spec(ids, id)) {
        RunPath::RunRejected(id)
    } else {
        RunPath::RunValidated(id)
    }
}

pub open spec fn bundled_ids() -> Seq<u32> {
    seq![1u32, 2u32]
}

pub open spec fn resolve_production_path(id: u32) -> ResolverPath {
    resolve_production_path_for(bundled_ids(), id)
}

pub open spec fn run_named_query_production_path(id: u32) -> RunPath {
    run_production_path_for(bundled_ids(), id)
}

proof fn bridge_found_spec(ids: &[u32], result: Option<usize>, id: u32)
    requires
        find_id_contract(ids, result, id),
    ensures
        result.is_some() == lookup::find_id_found_spec(ids@, id),
{
    match result {
        Some(position) => {
            assert(ids@[position as int] == id);
        },
        None => {
            assert forall|index: int| 0 <= index < ids@.len() implies ids@[index] != id by {
                assert(sample_entry_id(ids@[index]) != id);
            }
        },
    }
}

fn resolve_path(ids: &[u32], id: u32) -> (result: ResolverPath)
    ensures
        result == resolve_production_path_for(ids@, id),
{
    let definition = find_id_position(ids, id);
    assert(find_id_contract(ids, definition, id));
    proof {
        bridge_found_spec(ids, definition, id);
    }
    let unknown = decision::id_is_unknown(definition.is_some());
    if unknown {
        ResolverPath::UnknownId(id)
    } else {
        match definition {
            Some(_) => ResolverPath::Found(id),
            None => ResolverPath::UnknownId(id),
        }
    }
}

fn run_path(ids: &[u32], id: u32) -> (result: RunPath)
    ensures
        result == run_production_path_for(ids@, id),
{
    let definition = find_id_position(ids, id);
    assert(find_id_contract(ids, definition, id));
    proof {
        bridge_found_spec(ids, definition, id);
    }
    let unknown = decision::id_is_unknown(definition.is_some());
    if unknown {
        RunPath::RunRejected(id)
    } else {
        match definition {
            Some(_) => RunPath::RunValidated(id),
            None => RunPath::RunRejected(id),
        }
    }
}

fn resolve_known_id_returns_that_definition() -> (result: ResolverPath)
    ensures
        result == resolve_production_path(1),
        result == ResolverPath::Found(1),
{
    let ids = [1u32, 2u32];
    resolve_path(&ids, 1)
}

fn resolve_second_known_id_returns_that_definition() -> (result: ResolverPath)
    ensures
        result == resolve_production_path(2),
        result == ResolverPath::Found(2),
{
    let ids = [1u32, 2u32];
    resolve_path(&ids, 2)
}

fn resolve_unbundled_id_reports_unknown_id() -> (result: ResolverPath)
    ensures
        result == resolve_production_path(9),
        result == ResolverPath::UnknownId(9),
{
    let ids = [1u32, 2u32];
    resolve_path(&ids, 9)
}

fn run_path_matches_resolver_path_for_known_id() -> (result: RunPath)
    ensures
        result == run_named_query_production_path(1),
        result == RunPath::RunValidated(1),
{
    let ids = [1u32, 2u32];
    run_path(&ids, 1)
}

fn run_path_matches_resolver_path_for_unknown_id() -> (result: RunPath)
    ensures
        result == run_named_query_production_path(9),
        result == RunPath::RunRejected(9),
{
    let ids = [1u32, 2u32];
    run_path(&ids, 9)
}

fn resolver_and_run_both_reject_unknown_id() -> (result: (ResolverPath, RunPath))
    ensures
        result.0 == resolve_production_path(9),
        result.1 == run_named_query_production_path(9),
        result.0 == ResolverPath::UnknownId(9),
        result.1 == RunPath::RunRejected(9),
{
    let ids = [1u32, 2u32];
    let resolved = resolve_path(&ids, 9);
    let ran = run_path(&ids, 9);
    (resolved, ran)
}

fn resolver_and_run_both_accept_known_id() -> (result: (ResolverPath, RunPath))
    ensures
        result.0 == resolve_production_path(2),
        result.1 == run_named_query_production_path(2),
        result.0 == ResolverPath::Found(2),
        result.1 == RunPath::RunValidated(2),
{
    let ids = [1u32, 2u32];
    let resolved = resolve_path(&ids, 2);
    let ran = run_path(&ids, 2);
    (resolved, ran)
}

fn first_match_position(ids: &[u32], wanted: u32) -> (result: Option<usize>)
    ensures
        match result {
            Some(position) => position < ids.len() && ids@[position as int] == wanted && forall|
                prior: int,
            |
                0 <= prior < position as int ==> #[trigger] ids@[prior] != wanted,
            None => forall|index: int|
                0 <= index < ids.len() ==> #[trigger] ids@[index as int] != wanted,
        },
{
    let result = find_id_position(ids, wanted);
    assert(find_id_contract(ids, result, wanted));
    match result {
        Some(position) => {
            proof {
                assert(position < ids.len());
                assert(ids@[position as int] == wanted);
                assert forall|prior: int| 0 <= prior < position as int implies ids@[prior]
                    != wanted by {
                    assert(sample_entry_id(ids@[prior]) != wanted);
                }
            }
            result
        },
        None => {
            proof {
                assert forall|index: int| 0 <= index < ids@.len() implies ids@[index] != wanted by {
                    assert(sample_entry_id(ids@[index]) != wanted);
                }
            }
            result
        },
    }
}

fn selection_cases() {
    let ids = [1u32, 2u32, 2u32];
    let first = first_match_position(&ids, 2);
    let unknown = first_match_position(&ids, 9);
    let recovered = first_match_position(&ids, 1);
    assert(first == Some(1));
    assert(unknown.is_none());
    assert(recovered == Some(0));
}

fn valid_unknown_valid_recovery(ids: &[u32], valid_id: u32, unknown_id: u32) -> (result: (
    Option<usize>,
    Option<usize>,
    Option<usize>,
))
    requires
        exists|index: int| 0 <= index < ids.len() && ids@[index] == valid_id,
        forall|index: int| 0 <= index < ids.len() ==> ids@[index] != unknown_id,
    ensures
        result.0.is_some(),
        result.1.is_none(),
        result.0 == result.2,
{
    let first = first_match_position(ids, valid_id);
    let middle = first_match_position(ids, unknown_id);
    let last = first_match_position(ids, valid_id);
    assert(first.is_some());
    assert(middle.is_none());
    assert(last.is_some());
    assert(first == last);
    (first, middle, last)
}

}

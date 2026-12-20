#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;
#[macro_use]
#[path = "crates/assessment/src/query/q08/lookup.rs"]
mod lookup;

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Generic proof binding for the same production `define_find_position!`
/// macro, using identity on bare ids. Its `ensures` ties the exec projection
/// to the spec projection. This graph proves the shared algorithm only;
/// concrete native q08 tests bind the actual runtime id projection.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == sample_entry_id(*entry)))]
fn sample_entry_id_of(entry: &u32) -> u32 {
    *entry
}

// Instantiate the shared lookup macro over the shell's sample entry type so
// the resolver and run-path witnesses below exercise its real body and loop
// invariant. The contract and prefix spec fns carry the Verus-only tokens so
// macro expansion stays plain Rust.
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

/// Spec-level id projection for the sample entry type (identity on bare ids).
pub open spec fn sample_entry_id(entry: u32) -> u32 {
    entry
}

/// Contract twin for the shell's instantiation of the shared lookup.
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

/// Prefix invariant twin for the shell's instantiation of the shared lookup.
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

/// Resolver outcome shape from production q08 `CatalogLookupError` /
/// `ValidatedNamedQuery`: a known id resolves to its definition, an unknown
/// id is rejected as `UnknownId`.
pub enum ResolverPath {
    Found(u32),
    UnknownId(u32),
}

/// Run-path outcome shape from production q07 `NamedQueryRunError` /
/// `QueryOutcome`: a known id runs validated, an unknown id is rejected.
pub enum RunPath {
    RunValidated(u32),
    RunRejected(u32),
}

/// Spec twin of the q08 resolve path for ANY catalog id list. Both this and
/// the run-path twin reference the SAME shared lookup predicate
/// (`lookup::find_id_found_spec`, spec twin of the shared production
/// `define_find_position!` lookup) and the SAME shared gate
/// (`decision::id_is_unknown_spec`).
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

/// The real bundled catalog shape: q08 `LocalQueryCatalog` is
/// `definitions: [q07::NamedQueryDefinition; 2]` with ids Q1, Q2.
pub open spec fn bundled_ids() -> Seq<u32> {
    seq![1u32, 2u32]
}

pub open spec fn resolve_production_path(id: u32) -> ResolverPath {
    resolve_production_path_for(bundled_ids(), id)
}

pub open spec fn run_named_query_production_path(id: u32) -> RunPath {
    run_production_path_for(bundled_ids(), id)
}

/// One lemma per direction tying the shared lookup's postcondition to the
/// spec-level existence predicate both consumer path specifications use. The
/// forward direction instantiates the contract's None branch at the witness
/// index the existential supplies; the backward direction supplies the found
/// position as the existential witness.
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

/// Executable twin of the q08 `LocalQueryCatalog::resolve` lookup/gate path.
/// The lookup is the shared production `define_find_position!` expansion
/// instantiated above from `q08/lookup.rs` via `#[path]`. Verified generically
/// for every catalog and every id.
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

/// Executable twin of the q07 `run_named_query` / `QueryCatalog::run`
/// lookup/gate path, calling the same shared production lookup expansion and
/// the same production gate as `resolve_path`.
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

/// Real-input witness: the production helper runs on the real bundled catalog
/// ids [Q1, Q2] with the real known id Q1.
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

/// Distinct real consumers on the SAME real bundled catalog ids for the SAME
/// unknown id: q08 resolve's path and q07 run's path each call the shared
/// production `define_find_position!` expansion and the production
/// `decision::id_is_unknown` gate, and both must land on their rejected
/// branches. Cross-consumer postconditions, not a same-expression tautology.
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

/// Same cross-consumer linkage for a known id: both consumers must land on
/// their accepted branches for Q2 on the real bundled catalog ids.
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

/// The same first-match transition used by q08's borrowed catalog scan gives
/// the earliest matching index, or None when the id does not occur.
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

/// Repeated and absent ids exercise first-match behavior and recovery across
/// multiple scans sharing the same real catalog id values.
fn selection_cases() {
    let ids = [1u32, 2u32, 2u32];
    let first = first_match_position(&ids, 2);
    let unknown = first_match_position(&ids, 9);
    let recovered = first_match_position(&ids, 1);
    assert(first == Some(1));
    assert(unknown.is_none());
    assert(recovered == Some(0));
}

/// Independent calls over one catalog preserve valid -> unknown -> valid
/// recovery: a missing lookup retains no state that hides the known result.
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

} // verus!

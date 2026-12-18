#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/q03/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn binding_is_compatible(expected: u8, actual: u8) -> bool {
        actual == 0 || actual == expected
    }

    pub fn exact_binding_is_accepted(expected: u8) -> (accepted: bool)
        requires
            1 <= expected,
            expected <= 4,
        ensures
            accepted == binding_is_compatible(expected, expected),
    {
        decision::parameter_binding_matches(expected, expected)
    }

    pub fn missing_binding_is_optional(expected: u8) -> (accepted: bool)
        requires
            1 <= expected,
            expected <= 4,
        ensures
            accepted == binding_is_compatible(expected, 0),
    {
        decision::parameter_binding_matches(expected, 0)
    }

    pub fn incompatible_nonempty_binding_is_rejected(expected: u8, actual: u8) -> (accepted: bool)
        requires
            1 <= expected,
            expected <= 4,
            1 <= actual,
            actual <= 4,
            actual != expected,
        ensures
            !accepted,
            accepted == binding_is_compatible(expected, actual),
    {
        decision::parameter_binding_matches(expected, actual)
    }

    pub fn mutation_statement_is_rejected() -> (rejected: bool)
        ensures rejected,
    {
        match decision::authorize_statement(decision::StatementClass::MutationOrOther) {
            Ok(()) => false,
            Err(()) => true,
        }
    }

    pub fn read_statement_is_authorized() -> (accepted: bool)
        ensures accepted,
    {
        match decision::authorize_statement(decision::StatementClass::ReadQuery) {
            Ok(()) => true,
            Err(()) => false,
        }
    }

    pub fn valid_aggregate_name_is_selected() -> (selected: bool)
        ensures selected,
    {
        match decision::authorize_aggregate_function("count") {
            Some(decision::AggregateKind::Count) => true,
            Some(decision::AggregateKind::Sum) => false,
            Some(decision::AggregateKind::Min) => false,
            Some(decision::AggregateKind::Max) => false,
            None => false,
        }
    }

    pub fn external_scan_function_is_rejected() -> (rejected: bool)
        ensures rejected,
    {
        match decision::authorize_source_factor(decision::SourceFactorKind::ExternalFunction) {
            Ok(()) => false,
            Err(()) => true,
        }
    }

    pub fn count_of_three_rows_is_three() -> (count: Result<i64, ()>)
        ensures count == Ok(3),
    {
        let after_first = decision::aggregate_count_step(0, true);
        let after_second = match after_first {
            Ok(value) => decision::aggregate_count_step(value, true),
            Err(()) => Err(()),
        };
        match after_second {
            Ok(value) => decision::aggregate_count_step(value, true),
            Err(()) => Err(()),
        }
    }
}

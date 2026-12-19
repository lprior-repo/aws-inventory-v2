use super::decision::{
    AggregateKind, SourceFactorKind, StatementClass, aggregate_count_step,
    authorize_aggregate_function, authorize_source_factor, authorize_statement,
    parameter_binding_matches,
};
use vstd::prelude::*;

verus! {

fn binding_decision(expected: u8, actual: u8) -> (accepted: bool)
    requires expected > 0, actual <= 4,
    ensures accepted == (actual == 0 || actual == expected),
{
    parameter_binding_matches(expected, actual)
}

fn accepted_binding_preserves_type(expected: u8, actual: u8) -> (preserved: bool)
    requires expected > 0, actual <= 4,
    ensures preserved == (actual == 0 || actual == expected),
{
    let accepted = binding_decision(expected, actual);
    accepted
}

fn read_statement_is_accepted() -> (accepted: bool)
    ensures accepted,
{
    match authorize_statement(StatementClass::ReadQuery) {
        Ok(()) => true,
        Err(()) => false,
    }
}

fn mutation_statement_is_rejected() -> (rejected: bool)
    ensures rejected,
{
    match authorize_statement(StatementClass::MutationOrOther) {
        Ok(()) => false,
        Err(()) => true,
    }
}

fn external_scan_factor_is_rejected() -> (rejected: bool)
    ensures rejected,
{
    match authorize_source_factor(SourceFactorKind::ExternalFunction) {
        Ok(()) => false,
        Err(()) => true,
    }
}

fn count_aggregate_is_registered() -> (registered: bool)
    ensures registered,
{
    match authorize_aggregate_function("count") {
        Some(AggregateKind::Count) => true,
        Some(AggregateKind::Sum) | Some(AggregateKind::Min) | Some(AggregateKind::Max) | None => false,
    }
}

fn known_three_row_count() -> (count: i64)
    ensures count == 3,
{
    let first_result = aggregate_count_step(0, true);
    assert(first_result == Ok(1));
    let first = match first_result { Ok(value) => value, Err(()) => 0 };
    let second_result = aggregate_count_step(first, true);
    assert(second_result == Ok(2));
    let second = match second_result { Ok(value) => value, Err(()) => 0 };
    let third_result = aggregate_count_step(second, true);
    assert(third_result == Ok(3));
    match third_result { Ok(value) => value, Err(()) => 0 }
}

}

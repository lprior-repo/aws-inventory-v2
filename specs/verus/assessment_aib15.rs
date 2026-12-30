#![feature(proc_macro_hygiene)]

macro_rules! new_from_fields {
    ($vis:vis $($qualifier:ident)? ($($field:ident: $ty:ty),+ $(,)?)) => {
        $vis $($qualifier)? fn new($($field: $ty),+) -> Self {
            Self { $($field),+ }
        }
    };
}

#[path = "../../crates/assessment/src/finance/owner_allocation.rs"]
mod owner_allocation;

use crate::owner_allocation::decision;
use vstd::prelude::*;

verus! {

fn resolved_owner_maps_to_application_team_code(owner: &str, team: &str) -> (result: u8)
    requires
        owner@.len() > 0,
        team@.len() > 0,
    ensures
        result as int == decision::disposition_spec(owner, team, false, false, false),
        result == 0,
{
    decision::disposition_code(owner, team, false, false, false)
}

fn unowned_is_excluded_from_application_team_code() -> (result: u8)
    ensures
        result as int == decision::disposition_spec("", "", true, false, false),
        result == 1,
{
    decision::disposition_code("", "", true, false, false)
}

fn production_assigned_optional_application<'a>(line: &owner_allocation::Line<'a>) -> (result:
    owner_allocation::ApplicationTotal<'a>)
    requires
        line.application.is_none(),
        match line.ownership {
            owner_allocation::OwnerResolution::Resolved { owner, team } => {
                owner@.len() > 0 && team@.len() > 0
            },
            _ => false,
        },
    ensures
        result.disposition == owner_allocation::Disposition::Assigned,
        result.application.is_none(),
        match (line.ownership, result.team) {
            (
                owner_allocation::OwnerResolution::Resolved { team: expected, .. },
                Some(actual),
            ) => actual@ == expected@,
            _ => false,
        },
        result.total_cents == line.amount_cents,
        result.line_count == 1,
{
    owner_allocation::total_for_line(line)
}

fn production_unassigned_amount_remains_observable<'a>(
    line: &owner_allocation::Line<'a>,
) -> (result: owner_allocation::ApplicationTotal<'a>)
    requires
        match line.ownership {
            owner_allocation::OwnerResolution::Resolved { owner, team } => {
                !(owner@.len() > 0 && team@.len() > 0)
            },
            _ => true,
        },
    ensures
        result.disposition == owner_allocation::classify_spec(line),
        result.disposition != owner_allocation::Disposition::Assigned,
        result.application.is_none(),
        result.team.is_none(),
        result.total_cents == line.amount_cents,
        result.line_count == 1,
{
    owner_allocation::total_for_line(line)
}

fn production_classify_assigned(line: &owner_allocation::Line) -> (assigned: bool)
    ensures
        assigned
            == matches!(owner_allocation::classify_spec(line), owner_allocation::Disposition::Assigned),
{
    matches!(owner_allocation::classify(line), owner_allocation::Disposition::Assigned)
}

fn production_aggregation_sums_same_bucket(total: i128, amount: i64) -> (next: Option<i128>)
    ensures
        next.is_some() == (i128::MIN as int <= total as int + amount as int <= i128::MAX as int),
        next.is_some() ==> next.unwrap() as int == total as int + amount as int,
{
    decision::checked_add_wide_cents(total, amount)
}

fn production_aggregation_narrows_final_bucket(total: i128) -> (result: Option<i64>)
    ensures
        result.is_some() == (i64::MIN as int <= total as int <= i64::MAX as int),
        result.is_some() ==> result.unwrap() as int == total as int,
{
    decision::narrow_cents(total)
}

}

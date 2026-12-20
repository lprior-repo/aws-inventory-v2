#![forbid(unsafe_code)]

//! Genuine duplicate-row witness for the containers query proof root.
//! The parent supplies the same production projection, admission, and grouped
//! count helpers used by the other witnesses; this module only adds the
//! identity comparison and repeat fold needed to exercise a second row.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use super::{
    account_key_match, count_projected_row, ecs_row, optional_text_matches, question_admission,
    ACCOUNT_A, ARN_A_ACTIVE, ARN_A_PROVISIONING, EAST,
};
#[cfg(inventory_verus)]
use crate::production_query_core::{
    classify_identity_repeat, CapturedDetail, DetailMissingReason, IdentityRepeat, InventoryRow,
    Question,
};

#[cfg(inventory_verus)]
verus! {

fn optional_text_equal(left: Option<&str>, right: Option<&str>) -> (result: bool)
    ensures
        result == optional_text_matches(left, right),
{
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// Identity is the production resource key projected into an InventoryRow.
fn same_identity(left: &InventoryRow<'_>, right: &InventoryRow<'_>) -> (result: bool)
    ensures
        result == (left.account_id@ == right.account_id@
            && left.region@ == right.region@
            && left.kind@ == right.kind@
            && left.resource_id@ == right.resource_id@),
{
    left.account_id == right.account_id
        && left.region == right.region
        && left.kind == right.kind
        && left.resource_id == right.resource_id
}

/// Payload equality covers every projected field outside the resource key.
fn same_payload(left: &InventoryRow<'_>, right: &InventoryRow<'_>) -> (result: bool)
    ensures
        result == (optional_text_matches(left.state, right.state)
            && left.state_observed == right.state_observed
            && left.details_complete == right.details_complete
            && optional_text_matches(left.detail_missing_reason, right.detail_missing_reason)),
{
    optional_text_equal(left.state, right.state)
        && left.state_observed == right.state_observed
        && left.details_complete == right.details_complete
        && optional_text_equal(left.detail_missing_reason, right.detail_missing_reason)
}

/// Fold two independently constructed copies of alpha, then a distinct beta.
/// Only the production classifier decides whether the second row is counted.
pub fn duplicate_row_adds_no_aggregate() {
    let original = ecs_row(
        ACCOUNT_A,
        EAST,
        ARN_A_ACTIVE,
        Some("ACTIVE"),
        CapturedDetail::Complete,
    );
    let duplicate = ecs_row(
        ACCOUNT_A,
        EAST,
        ARN_A_ACTIVE,
        Some("ACTIVE"),
        CapturedDetail::Complete,
    );
    let distinct = ecs_row(
        ACCOUNT_A,
        EAST,
        ARN_A_PROVISIONING,
        Some("PROVISIONING"),
        CapturedDetail::Missing(DetailMissingReason::Truncated),
    );
    let once = count_projected_row(
        0,
        account_key_match(ACCOUNT_A, &original),
        question_admission(&original, Question::CountByAccount),
    );
    let repeat_identity = same_identity(&original, &duplicate);
    let repeat_payload = same_payload(&original, &duplicate);
    let repeat = classify_identity_repeat(repeat_identity, repeat_payload);
    let repeated_count = match repeat {
        IdentityRepeat::New => match once {
            Ok(count) => count_projected_row(
                count,
                account_key_match(ACCOUNT_A, &duplicate),
                question_admission(&duplicate, Question::CountByAccount),
            ),
            Err(()) => Err(()),
        },
        IdentityRepeat::Duplicate => once,
        IdentityRepeat::Conflict => Err(()),
    };
    let distinct_identity = same_identity(&original, &distinct);
    let distinct_payload = same_payload(&original, &distinct);
    let distinct_class = classify_identity_repeat(distinct_identity, distinct_payload);
    let distinct_count = match distinct_class {
        IdentityRepeat::New => match repeated_count {
            Ok(count) => count_projected_row(
                count,
                account_key_match(ACCOUNT_A, &distinct),
                question_admission(&distinct, Question::CountByAccount),
            ),
            Err(()) => Err(()),
        },
        IdentityRepeat::Duplicate => repeated_count,
        IdentityRepeat::Conflict => Err(()),
    };
    assert(repeat_identity);
    assert(repeat_payload);
    assert(repeat == IdentityRepeat::Duplicate);
    assert(once == Ok(1i64));
    assert(repeated_count == Ok(1i64));
    assert(!distinct_identity);
    assert(distinct_class == IdentityRepeat::New);
    assert(distinct_count == Ok(2i64));
}

} // verus!

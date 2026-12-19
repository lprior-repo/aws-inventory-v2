#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/cloud/m02/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
mod verus_bridge {
    use super::production_decision;
    use vstd::prelude::*;

    verus! {
    fn production_admission(
        selected: bool,
        valid: bool,
        open: bool,
        has_token_error: bool,
        rows_valid: bool,
        budget: bool,
    ) -> (out: u8)
        ensures
            (!selected || !valid || !open) ==> out == 1,
            selected && valid && open && has_token_error ==> out == 2,
            selected && valid && open && !has_token_error && !rows_valid ==> out == 3,
            selected && valid && open && !has_token_error && rows_valid && !budget ==> out == 4,
            selected && valid && open && !has_token_error && rows_valid && budget ==> out == 0,
    {
        let token_failure = if has_token_error {
            production_decision::TokenFailure::Cycle
        } else {
            production_decision::TokenFailure::NoFailure
        };
        match production_decision::admit_page(selected, valid, open, token_failure, rows_valid, budget) {
            production_decision::PageAdmission::Accept => 0,
            production_decision::PageAdmission::Ignore => 1,
            production_decision::PageAdmission::RejectEmptyToken => 2,
            production_decision::PageAdmission::RejectLongToken => 2,
            production_decision::PageAdmission::RejectTokenCycle => 2,
            production_decision::PageAdmission::RejectRows => 3,
            production_decision::PageAdmission::RejectBudget => 4,
        }
    }

    fn production_token_length(token_length: usize, already_seen: bool) -> (out: u8)
        ensures
            token_length == 0 ==> out == 1,
            token_length > 4096 ==> out == 2,
            token_length > 0 && token_length <= 4096 && already_seen ==> out == 3,
            token_length > 0 && token_length <= 4096 && !already_seen ==> out == 0,
    {
        match production_decision::token_failure_for_length(token_length, already_seen) {
            production_decision::TokenFailure::NoFailure => 0,
            production_decision::TokenFailure::Empty => 1,
            production_decision::TokenFailure::TooLong => 2,
            production_decision::TokenFailure::Cycle => 3,
        }
    }

    fn production_row_scope(relation: Option<bool>) -> (out: u8)
        ensures
            relation == Some(false) ==> out == 1,
            relation != Some(false) ==> out == 0,
    {
        match production_decision::admit_row(relation == Some(false)) {
            production_decision::RowAdmission::Accept => 0,
            production_decision::RowAdmission::ScopeMismatch => 1,
        }
    }

    fn production_response(status: u16, within_limit: bool) -> (out: u8)
        ensures
            status == 403 ==> out == 1,
            status != 403 && !(200 <= status && status < 300) ==> out == 2,
            200 <= status && status < 300 && !within_limit ==> out == 3,
            200 <= status && status < 300 && within_limit ==> out == 0,
    {
        match production_decision::admit_response(status, within_limit) {
            production_decision::ResponseAdmission::Accept => 0,
            production_decision::ResponseAdmission::Denied => 1,
            production_decision::ResponseAdmission::Status => 2,
            production_decision::ResponseAdmission::TooLarge => 3,
        }
    }

    fn production_progress(accepted: u16, final_page: bool, maximum: u16) -> (out: u8)
        requires maximum > 0
        ensures
            accepted == u16::MAX ==> out == 3,
            accepted < u16::MAX && final_page ==> out == 1,
            accepted < u16::MAX && !final_page && accepted as int + 1 >= maximum as int ==> out == 2,
            accepted < u16::MAX && !final_page && accepted as int + 1 < maximum as int ==> out == 0,
    {
        match production_decision::progress_after_page(accepted, final_page, maximum) {
            None => 3,
            Some(production_decision::PageProgress::Open) => 0,
            Some(production_decision::PageProgress::Complete) => 1,
            Some(production_decision::PageProgress::Partial) => 2,
        }
    }

    fn production_coverage(scope_count: usize, complete_count: usize, errors: bool, adapter_errors: bool) -> (out: bool)
        ensures
            out == (scope_count > 0 && complete_count == scope_count && !errors && !adapter_errors),
    {
        production_decision::coverage_complete(scope_count, complete_count, errors, adapter_errors)
    }

    fn production_capture_publication(scope_complete: bool, encoding_succeeded: bool) -> (out: bool)
        ensures out == (scope_complete && encoding_succeeded)
    {
        production_decision::capture_publication_allowed(scope_complete, encoding_succeeded)
    }
    }
}

#[cfg_attr(flux, flux::sig(fn(selected: bool, valid: bool, open: bool, token_error: production_decision::TokenFailure, rows_valid: bool, budget: bool) -> production_decision::PageAdmission{v:
    if !selected || !valid || !open { v == production_decision::PageAdmission::Ignore }
    else if token_error == production_decision::TokenFailure::Empty { v == production_decision::PageAdmission::RejectEmptyToken }
    else if token_error == production_decision::TokenFailure::TooLong { v == production_decision::PageAdmission::RejectLongToken }
    else if token_error == production_decision::TokenFailure::Cycle { v == production_decision::PageAdmission::RejectTokenCycle }
    else if !rows_valid { v == production_decision::PageAdmission::RejectRows }
    else if !budget { v == production_decision::PageAdmission::RejectBudget }
    else { v == production_decision::PageAdmission::Accept }
}))]
fn flux_page_admission(
    selected: bool,
    valid: bool,
    open: bool,
    token_error: production_decision::TokenFailure,
    rows_valid: bool,
    budget: bool,
) -> production_decision::PageAdmission {
    production_decision::admit_page(selected, valid, open, token_error, rows_valid, budget)
}

#[cfg_attr(flux, flux::sig(fn(token_length: usize, already_seen: bool) -> production_decision::TokenFailure{v:
    if token_length == 0 { v == production_decision::TokenFailure::Empty }
    else if token_length > 4096 { v == production_decision::TokenFailure::TooLong }
    else if already_seen { v == production_decision::TokenFailure::Cycle }
    else { v == production_decision::TokenFailure::NoFailure }
}))]
fn flux_token_length(token_length: usize, already_seen: bool) -> production_decision::TokenFailure {
    production_decision::token_failure_for_length(token_length, already_seen)
}

#[cfg_attr(flux, flux::sig(fn(mismatch: bool) -> production_decision::RowAdmission{v:
    if mismatch { v == production_decision::RowAdmission::ScopeMismatch }
    else { v == production_decision::RowAdmission::Accept }
}))]
fn flux_row_scope(mismatch: bool) -> production_decision::RowAdmission {
    production_decision::admit_row(mismatch)
}

#[cfg_attr(flux, flux::sig(fn(status: u16, within_limit: bool) -> production_decision::ResponseAdmission{v:
    if status == 403 { v == production_decision::ResponseAdmission::Denied }
    else if status >= 200 && status <= 299 {
        if within_limit { v == production_decision::ResponseAdmission::Accept }
        else { v == production_decision::ResponseAdmission::TooLarge }
    }
    else { v == production_decision::ResponseAdmission::Status }
}))]
fn flux_response_admission(status: u16, within_limit: bool) -> production_decision::ResponseAdmission {
    production_decision::admit_response(status, within_limit)
}

#[cfg_attr(flux, flux::sig(fn(accepted: u16, final_page: bool, maximum: u16) -> Option<production_decision::PageProgress>))]
fn flux_page_progress(accepted: u16, final_page: bool, maximum: u16) -> Option<production_decision::PageProgress> {
    production_decision::progress_after_page(accepted, final_page, maximum)
}

#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, encoding_succeeded: bool) -> bool{v:
    v == (scope_complete && encoding_succeeded)
}))]
fn flux_capture_publication(scope_complete: bool, encoding_succeeded: bool) -> bool {
    production_decision::capture_publication_allowed(scope_complete, encoding_succeeded)
}


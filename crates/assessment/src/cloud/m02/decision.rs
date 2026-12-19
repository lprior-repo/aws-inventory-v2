#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenFailure {
    NoFailure,
    Empty,
    TooLong,
    Cycle,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageProgress {
    Open,
    Complete,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAdmission {
    Accept,
    Ignore,
    RejectEmptyToken,
    RejectLongToken,
    RejectTokenCycle,
    RejectRows,
    RejectBudget,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseAdmission {
    Accept,
    Denied,
    Status,
    TooLarge,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAdmission {
    Accept,
    ScopeMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (scope_count > 0
        && complete_scope_count == scope_count
        && !has_errors
        && !has_adapter_errors),
))]
#[cfg_attr(flux, flux::sig(fn(scope_count: usize, complete_scope_count: usize, has_errors: bool, has_adapter_errors: bool) -> bool{v:
    v == (scope_count > 0
        && complete_scope_count == scope_count
        && !has_errors
        && !has_adapter_errors)
}))]
pub fn coverage_complete(
    scope_count: usize,
    complete_scope_count: usize,
    has_errors: bool,
    has_adapter_errors: bool,
) -> bool {
    scope_count > 0 && complete_scope_count == scope_count && !has_errors && !has_adapter_errors
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scope_complete && encoding_succeeded)))]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, encoding_succeeded: bool) -> bool{v:
    v == (scope_complete && encoding_succeeded)
}))]
pub fn capture_publication_allowed(scope_complete: bool, encoding_succeeded: bool) -> bool {
    scope_complete && encoding_succeeded
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        PageAdmission::Ignore => !scope_selected || !scope_valid || !scope_open,
        PageAdmission::RejectEmptyToken => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::Empty,
        PageAdmission::RejectLongToken => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::TooLong,
        PageAdmission::RejectTokenCycle => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::Cycle,
        PageAdmission::RejectRows => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::NoFailure && !rows_valid,
        PageAdmission::RejectBudget => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::NoFailure && rows_valid && !budget_available,
        PageAdmission::Accept => scope_selected && scope_valid && scope_open && token_failure == TokenFailure::NoFailure && rows_valid && budget_available,
    },
))]
#[cfg_attr(flux, flux::sig(fn(scope_selected: bool, scope_valid: bool, scope_open: bool, token_failure: TokenFailure, rows_valid: bool, budget_available: bool) -> PageAdmission{v:
    if !scope_selected || !scope_valid || !scope_open { v == PageAdmission::Ignore }
    else if token_failure == TokenFailure::Empty { v == PageAdmission::RejectEmptyToken }
    else if token_failure == TokenFailure::TooLong { v == PageAdmission::RejectLongToken }
    else if token_failure == TokenFailure::Cycle { v == PageAdmission::RejectTokenCycle }
    else if !rows_valid { v == PageAdmission::RejectRows }
    else if !budget_available { v == PageAdmission::RejectBudget }
    else { v == PageAdmission::Accept }
}))]
pub fn admit_page(
    scope_selected: bool,
    scope_valid: bool,
    scope_open: bool,
    token_failure: TokenFailure,
    rows_valid: bool,
    budget_available: bool,
) -> PageAdmission {
    match (
        scope_selected,
        scope_valid,
        scope_open,
        token_failure,
        rows_valid,
        budget_available,
    ) {
        (false, _, _, _, _, _) | (true, false, _, _, _, _) | (true, true, false, _, _, _) => {
            PageAdmission::Ignore
        }
        (true, true, true, TokenFailure::Empty, _, _) => PageAdmission::RejectEmptyToken,
        (true, true, true, TokenFailure::TooLong, _, _) => PageAdmission::RejectLongToken,
        (true, true, true, TokenFailure::Cycle, _, _) => PageAdmission::RejectTokenCycle,
        (true, true, true, TokenFailure::NoFailure, false, _) => PageAdmission::RejectRows,
        (true, true, true, TokenFailure::NoFailure, true, false) => PageAdmission::RejectBudget,
        (true, true, true, TokenFailure::NoFailure, true, true) => PageAdmission::Accept,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        RowAdmission::ScopeMismatch => native_scope_mismatch,
        RowAdmission::Accept => !native_scope_mismatch,
    },
))]
#[cfg_attr(flux, flux::sig(fn(native_scope_mismatch: bool) -> RowAdmission{v:
    if native_scope_mismatch { v == RowAdmission::ScopeMismatch }
    else { v == RowAdmission::Accept }
}))]
pub fn admit_row(native_scope_mismatch: bool) -> RowAdmission {
    if native_scope_mismatch {
        RowAdmission::ScopeMismatch
    } else {
        RowAdmission::Accept
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (status, body_within_limit, result) {
        (403, _, ResponseAdmission::Denied) => true,
        (200..=299, true, ResponseAdmission::Accept) => true,
        (200..=299, false, ResponseAdmission::TooLarge) => true,
        (_, _, ResponseAdmission::Status) => status != 403 && (status < 200 || status > 299),
        _ => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(status: u16, body_within_limit: bool) -> ResponseAdmission{v:
    if status == 403 { v == ResponseAdmission::Denied }
    else if status >= 200 && status <= 299 {
        if body_within_limit { v == ResponseAdmission::Accept }
        else { v == ResponseAdmission::TooLarge }
    }
    else { v == ResponseAdmission::Status }
}))]
pub fn admit_response(status: u16, body_within_limit: bool) -> ResponseAdmission {
    match status {
        403 => ResponseAdmission::Denied,
        200..=299 if body_within_limit => ResponseAdmission::Accept,
        200..=299 => ResponseAdmission::TooLarge,
        _ => ResponseAdmission::Status,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if token_length == 0 {
        TokenFailure::Empty
    } else if token_length > 4096 {
        TokenFailure::TooLong
    } else if already_seen {
        TokenFailure::Cycle
    } else {
        TokenFailure::NoFailure
    },
))]
#[cfg_attr(flux, flux::sig(fn(token_length: usize, already_seen: bool) -> TokenFailure{v:
    if token_length == 0 { v == TokenFailure::Empty }
    else if token_length > 4096 { v == TokenFailure::TooLong }
    else if already_seen { v == TokenFailure::Cycle }
    else { v == TokenFailure::NoFailure }
}))]
pub fn token_failure_for_length(token_length: usize, already_seen: bool) -> TokenFailure {
    if token_length == 0 {
        TokenFailure::Empty
    } else if token_length > 4096 {
        TokenFailure::TooLong
    } else if already_seen {
        TokenFailure::Cycle
    } else {
        TokenFailure::NoFailure
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn token_failure(token: &str, already_seen: bool) -> TokenFailure {
    token_failure_for_length(token.len(), already_seen)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (accepted_pages.checked_add(1), final_page, max_pages, result) {
        (Some(_), true, m, Some(PageProgress::Complete)) => m > 0,
        (Some(next), false, m, Some(PageProgress::Partial)) => m > 0 && next >= m,
        (Some(next), false, m, Some(PageProgress::Open)) => m > 0 && next < m,
        (None, _, _, None) => true,
        (_, _, 0, None) => true,
        _ => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(accepted_pages: u16, final_page: bool, max_pages: u16) -> Option<PageProgress>))]
pub fn progress_after_page(
    accepted_pages: u16,
    final_page: bool,
    max_pages: u16,
) -> Option<PageProgress> {
    let next = accepted_pages.checked_add(1)?;
    if max_pages == 0 {
        None
    } else if final_page {
        Some(PageProgress::Complete)
    } else if next >= max_pages {
        Some(PageProgress::Partial)
    } else {
        Some(PageProgress::Open)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PageAdmission, PageProgress, ResponseAdmission, RowAdmission, TokenFailure, admit_page,
        admit_response, admit_row, capture_publication_allowed, coverage_complete,
        progress_after_page, token_failure, token_failure_for_length,
    };

    #[test]
    fn completion_requires_every_scope_and_no_recorded_errors() {
        assert!(coverage_complete(1, 1, false, false));
        assert!(!coverage_complete(0, 0, false, false));
        assert!(!coverage_complete(2, 1, false, false));
        assert!(!coverage_complete(1, 1, true, false));
        assert!(!coverage_complete(1, 1, false, true));
    }

    #[test]
    fn capture_publication_requires_complete_scope_and_successful_encoding() {
        assert!(capture_publication_allowed(true, true));
        assert!(!capture_publication_allowed(true, false));
        assert!(!capture_publication_allowed(false, true));
        assert!(!capture_publication_allowed(false, false));
    }

    #[test]
    fn page_admission_checks_scope_token_rows_and_budget_before_commit() {
        assert_eq!(
            admit_page(false, true, true, TokenFailure::NoFailure, true, true),
            PageAdmission::Ignore
        );
        assert_eq!(
            admit_page(true, false, true, TokenFailure::NoFailure, true, true),
            PageAdmission::Ignore
        );
        assert_eq!(
            admit_page(true, true, false, TokenFailure::NoFailure, true, true),
            PageAdmission::Ignore
        );
        assert_eq!(
            admit_page(true, true, true, TokenFailure::Cycle, true, true),
            PageAdmission::RejectTokenCycle
        );
        assert_eq!(
            admit_page(true, true, true, TokenFailure::NoFailure, false, true),
            PageAdmission::RejectRows
        );
        assert_eq!(
            admit_page(true, true, true, TokenFailure::NoFailure, true, false),
            PageAdmission::RejectBudget
        );
        assert_eq!(
            admit_page(true, true, true, TokenFailure::NoFailure, true, true),
            PageAdmission::Accept
        );
    }

    #[test]
    fn native_id_scope_mismatch_is_rejected() {
        assert_eq!(admit_row(false), RowAdmission::Accept);
        assert_eq!(admit_row(true), RowAdmission::ScopeMismatch);
    }

    #[test]
    fn token_error_precedes_row_shape_rejection() {
        assert_eq!(
            admit_page(true, true, true, TokenFailure::Cycle, false, true),
            PageAdmission::RejectTokenCycle
        );
    }

    #[test]
    fn response_admission_distinguishes_status_size_and_denial() {
        assert_eq!(admit_response(200, true), ResponseAdmission::Accept);
        assert_eq!(admit_response(200, false), ResponseAdmission::TooLarge);
        assert_eq!(admit_response(403, true), ResponseAdmission::Denied);
        assert_eq!(admit_response(503, true), ResponseAdmission::Status);
    }

    #[test]
    fn token_failure_order_and_boundaries_are_exact() {
        assert_eq!(token_failure_for_length(0, true), TokenFailure::Empty);
        assert_eq!(token_failure_for_length(4097, true), TokenFailure::TooLong);
        assert_eq!(
            token_failure_for_length(4096, false),
            TokenFailure::NoFailure
        );
        assert_eq!(token_failure_for_length(5, true), TokenFailure::Cycle);
        assert_eq!(token_failure("", true), TokenFailure::Empty);
        assert_eq!(
            token_failure(&"x".repeat(4097), true),
            TokenFailure::TooLong
        );
        assert_eq!(token_failure("repeat", true), TokenFailure::Cycle);
        assert_eq!(
            token_failure(&"x".repeat(4096), false),
            TokenFailure::NoFailure
        );
        assert_eq!(token_failure("new", false), TokenFailure::NoFailure);
    }

    #[test]
    fn terminal_and_partial_progress_are_decided_from_accepted_count() {
        assert_eq!(
            progress_after_page(0, true, 1),
            Some(PageProgress::Complete)
        );
        assert_eq!(
            progress_after_page(0, false, 1),
            Some(PageProgress::Partial)
        );
        assert_eq!(progress_after_page(0, false, 2), Some(PageProgress::Open));
        assert_eq!(progress_after_page(u16::MAX, true, 2), None);
        assert_eq!(progress_after_page(0, false, 0), None);
    }
}

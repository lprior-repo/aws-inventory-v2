use crate::evidence::fact::{CoverageClass, ReasonCode};
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! coverage_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

coverage_codes! {
pub const REQUEST_ABSENT: u8 = 0;
pub const REQUEST_FAILED: u8 = 1;
pub const REQUEST_SUCCEEDED: u8 = 2;

pub const PAGINATION_UNKNOWN: u8 = 0;
pub const PAGINATION_EXHAUSTED: u8 = 1;
pub const PAGINATION_TRUNCATED: u8 = 2;

pub const MAX_STACK_LIST_PAGES: u32 = 10_000;
pub const MAX_STACK_LIST_RECORDS: u32 = 100_000;
pub const PAGE_CAPACITY: u32 = 18_724;
}

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Decision {
    #[cfg_attr(flux, flux::variant(Decision[0]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(Decision[1]))]
    Complete,
    #[cfg_attr(flux, flux::variant(Decision[2]))]
    FailedRequest,
    #[cfg_attr(flux, flux::variant(Decision[3]))]
    Truncated,
    #[cfg_attr(flux, flux::variant(Decision[4]))]
    Invalid,
}

#[cfg_attr(flux, flux::sig(fn(request: u8, pagination: u8, pages: u32, records: u32, regions_match: bool) -> Decision[if request == REQUEST_ABSENT { 0 } else if request == REQUEST_FAILED { 2 } else if request != REQUEST_SUCCEEDED || pages == 0 || pages > MAX_STACK_LIST_PAGES || records > MAX_STACK_LIST_RECORDS || records > pages * PAGE_CAPACITY || !regions_match { 4 } else if pagination == PAGINATION_EXHAUSTED { 1 } else if pagination == PAGINATION_TRUNCATED { 3 } else { 4 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    request == REQUEST_ABSENT ==> result == Decision::Unobserved,
    request == REQUEST_FAILED ==> result == Decision::FailedRequest,
    (request == REQUEST_SUCCEEDED
        && pagination == PAGINATION_EXHAUSTED
        && pages > 0 && pages <= MAX_STACK_LIST_PAGES
        && records <= MAX_STACK_LIST_RECORDS
        && records <= pages * PAGE_CAPACITY
        && regions_match) ==> result == Decision::Complete,
    (request == REQUEST_SUCCEEDED
        && pagination == PAGINATION_TRUNCATED
        && pages > 0 && pages <= MAX_STACK_LIST_PAGES
        && records <= MAX_STACK_LIST_RECORDS
        && records <= pages * PAGE_CAPACITY
        && regions_match) ==> result == Decision::Truncated,
    request > REQUEST_SUCCEEDED ==> result == Decision::Invalid,
    (request == REQUEST_SUCCEEDED
        && (pagination == PAGINATION_UNKNOWN
            || pagination > PAGINATION_TRUNCATED
            || pages == 0 || pages > MAX_STACK_LIST_PAGES
            || records > MAX_STACK_LIST_RECORDS || records > pages * PAGE_CAPACITY || !regions_match))
        ==> result == Decision::Invalid,
    result == Decision::Unobserved ==> request == REQUEST_ABSENT,
    result == Decision::FailedRequest ==> request == REQUEST_FAILED,
    result == Decision::Complete ==>
        request == REQUEST_SUCCEEDED
        && pagination == PAGINATION_EXHAUSTED
        && pages > 0 && pages <= MAX_STACK_LIST_PAGES
        && records <= MAX_STACK_LIST_RECORDS
        && records <= pages * PAGE_CAPACITY
        && regions_match,
    result == Decision::Truncated ==>
        request == REQUEST_SUCCEEDED
        && pagination == PAGINATION_TRUNCATED
        && pages > 0 && pages <= MAX_STACK_LIST_PAGES
        && records <= MAX_STACK_LIST_RECORDS
        && records <= pages * PAGE_CAPACITY
        && regions_match,
    result == Decision::Invalid ==>
        request > REQUEST_SUCCEEDED
        || (request == REQUEST_SUCCEEDED
            && (pagination == PAGINATION_UNKNOWN
                || pagination > PAGINATION_TRUNCATED
                || pages == 0 || pages > MAX_STACK_LIST_PAGES
                || records > MAX_STACK_LIST_RECORDS || records > pages * PAGE_CAPACITY || !regions_match)),
))]
pub(crate) fn decide(
    request: u8,
    pagination: u8,
    pages: u32,
    records: u32,
    regions_match: bool,
) -> Decision {
    if request == REQUEST_ABSENT {
        return Decision::Unobserved;
    }
    if request == REQUEST_FAILED {
        return Decision::FailedRequest;
    }
    if request != REQUEST_SUCCEEDED
        || pages == 0
        || pages > MAX_STACK_LIST_PAGES
        || records > MAX_STACK_LIST_RECORDS
        || !regions_match
    {
        return Decision::Invalid;
    }
    let full_pages = records / PAGE_CAPACITY;
    let trailing_records = records % PAGE_CAPACITY;
    if full_pages > pages || (full_pages == pages && trailing_records > 0) {
        return Decision::Invalid;
    }
    if pagination == PAGINATION_EXHAUSTED {
        return Decision::Complete;
    }
    if pagination == PAGINATION_TRUNCATED {
        return Decision::Truncated;
    }
    Decision::Invalid
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverageState {
    Complete,
    Failed,
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match decision {
        Decision::Unobserved => (CoverageState::Unobserved, CoverageClass::NoCoverage, ReasonCode::FieldAbsent),
        Decision::Complete => (CoverageState::Complete, CoverageClass::Fresh, ReasonCode::None),
        Decision::FailedRequest => (CoverageState::Failed, CoverageClass::Unreadable, ReasonCode::SourceUnreadable),
        Decision::Truncated | Decision::Invalid => (CoverageState::Failed, CoverageClass::Partial, ReasonCode::PartialCoverage),
    },
))]
pub(crate) fn taxonomy(decision: Decision) -> (CoverageState, CoverageClass, ReasonCode) {
    match decision {
        Decision::Unobserved => (
            CoverageState::Unobserved,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
        ),
        Decision::Complete => (
            CoverageState::Complete,
            CoverageClass::Fresh,
            ReasonCode::None,
        ),
        Decision::FailedRequest => (
            CoverageState::Failed,
            CoverageClass::Unreadable,
            ReasonCode::SourceUnreadable,
        ),
        Decision::Truncated | Decision::Invalid => (
            CoverageState::Failed,
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
        ),
    }
}

#[cfg(kani)]
mod verification {
    use super::{
        Decision, MAX_STACK_LIST_PAGES, MAX_STACK_LIST_RECORDS, PAGE_CAPACITY,
        PAGINATION_EXHAUSTED, PAGINATION_TRUNCATED, PAGINATION_UNKNOWN, REQUEST_ABSENT,
        REQUEST_FAILED, REQUEST_SUCCEEDED, decide,
    };

    #[kani::proof]
    #[kani::unwind(1)]
    fn symbolic_request_and_pagination_never_publish_unverified_completeness() {
        let request: u8 = kani::any();
        let pagination: u8 = kani::any();
        let pages: u32 = kani::any();
        let records: u32 = kani::any();
        let regions_match: bool = kani::any();
        let result = decide(request, pagination, pages, records, regions_match);

        match (request, pagination, pages, records, regions_match) {
            (REQUEST_ABSENT, _, _, _, _) => assert_eq!(result, Decision::Unobserved),
            (REQUEST_FAILED, _, _, _, _) => assert_eq!(result, Decision::FailedRequest),
            (REQUEST_SUCCEEDED, PAGINATION_EXHAUSTED, pages, records, true)
                if pages > 0
                    && pages <= MAX_STACK_LIST_PAGES
                    && records <= MAX_STACK_LIST_RECORDS
                    && records <= pages * PAGE_CAPACITY =>
            {
                assert_eq!(result, Decision::Complete);
            }
            (REQUEST_SUCCEEDED, PAGINATION_TRUNCATED, pages, records, true)
                if pages > 0
                    && pages <= MAX_STACK_LIST_PAGES
                    && records <= MAX_STACK_LIST_RECORDS
                    && records <= pages * PAGE_CAPACITY =>
            {
                assert_eq!(result, Decision::Truncated);
            }
            _ => assert_eq!(result, Decision::Invalid),
        }

        kani::cover!(request == REQUEST_ABSENT && result == Decision::Unobserved);
        kani::cover!(request == REQUEST_FAILED && result == Decision::FailedRequest);
        kani::cover!(request > REQUEST_SUCCEEDED && result == Decision::Invalid);
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 1
                && records == 0
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_TRUNCATED
                && pages == 1
                && records == 0
                && regions_match
                && result == Decision::Truncated
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_UNKNOWN
                && pages == 1
                && records == 0
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination > PAGINATION_TRUNCATED
                && pages == 1
                && records == 0
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 0
                && records == 0
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == MAX_STACK_LIST_PAGES - 1
                && records == 0
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == MAX_STACK_LIST_PAGES
                && records == 0
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == MAX_STACK_LIST_PAGES + 1
                && records == 0
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 6
                && records == MAX_STACK_LIST_RECORDS - 1
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 6
                && records == MAX_STACK_LIST_RECORDS
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 6
                && records == MAX_STACK_LIST_RECORDS + 1
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 1
                && records == PAGE_CAPACITY + 1
                && regions_match
                && result == Decision::Invalid
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 1
                && records == PAGE_CAPACITY
                && regions_match
                && result == Decision::Complete
        );
        kani::cover!(
            request == REQUEST_SUCCEEDED
                && pagination == PAGINATION_EXHAUSTED
                && pages == 1
                && records == 0
                && !regions_match
                && result == Decision::Invalid
        );
    }

    #[kani::proof]
    #[kani::unwind(1)]
    fn accepted_then_adverse_calls_do_not_retain_complete_result() {
        let pages: u32 = kani::any();
        let records: u32 = kani::any();
        let regions_match: bool = kani::any();
        let accepted = decide(
            REQUEST_SUCCEEDED,
            PAGINATION_EXHAUSTED,
            pages,
            records,
            regions_match,
        );
        let failed_request = decide(
            REQUEST_FAILED,
            PAGINATION_EXHAUSTED,
            pages,
            records,
            regions_match,
        );
        let truncated = decide(
            REQUEST_SUCCEEDED,
            PAGINATION_TRUNCATED,
            pages,
            records,
            regions_match,
        );
        if pages > 0
            && pages <= MAX_STACK_LIST_PAGES
            && records <= MAX_STACK_LIST_RECORDS
            && records <= pages * PAGE_CAPACITY
            && regions_match
        {
            assert_eq!(accepted, Decision::Complete);
            assert_eq!(failed_request, Decision::FailedRequest);
            assert_eq!(truncated, Decision::Truncated);
            kani::cover!(
                accepted == Decision::Complete && failed_request == Decision::FailedRequest
            );
            kani::cover!(accepted == Decision::Complete && truncated == Decision::Truncated);
        }
    }

    #[kani::proof]
    #[kani::unwind(1)]
    fn invalid_adjacent_codes_fail_closed() {
        let code: u8 = kani::any();
        let invalid_request = decide(code, PAGINATION_EXHAUSTED, 1, 0, true);
        let invalid_pagination = decide(REQUEST_SUCCEEDED, code, 1, 0, true);
        if code > REQUEST_SUCCEEDED {
            assert_eq!(invalid_request, Decision::Invalid);
        }
        if code > PAGINATION_TRUNCATED || code == PAGINATION_UNKNOWN {
            assert_eq!(invalid_pagination, Decision::Invalid);
        }
        kani::cover!(code > REQUEST_SUCCEEDED && invalid_request == Decision::Invalid);
        kani::cover!(code > PAGINATION_TRUNCATED && invalid_pagination == Decision::Invalid);
    }
}

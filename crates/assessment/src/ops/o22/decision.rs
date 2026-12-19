#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(all(not(inventory_verus), not(flux)))]
use inventory_core::inventory::ScopeOutcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum OrganizationHealthUnknownReason {
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[0]))]
    Partial,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[1]))]
    Inaccessible,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[2]))]
    Unsupported,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[3]))]
    Failed,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[4]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[5]))]
    Denied,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[6]))]
    Truncated,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[7]))]
    InvalidResponse,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[8]))]
    BudgetExceeded,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[9]))]
    DeadlineExceeded,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[10]))]
    Cancelled,
    #[cfg_attr(flux, flux::variant(OrganizationHealthUnknownReason[11]))]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum OrganizationHealthStatus {
    #[cfg_attr(flux, flux::variant(OrganizationHealthStatus[0]))]
    NoEventsObserved,
    #[cfg_attr(flux, flux::variant(OrganizationHealthStatus[1]))]
    EventsObserved,
    #[cfg_attr(flux, flux::variant((OrganizationHealthUnknownReason[@reason]) -> OrganizationHealthStatus[reason + 2]))]
    Unknown(OrganizationHealthUnknownReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum ListingDecision {
    #[cfg_attr(flux, flux::variant(ListingDecision[0]))]
    Clear,
    #[cfg_attr(flux, flux::variant(ListingDecision[1]))]
    Observed,
    #[cfg_attr(flux, flux::variant((OrganizationHealthUnknownReason[@reason]) -> ListingDecision[reason + 2]))]
    Unknown(OrganizationHealthUnknownReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
pub enum ScopeClass {
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed,
    Unobserved,
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub(super) fn scope_class(outcome: ScopeOutcome) -> ScopeClass {
    match outcome {
        ScopeOutcome::Complete => ScopeClass::Complete,
        ScopeOutcome::Partial => ScopeClass::Partial,
        ScopeOutcome::Inaccessible => ScopeClass::Inaccessible,
        ScopeOutcome::Unsupported => ScopeClass::Unsupported,
        ScopeOutcome::Failed => ScopeClass::Failed,
        ScopeOutcome::Unobserved => ScopeClass::Unobserved,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub(super) fn status_for_decision(decision: ListingDecision) -> OrganizationHealthStatus {
    match decision {
        ListingDecision::Clear => OrganizationHealthStatus::NoEventsObserved,
        ListingDecision::Observed => OrganizationHealthStatus::EventsObserved,
        ListingDecision::Unknown(reason) => OrganizationHealthStatus::Unknown(reason),
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub(super) fn initial_scope_status(outcome: ScopeOutcome) -> OrganizationHealthStatus {
    if outcome == ScopeOutcome::Complete {
        OrganizationHealthStatus::Unknown(OrganizationHealthUnknownReason::Unobserved)
    } else {
        status_for_decision(listing_decision(
            scope_class(outcome),
            true,
            false,
            false,
            false,
            false,
        ))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(outcome: ScopeClass, supported: bool, complete: bool, observed: bool, denied: bool, truncated: bool) -> ListingDecision[if denied { 7 } else if truncated { 8 } else if !supported || outcome == ScopeClass::Unsupported { 4 } else if outcome == ScopeClass::Partial { 2 } else if outcome == ScopeClass::Inaccessible { 3 } else if outcome == ScopeClass::Failed { 5 } else if outcome == ScopeClass::Unobserved || !complete { 6 } else if observed { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    denied ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Denied),
    (!denied && truncated) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Truncated),
    (!denied && !truncated && !supported) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Unsupported),
    (!denied && !truncated && supported && outcome == ScopeClass::Complete && complete && !observed) ==> result == ListingDecision::Clear,
    (!denied && !truncated && supported && outcome == ScopeClass::Complete && complete && observed) ==> result == ListingDecision::Observed,
    (!denied && !truncated && supported && outcome == ScopeClass::Complete && !complete) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Unobserved),
    (!denied && !truncated && supported && outcome == ScopeClass::Partial) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Partial),
    (!denied && !truncated && supported && outcome == ScopeClass::Inaccessible) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Inaccessible),
    (!denied && !truncated && supported && outcome == ScopeClass::Unsupported) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Unsupported),
    (!denied && !truncated && supported && outcome == ScopeClass::Failed) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Failed),
    (!denied && !truncated && supported && outcome == ScopeClass::Unobserved) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Unobserved),
))]
pub fn listing_decision(
    outcome: ScopeClass,
    supported: bool,
    complete: bool,
    observed: bool,
    denied: bool,
    truncated: bool,
) -> ListingDecision {
    if denied {
        return ListingDecision::Unknown(OrganizationHealthUnknownReason::Denied);
    }
    if truncated {
        return ListingDecision::Unknown(OrganizationHealthUnknownReason::Truncated);
    }
    if !supported {
        return ListingDecision::Unknown(OrganizationHealthUnknownReason::Unsupported);
    }
    match outcome {
        ScopeClass::Complete if complete && observed => ListingDecision::Observed,
        ScopeClass::Complete if complete => ListingDecision::Clear,
        ScopeClass::Complete => {
            ListingDecision::Unknown(OrganizationHealthUnknownReason::Unobserved)
        }
        ScopeClass::Partial => ListingDecision::Unknown(OrganizationHealthUnknownReason::Partial),
        ScopeClass::Inaccessible => {
            ListingDecision::Unknown(OrganizationHealthUnknownReason::Inaccessible)
        }
        ScopeClass::Unsupported => {
            ListingDecision::Unknown(OrganizationHealthUnknownReason::Unsupported)
        }
        ScopeClass::Failed => ListingDecision::Unknown(OrganizationHealthUnknownReason::Failed),
        ScopeClass::Unobserved => {
            ListingDecision::Unknown(OrganizationHealthUnknownReason::Unobserved)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(accounts: usize, regions: usize, max_accounts: usize, max_regions: usize, max_scopes: usize) -> bool{admitted: admitted == if regions == 0 { false } else { accounts > 0 && accounts <= max_accounts && regions <= max_regions && accounts <= max_scopes / regions }}))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (accounts > 0 && regions > 0 && accounts <= max_accounts && regions <= max_regions &&
        match accounts.checked_mul(regions) {
            Some(count) => count <= max_scopes,
            None => false,
        }),
))]
pub fn scope_count_admitted(
    accounts: usize,
    regions: usize,
    max_accounts: usize,
    max_regions: usize,
    max_scopes: usize,
) -> bool {
    accounts > 0
        && regions > 0
        && accounts <= max_accounts
        && regions <= max_regions
        && match accounts.checked_mul(regions) {
            Some(count) => count <= max_scopes,
            None => false,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(retained: usize, page_index: usize) -> Option<usize{v: v == retained + 1 && v <= MAX_ORGANIZATION_HEALTH_PAGES}>[page_index == retained && retained < MAX_ORGANIZATION_HEALTH_PAGES]))]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    match next {
        Some(value) => retained < MAX_ORGANIZATION_HEALTH_PAGES
            && page_index as int == retained as int
            && value as int == retained as int + 1
            && value <= MAX_ORGANIZATION_HEALTH_PAGES,
        None => page_index != retained || retained >= MAX_ORGANIZATION_HEALTH_PAGES,
    },
))]
pub fn next_page_count(retained: usize, page_index: usize) -> Option<usize> {
    if page_index != retained || retained >= MAX_ORGANIZATION_HEALTH_PAGES {
        None
    } else {
        retained.checked_add(1)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(complete: bool, page_count: usize) -> bool{valid: valid == (!complete || page_count > 0)}))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (!complete || page_count > 0),))]
pub fn page_report_consistent(complete: bool, page_count: usize) -> bool {
    !complete || page_count > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ORGANIZATION_HEALTH_PAGES: usize = 64;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(previous: usize, current: usize) -> usize[if previous < current { current } else { previous }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result >= previous && result >= current && (result == previous || result == current),
))]
pub fn later_event_index(previous: usize, current: usize) -> usize {
    if previous < current {
        current
    } else {
        previous
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(
    fn(first: usize, second: usize, maximum: usize) -> Option<usize{v: v == first + second && v <= maximum}>[
        first + second <= maximum
    ]
))]
#[cfg_attr(inventory_verus, verus_spec(total => ensures
    match total {
        Some(value) => value as int == first as int + second as int && value <= maximum,
        None => match first.checked_add(second) {
            Some(value) => value > maximum,
            None => true,
        },
    },
))]
pub fn bounded_total(first: usize, second: usize, maximum: usize) -> Option<usize> {
    match first.checked_add(second) {
        Some(total) if total <= maximum => Some(total),
        _ => None,
    }
}

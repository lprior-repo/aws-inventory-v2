#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/ops/o22/decision.rs"]
mod production_decision;

use production_decision::{
    ListingDecision, OrganizationHealthUnknownReason, OrganizationHealthStatus, ScopeClass,
    listing_decision, next_page_count, bounded_total, scope_count_admitted,
    page_report_consistent,
};

#[cfg(not(inventory_verus))]
pub fn run_unverified_driver() {
    let clear = listing_decision(ScopeClass::Complete, true, true, false, false, false);
    assert_eq!(clear, ListingDecision::Clear);
    let denied = listing_decision(ScopeClass::Complete, true, true, true, true, false);
    assert_eq!(denied, ListingDecision::Unknown(OrganizationHealthUnknownReason::Denied));
    let status = OrganizationHealthStatus::Unknown(OrganizationHealthUnknownReason::Denied);
    assert_ne!(status, OrganizationHealthStatus::NoEventsObserved);
    assert!(scope_count_admitted(2, 2, 4, 4, 16));
    assert!(!scope_count_admitted(5, 2, 4, 4, 16));
    assert_eq!(next_page_count(0, 0), Some(1));
    assert_eq!(next_page_count(1, 1), Some(2));
    assert_eq!(next_page_count(1, 0), None);
    assert_eq!(next_page_count(production_decision::MAX_ORGANIZATION_HEALTH_PAGES, production_decision::MAX_ORGANIZATION_HEALTH_PAGES), None);
    assert_eq!(bounded_total(2, 3, 5), Some(5));
    assert_eq!(bounded_total(3, 3, 5), None);
    assert_eq!(bounded_total(0, 4096, 4096), Some(4096));
    assert_eq!(bounded_total(4096, 1, 4096), None);
    assert!(page_report_consistent(true, 2));
    assert!(!page_report_consistent(true, 0));
    assert!(page_report_consistent(false, 0));
    assert!(page_report_consistent(false, 2));
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    denied ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Denied),
    (!denied && truncated) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Truncated),
    (!denied && !truncated && !supported) ==> result == ListingDecision::Unknown(OrganizationHealthUnknownReason::Unsupported),
    (!denied && !truncated && supported && outcome == ScopeClass::Complete && complete && !observed) ==> result == ListingDecision::Clear,
    (!denied && !truncated && supported && outcome == ScopeClass::Complete && complete && observed) ==> result == ListingDecision::Observed,
))]
pub fn decision_contract_bridge(
    outcome: ScopeClass,
    supported: bool,
    complete: bool,
    observed: bool,
    denied: bool,
    truncated: bool,
) -> ListingDecision {
    listing_decision(outcome, supported, complete, observed, denied, truncated)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (accounts > 0 && regions > 0 && accounts <= max_accounts
        && regions <= max_regions
        && match accounts.checked_mul(regions) {
            Some(count) => count <= max_scopes,
            None => false,
        }),
))]
pub fn scope_count_contract_bridge(
    accounts: usize,
    regions: usize,
    max_accounts: usize,
    max_regions: usize,
    max_scopes: usize,
) -> bool {
    scope_count_admitted(accounts, regions, max_accounts, max_regions, max_scopes)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    match next {
        Some(value) => retained < 64 && page_index as int == retained as int
            && value as int == retained as int + 1 && value <= 64,
        None => page_index != retained || retained >= 64,
    },
))]
pub fn page_count_contract_bridge(retained: usize, page_index: usize) -> Option<usize> {
    next_page_count(retained, page_index)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match first.checked_add(second) {
        Some(total) if total <= maximum => Some(total),
        _ => None,
    },
))]
pub fn total_contract_bridge(first: usize, second: usize, maximum: usize) -> Option<usize> {
    bounded_total(first, second, maximum)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (!complete || page_count > 0),
))]
pub fn page_report_contract_bridge(complete: bool, page_count: usize) -> bool {
    page_report_consistent(complete, page_count)
}

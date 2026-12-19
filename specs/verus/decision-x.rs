#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use super::inventory_core::inventory::Kind;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Kind;
use super::projection::{CoverageReport, ScopeStatus, Subject};

/// A coverage summary is complete only when the selected projection contains
/// at least one exact matching scope and all selected scopes are complete.
    complete == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
pub(crate) fn coverage_result_is_complete(
    has_matching_scope: bool,
    all_matching_complete: bool,
) -> bool {
    has_matching_scope && all_matching_complete
}

/// The bounded coverage summary admits only exact native-kind/account/region
/// scopes, and requires at least one matching complete scope.
    accepted == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
pub(crate) fn coverage_scope_result(has_matching_scope: bool, all_matching_complete: bool) -> bool {
    coverage_result_is_complete(has_matching_scope, all_matching_complete)
}

#[cfg_attr(flux, flux::sig(fn(report: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn coverage_complete_by_scopes(
    report: &CoverageReport,
    subject: Subject,
    account: Option<&str>,
    region: Option<&str>,
) -> bool {
    let mut has_matching_scope = false;
    let mut all_matching_complete = true;
    for scope in report.scopes() {
        let scope_matches = subject_kind_matches(subject, scope.kind())
            && text_filter_matches(account, scope.account().as_str())
            && text_filter_matches(region, scope.region().as_str());
        if scope_matches {
            has_matching_scope = true;
            all_matching_complete =
                all_matching_complete && scope.status() == ScopeStatus::Complete;
        }
    }
    coverage_scope_result(has_matching_scope, all_matching_complete)
}

/// An absent filter matches every scope; a present filter matches only the
/// scope whose captured text equals it exactly.
#[cfg_attr(flux, flux::sig(fn(filter: Option<&str>, value: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn text_filter_matches(filter: Option<&str>, value: &str) -> bool {
    match filter {
        None => true,
        Some(wanted) => native_kind_equality(wanted, value),
    }
}

/// The supported, captured scope is admitted only when every selected scope
/// for this exact subject is present and complete. Empty selections are not zero.
    accepted == report.is_complete_for(subject, account, region),
))]
#[cfg_attr(flux, flux::sig(fn(report: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool[report.is_complete_for(subject, account, region)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
pub fn coverage_complete(
    report: &CoverageReport,
    subject: Subject,
    account: Option<&str>,
    region: Option<&str>,
) -> bool {
    report.is_complete_for(subject, account, region)
}

/// Closed subjects are matched by their catalog's native resource type. This
/// predicate is called by the production projection before a row is retained.
    matches == native_kind_equality(native_kind.as_str(), subject.catalog_kind()),
))]
#[cfg_attr(flux, flux::sig(fn(subject: Subject, native_kind: &Kind) -> bool{v: v == (native_kind.as_str() == subject.catalog_kind())}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
pub fn subject_kind_matches(subject: Subject, native_kind: &Kind) -> bool {
    native_kind_equality(native_kind.as_str(), subject.catalog_kind())
}

/// Exact native-kind equality used by the real resource projection.
    matches == (native_kind@ == expected_kind@),
))]
#[cfg_attr(flux, flux::sig(fn(native_kind: &str, expected_kind: &str) -> bool[native_kind == expected_kind]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
pub(crate) fn native_kind_equality(native_kind: &str, expected_kind: &str) -> bool {
    native_kind == expected_kind
}

/// A repeat of a resource identity is safe only if every projected payload
/// agrees. Equal repetitions can be deduplicated; conflicting repeats reject.
    consistent == (!same_identity || same_payload),
))]
#[cfg_attr(flux, flux::sig(fn(same_identity: bool, same_payload: bool) -> bool[!same_identity || same_payload]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(consistent => ensures
pub fn identity_repeat_is_consistent(same_identity: bool, same_payload: bool) -> bool {
    !same_identity || same_payload
}

/// A projected row enters the offline query tables only when the native kind,
/// captured contract, exact coverage, identity policy, and detail schema agree.
    safe == (subject_match && contract_valid && coverage_complete
        && identity_consistent && detail_supported),
))]
#[cfg_attr(flux, flux::sig(fn(subject_match: bool, contract_valid: bool, coverage_complete: bool, identity_consistent: bool, detail_supported: bool) -> bool[subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(safe => ensures
pub fn projection_is_safe(
    subject_match: bool,
    contract_valid: bool,
    coverage_complete: bool,
    identity_consistent: bool,
    detail_supported: bool,
) -> bool {
    subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported
}

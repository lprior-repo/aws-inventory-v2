#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::projection::{CoverageReport, ScopeStatus, Subject};
use inventory_core::inventory::Kind;

/// A coverage summary is complete only when the selected projection contains
/// at least one exact matching scope and all selected scopes are complete.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
pub(crate) fn coverage_result_is_complete(
    has_matching_scope: bool,
    all_matching_complete: bool,
) -> bool {
    has_matching_scope && all_matching_complete
}

/// The bounded coverage summary admits only exact native-kind/account/region
/// scopes, and requires at least one matching complete scope.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool[has_matching_scope && all_matching_complete]))]
pub(crate) fn coverage_scope_result(has_matching_scope: bool, all_matching_complete: bool) -> bool {
    coverage_result_is_complete(has_matching_scope, all_matching_complete)
}

/// Per-scope queue admission used by the coverage fold: an already matched
/// scope admits only when its captured status is complete. A removed scope
/// never matches the selection, so no zero aggregate is invented for it.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == scope_complete,
))]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool) -> bool[scope_complete]))]
pub(crate) fn queue_scope_admission(scope_complete: bool) -> bool {
    scope_complete
}

/// Row-level coverage enforcement for captured inventory rows: a row enters
/// the offline question only when its exact account/region scope is complete
/// for the question's subject kind. Incomplete or removed scope coverage drops
/// the row instead of leaking unverified evidence into aggregates.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(covered => ensures
    covered == (scope_complete && kind_exact),
))]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, kind_exact: bool) -> bool[scope_complete && kind_exact]))]
pub fn row_coverage_covered(scope_complete: bool, kind_exact: bool) -> bool {
    scope_complete && kind_exact
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(report: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool))]
pub fn coverage_complete_by_scopes(
    report: &CoverageReport,
    subject: Subject,
    account: Option<&str>,
    region: Option<&str>,
) -> bool {
    let (has_matching_scope, all_matching_complete) = report.scopes().iter().fold(
        (false, true),
        |(has_matching_scope, all_matching_complete), scope| {
            let scope_matches = subject_kind_matches(subject, scope.kind())
                && account.is_none_or(|wanted| wanted == scope.account().as_str())
                && region.is_none_or(|wanted| wanted == scope.region().as_str());
            if scope_matches {
                let scope_admission = queue_scope_admission(scope.status() == ScopeStatus::Complete);
                (true, all_matching_complete && scope_admission)
            } else {
                (has_matching_scope, all_matching_complete)
            }
        },
    );
    coverage_scope_result(has_matching_scope, all_matching_complete)
}

/// The supported, captured scope is admitted only when every selected scope
/// for this exact subject is present and complete. Empty selections are not zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == report.is_complete_for(subject, account, region),
))]
#[cfg_attr(flux, flux::sig(fn(report: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool[report.is_complete_for(subject, account, region)]))]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches ==> native_kind.as_str()@ == subject.catalog_kind()@,
))]
#[cfg_attr(flux, flux::sig(fn(subject: Subject, native_kind: &Kind) -> bool{v: v == (native_kind.as_str() == subject.catalog_kind())}))]
pub fn subject_kind_matches(subject: Subject, native_kind: &Kind) -> bool {
    native_kind_equality(native_kind.as_str(), subject.catalog_kind())
}

/// Exact native-kind equality used by the real resource projection.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (native_kind@ == expected_kind@),
))]
#[cfg_attr(flux, flux::sig(fn(native_kind: &str, expected_kind: &str) -> bool[native_kind == expected_kind]))]
pub(crate) fn native_kind_equality(native_kind: &str, expected_kind: &str) -> bool {
    native_kind == expected_kind
}

/// A repeat of a resource identity is safe only if every projected payload
/// agrees. Equal repetitions can be deduplicated; conflicting repeats reject.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(consistent => ensures
    consistent == (!same_identity || same_payload),
))]
#[cfg_attr(flux, flux::sig(fn(same_identity: bool, same_payload: bool) -> bool[!same_identity || same_payload]))]
pub fn identity_repeat_is_consistent(same_identity: bool, same_payload: bool) -> bool {
    !same_identity || same_payload
}

/// A projected row enters the offline query tables only when the native kind,
/// captured contract, exact coverage, identity policy, and detail schema agree.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(safe => ensures
    safe == (subject_match && contract_valid && coverage_complete
        && identity_consistent && detail_supported),
))]
#[cfg_attr(flux, flux::sig(fn(subject_match: bool, contract_valid: bool, coverage_complete: bool, identity_consistent: bool, detail_supported: bool) -> bool[subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported]))]
pub fn projection_is_safe(
    subject_match: bool,
    contract_valid: bool,
    coverage_complete: bool,
    identity_consistent: bool,
    detail_supported: bool,
) -> bool {
    subject_match && contract_valid && coverage_complete && identity_consistent && detail_supported
}

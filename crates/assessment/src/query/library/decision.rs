#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) use super::decision_core::{
    coverage_scope_matches, coverage_scope_result, coverage_scope_step, native_kind_equality,
};
pub use super::decision_core::{identity_repeat_is_consistent, projection_is_safe};
use super::projection::{CoverageReport, ScopeStatus, Subject};
use inventory_core::inventory::Kind;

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
            let subject_matches = subject_kind_matches(subject, scope.kind());
            let account_matches = account.is_none_or(|wanted| wanted == scope.account().as_str());
            let region_matches = region.is_none_or(|wanted| wanted == scope.region().as_str());
            let scope_matches =
                coverage_scope_matches(subject_matches, account_matches, region_matches);
            coverage_scope_step(
                has_matching_scope,
                all_matching_complete,
                scope_matches,
                scope.status() == ScopeStatus::Complete,
            )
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
    native_kind_equality(
        native_kind.as_str().as_bytes(),
        subject.catalog_kind().as_bytes(),
    )
}

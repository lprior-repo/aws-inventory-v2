#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) use super::decision_core::{
    coverage_scope_matches, coverage_scope_result, coverage_scope_step, native_kind_equality,
};
pub use super::decision_core::{identity_repeat_is_consistent, projection_is_safe};
use super::projection::{CoverageReport, ScopeStatus, Subject};
use inventory_core::inventory::Kind;

#[cfg(inventory_verus)]
verus! {
    use super::projection::ScopeCoverage;

    pub open spec fn optional_filter_matches_spec(filter: Option<&str>, value_bytes: Seq<u8>) -> bool {
        match filter {
            None => true,
            Some(wanted) => wanted.as_bytes()@ == value_bytes,
        }
    }

    pub open spec fn scope_admits_spec(
        scopes: Seq<ScopeCoverage>,
        subject: Subject,
        account: Option<&str>,
        region: Option<&str>,
        i: int,
    ) -> bool {
        subject.catalog_kind().as_bytes()@ == scopes[i].kind().as_str().as_bytes()@
            && optional_filter_matches_spec(account, scopes[i].account().as_str().as_bytes()@)
            && optional_filter_matches_spec(region, scopes[i].region().as_str().as_bytes()@)
    }

    pub open spec fn fold_admission(
        scopes: Seq<ScopeCoverage>,
        subject: Subject,
        account: Option<&str>,
        region: Option<&str>,
    ) -> bool {
        exists|i: int| 0 <= i < scopes.len()
            && scope_admits_spec(scopes, subject, account, region, i)
            && forall|i: int| 0 <= i < scopes.len() ==> (
                !scope_admits_spec(scopes, subject, account, region, i)
                    || scopes[i].status_spec() == ScopeStatus::Complete
            )
    }

    pub open spec fn report_scopes_spec(report: &CoverageReport) -> Seq<ScopeCoverage> {
        report.scopes()@
    }
}

/// Exact byte-sequence equality shared by every text comparison in the
/// admission core, so the production decisions reduce to proved byte loops.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: &[u8], right: &[u8]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(crate) fn byte_sequences_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            return false;
        }
        index += 1;
    }
    true
}

/// An absent filter admits every scope; a present filter admits only the
/// exact captured value, compared as bytes.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(filter: Option<&str>, value: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == match filter {
        None => true,
        Some(wanted) => byte_sequences_equal(wanted.as_bytes(), value.as_bytes()),
    },
))]
pub(crate) fn optional_filter_matches(filter: Option<&str>, value: &str) -> bool {
    match filter {
        None => true,
        Some(wanted) => byte_sequences_equal(wanted.as_bytes(), value.as_bytes()),
    }
}

/// The bounded coverage summary admits only exact native-kind/account/region
/// scopes, and requires at least one matching complete scope.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == fold_admission(report_scopes_spec(report), subject, account, region),
))]
#[cfg_attr(flux, flux::sig(fn(report: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool))]
pub fn coverage_complete_by_scopes(
    report: &CoverageReport,
    subject: Subject,
    account: Option<&str>,
    region: Option<&str>,
) -> bool {
    let scopes = report.scopes();
    let mut index = 0usize;
    let mut has_matching_scope = false;
    let mut all_matching_complete = true;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= scopes.len(),
            has_matching_scope == exists|i: int| 0 <= i < index
                && scope_admits_spec(scopes@, subject, account, region, i),
            all_matching_complete == forall|i: int| 0 <= i < index ==> (
                !scope_admits_spec(scopes@, subject, account, region, i)
                    || scopes@[i].status_spec() == ScopeStatus::Complete
            ),
        decreases scopes.len() - index,
    ))]
    while index < scopes.len() {
        let scope = &scopes[index];
        let scope_matches = subject_kind_matches(subject, scope.kind())
            && optional_filter_matches(account, scope.account().as_str())
            && optional_filter_matches(region, scope.region().as_str());
        if scope_matches {
            has_matching_scope = true;
            if scope.status() != ScopeStatus::Complete {
                all_matching_complete = false;
            }
        }
        index += 1;
    }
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
    matches == (native_kind.as_str().as_bytes()@ == subject.catalog_kind().as_bytes()@),
))]
#[cfg_attr(flux, flux::sig(fn(subject: Subject, native_kind: &Kind) -> bool{v: v == (native_kind.as_str() == subject.catalog_kind())}))]
pub fn subject_kind_matches(subject: Subject, native_kind: &Kind) -> bool {
    native_kind_equality(
        native_kind.as_str().as_bytes(),
        subject.catalog_kind().as_bytes(),
    )
}

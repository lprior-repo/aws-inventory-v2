#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify, *};

pub(crate) use super::decision_core::{
    coverage_fold_preserved, coverage_fold_spec, coverage_scope_matches, coverage_scope_result,
    coverage_scope_step, native_kind_equality,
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
    let mut matches: Vec<bool> = Vec::new();
    let mut completes: Vec<bool> = Vec::new();
    if matches.try_reserve(report.scopes().len()).is_err()
        || completes.try_reserve(report.scopes().len()).is_err()
    {
        return false;
    }
    for scope in report.scopes() {
        let subject_matches = subject_kind_matches(subject, scope.kind());
        let account_matches = account.is_none_or(|wanted| wanted == scope.account().as_str());
        let region_matches = region.is_none_or(|wanted| wanted == scope.region().as_str());
        matches.push(coverage_scope_matches(
            subject_matches,
            account_matches,
            region_matches,
        ));
        completes.push(scope.status() == ScopeStatus::Complete);
    }
    let mut has_matching_scope = false;
    let mut all_matching_complete = true;
    let mut consumed = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            consumed <= matches.len(),
            matches.len() == completes.len(),
            matches@.len() == completes@.len(),
            forall|index: int| 0 <= index < consumed
                ==> matches@[index] == (subject_matches_spec(
                    subject, report.scopes()@[index].kind(),
                ) && account_matches_spec(
                    account, report.scopes()@[index].account().as_str(),
                ) && region_matches_spec(
                    region, report.scopes()@[index].region().as_str(),
                )),
            forall|index: int| 0 <= index < consumed
                ==> completes@[index] == (report.scopes()@[index].status() == ScopeStatus::Complete),
        decreases matches.len() - consumed,
    ))]
    while consumed < matches.len() {
        let step = coverage_scope_step(
            has_matching_scope,
            all_matching_complete,
            matches[consumed],
            completes[consumed],
        );
        has_matching_scope = step.0;
        all_matching_complete = step.1;
        consumed += 1;
    }
    #[cfg(inventory_verus)]
    proof! {
        fold_acceptance_of_prefixes(
            matches@,
            completes@,
            subject,
            report,
            account,
            region,
            consumed,
            has_matching_scope,
            all_matching_complete,
        );
    }
    coverage_scope_result(has_matching_scope, all_matching_complete)
}

#[cfg(inventory_verus)]
verus! {
    proof fn fold_acceptance_of_prefixes(
        matches: &[bool],
        completes: &[bool],
        subject: Subject,
        report: &CoverageReport,
        account: Option<&str>,
        region: Option<&str>,
        consumed: usize,
        has_matching_scope: bool,
        all_matching_complete: bool,
    )
        requires
            matches.len() == report.scopes().len(),
            completes.len() == report.scopes().len(),
            consumed <= matches.len(),
            forall|index: int| 0 <= index < consumed
                ==> matches[index] == (subject_matches_spec(
                    subject, report.scopes()[index].kind(),
                ) && account_matches_spec(
                    account, report.scopes()[index].account().as_str(),
                ) && region_matches_spec(
                    region, report.scopes()[index].region().as_str(),
                )),
            forall|index: int| 0 <= index < consumed
                ==> completes[index] == (report.scopes()[index].status() == ScopeStatus::Complete),
        ensures coverage_fold_spec(
            consumed as int,
            matches,
            completes,
            has_matching_scope,
            all_matching_complete,
        ) == coverage_scope_result(has_matching_scope, all_matching_complete),
    {
        let mut index: usize = consumed;
        while index < matches.len()
            invariant
                consumed <= index <= matches.len(),
                coverage_fold_spec(
                    index as int,
                    matches,
                    completes,
                    has_matching_scope,
                    all_matching_complete,
                ) == coverage_scope_result(has_matching_scope, all_matching_complete),
            decreases matches.len() - index,
        {
            coverage_fold_preserved(
                index as int,
                matches,
                completes,
                has_matching_scope,
                all_matching_complete,
            );
            index = index + 1;
        }
    }

    pub open spec fn subject_matches_spec(subject: Subject, kind: &Kind) -> bool {
        kind.as_str() == subject.catalog_kind()
    }

    pub open spec fn account_matches_spec(wanted: Option<&str>, account: &str) -> bool {
        wanted.is_none_or(|wanted| wanted == account)
    }

    pub open spec fn region_matches_spec(wanted: Option<&str>, region: &str) -> bool {
        wanted.is_none_or(|wanted| wanted == region)
    }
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

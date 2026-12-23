#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Question {
    Identifiers,
    CountByAccount,
    CountByRegion,
    ByState,
    MissingDetails,
}

impl Question {
    pub const ALL: [Self; 5] = [
        Self::Identifiers,
        Self::CountByAccount,
        Self::CountByRegion,
        Self::ByState,
        Self::MissingDetails,
    ];

    pub const fn ordinal(self) -> u32 {
        match self {
            Self::Identifiers => 1,
            Self::CountByAccount => 2,
            Self::CountByRegion => 3,
            Self::ByState => 4,
            Self::MissingDetails => 5,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageAdmissionError {
    CoverageIncomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if coverage_complete { Ok(()) } else { Err(CoverageAdmissionError::CoverageIncomplete) },
))]
#[cfg_attr(flux, flux::sig(fn(coverage_complete: bool) -> Result<(), CoverageAdmissionError>))]
pub fn coverage_admission(coverage_complete: bool) -> Result<(), CoverageAdmissionError> {
    if coverage_complete {
        Ok(())
    } else {
        Err(CoverageAdmissionError::CoverageIncomplete)
    }
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(subject_matches: bool, account_matches: bool, region_matches: bool) -> bool{result: result == (subject_matches && account_matches && region_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (subject_matches && account_matches && region_matches),
))]
pub(crate) fn coverage_scope_matches(
    subject_matches: bool,
    account_matches: bool,
    region_matches: bool,
) -> bool {
    subject_matches && account_matches && region_matches
}

#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool, scope_matches: bool, scope_complete: bool) -> (
    bool{v: v == (has_matching_scope || scope_matches)},
    bool{v: v == (all_matching_complete && (!scope_matches || scope_complete))},
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == (has_matching_scope || scope_matches),
    result.1 == (all_matching_complete && (!scope_matches || scope_complete)),
))]
pub(crate) fn coverage_scope_step(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope_matches: bool,
    scope_complete: bool,
) -> (bool, bool) {
    if scope_matches {
        (true, all_matching_complete && scope_complete)
    } else {
        (has_matching_scope, all_matching_complete)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == (has_matching_scope && all_matching_complete),
))]
#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool) -> bool{result: result == (has_matching_scope && all_matching_complete)}))]
pub(crate) fn coverage_scope_result(has_matching_scope: bool, all_matching_complete: bool) -> bool {
    coverage_result_is_complete(has_matching_scope, all_matching_complete)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (native_kind@ == expected_kind@),))]
pub(crate) fn native_kind_equality(native_kind: &[u8], expected_kind: &[u8]) -> bool {
    if native_kind.len() != expected_kind.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            native_kind.len() == expected_kind.len(),
            index <= native_kind.len(),
            forall|i: int| 0 <= i < index ==> native_kind@[i] == expected_kind@[i],
        decreases native_kind.len() - index,
    ))]
    while index < native_kind.len() {
        if native_kind.get(index) != expected_kind.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(native_kind@ =~= expected_kind@); }
    true
}

#[cfg_attr(flux, flux::sig(fn(native_kind: &str, expected_kind: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (native_kind@ == expected_kind@),))]
pub(crate) fn native_kind_equality_text(native_kind: &str, expected_kind: &str) -> bool {
    native_kind == expected_kind
}

#[cfg_attr(flux, flux::sig(fn(filter: &str, enabled: bool, actual: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == (!enabled || filter@ == actual@),))]
pub(crate) fn optional_text_match(filter: &str, enabled: bool, actual: &str) -> bool {
    !enabled || filter == actual
}

#[cfg_attr(flux, flux::sig(fn(scope_kind: &str, scope_account: &str, scope_region: &str, subject_kind: &str, account: &str, account_selected: bool, region: &str, region_selected: bool) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (scope_kind@ == subject_kind@
        && (!account_selected || account@ == scope_account@)
        && (!region_selected || region@ == scope_region@)),
))]
pub(crate) fn coverage_scope_matches_text(
    scope_kind: &str,
    scope_account: &str,
    scope_region: &str,
    subject_kind: &str,
    account: &str,
    account_selected: bool,
    region: &str,
    region_selected: bool,
) -> bool {
    native_kind_equality_text(scope_kind, subject_kind)
        && optional_text_match(account, account_selected, scope_account)
        && optional_text_match(region, region_selected, scope_region)
}

#[cfg_attr(flux, flux::sig(fn(has_matching_scope: bool, all_matching_complete: bool, scope_matches: bool, scope_complete: bool) -> (
    bool{v: v == (has_matching_scope || scope_matches)},
    bool{v: v == (all_matching_complete && (!scope_matches || scope_complete))},
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == (has_matching_scope || scope_matches),
    result.1 == (all_matching_complete && (!scope_matches || scope_complete)),
))]
pub(crate) fn coverage_scope_step_text(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope_matches: bool,
    scope_complete: bool,
) -> (bool, bool) {
    if scope_matches {
        (true, all_matching_complete && scope_complete)
    } else {
        (has_matching_scope, all_matching_complete)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityRepeat {
    New,
    Duplicate,
    Conflict,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(action => ensures
    action == (if !same_identity {
        IdentityRepeat::New
    } else if same_payload {
        IdentityRepeat::Duplicate
    } else {
        IdentityRepeat::Conflict
    }),
))]
#[cfg_attr(flux, flux::sig(fn(same_identity: bool, same_payload: bool) -> IdentityRepeat))]
pub fn classify_identity_repeat(same_identity: bool, same_payload: bool) -> IdentityRepeat {
    if !same_identity {
        IdentityRepeat::New
    } else if same_payload {
        IdentityRepeat::Duplicate
    } else {
        IdentityRepeat::Conflict
    }
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeLookupError {
    MissingScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (scope_index, result) {
        (Some(expected), Ok(actual)) => expected == actual,
        (None, Err(ScopeLookupError::MissingScope)) => true,
        _ => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(scope_index: Option<usize>) -> Result<usize, ScopeLookupError>))]
pub fn require_scope_index(scope_index: Option<usize>) -> Result<usize, ScopeLookupError> {
    scope_index.ok_or(ScopeLookupError::MissingScope)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverageScope<'a> {
    pub kind: &'a [u8],
    pub account: &'a [u8],
    pub region: &'a [u8],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.kind@ == kind@,
    result.account@ == account@,
    result.region@ == region@,
))]
pub fn new_coverage_scope<'a>(
    kind: &'a [u8],
    account: &'a [u8],
    region: &'a [u8],
) -> CoverageScope<'a> {
    CoverageScope {
        kind,
        account,
        region,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn optional_bytes_match(filter: Option<&[u8]>, actual: &[u8]) -> bool {
        match filter {
            Some(expected) => expected@ == actual@,
            None => true,
        }
    }

    pub open spec fn coverage_scope_match_spec(
        scope: CoverageScope<'_>,
        subject_kind: &[u8],
        account: Option<&[u8]>,
        region: Option<&[u8]>,
    ) -> bool {
        scope.kind@ == subject_kind@
            && optional_bytes_match(account, scope.account)
            && optional_bytes_match(region, scope.region)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == optional_bytes_match(filter, actual),
))]
fn optional_bytes_match_exec(filter: Option<&[u8]>, actual: &[u8]) -> bool {
    match filter {
        Some(expected) => native_kind_equality(expected, actual),
        None => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == coverage_scope_match_spec(scope, subject_kind, account, region),
))]
pub(crate) fn coverage_scope_matches_bytes(
    scope: CoverageScope<'_>,
    subject_kind: &[u8],
    account: Option<&[u8]>,
    region: Option<&[u8]>,
) -> bool {
    let subject_matches = native_kind_equality(scope.kind, subject_kind);
    let account_matches = optional_bytes_match_exec(account, scope.account);
    let region_matches = optional_bytes_match_exec(region, scope.region);
    coverage_scope_matches(subject_matches, account_matches, region_matches)
}

/// The production report fold and its executable proof witnesses share this
/// exact match-and-accumulate step; no proof-only match flags are accepted.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == (has_matching_scope || coverage_scope_match_spec(
        scope, subject_kind, account, region,
    )),
    result.1 == (all_matching_complete && (!coverage_scope_match_spec(
        scope, subject_kind, account, region,
    ) || scope_complete)),
))]
pub(crate) fn coverage_scope_step_bytes(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope: CoverageScope<'_>,
    subject_kind: &[u8],
    account: Option<&[u8]>,
    region: Option<&[u8]>,
    scope_complete: bool,
) -> (bool, bool) {
    let scope_matches = coverage_scope_matches_bytes(scope, subject_kind, account, region);
    coverage_scope_step(
        has_matching_scope,
        all_matching_complete,
        scope_matches,
        scope_complete,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailMissingReason {
    NotCaptured,
    Truncated,
    DecodeFailed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedDetail {
    Complete,
    Missing(DetailMissingReason),
    Unsupported,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateProjection<'a> {
    pub value: Option<&'a str>,
    pub observed: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailProjection {
    pub complete: bool,
    pub missing_reason: Option<&'static str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryRow<'a> {
    pub account_id: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub resource_id: &'a str,
    pub state: Option<&'a str>,
    pub state_observed: bool,
    pub details_complete: bool,
    pub detail_missing_reason: Option<&'a str>,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn missing_reason_spec(reason: DetailMissingReason) -> &'static str {
        match reason {
            DetailMissingReason::NotCaptured => "not_captured",
            DetailMissingReason::Truncated => "truncated",
            DetailMissingReason::DecodeFailed => "decode_failed",
        }
    }

    pub open spec fn detail_reason_spec(detail: CapturedDetail) -> Option<&'static str> {
        match detail {
            CapturedDetail::Complete => None,
            CapturedDetail::Missing(reason) => Some(missing_reason_spec(reason)),
            CapturedDetail::Unsupported => Some("unsupported"),
        }
    }

    pub open spec fn detail_complete_spec(detail: CapturedDetail) -> bool {
        match detail {
            CapturedDetail::Complete => true,
            CapturedDetail::Missing(_) | CapturedDetail::Unsupported => false,
        }
    }

    pub open spec fn text_state_observed_spec(
        value: Option<&str>,
        complete: bool,
        absent_groupable: bool,
    ) -> bool {
        value.is_some() || (complete && absent_groupable)
    }

    pub open spec fn optional_text_matches(
        actual: Option<&str>,
        expected: Option<&str>,
    ) -> bool {
        match (actual, expected) {
            (None, None) => true,
            (Some(actual), Some(expected)) => actual@ == expected@,
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reason_text => ensures
    reason_text@ == missing_reason_spec(reason)@,
))]
fn detail_reason(reason: DetailMissingReason) -> &'static str {
    match reason {
        DetailMissingReason::NotCaptured => "not_captured",
        DetailMissingReason::Truncated => "truncated",
        DetailMissingReason::DecodeFailed => "decode_failed",
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(projected => ensures
    projected.complete == detail_complete_spec(detail),
    optional_text_matches(projected.missing_reason, detail_reason_spec(detail)),
))]
pub fn project_detail(detail: CapturedDetail) -> DetailProjection {
    match detail {
        CapturedDetail::Complete => DetailProjection {
            complete: true,
            missing_reason: None,
        },
        CapturedDetail::Missing(reason) => DetailProjection {
            complete: false,
            missing_reason: Some(detail_reason(reason)),
        },
        CapturedDetail::Unsupported => DetailProjection {
            complete: false,
            missing_reason: Some("unsupported"),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(projected => ensures
    optional_text_matches(projected.value, value),
    projected.observed == text_state_observed_spec(value, complete, absent_groupable),
))]
pub fn project_text_state<'a>(
    value: Option<&'a str>,
    complete: bool,
    absent_groupable: bool,
) -> StateProjection<'a> {
    StateProjection {
        value,
        observed: value.is_some() || (complete && absent_groupable),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row => ensures
    row.account_id@ == account_id@,
    row.region@ == region@,
    row.kind@ == kind@,
    row.resource_id@ == resource_id@,
    optional_text_matches(row.state, state.value),
    row.state_observed == state.observed,
    row.details_complete == detail_complete_spec(detail),
    optional_text_matches(row.detail_missing_reason, detail_reason_spec(detail)),
))]
pub fn project_inventory_row<'a>(
    account_id: &'a str,
    region: &'a str,
    kind: &'a str,
    resource_id: &'a str,
    state: StateProjection<'a>,
    detail: CapturedDetail,
) -> InventoryRow<'a> {
    let detail = project_detail(detail);
    InventoryRow {
        account_id,
        region,
        kind,
        resource_id,
        state: state.value,
        state_observed: state.observed,
        details_complete: detail.complete,
        detail_missing_reason: detail.missing_reason,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (safe, row, result) {
        (true, Some(expected), Some(actual)) =>
            actual.account_id@ == expected.account_id@
                && actual.region@ == expected.region@
                && actual.kind@ == expected.kind@
                && actual.resource_id@ == expected.resource_id@
                && optional_text_matches(actual.state, expected.state)
                && actual.state_observed == expected.state_observed
                && actual.details_complete == expected.details_complete
                && optional_text_matches(
                    actual.detail_missing_reason,
                    expected.detail_missing_reason,
                ),
        (true, None, None) => true,
        (false, _, None) => true,
        _ => false,
    },
))]
pub fn published_row<'a>(safe: bool, row: Option<InventoryRow<'a>>) -> Option<InventoryRow<'a>> {
    if safe { row } else { None }
}

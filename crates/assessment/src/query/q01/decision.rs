#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    #[cfg_attr(flux, flux::variant(Confidence[0]))]
    Verified,
    #[cfg_attr(flux, flux::variant(Confidence[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(Confidence[2]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCoverageState {
    Complete,
    Partial,
    Uncovered,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindState<'a> {
    Known(&'a str),
    Unknown(&'a str),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceIdentity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: KindState<'a>,
    pub id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag<'a> {
    pub key: &'a str,
    pub value: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope<'a> {
    pub partition: &'a str,
    pub account: Option<&'a str>,
    pub region: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryError {
    InvalidLimit,
    InvalidScope,
    MissingIdentity,
    ResourceLimit,
    TagLimit,
    ProvenanceLimit,
    Allocation,
    MalformedSnapshot,
    UnsupportedKind,
    CatalogMismatch,
    InvalidCursor,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const MAX_PAGE_SIZE: usize = 1_000;
pub(super) const MAX_RESOURCES: usize = 16_384;
pub(super) const MAX_TAGS_PER_RESOURCE: usize = 100;
pub(super) const MAX_PROVENANCE: usize = 3;
pub(super) const MAX_QUERY_BYTES: usize = 67_108_864;

#[cfg_attr(flux, flux::sig(fn(limit: usize) -> bool[limit > 0 && limit <= 1000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (limit > 0 && limit <= 1000)))]
pub(super) fn page_limit_is_admitted(limit: usize) -> bool {
    limit > 0 && limit <= MAX_PAGE_SIZE
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.account@ == account@ && result.region@ == region@ && result.kind == *kind && result.id@ == id@))]
pub(super) fn resource_identity<'a>(
    account: &'a str,
    region: &'a str,
    kind: &KindState<'a>,
    id: &'a str,
) -> ResourceIdentity<'a> {
    ResourceIdentity {
        account,
        region,
        kind: *kind,
        id,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match schema_kind {
        Some(name) => result == KindState::Known(name),
        None => result == KindState::Unknown(record_kind),
    },
))]
pub(super) fn kind_state<'a>(schema_kind: Option<&'a str>, record_kind: &'a str) -> KindState<'a> {
    match schema_kind {
        Some(kind) => KindState::Known(kind),
        None => KindState::Unknown(record_kind),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(unknown_kind: bool, records_complete: bool, has_history: bool)
    -> Confidence[if unknown_kind { 2 } else if !records_complete { 1 } else if has_history { 0 } else { 2 }]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Confidence::Verified) == (!unknown_kind && records_complete && has_history),
    (result == Confidence::Partial) == (!unknown_kind && !records_complete),
    (result == Confidence::Unknown) == (unknown_kind || (records_complete && !has_history)),
))]
pub(super) fn confidence_for(
    unknown_kind: bool,
    records_complete: bool,
    has_history: bool,
) -> Confidence {
    if unknown_kind {
        Confidence::Unknown
    } else if !records_complete {
        Confidence::Partial
    } else if has_history {
        Confidence::Verified
    } else {
        Confidence::Unknown
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == ScopeCoverageState::Uncovered) == (
        expected == Some(0) || (expected != None && found == 0)
    ),
    (result == ScopeCoverageState::Complete) == (
        expected == Some(found) && found > 0 && all_complete && records_complete
    ),
    (result == ScopeCoverageState::Partial) == (
        expected != Some(0)
            && !(expected == Some(0) || (expected != None && found == 0))
            && !(expected == Some(found) && found > 0 && all_complete && records_complete)
    ),
))]
pub(super) fn scope_coverage_state(
    records_complete: bool,
    expected: Option<usize>,
    found: usize,
    all_complete: bool,
) -> ScopeCoverageState {
    if expected == Some(0) || (expected.is_some() && found == 0) {
        ScopeCoverageState::Uncovered
    } else if expected == Some(found) && all_complete && records_complete {
        ScopeCoverageState::Complete
    } else {
        ScopeCoverageState::Partial
    }
}

#[cfg(test)]
mod tests {
    use super::{Scope, page_limit_is_admitted};

    #[test]
    fn scope_and_page_bounds_are_explicit_values() {
        assert_eq!(
            super::scope_coverage_state(false, Some(1), 1, true),
            super::ScopeCoverageState::Partial
        );
        assert_eq!(
            super::scope_coverage_state(true, Some(1), 0, true),
            super::ScopeCoverageState::Uncovered
        );
        assert_eq!(
            super::scope_coverage_state(true, Some(1), 1, true),
            super::ScopeCoverageState::Complete
        );
        assert_eq!(
            super::scope_coverage_state(true, None, 0, true),
            super::ScopeCoverageState::Partial
        );
        let scope = Scope {
            partition: "aws",
            account: Some("123456789012"),
            region: Some("global"),
        };
        assert_eq!(scope.region, Some("global"));
        assert!(page_limit_is_admitted(1));
        assert!(page_limit_is_admitted(1000));
        assert!(!page_limit_is_admitted(0));
        assert!(!page_limit_is_admitted(1001));
    }
}

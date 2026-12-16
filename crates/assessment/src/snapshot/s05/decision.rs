#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const MAX_EVIDENCE_KEYS: usize = 64;
pub const MAX_CANDIDATES: usize = 64;
pub const MAX_EVIDENCE_KEY_BYTES: usize = 128;
pub const MAX_SECTION_ENTRIES: usize = 256;
pub const MAX_PATH_FIELDS: usize = 8;
pub(crate) const STATUS_RESOLVED: u8 = 1;
pub(crate) const STATUS_AMBIGUOUS: u8 = 2;
pub(crate) const STATUS_UNRESOLVED: u8 = 3;
pub(crate) const PROVENANCE_MODEL: u8 = 1;
pub(crate) const PROVENANCE_REVIEWED_RULE: u8 = 2;
pub(crate) const PROVENANCE_INFERRED_EXACT: u8 = 3;

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code >= 1 && code <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code >= 1 && code <= 3),
))]
pub(crate) fn status_admitted(code: u8) -> bool {
    code >= 1 && code <= 3
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code >= 1 && code <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code >= 1 && code <= 3),
))]
pub(crate) fn provenance_admitted(code: u8) -> bool {
    code >= 1 && code <= 3
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 4]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code <= 4),
))]
pub(crate) fn target_mode_admitted(code: u8) -> bool {
    code <= 4
}

#[cfg_attr(flux, flux::sig(fn(mode: u8, length: usize) -> bool[
    ((mode == 0 || mode == 2) && length >= 1 && length <= 8)
    || ((mode == 1 || mode == 3 || mode == 4) && length == 0)
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (((mode == 0 || mode == 2) && length >= 1 && length <= 8)
        || ((mode == 1 || mode == 3 || mode == 4) && length == 0)),
))]
pub(crate) fn path_admitted(mode: u8, length: usize) -> bool {
    ((mode == 0 || mode == 2) && length >= 1 && length <= 8)
        || ((mode == 1 || mode == 3 || mode == 4) && length == 0)
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool, contains_primary: bool) -> bool[count >= 1 && count <= 64 && ordered_unique && contains_primary]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64 && ordered_unique && contains_primary),
))]
pub(crate) fn candidate_kind_admitted(
    count: usize,
    ordered_unique: bool,
    contains_primary: bool,
) -> bool {
    count >= 1 && count <= MAX_CANDIDATES && ordered_unique && contains_primary
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count >= 1 && count <= 64]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64),
))]
pub(crate) fn evidence_count_admitted(count: usize) -> bool {
    count >= 1 && count <= MAX_EVIDENCE_KEYS
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool) -> bool[count >= 1 && count <= 64 && ordered_unique]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64 && ordered_unique),
))]
pub(crate) fn evidence_admitted(count: usize, ordered_unique: bool) -> bool {
    evidence_count_admitted(count) && ordered_unique
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool) -> bool[count >= 2 && count <= 64 && ordered_unique]))]
#[cfg_attr(inventory_verus, verus_spec(traceable => ensures
    traceable == (count >= 2 && count <= 64 && ordered_unique),
    traceable ==> count >= 2,
))]
pub(crate) fn traceable_sources(count: usize, ordered_unique: bool) -> bool {
    count >= 2 && count <= MAX_EVIDENCE_KEYS && ordered_unique
}

#[cfg_attr(flux, flux::sig(fn(target_valid: bool, endpoint_valid: bool, account_matches: bool, region_matches: bool, kind_matches: bool) -> bool[target_valid && endpoint_valid && account_matches && region_matches && kind_matches]))]
#[cfg_attr(inventory_verus, verus_spec(resolved => ensures
    resolved == (target_valid && endpoint_valid && account_matches && region_matches && kind_matches),
    resolved ==> target_valid && endpoint_valid && account_matches && region_matches && kind_matches,
    !endpoint_valid ==> !resolved,
))]
pub(crate) fn resolved_admitted(
    target_valid: bool,
    endpoint_valid: bool,
    account_matches: bool,
    region_matches: bool,
    kind_matches: bool,
) -> bool {
    target_valid && endpoint_valid && account_matches && region_matches && kind_matches
}

#[cfg_attr(flux, flux::sig(fn(mode: u8, account_matches: bool, region_matches: bool, kind_matches: bool, canonical_matches: bool) -> bool[account_matches && region_matches && kind_matches && (mode != 4 || canonical_matches)]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (account_matches && region_matches && kind_matches && (mode != 4 || canonical_matches)),
    matches ==> account_matches && region_matches && kind_matches,
    mode == 4 && !canonical_matches ==> !matches,
))]
pub(crate) fn endpoint_matches(
    mode: u8,
    account_matches: bool,
    region_matches: bool,
    kind_matches: bool,
    canonical_matches: bool,
) -> bool {
    account_matches && region_matches && kind_matches && (mode != 4 || canonical_matches)
}

#[cfg_attr(flux, flux::sig(fn(target_valid: bool, endpoint_valid: bool, account_matches: bool, region_matches: bool, kind_matches: bool, mode: u8, canonical_matches: bool) -> bool[
    target_valid && endpoint_valid && account_matches && region_matches && kind_matches && (mode != 4 || canonical_matches)
]))]
#[cfg_attr(inventory_verus, verus_spec(resolved => ensures
    resolved == (target_valid && endpoint_valid && account_matches && region_matches && kind_matches && (mode != 4 || canonical_matches)),
    resolved ==> target_valid && endpoint_valid && account_matches && region_matches && kind_matches,
    !endpoint_valid ==> !resolved,
    mode == 4 && !canonical_matches ==> !resolved,
))]
pub(crate) fn resolved_outcome_admitted(
    target_valid: bool,
    endpoint_valid: bool,
    account_matches: bool,
    region_matches: bool,
    kind_matches: bool,
    mode: u8,
    canonical_matches: bool,
) -> bool {
    resolved_admitted(
        target_valid,
        endpoint_valid,
        account_matches,
        region_matches,
        kind_matches,
    ) && endpoint_matches(
        mode,
        account_matches,
        region_matches,
        kind_matches,
        canonical_matches,
    )
}

#[cfg_attr(flux, flux::sig(fn(count: usize, valid_distinct: bool) -> bool[count >= 2 && count <= 64 && valid_distinct]))]
#[cfg_attr(inventory_verus, verus_spec(ambiguous => ensures
    ambiguous == (count >= 2 && count <= 64 && valid_distinct),
    ambiguous ==> count >= 2,
))]
pub(crate) fn ambiguous_admitted(count: usize, valid_distinct: bool) -> bool {
    count >= 2 && count <= MAX_CANDIDATES && valid_distinct
}

#[cfg_attr(flux, flux::sig(fn(status: u8, candidates: usize) -> bool[
    (status == 1 && candidates == 1)
    || (status == 2 && candidates >= 2 && candidates <= 64)
    || (status == 3 && candidates == 0)
]))]
#[cfg_attr(inventory_verus, verus_spec(shape => ensures
    shape == (
        (status == 1 && candidates == 1)
        || (status == 2 && candidates >= 2 && candidates <= 64)
        || (status == 3 && candidates == 0)
    ),
    shape ==> (status == 1 || status == 2 || status == 3),
    shape && status == 2 ==> candidates >= 2,
    shape && status == 3 ==> candidates == 0,
    shape && status == 1 ==> candidates == 1,
))]
pub(crate) fn resolution_shape_admitted(status: u8, candidates: usize) -> bool {
    (status == STATUS_RESOLVED && candidates == 1)
        || (status == STATUS_AMBIGUOUS && candidates >= 2 && candidates <= MAX_CANDIDATES)
        || (status == STATUS_UNRESOLVED && candidates == 0)
}

#[cfg_attr(flux, flux::sig(fn(status: u8, candidates: usize, candidates_valid: bool) -> bool[
    (status == 1 && candidates == 1 && candidates_valid)
    || (status == 2 && candidates >= 2 && candidates <= 64 && candidates_valid)
    || (status == 3 && candidates == 0 && candidates_valid)
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (
        (status == 1 && candidates == 1 && candidates_valid)
        || (status == 2 && candidates >= 2 && candidates <= 64 && candidates_valid)
        || (status == 3 && candidates == 0 && candidates_valid)
    ),
    admitted ==> (status == 1 || status == 2 || status == 3),
    status == 2 && admitted ==> candidates >= 2,
    status == 3 && admitted ==> candidates == 0,
    status == 1 && admitted ==> candidates == 1,
))]
pub(crate) fn resolution_admitted(status: u8, candidates: usize, candidates_valid: bool) -> bool {
    resolution_shape_admitted(status, candidates) && candidates_valid
}

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (record + account + region + kind + id + name + 256 <= usize::MAX),
    result.is_some() ==> result.unwrap() == record + account + region + kind + id + name + 256,
))]
pub(crate) fn row_bytes(
    record: usize,
    account: usize,
    region: usize,
    kind: usize,
    id: usize,
    name: usize,
) -> Option<usize> {
    record
        .checked_add(account)?
        .checked_add(region)?
        .checked_add(kind)?
        .checked_add(id)?
        .checked_add(name)?
        .checked_add(256)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (total + key + value + 64 <= usize::MAX),
    result.is_some() ==> result.unwrap() == total + key + value + 64,
))]
pub(crate) fn with_tag(total: usize, key: usize, value: usize) -> Option<usize> {
    total.checked_add(key)?.checked_add(value)?.checked_add(64)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct Identity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
}

#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == (header.account@ == detail.account@ && header.region@ == detail.region@
        && header.kind@ == detail.kind@ && header.id@ == detail.id@
        && metadata_matches && !truncated && complete && valid_tags),
))]
pub(crate) fn row_admitted(
    header: Identity<'_>,
    detail: Identity<'_>,
    metadata_matches: bool,
    truncated: bool,
    complete: bool,
    valid_tags: bool,
) -> bool {
    header.account == detail.account
        && header.region == detail.region
        && header.kind == detail.kind
        && header.id == detail.id
        && metadata_matches
        && !truncated
        && complete
        && valid_tags
}

#[cfg_attr(flux, flux::sig(fn(rows: usize, expected: usize, retained: usize, budget: usize, evidence: bool) -> bool[rows == expected && retained <= budget && evidence]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (rows == expected && retained <= budget && evidence),))]
pub(crate) fn page_admitted(
    rows: usize,
    expected: usize,
    retained: usize,
    budget: usize,
    evidence: bool,
) -> bool {
    rows == expected && retained <= budget && evidence
}

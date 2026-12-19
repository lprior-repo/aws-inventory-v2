#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(account_matches: bool, region_matches: bool, id_matches: bool, emitted_kind_matches: bool) -> bool{result: result == (account_matches && region_matches && id_matches && emitted_kind_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (account_matches && region_matches && id_matches && emitted_kind_matches),
    result ==> account_matches && region_matches && id_matches && emitted_kind_matches,
))]
pub(super) fn candidate_identity_matches(
    account_matches: bool,
    region_matches: bool,
    id_matches: bool,
    emitted_kind_matches: bool,
) -> bool {
    account_matches && region_matches && id_matches && emitted_kind_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(valid: bool, ambiguous: bool, candidates: usize, scope_complete: bool, references_complete: bool) -> bool{result: result == (valid && !ambiguous && candidates == 1 && scope_complete && references_complete)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (valid && !ambiguous && candidates == 1 && scope_complete && references_complete),
    result ==> valid && !ambiguous && candidates == 1 && scope_complete && references_complete,
))]
pub(super) fn unique_candidate_has_complete_evidence(
    valid: bool,
    ambiguous: bool,
    candidates: usize,
    scope_complete: bool,
    references_complete: bool,
) -> bool {
    valid && !ambiguous && candidates == 1 && scope_complete && references_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(ambiguous: bool) -> bool{result: result == ambiguous}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ambiguous,))]
pub(super) fn ambiguous_relationship_takes_precedence(ambiguous: bool) -> bool {
    ambiguous
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (inventory_finished_at as int >= 0
        && usage_end as int >= 0
        && report_as_of as int >= 0
        && max_age_ms as int >= 0
        && inventory_finished_at as int >= usage_end as int
        && inventory_finished_at as int <= report_as_of as int
        && report_as_of as int - inventory_finished_at as int <= max_age_ms as int),
    result ==> max_age_ms as int >= 0
        && inventory_finished_at as int >= usage_end as int
        && inventory_finished_at as int <= report_as_of as int
        && report_as_of as int - inventory_finished_at as int <= max_age_ms as int,
))]
#[cfg_attr(flux, flux::sig(fn(inventory_finished_at: i64, usage_end: i64, report_as_of: i64, max_age_ms: i64) -> bool{result: result == (inventory_finished_at >= 0 && usage_end >= 0 && report_as_of >= 0 && max_age_ms >= 0 && inventory_finished_at >= usage_end && inventory_finished_at <= report_as_of && report_as_of - inventory_finished_at <= max_age_ms)}))]
pub(super) fn inventory_is_current_for_usage(
    inventory_finished_at: i64,
    usage_end: i64,
    report_as_of: i64,
    max_age_ms: i64,
) -> bool {
    if inventory_finished_at < 0
        || usage_end < 0
        || report_as_of < 0
        || max_age_ms < 0
        || inventory_finished_at < usage_end
        || inventory_finished_at > report_as_of
    {
        return false;
    }
    report_as_of - inventory_finished_at <= max_age_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(candidate_count: usize, limit: usize) -> bool{result: result == (candidate_count <= limit)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (candidate_count <= limit),
    result ==> candidate_count <= limit,
    candidate_count > limit ==> !result,
))]
pub(super) fn candidate_scan_is_bounded(candidate_count: usize, limit: usize) -> bool {
    candidate_count <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(enumeration_complete: bool, membership_absent: bool) -> bool{result: result == (enumeration_complete && membership_absent)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (enumeration_complete && membership_absent),
    result ==> enumeration_complete && membership_absent,
    !enumeration_complete || !membership_absent ==> !result,
))]
pub(super) fn catalog_candidate_proves_absence(
    enumeration_complete: bool,
    membership_absent: bool,
) -> bool {
    enumeration_complete && membership_absent
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(inventory_current: bool, candidate_count: usize, limit: usize, all_candidates_absent: bool) -> bool{result: result == (inventory_current && candidate_count <= limit && all_candidates_absent)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (inventory_current
        && candidate_count <= limit
        && all_candidates_absent),
    result ==> inventory_current
        && candidate_count <= limit
        && all_candidates_absent,
    !inventory_current || candidate_count > limit || !all_candidates_absent ==> !result,
))]
pub(super) fn inventory_proves_complete_absence(
    inventory_current: bool,
    candidate_count: usize,
    limit: usize,
    all_candidates_absent: bool,
) -> bool {
    inventory_current && candidate_scan_is_bounded(candidate_count, limit) && all_candidates_absent
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(already_matched: bool) -> bool{result: result == already_matched}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == already_matched,))]
pub(super) fn candidate_match_is_ambiguous(already_matched: bool) -> bool {
    already_matched
}

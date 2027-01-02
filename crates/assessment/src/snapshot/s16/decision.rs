#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(authority_matches: bool, record_verified: bool, paths_authorized: bool) -> bool[authority_matches && record_verified && paths_authorized]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (authority_matches && record_verified && paths_authorized),
    admitted ==> authority_matches,
    admitted ==> record_verified,
    admitted ==> paths_authorized,
    !authority_matches ==> !admitted,
    !record_verified ==> !admitted,
    !paths_authorized ==> !admitted,
))]
pub(crate) fn admit_facet(
    authority_matches: bool,
    record_verified: bool,
    paths_authorized: bool,
) -> bool {
    authority_matches && record_verified && paths_authorized
}

#[cfg_attr(flux, flux::sig(fn(left_precedence: u16, right_precedence: u16, source_order: i8) -> bool[left_precedence < right_precedence || (left_precedence == right_precedence && source_order < 0)]))]
#[cfg_attr(inventory_verus, verus_spec(left_first => ensures
    left_first == (left_precedence < right_precedence
        || (left_precedence == right_precedence && source_order < 0)),
    left_precedence < right_precedence ==> left_first,
    left_precedence > right_precedence ==> !left_first,
    left_precedence == right_precedence && source_order < 0 ==> left_first,
    left_precedence == right_precedence && source_order > 0 ==> !left_first,
))]
pub(crate) fn left_first(left_precedence: u16, right_precedence: u16, source_order: i8) -> bool {
    left_precedence < right_precedence || (left_precedence == right_precedence && source_order < 0)
}

#[cfg_attr(flux, flux::sig(fn(complete: bool, grant_covers: bool) -> bool[complete && grant_covers]))]
#[cfg_attr(inventory_verus, verus_spec(overridable => ensures
    overridable == (complete && grant_covers),
    overridable ==> complete,
    overridable ==> grant_covers,
    complete && grant_covers ==> overridable,
))]
pub(crate) fn exclusion_overridable(complete: bool, grant_covers: bool) -> bool {
    complete && grant_covers
}

#[cfg_attr(flux, flux::sig(fn(existing_is_map: bool, incoming_is_map: bool) -> bool[existing_is_map && incoming_is_map]))]
#[cfg_attr(inventory_verus, verus_spec(preserve => ensures
    preserve == (existing_is_map && incoming_is_map),
    preserve ==> existing_is_map,
    preserve ==> incoming_is_map,
    existing_is_map && incoming_is_map ==> preserve,
))]
pub(crate) fn preserve_existing(existing_is_map: bool, incoming_is_map: bool) -> bool {
    existing_is_map && incoming_is_map
}

#[cfg_attr(flux, flux::sig(fn(existing_is_map: bool, incoming_is_map: bool) -> bool[existing_is_map && !incoming_is_map]))]
#[cfg_attr(inventory_verus, verus_spec(recurse => ensures
    recurse == (existing_is_map && !incoming_is_map),
    recurse ==> existing_is_map,
    recurse ==> !incoming_is_map,
    existing_is_map && !incoming_is_map ==> recurse,
))]
pub(crate) fn remove_descendants(existing_is_map: bool, incoming_is_map: bool) -> bool {
    existing_is_map && !incoming_is_map
}

#[cfg_attr(flux, flux::sig(fn(authorized: bool, scaffold: bool, ancestors_admitted: bool, existing_present: bool, existing_is_map: bool, incoming_is_map: bool) -> bool[(authorized || scaffold) && ancestors_admitted && (!existing_present || existing_is_map == incoming_is_map || authorized)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == ((authorized || scaffold)
        && ancestors_admitted
        && (!existing_present || existing_is_map == incoming_is_map || authorized)),
    admitted ==> ancestors_admitted,
    admitted && !authorized ==> scaffold,
    admitted && existing_present && existing_is_map != incoming_is_map ==> authorized,
))]
pub(crate) fn field_update_admitted(
    authorized: bool,
    scaffold: bool,
    ancestors_admitted: bool,
    existing_present: bool,
    existing_is_map: bool,
    incoming_is_map: bool,
) -> bool {
    (authorized || scaffold)
        && ancestors_admitted
        && (!existing_present || existing_is_map == incoming_is_map || authorized)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldUpdate {
    Reject,
    PreserveMap,
    Replace,
    ReplaceSubtree,
}

#[cfg_attr(inventory_verus, verus_spec(action => ensures
    action == if !ancestors_admitted || (!authorized && (!scaffold
        || (existing_present && existing_is_map != incoming_is_map))) {
        FieldUpdate::Reject
    } else if !existing_present || !existing_is_map {
        FieldUpdate::Replace
    } else if incoming_is_map {
        FieldUpdate::PreserveMap
    } else {
        FieldUpdate::ReplaceSubtree
    },
))]
pub(crate) fn field_update(
    authorized: bool,
    scaffold: bool,
    ancestors_admitted: bool,
    existing_present: bool,
    existing_is_map: bool,
    incoming_is_map: bool,
) -> FieldUpdate {
    if !field_update_admitted(
        authorized,
        scaffold,
        ancestors_admitted,
        existing_present,
        existing_is_map,
        incoming_is_map,
    ) {
        return FieldUpdate::Reject;
    }
    if existing_present && preserve_existing(existing_is_map, incoming_is_map) {
        return FieldUpdate::PreserveMap;
    }
    if existing_present && remove_descendants(existing_is_map, incoming_is_map) {
        return FieldUpdate::ReplaceSubtree;
    }
    FieldUpdate::Replace
}

#[cfg_attr(flux, flux::sig(fn(value: usize, limit: usize) -> bool[value <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(within => ensures
    within == (value <= limit),
    within ==> value <= limit,
    value <= limit ==> within,
))]
pub(crate) fn within_limit(value: usize, limit: usize) -> bool {
    value <= limit
}

#[cfg_attr(flux, flux::sig(fn(current: usize, additional: usize, limit: usize) -> bool[current <= limit && additional <= limit - current]))]
#[cfg_attr(inventory_verus, verus_spec(allowed => ensures
    allowed == (current <= limit && additional <= limit - current),
    allowed ==> current <= limit,
    allowed ==> additional <= limit - current,
    current <= limit && additional <= limit - current ==> allowed,
))]
pub(crate) fn checked_total_within(current: usize, additional: usize, limit: usize) -> bool {
    match limit.checked_sub(current) {
        Some(remaining) => additional <= remaining,
        None => false,
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        FieldUpdate, admit_facet, checked_total_within, field_update, left_first,
        preserve_existing, remove_descendants, within_limit,
    };

    #[kani::proof]
    #[kani::unwind(8)]
    fn authorization_record_and_path_validation_gate_admission() {
        let authority_matches: bool = kani::any();
        let record_verified: bool = kani::any();
        let paths_authorized: bool = kani::any();
        let result = admit_facet(authority_matches, record_verified, paths_authorized);
        assert_eq!(
            result,
            authority_matches && record_verified && paths_authorized
        );
        kani::cover!(result, "verified authorized facet with admitted paths");
        kani::cover!(!result && !authority_matches, "unauthorized facet rejected");
        kani::cover!(
            !result && authority_matches && !record_verified,
            "unverified record rejected"
        );
        kani::cover!(
            !result && authority_matches && record_verified && !paths_authorized,
            "ungranted path rejected"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn forward_and_reverse_deliveries_both_reject_unverified_records() {
        let first_authorized: bool = kani::any();
        let first_paths: bool = kani::any();
        let second_authorized: bool = kani::any();
        let second_paths: bool = kani::any();
        let first = admit_facet(first_authorized, false, first_paths);
        let second = admit_facet(second_authorized, false, second_paths);
        let forward_published = first && second;
        let reverse_published = second && first;
        assert!(!forward_published);
        assert!(!reverse_published);
        kani::cover!(
            first_authorized && first_paths,
            "valid first source before invalid same-record facet"
        );
        kani::cover!(
            second_authorized && second_paths,
            "same record delivered in reverse before invalid facet"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn valid_delivery_order_does_not_change_admission_or_overlay_decisions() {
        let first_authorized: bool = kani::any();
        let first_verified: bool = kani::any();
        let first_paths: bool = kani::any();
        let second_authorized: bool = kani::any();
        let second_verified: bool = kani::any();
        let second_paths: bool = kani::any();
        let first = admit_facet(first_authorized, first_verified, first_paths);
        let second = admit_facet(second_authorized, second_verified, second_paths);
        let forward = first && second;
        let reverse = second && first;
        assert_eq!(forward, reverse);
        if !second_authorized || !second_verified || !second_paths {
            assert!(!forward);
            assert!(!reverse);
            kani::cover!(
                first && !second,
                "valid first facet followed by rejected facet"
            );
        }
        kani::cover!(
            first && second && forward && reverse,
            "both delivery orders admit valid facets"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn production_field_update_rejects_unauthorized_overwrite_and_admits_enrichment() {
        let authorized: bool = kani::any();
        let scaffold: bool = kani::any();
        let ancestors_admitted: bool = kani::any();
        let existing_present: bool = kani::any();
        let existing_is_map: bool = kani::any();
        let incoming_is_map: bool = kani::any();
        let admitted = (authorized || scaffold)
            && ancestors_admitted
            && (!existing_present || existing_is_map == incoming_is_map || authorized);
        let action = field_update(
            authorized,
            scaffold,
            ancestors_admitted,
            existing_present,
            existing_is_map,
            incoming_is_map,
        );
        assert_eq!(action == FieldUpdate::Reject, !admitted);
        if !authorized && existing_present && existing_is_map != incoming_is_map {
            assert_eq!(action, FieldUpdate::Reject);
            kani::cover!(
                action == FieldUpdate::Reject,
                "unauthorized map/scalar overwrite is rejected"
            );
        }
        if existing_present && existing_is_map && incoming_is_map && admitted {
            assert_eq!(action, FieldUpdate::PreserveMap);
            kani::cover!(
                action == FieldUpdate::PreserveMap,
                "admitted map detail preserves existing list contributions"
            );
        }
        if action == FieldUpdate::Replace {
            assert!(admitted);
            kani::cover!(
                authorized && action == FieldUpdate::Replace,
                "authorized value replacement"
            );
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn empty_maps_preserve_existing_maps_but_replace_scalars() {
        let existing_is_map: bool = kani::any();
        let incoming_is_map: bool = kani::any();
        let preserved = preserve_existing(existing_is_map, incoming_is_map);
        assert_eq!(preserved, existing_is_map && incoming_is_map);
        kani::cover!(preserved, "empty detail preserves an existing map");
        kani::cover!(
            !preserved && !existing_is_map && incoming_is_map,
            "empty detail replaces a scalar field"
        );
        kani::cover!(
            !preserved && existing_is_map && !incoming_is_map,
            "scalar detail replaces the existing map"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn replacing_map_with_scalar_removes_descendants() {
        let existing_is_map: bool = kani::any();
        let incoming_is_map: bool = kani::any();
        let recurse = remove_descendants(existing_is_map, incoming_is_map);
        assert_eq!(recurse, existing_is_map && !incoming_is_map);
        kani::cover!(recurse, "scalar detail removes existing map children");
        kani::cover!(
            !recurse && !existing_is_map && !incoming_is_map,
            "scalar replaces a scalar without descendants"
        );
        kani::cover!(
            !recurse && existing_is_map && incoming_is_map,
            "empty detail is preserved without erasure"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn limits_accept_exact_and_reject_adjacent_values() {
        let facets = super::within_limit(256, 256);
        let too_many_facets = super::within_limit(257, 256);
        let source_key = within_limit(4096, 4096);
        let oversized_source_key = within_limit(4097, 4096);
        let grant_paths = within_limit(4096, 4096);
        let excessive_grant_paths = within_limit(4097, 4096);
        assert!(facets);
        assert!(!too_many_facets);
        assert!(source_key);
        assert!(!oversized_source_key);
        assert!(grant_paths);
        assert!(!excessive_grant_paths);
        kani::cover!(
            facets && source_key && grant_paths,
            "all configured limits accept exact values"
        );
        kani::cover!(
            !too_many_facets && !oversized_source_key && !excessive_grant_paths,
            "adjacent values are rejected"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn aggregate_limit_rejects_combined_source_bytes_overflow() {
        let record_bytes: u8 = kani::any();
        let grant_bytes: u8 = kani::any();
        let source_bytes: u8 = kani::any();
        let limit: u8 = kani::any();
        let total = u16::from(record_bytes) + u16::from(grant_bytes) + u16::from(source_bytes);
        let admitted = checked_total_within(
            usize::from(record_bytes),
            usize::from(grant_bytes),
            usize::from(limit),
        ) && checked_total_within(
            usize::from(record_bytes) + usize::from(grant_bytes),
            usize::from(source_bytes),
            usize::from(limit),
        );
        assert_eq!(admitted, total <= u16::from(limit));
        kani::cover!(
            admitted && total == u16::from(limit),
            "combined source input accepts exact bound"
        );
        kani::cover!(
            !admitted && total > u16::from(limit),
            "combined source input rejects excess"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn aggregate_limit_addition_rejects_overflow_and_exact_excess() {
        let current: u8 = kani::any();
        let additional: u8 = kani::any();
        let limit: u8 = kani::any();
        let within = checked_total_within(
            usize::from(current),
            usize::from(additional),
            usize::from(limit),
        );
        if let Some(total) = current.checked_add(additional) {
            assert_eq!(within, total <= limit);
            kani::cover!(
                total == limit && within,
                "aggregate count accepts exact limit"
            );
            kani::cover!(
                total > limit && !within,
                "aggregate count rejects adjacent excess"
            );
        } else {
            assert!(!within);
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn precedence_and_source_order_make_a_deterministic_total_order() {
        let left_precedence: u16 = kani::any();
        let right_precedence: u16 = kani::any();
        let source_order: i8 = kani::any();
        let source_order = if source_order < 0 {
            -1
        } else if source_order > 0 {
            1
        } else {
            0
        };
        let left = left_first(
            u16::from(left_precedence),
            u16::from(right_precedence),
            source_order,
        );
        let right = left_first(
            u16::from(right_precedence),
            u16::from(left_precedence),
            -source_order,
        );
        if left_precedence != right_precedence || source_order != 0 {
            assert_ne!(left, right);
        }
        assert_eq!(
            left,
            left_precedence < right_precedence
                || source_order < 0 && left_precedence == right_precedence
        );
        kani::cover!(
            left_precedence < right_precedence && left,
            "lower-precedence facet first"
        );
        kani::cover!(
            left_precedence > right_precedence && !left,
            "higher-precedence facet first"
        );
        kani::cover!(
            left_precedence == right_precedence && source_order < 0 && left,
            "source tie-break"
        );
    }
}

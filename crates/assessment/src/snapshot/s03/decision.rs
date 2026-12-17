#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const MAX_PROVENANCE_BYTES: usize = 256;

#[cfg_attr(flux, flux::sig(fn(account_bytes: usize, region_bytes: usize, kind_bytes: usize, id_bytes: usize, core_valid: bool) -> Option<()>[account_bytes == 12 && region_bytes > 0 && region_bytes <= 64 && kind_bytes > 0 && kind_bytes <= 256 && id_bytes > 0 && id_bytes <= 4096 && core_valid]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (
        account_bytes == 12
        && region_bytes > 0 && region_bytes <= 64
        && kind_bytes > 0 && kind_bytes <= 256
        && id_bytes > 0 && id_bytes <= 4096
        && core_valid
    ),
))]
pub(crate) fn identity_admission(
    account_bytes: usize,
    region_bytes: usize,
    kind_bytes: usize,
    id_bytes: usize,
    core_valid: bool,
) -> Option<()> {
    if account_bytes == 12
        && region_bytes > 0
        && region_bytes <= 64
        && kind_bytes > 0
        && kind_bytes <= 256
        && id_bytes > 0
        && id_bytes <= 4096
        && core_valid
    {
        Some(())
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8) -> bool[left != right]))]
#[cfg_attr(inventory_verus, verus_spec(distinct => ensures distinct == (left != right),))]
fn account_byte_differs(left: u8, right: u8) -> bool {
    left != right
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (
    left[0] == right[0] && left[1] == right[1] && left[2] == right[2]
    && left[3] == right[3] && left[4] == right[4] && left[5] == right[5]
    && left[6] == right[6] && left[7] == right[7] && left[8] == right[8]
    && left[9] == right[9] && left[10] == right[10] && left[11] == right[11]
),))]
pub(crate) fn account_bytes_equal(left: &[u8; 12], right: &[u8; 12]) -> bool {
    !account_byte_differs(left[0], right[0])
        && !account_byte_differs(left[1], right[1])
        && !account_byte_differs(left[2], right[2])
        && !account_byte_differs(left[3], right[3])
        && !account_byte_differs(left[4], right[4])
        && !account_byte_differs(left[5], right[5])
        && !account_byte_differs(left[6], right[6])
        && !account_byte_differs(left[7], right[7])
        && !account_byte_differs(left[8], right[8])
        && !account_byte_differs(left[9], right[9])
        && !account_byte_differs(left[10], right[10])
        && !account_byte_differs(left[11], right[11])
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (
    left_account[0] == right_account[0]
        && left_account[1] == right_account[1]
        && left_account[2] == right_account[2]
        && left_account[3] == right_account[3]
        && left_account[4] == right_account[4]
        && left_account[5] == right_account[5]
        && left_account[6] == right_account[6]
        && left_account[7] == right_account[7]
        && left_account[8] == right_account[8]
        && left_account[9] == right_account[9]
        && left_account[10] == right_account[10]
        && left_account[11] == right_account[11]
        && same_region
        && same_kind
        && same_id
),))]
pub(crate) fn resource_identity_equal(
    left_account: &[u8; 12],
    right_account: &[u8; 12],
    same_region: bool,
    same_kind: bool,
    same_id: bool,
) -> bool {
    account_bytes_equal(left_account, right_account) && same_region && same_kind && same_id
}

#[cfg_attr(flux, flux::sig(fn(digest_bytes: usize) -> bool[digest_bytes == 32]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (digest_bytes == 32),))]
pub(crate) fn digest_admitted(digest_bytes: usize) -> bool {
    digest_bytes == 32
}

#[cfg_attr(flux, flux::sig(fn(first_seen: u64, last_changed: u64, provenance_bytes: usize) -> bool[first_seen <= last_changed && provenance_bytes <= 256]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (first_seen <= last_changed && provenance_bytes <= 256),))]
pub(crate) fn history_admitted(
    first_seen: u64,
    last_changed: u64,
    provenance_bytes: usize,
) -> bool {
    first_seen <= last_changed && provenance_bytes <= 256
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (
    left[0] == right[0] && left[1] == right[1] && left[2] == right[2]
        && left[3] == right[3] && left[4] == right[4] && left[5] == right[5]
        && left[6] == right[6] && left[7] == right[7] && left[8] == right[8]
        && left[9] == right[9] && left[10] == right[10] && left[11] == right[11]
        && left[12] == right[12] && left[13] == right[13] && left[14] == right[14]
        && left[15] == right[15] && left[16] == right[16] && left[17] == right[17]
        && left[18] == right[18] && left[19] == right[19] && left[20] == right[20]
        && left[21] == right[21] && left[22] == right[22] && left[23] == right[23]
        && left[24] == right[24] && left[25] == right[25] && left[26] == right[26]
        && left[27] == right[27] && left[28] == right[28] && left[29] == right[29]
        && left[30] == right[30] && left[31] == right[31]
),))]
fn hash_bytes_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
    left[0] == right[0]
        && left[1] == right[1]
        && left[2] == right[2]
        && left[3] == right[3]
        && left[4] == right[4]
        && left[5] == right[5]
        && left[6] == right[6]
        && left[7] == right[7]
        && left[8] == right[8]
        && left[9] == right[9]
        && left[10] == right[10]
        && left[11] == right[11]
        && left[12] == right[12]
        && left[13] == right[13]
        && left[14] == right[14]
        && left[15] == right[15]
        && left[16] == right[16]
        && left[17] == right[17]
        && left[18] == right[18]
        && left[19] == right[19]
        && left[20] == right[20]
        && left[21] == right[21]
        && left[22] == right[22]
        && left[23] == right[23]
        && left[24] == right[24]
        && left[25] == right[25]
        && left[26] == right[26]
        && left[27] == right[27]
        && left[28] == right[28]
        && left[29] == right[29]
        && left[30] == right[30]
        && left[31] == right[31]
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (
        first_seen <= last_changed
        && ((left_hash[0] == right_hash[0] && left_hash[1] == right_hash[1]
            && left_hash[2] == right_hash[2] && left_hash[3] == right_hash[3]
            && left_hash[4] == right_hash[4] && left_hash[5] == right_hash[5]
            && left_hash[6] == right_hash[6] && left_hash[7] == right_hash[7]
            && left_hash[8] == right_hash[8] && left_hash[9] == right_hash[9]
            && left_hash[10] == right_hash[10] && left_hash[11] == right_hash[11]
            && left_hash[12] == right_hash[12] && left_hash[13] == right_hash[13]
            && left_hash[14] == right_hash[14] && left_hash[15] == right_hash[15]
            && left_hash[16] == right_hash[16] && left_hash[17] == right_hash[17]
            && left_hash[18] == right_hash[18] && left_hash[19] == right_hash[19]
            && left_hash[20] == right_hash[20] && left_hash[21] == right_hash[21]
            && left_hash[22] == right_hash[22] && left_hash[23] == right_hash[23]
            && left_hash[24] == right_hash[24] && left_hash[25] == right_hash[25]
            && left_hash[26] == right_hash[26] && left_hash[27] == right_hash[27]
            && left_hash[28] == right_hash[28] && left_hash[29] == right_hash[29]
            && left_hash[30] == right_hash[30] && left_hash[31] == right_hash[31])
            || observed_at >= last_changed)
    ),
    result.is_some() ==> result.unwrap().0 == first_seen,
    result.is_some() ==> result.unwrap().1 == if
        (left_hash[0] == right_hash[0] && left_hash[1] == right_hash[1]
            && left_hash[2] == right_hash[2] && left_hash[3] == right_hash[3]
            && left_hash[4] == right_hash[4] && left_hash[5] == right_hash[5]
            && left_hash[6] == right_hash[6] && left_hash[7] == right_hash[7]
            && left_hash[8] == right_hash[8] && left_hash[9] == right_hash[9]
            && left_hash[10] == right_hash[10] && left_hash[11] == right_hash[11]
            && left_hash[12] == right_hash[12] && left_hash[13] == right_hash[13]
            && left_hash[14] == right_hash[14] && left_hash[15] == right_hash[15]
            && left_hash[16] == right_hash[16] && left_hash[17] == right_hash[17]
            && left_hash[18] == right_hash[18] && left_hash[19] == right_hash[19]
            && left_hash[20] == right_hash[20] && left_hash[21] == right_hash[21]
            && left_hash[22] == right_hash[22] && left_hash[23] == right_hash[23]
            && left_hash[24] == right_hash[24] && left_hash[25] == right_hash[25]
            && left_hash[26] == right_hash[26] && left_hash[27] == right_hash[27]
            && left_hash[28] == right_hash[28] && left_hash[29] == right_hash[29]
            && left_hash[30] == right_hash[30] && left_hash[31] == right_hash[31])
        { last_changed } else { observed_at },
))]
pub(crate) fn updated_timestamps(
    left_hash: &[u8; 32],
    right_hash: &[u8; 32],
    first_seen: u64,
    last_changed: u64,
    observed_at: u64,
) -> Option<(u64, u64)> {
    let unchanged_hash = hash_bytes_equal(left_hash, right_hash);
    if first_seen > last_changed || (!unchanged_hash && observed_at < last_changed) {
        return None;
    }
    if unchanged_hash {
        Some((first_seen, last_changed))
    } else {
        Some((first_seen, observed_at))
    }
}
#[cfg(kani)]
mod proofs {
    use super::super::{CodecError, ObservationHistory, ResourceIdentity};
    use super::{
        account_bytes_equal, digest_admitted, hash_bytes_equal, history_admitted,
        identity_admission, resource_identity_equal, updated_timestamps,
    };

    #[kani::proof]
    #[kani::unwind(16)]
    fn bounds_and_digest_gate_are_exact() {
        let account_bytes = kani::any();
        let region = kani::any();
        let kind = kani::any();
        let id = kani::any();
        let core_valid = kani::any();
        let digest = kani::any();
        let admission = identity_admission(account_bytes, region, kind, id, core_valid);
        assert_eq!(
            admission.is_some(),
            account_bytes == 12
                && region > 0
                && region <= 64
                && kind > 0
                && kind <= 256
                && id > 0
                && id <= 4096
                && core_valid
        );
        let valid = admission.is_some();
        assert_eq!(digest_admitted(digest), digest == 32);
        kani::cover!(
            valid && account_bytes == 12 && region == 1 && kind == 1 && id == 1,
            "minimum typed identity admission"
        );
        kani::cover!(
            valid && account_bytes == 12 && region == 64 && kind == 256 && id == 4096,
            "maximum typed identity admission"
        );
        kani::cover!(
            !valid && account_bytes == 12 && region == 0 && kind == 1 && id == 1,
            "empty region"
        );
        kani::cover!(
            !valid && account_bytes == 11 && region == 1 && kind == 1 && id == 1,
            "wrong fixed account width"
        );
        kani::cover!(
            !valid && region == 1 && kind == 1 && id == 1 && !core_valid,
            "invalid core identity"
        );
        kani::cover!(!digest_admitted(digest) && digest == 31, "short digest");
        kani::cover!(!digest_admitted(digest) && digest == 33, "long digest");
    }

    #[kani::proof]
    #[kani::unwind(13)]
    fn fixed_account_byte_comparison_matches_array_identity() {
        let left: [u8; 12] = kani::any();
        let right: [u8; 12] = kani::any();
        let equal = account_bytes_equal(&left, &right);
        assert_eq!(equal, left == right);
        kani::cover!(equal, "equal fixed-width account bytes");
        kani::cover!(!equal, "different fixed-width account bytes");
        kani::cover!(left[0] != right[0] && !equal, "first account byte differs");
        kani::cover!(left[11] != right[11] && !equal, "last account byte differs");
    }

    #[kani::proof]
    #[kani::unwind(13)]
    fn resource_identity_equality_rejects_cross_account_match() {
        let left: [u8; 12] = kani::any();
        let right: [u8; 12] = kani::any();
        let equal = resource_identity_equal(&left, &right, true, true, true);
        assert_eq!(equal, left == right);
        kani::cover!(equal, "same account identities compare equal");
        kani::cover!(
            left != right && !equal,
            "different accounts reject identity equality"
        );
    }

    #[kani::proof]
    #[kani::unwind(33)]
    fn hash_comparison_matches_fixed_width_array_identity() {
        let left: [u8; 32] = kani::any();
        let right: [u8; 32] = kani::any();
        assert_eq!(hash_bytes_equal(&left, &right), left == right);
        kani::cover!(left == right, "identical hashes");
        kani::cover!(left != right, "different hashes");
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn production_resource_identity_accepts_valid_and_rejects_invalid_keys() {
        let valid = ResourceIdentity::new("123456789012", "global", "a::b::c", "x");
        assert!(valid.is_ok());
        if let Ok(identity) = valid {
            assert_eq!(identity.account(), "123456789012");
            assert_eq!(identity.region(), "global");
            assert_eq!(identity.kind(), "a::b::c");
            assert_eq!(identity.id(), "x");
        }
        let invalid = ResourceIdentity::new("notanaccount", "global", "a::b::c", "x");
        assert!(matches!(invalid, Err(CodecError::InvalidKey)));
        kani::cover!(valid.is_ok() && invalid.is_err());
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn production_resource_identity_rejects_cross_account_equality() {
        let left = ResourceIdentity::new("123456789012", "global", "a::b::c", "x");
        let right = ResourceIdentity::new("123456789013", "global", "a::b::c", "x");
        assert!(left.is_ok());
        assert!(right.is_ok());
        if let (Ok(left), Ok(right)) = (left, right) {
            assert_ne!(left, right);
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn production_observe_preserves_recorded_history_on_duplicate() {
        let identity = ResourceIdentity::new("123456789012", "global", "a::b::c", "x");
        assert!(identity.is_ok());
        let original_hash = [0x31; 32];
        let changed_hash = [0x32; 32];
        if let Ok(identity) = identity {
            let history = ObservationHistory::new(identity, &original_hash, 10, 20, "source");
            assert!(history.is_ok());
            if let Ok(history) = history {
                let duplicate = history.observe(&original_hash, 3, "duplicate-source");
                assert!(duplicate.is_ok());
                if let Ok(duplicate) = duplicate {
                    assert_eq!(duplicate.first_seen(), 10);
                    assert_eq!(duplicate.last_changed(), 20);
                }
                assert_eq!(
                    history.observe(&changed_hash, 19, "stale-change"),
                    Err(CodecError::InvalidHistory)
                );
                let changed = history.observe(&changed_hash, 21, "changed-source");
                assert!(changed.is_ok());
                if let Ok(changed) = changed {
                    assert_eq!(changed.first_seen(), 10);
                    assert_eq!(changed.last_changed(), 21);
                }
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn history_rejects_reverse_and_accepts_equal_boundary() {
        let first = kani::any();
        let last = kani::any();
        let bytes = kani::any();
        let allowed = history_admitted(first, last, bytes);
        assert_eq!(
            allowed,
            first <= last && bytes <= super::MAX_PROVENANCE_BYTES
        );
        kani::cover!(
            allowed && first == 0 && last == 0 && bytes == 0,
            "zero boundary"
        );
        kani::cover!(
            allowed && first == u64::MAX && bytes == 256,
            "maximum boundary"
        );
        kani::cover!(
            !allowed && first == 1 && last == 0 && bytes == 0,
            "reverse timestamps"
        );
        kani::cover!(
            !allowed && first == last && bytes == 257,
            "oversized provenance"
        );
    }

    #[kani::proof]
    #[kani::unwind(1)]
    fn production_hash_transition_preserves_observed_history() {
        let first = kani::any();
        let previous = kani::any();
        let observed = kani::any();
        let old_hash = [0x31; 32];
        let same_hash = [0x31; 32];
        let changed_hash = [0x32; 32];
        let unchanged = updated_timestamps(&old_hash, &same_hash, first, previous, observed);
        let changed = updated_timestamps(&old_hash, &changed_hash, first, previous, observed);
        if first > previous {
            assert!(unchanged.is_none());
            assert!(changed.is_none());
            kani::cover!(first > previous, "invalid stored history");
        } else {
            assert_eq!(unchanged, Some((first, previous)));
            kani::cover!(
                first < previous && observed < previous,
                "out-of-order duplicate preserves earliest recorded history"
            );
            if observed >= previous {
                assert_eq!(changed, Some((first, observed)));
                kani::cover!(observed == previous, "equal changed timestamp");
                kani::cover!(
                    previous.checked_add(1) == Some(observed),
                    "monotonic update"
                );
            } else {
                assert!(changed.is_none());
                kani::cover!(
                    first <= previous && observed < previous,
                    "stale changed hash"
                );
            }
        }
    }
}

pub(crate) const MAX_PROVENANCE_BYTES: usize = 256;
pub(crate) const DIGEST_BYTES: usize = 32;

#[cfg_attr(flux, flux::sig(fn(account_bytes: usize, region_bytes: usize, kind_bytes: usize, id_bytes: usize) -> bool[account_bytes == 12 && region_bytes > 0 && region_bytes <= 64 && kind_bytes > 0 && kind_bytes <= 256 && id_bytes > 0 && id_bytes <= 4096]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (account_bytes == 12 && region_bytes > 0 && region_bytes <= 64 && kind_bytes > 0 && kind_bytes <= 256 && id_bytes > 0 && id_bytes <= 4096),))]
pub(crate) fn key_admitted(
    account_bytes: usize,
    region_bytes: usize,
    kind_bytes: usize,
    id_bytes: usize,
) -> bool {
    account_bytes == 12
        && region_bytes > 0
        && region_bytes <= 64
        && kind_bytes > 0
        && kind_bytes <= 256
        && id_bytes > 0
        && id_bytes <= 4096
}

#[cfg_attr(flux, flux::sig(fn(digest_bytes: usize) -> bool[digest_bytes == 32]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (digest_bytes == 32),))]
pub(crate) fn digest_admitted(digest_bytes: usize) -> bool {
    digest_bytes == DIGEST_BYTES
}

#[cfg_attr(flux, flux::sig(fn(first_seen: u64, last_changed: u64, provenance_bytes: usize) -> bool[first_seen <= last_changed && provenance_bytes <= 256]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (first_seen <= last_changed && provenance_bytes <= MAX_PROVENANCE_BYTES),))]
pub(crate) fn history_admitted(first_seen: u64, last_changed: u64, provenance_bytes: usize) -> bool {
    first_seen <= last_changed && provenance_bytes <= MAX_PROVENANCE_BYTES
}

pub(crate) fn updated_timestamps(
    prior_hash: &[u8; DIGEST_BYTES],
    next_hash: &[u8; DIGEST_BYTES],
    first_seen: u64,
    last_changed: u64,
    observed_at: u64,
) -> Option<(u64, u64)> {
    if first_seen > last_changed {
        return None;
    }
    if prior_hash == next_hash {
        Some((first_seen, last_changed))
    } else if observed_at >= last_changed {
        Some((first_seen, observed_at))
    } else {
        None
    }
}

#[cfg(kani)]
mod proofs {
    use super::{digest_admitted, history_admitted, key_admitted, updated_timestamps};

    #[kani::proof]
    #[kani::unwind(16)]
    fn bounds_and_digest_gate_are_exact() {
        let account = kani::any();
        let region = kani::any();
        let kind = kani::any();
        let id = kani::any();
        let digest = kani::any();
        kani::assert!(key_admitted(account, region, kind, id) ==
            (account == 12 && region > 0 && region <= 64 && kind > 0 && kind <= 256 && id > 0 && id <= 4096));
        kani::assert!(digest_admitted(digest) == (digest == 32));
        kani::cover!(key_admitted(12, 1, 1, 1), "minimum accepted key bounds");
        kani::cover!(key_admitted(12, 64, 256, 4096), "maximum accepted key bounds");
        kani::cover!(!key_admitted(11, 1, 1, 1), "invalid account length");
        kani::cover!(!key_admitted(12, 0, 1, 1), "empty region");
        kani::cover!(!digest_admitted(31), "short digest");
        kani::cover!(!digest_admitted(33), "long digest");
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn history_rejects_reverse_and_accepts_equal_boundary() {
        let first = kani::any();
        let last = kani::any();
        let bytes = kani::any();
        kani::assert!(history_admitted(first, last, bytes) ==
            (first <= last && bytes <= super::MAX_PROVENANCE_BYTES));
        kani::cover!(history_admitted(0, 0, 0), "equal zero boundary");
        kani::cover!(history_admitted(u64::MAX, u64::MAX, 256), "maximum timestamp and provenance");
        kani::cover!(!history_admitted(1, 0, 0), "reverse timestamps");
        kani::cover!(!history_admitted(0, 0, 257), "oversized provenance");
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn unchanged_hash_preserves_prior_timestamps_and_changed_hash_is_monotonic() {
        let hash = [kani::any(); 32];
        let first = kani::any();
        let changed = kani::any();
        let observed = kani::any();
        if first <= changed {
            kani::assert!(updated_timestamps(&hash, &hash, first, changed, observed) == Some((first, changed)));
            kani::cover!(first == 0 && changed == 0 && observed == 0, "zero timestamp");
            kani::cover!(first == u64::MAX && changed == u64::MAX && observed == u64::MAX, "max timestamp");
            kani::cover!(first < changed && observed < first, "stale unchanged observation");
        } else {
            kani::assert!(updated_timestamps(&hash, &hash, first, changed, observed).is_none());
            kani::cover!(first > changed, "invalid prior timestamps");
        }
        let next_hash = [kani::any(); 32];
        if first <= changed && observed >= changed {
            kani::assert!(updated_timestamps(&hash, &next_hash, first, changed, observed) == Some((first, observed)));
            kani::cover!(first < changed && observed == changed, "adjacent timestamp");
        } else {
            kani::assert!(updated_timestamps(&hash, &next_hash, first, changed, observed).is_none());
            kani::cover!(first <= changed && observed < changed, "stale changed observation");
        }
    }
}

//! ID-specific evidence gates shared by the WS304 classifier and Flux proofs.
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Cold-IA gates after storage-class and age eligibility are established.
/// Quantities are whole GiB; the policy value is legacy USD hundredths/month.
/// Reason 5 is valid-but-unpriced evidence because no scoped quote exists.
#[cfg_attr(flux, flux::sig(fn(quantity_present: bool, gib: i128, threshold_hundredths_month: i128) -> u8{reason: (!quantity_present ==> reason == 4) && (quantity_present && gib < 0 ==> reason == 1) && (quantity_present && 0 <= gib && threshold_hundredths_month < 0 ==> reason == 3) && (quantity_present && 0 <= gib && 0 <= threshold_hundredths_month ==> reason == 5)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!quantity_present ==> result == 4)
    && (quantity_present && gib < 0 ==> result == 1)
    && (quantity_present && 0 <= gib && threshold_hundredths_month < 0 ==> result == 3)
    && (quantity_present && 0 <= gib && 0 <= threshold_hundredths_month ==> result == 5),
))]
pub(super) fn cold_ia_reason(
    quantity_present: bool,
    gib: i128,
    threshold_hundredths_month: i128,
) -> u8 {
    if !quantity_present {
        4
    } else if gib < 0 {
        1
    } else if threshold_hundredths_month < 0 {
        3
    } else {
        5
    }
}

/// Archive gates after storage-class and age eligibility are established.
/// Retrieval and policy values are legacy USD hundredths/month. Reason 5 is
/// valid-but-unpriced evidence because no scoped quote exists.
#[cfg_attr(flux, flux::sig(fn(quantity_present: bool, gib: i128, retrieval_present: bool, retrieval_hundredths_month: i128, threshold_hundredths_month: i128) -> u8{reason: (!quantity_present ==> reason == 4) && (quantity_present && gib < 0 ==> reason == 1) && (quantity_present && 0 <= gib && !retrieval_present ==> reason == 7) && (quantity_present && 0 <= gib && retrieval_present && retrieval_hundredths_month < 0 ==> reason == 1) && (quantity_present && 0 <= gib && retrieval_present && 0 <= retrieval_hundredths_month && threshold_hundredths_month < 0 ==> reason == 3) && (quantity_present && 0 <= gib && retrieval_present && 0 <= retrieval_hundredths_month && 0 <= threshold_hundredths_month ==> reason == 5)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!quantity_present ==> result == 4)
    && (quantity_present && gib < 0 ==> result == 1)
    && (quantity_present && 0 <= gib && !retrieval_present ==> result == 7)
    && (quantity_present && 0 <= gib && retrieval_present && retrieval_hundredths_month < 0 ==> result == 1)
    && (quantity_present && 0 <= gib && retrieval_present && 0 <= retrieval_hundredths_month && threshold_hundredths_month < 0 ==> result == 3)
    && (quantity_present && 0 <= gib && retrieval_present && 0 <= retrieval_hundredths_month && 0 <= threshold_hundredths_month ==> result == 5),
))]
pub(super) fn archive_reason(
    quantity_present: bool,
    gib: i128,
    retrieval_present: bool,
    retrieval_hundredths_month: i128,
    threshold_hundredths_month: i128,
) -> u8 {
    if !quantity_present {
        4
    } else if gib < 0 {
        1
    } else if !retrieval_present {
        7
    } else if retrieval_hundredths_month < 0 {
        1
    } else if threshold_hundredths_month < 0 {
        3
    } else {
        5
    }
}

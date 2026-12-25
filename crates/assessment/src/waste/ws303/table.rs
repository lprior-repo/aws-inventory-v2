//! ws303 test table: resolved and malformed rate fixtures shared by the
//! cargo-native test module. Values are stable pricing examples, not live
//! AWS rates.

use super::Rates;

/// Resolved positive per-GiB-month rates for both checks:
/// noncurrent @10, STANDARD @23, cold class @13.
pub(crate) fn rates() -> Rates {
    Rates {
        noncurrent_per_gib_month: Some(10),
        standard_per_gib_month: Some(23),
        cold_per_gib_month: Some(13),
        authoritative_s3_scope: true,
    }
}

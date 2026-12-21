//! Scalar policy decisions shared by the S3 classifier and its Flux witnesses.

#[cfg_attr(flux, flux::sig(fn(age_ms: i128, ttl_ms: i128) -> bool[age_ms > ttl_ms]))]
pub(super) fn expiry_exceeds_retention(age_ms: i128, ttl_ms: i128) -> bool {
    age_ms > ttl_ms
}

#[cfg_attr(flux, flux::sig(
    fn(
        age_ms: i128,
        ttl_ms: Option<i128[@ttl]>[@has_ttl]
    ) -> Option<bool[age_ms > ttl]>[has_ttl]
))]
pub(super) fn expiry_decision(age_ms: i128, ttl_ms: Option<i128>) -> Option<bool> {
    match ttl_ms {
        Some(ttl) => Some(expiry_exceeds_retention(age_ms, ttl)),
        None => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(replica_rate: Option<i128>, source_rate: Option<i128>) -> bool[replica_rate.is_some() && source_rate.is_some()]))]
pub(super) fn replica_rates_present(replica_rate: Option<i128>, source_rate: Option<i128>) -> bool {
    replica_rate.is_some() && source_rate.is_some()
}

#[cfg_attr(flux, flux::sig(fn(replica_rate: Option<i128>, source_rate: Option<i128>) -> Option<(i128, i128)>))]
pub(super) fn pair_rates(
    replica_rate: Option<i128>,
    source_rate: Option<i128>,
) -> Option<(i128, i128)> {
    if !replica_rates_present(replica_rate, source_rate) {
        return None;
    }
    match (replica_rate, source_rate) {
        (Some(replica), Some(source)) => Some((replica, source)),
        _ => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(replica_rate: i128, source_rate: i128) -> bool[replica_rate >= 0 && source_rate >= 0]))]
pub(super) fn replica_rates_admissible(replica_rate: i128, source_rate: i128) -> bool {
    replica_rate >= 0 && source_rate >= 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(premium: i128, threshold: i128) -> bool[premium > 0 && premium >= threshold])
)]
pub(super) fn premium_meets_threshold(premium: i128, threshold: i128) -> bool {
    premium > 0 && premium >= threshold
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
pub(super) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[
        i128::MIN <= left - right && left - right <= i128::MAX
    ])
)]
pub(super) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(gib: i128, replica_rate: i128, source_rate: i128) -> Option<i128[gib * replica_rate - gib * source_rate]>[
        i128::MIN <= gib * replica_rate && gib * replica_rate <= i128::MAX
            && i128::MIN <= gib * source_rate && gib * source_rate <= i128::MAX
            && i128::MIN <= gib * replica_rate - gib * source_rate
            && gib * replica_rate - gib * source_rate <= i128::MAX
    ])
)]
pub(super) fn replica_premium(gib: i128, replica_rate: i128, source_rate: i128) -> Option<i128> {
    let replica_cost = checked_product(gib, replica_rate)?;
    let source_cost = checked_product(gib, source_rate)?;
    checked_difference(replica_cost, source_cost)
}

pub(super) const USD_MICROS_PER_DOLLAR: u64 = 1_000_000;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(dollars: u64) -> Option<u64[dollars * USD_MICROS_PER_DOLLAR]>[
            dollars <= u64::MAX / USD_MICROS_PER_DOLLAR
        ]
    )
)]
pub(super) fn whole_usd_to_micros(dollars: u64) -> Option<u64> {
    if dollars <= u64::MAX / USD_MICROS_PER_DOLLAR {
        Some(dollars * USD_MICROS_PER_DOLLAR)
    } else {
        None
    }
}

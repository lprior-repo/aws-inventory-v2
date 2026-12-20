#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supported => ensures
    supported == ((engine == 1 || engine == 2) && (deployment == 3 || deployment == 4)
        || (engine == 3 || engine == 4) && (deployment == 1 || deployment == 2 || deployment == 4)
        || (engine >= 5 && engine <= 7 && (deployment == 1 || deployment == 2))),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(engine: u8, deployment: u8) -> bool[
        (engine == 1 || engine == 2) && (deployment == 3 || deployment == 4)
        || (engine == 3 || engine == 4) && (deployment == 1 || deployment == 2 || deployment == 4)
        || (engine >= 5 && engine <= 7) && (deployment == 1 || deployment == 2)])
)]
pub(crate) fn tier_supported(engine: u8, deployment: u8) -> bool {
    matches!(
        (engine, deployment),
        (1 | 2, 3 | 4) | (3 | 4, 1 | 2 | 4) | (5..=7, 1 | 2)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    seconds < 0 ==> result.is_none(),
    seconds == 0 ==> result == Some(0i128),
    seconds == 1800 ==> result == Some(5_000_000_000i128),
    seconds == 3600 ==> result == Some(10_000_000_000i128),
    seconds == 1799 ==> result.is_none(),
))]
#[cfg_attr(flux, flux::sig(fn(seconds: i128) -> Option<i128{v:
    v >= 0 && v * 3600 == seconds * 10000000000
}>))]
pub(crate) fn instance_hours_scaled(seconds: i128) -> Option<i128> {
    if seconds < 0 {
        return None;
    }
    let scaled_seconds = checked_product(seconds, 10_000_000_000)?;
    let quotient = scaled_seconds / 3_600;
    let recomposed = checked_product(quotient, 3_600)?;
    let contract_numerator = checked_product(seconds, 10_000_000_000)?;
    if quotient < 0 {
        return None;
    }
    if recomposed != scaled_seconds {
        return None;
    }
    if recomposed != contract_numerator {
        return None;
    }
    Some(quotient)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!(((engine == 1 || engine == 2) && (deployment == 3 || deployment == 4))
        || ((engine == 3 || engine == 4) && (deployment == 1 || deployment == 2 || deployment == 4))
        || ((engine >= 5 && engine <= 7) && (deployment == 1 || deployment == 2)))
        || cores <= 0) && seconds > 0 ==> result.is_none(),
    seconds < 0 ==> result.is_none(),
    seconds == 0 ==> result == Some(0i128),
    (engine == 3 && deployment == 1 && cores == 2 && seconds == 1800)
        ==> result == Some(10_000_000_000i128),
    (engine == 3 && deployment == 1 && cores == 2 && seconds == 3600)
        ==> result == Some(20_000_000_000i128),
    (engine == 3 && deployment == 1 && cores == 2 && seconds == 1799)
        ==> result.is_none(),
))]
#[cfg_attr(flux, flux::sig(fn(engine: u8, deployment: u8, cores: i128, seconds: i128) -> Option<i128{v:
    v >= 0 && v * 3600 == seconds * cores * 10000000000
}>))]
pub(crate) fn vcpu_hours_scaled(
    engine: u8,
    deployment: u8,
    cores: i128,
    seconds: i128,
) -> Option<i128> {
    if seconds < 0 {
        return None;
    }
    if seconds == 0 {
        return Some(0);
    }
    if !tier_supported(engine, deployment) || cores <= 0 {
        return None;
    }
    let scaled_seconds = checked_product(seconds, 10_000_000_000)?;
    let numerator = checked_product(scaled_seconds, cores)?;
    let quotient = numerator / 3_600;
    let recomposed = checked_product(quotient, 3_600)?;
    let core_seconds = checked_product(seconds, cores)?;
    let contract_numerator = checked_product(core_seconds, 10_000_000_000)?;
    if quotient < 0 {
        return None;
    }
    if recomposed != numerator {
        return None;
    }
    if recomposed != contract_numerator {
        return None;
    }
    Some(quotient)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    seconds < 0 ==> result.is_none(),
    seconds == 0 ==> result == Some(0i128),
    (basis_marker != 1 && seconds == 1800) ==> result == Some(5_000_000_000i128),
    (basis_marker == 1 && engine == 3 && deployment == 1 && cores == 2 && seconds == 1800)
        ==> result == Some(10_000_000_000i128),
    (basis_marker != 1 && seconds == 3600) ==> result == Some(10_000_000_000i128),
    (basis_marker != 1 && seconds == 1799) ==> result.is_none(),
    (basis_marker == 1
        && (!(((engine == 1 || engine == 2) && (deployment == 3 || deployment == 4))
            || ((engine == 3 || engine == 4)
                && (deployment == 1 || deployment == 2 || deployment == 4))
            || ((engine >= 5 && engine <= 7) && (deployment == 1 || deployment == 2)))
            || cores <= 0)
        && seconds > 0) ==> result.is_none(),
))]
#[cfg_attr(flux, flux::sig(fn(basis_marker: u8, engine: u8, deployment: u8, cores: i128, seconds: i128) -> Option<i128{v:
    v >= 0 && ((basis_marker != 1 && v * 3600 == seconds * 10000000000)
        || (basis_marker == 1 && v * 3600 == seconds * cores * 10000000000))
}>))]
pub(crate) fn usage_hours_scaled(
    basis_marker: u8,
    engine: u8,
    deployment: u8,
    cores: i128,
    seconds: i128,
) -> Option<i128> {
    if basis_marker == 1 {
        vcpu_hours_scaled(engine, deployment, cores, seconds)
    } else {
        instance_hours_scaled(seconds)
    }
}

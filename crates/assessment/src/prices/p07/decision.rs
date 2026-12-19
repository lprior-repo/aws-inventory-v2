#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supported => ensures
    supported == ((engine == 1 || engine == 2) && (deployment == 3 || deployment == 4)
        || (engine == 3 || engine == 4) && (deployment == 1 || deployment == 2 || deployment == 4)
        || (engine >= 5 && engine <= 7 && (deployment == 1 || deployment == 2))),
))]
pub(crate) fn tier_supported(engine: u8, deployment: u8) -> bool {
    matches!(
        (engine, deployment),
        (1 | 2, 3 | 4) | (3 | 4, 1 | 2 | 4) | (5..=7, 1 | 2)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    seconds < 0 ==> result.is_none(),
    seconds == 0 ==> result == Some(0i128),
    seconds == 1800 ==> result == Some(5_000_000_000i128),
))]
pub(crate) fn instance_hours_scaled(seconds: i128) -> Option<i128> {
    if seconds < 0 {
        return None;
    }
    let scaled_seconds = seconds.checked_mul(10_000_000_000)?;
    if scaled_seconds % 3_600 != 0 {
        return None;
    }
    Some(scaled_seconds / 3_600)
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
))]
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
    let scaled_seconds = seconds.checked_mul(10_000_000_000)?;
    let numerator = scaled_seconds.checked_mul(cores)?;
    if numerator % 3_600 != 0 {
        return None;
    }
    Some(numerator / 3_600)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    seconds < 0 ==> result.is_none(),
    seconds == 0 ==> result == Some(0i128),
    (basis_marker != 1 && seconds == 1800) ==> result == Some(5_000_000_000i128),
    (basis_marker == 1 && engine == 3 && deployment == 1 && cores == 2 && seconds == 1800)
        ==> result == Some(10_000_000_000i128),
    (basis_marker == 1
        && (!(((engine == 1 || engine == 2) && (deployment == 3 || deployment == 4))
            || ((engine == 3 || engine == 4)
                && (deployment == 1 || deployment == 2 || deployment == 4))
            || ((engine >= 5 && engine <= 7) && (deployment == 1 || deployment == 2)))
            || cores <= 0)
        && seconds > 0) ==> result.is_none(),
))]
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

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(major_is_one: bool, minor_digits: usize, canonical_minor: Option<u16>) -> Option<u16>)
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (if major_is_one && 0 < minor_digits && minor_digits <= 5 {
            canonical_minor
        } else {
            None
        }),
    )
)]
pub(crate) fn admit_version(
    major_is_one: bool,
    minor_digits: usize,
    canonical_minor: Option<u16>,
) -> Option<u16> {
    if major_is_one && 0 < minor_digits && minor_digits <= 5 {
        canonical_minor
    } else {
        None
    }
}

#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        (admitted is Ok) == (version is Ok && standard is Ok && match extended {
            None => true,
            Some(parsed) => parsed is Ok,
        }),
        match admitted {
            Ok((minor, standard_date, extended_date)) =>
                version == Ok(minor) && standard == Ok(standard_date) &&
                match extended_date {
                    None => extended is None,
                    Some(date) => extended == Some(Ok(date)),
                },
            Err(_) => true,
        },
    )
)]
pub(crate) fn admit_milestone<S, X, E>(
    version: Result<u16, E>,
    standard: Result<S, E>,
    extended: Option<Result<X, E>>,
) -> Result<(u16, S, Option<X>), E> {
    let minor = version?;
    let standard_date = standard?;
    let extended_date = match extended {
        None => None,
        Some(Ok(date)) => Some(date),
        Some(Err(error)) => return Err(error),
    };
    Ok((minor, standard_date, extended_date))
}

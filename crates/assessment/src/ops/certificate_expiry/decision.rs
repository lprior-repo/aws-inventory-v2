#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Expiry<T> {
    Known(T),
    Unknown,
}

#[cfg_attr(flux, flux::sig(fn(length: usize, maximum: usize) -> bool[0 < length && length <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (0 < length && length <= maximum),
))]
pub fn admitted_length(length: usize, maximum: usize) -> bool {
    length != 0 && length <= maximum
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match parsed {
        None => Ok(Expiry::Unknown),
        Some(Ok(instant)) => Ok(Expiry::Known(instant)),
        Some(Err(error)) => Err(error),
    },
))]
pub fn resolve<T, E>(parsed: Option<Result<T, E>>) -> Result<Expiry<T>, E> {
    match parsed {
        None => Ok(Expiry::Unknown),
        Some(Ok(instant)) => Ok(Expiry::Known(instant)),
        Some(Err(error)) => Err(error),
    }
}

#[cfg(kani)]
mod verification {
    use super::{Expiry, resolve};

    #[kani::proof]
    fn expiry_preserves_value_or_rejection() {
        let parsed: Option<Result<u64, u8>> = kani::any();
        let expiry = resolve(parsed);
        kani::cover!(matches!(expiry, Ok(Expiry::Unknown)));
        kani::cover!(matches!(expiry, Ok(Expiry::Known(_))));
        kani::cover!(expiry.is_err());
        match expiry {
            Ok(Expiry::Unknown) => assert!(parsed.is_none()),
            Ok(Expiry::Known(value)) => assert_eq!(parsed, Some(Ok(value))),
            Err(error) => assert_eq!(parsed, Some(Err(error))),
        }
    }
}

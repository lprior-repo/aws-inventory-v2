#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub(crate) enum Decision {
    #[cfg_attr(flux, flux::variant(Decision[0]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(Decision[1]))]
    Known,
    #[cfg_attr(flux, flux::variant(Decision[2]))]
    Undefined,
}

#[cfg_attr(flux, flux::sig(fn(usage_known: bool, limit: u128, fresh: bool) -> Decision[
    if !usage_known || !fresh { 0 } else if limit == 0 { 2 } else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !usage_known || !fresh {
        Decision::Unknown
    } else if limit == 0 {
        Decision::Undefined
    } else {
        Decision::Known
    },
    result == Decision::Known ==> usage_known && fresh && limit > 0,
    (!usage_known || !fresh) ==> result == Decision::Unknown,
    usage_known && fresh && limit == 0 ==> result == Decision::Undefined,
))]
pub(crate) fn classify(usage_known: bool, limit: u128, fresh: bool) -> Decision {
    if !usage_known || !fresh {
        return Decision::Unknown;
    }
    if limit == 0 {
        return Decision::Undefined;
    }
    Decision::Known
}

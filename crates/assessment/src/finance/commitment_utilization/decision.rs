#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(committed: int, utilized: int, unused: int))]
#[cfg_attr(flux, flux::invariant(0 < committed))]
#[cfg_attr(flux, flux::invariant(0 <= utilized && utilized <= committed))]
#[cfg_attr(flux, flux::invariant(unused == committed - utilized))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ExactAmounts {
    #[cfg_attr(flux, flux::field(i128[committed]))]
    pub(super) committed: i128,
    #[cfg_attr(flux, flux::field(i128[utilized]))]
    pub(super) utilized: i128,
    #[cfg_attr(flux, flux::field(i128[unused]))]
    pub(super) unused: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(committed: int, utilized: int))]
#[cfg_attr(flux, flux::invariant(0 <= committed && 0 <= utilized && utilized <= committed))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PartialAmounts {
    #[cfg_attr(flux, flux::field(i128[committed]))]
    pub(super) observed_committed: i128,
    #[cfg_attr(flux, flux::field(i128[utilized]))]
    pub(super) observed_utilized: i128,
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn partial_amounts_spec(
        charge: i128,
        committed: i128,
        utilized: i128,
    ) -> Option<PartialAmounts> {
        if 0 < charge && 0 <= committed
            && 0 <= utilized && utilized <= committed && utilized <= charge {
            Some(PartialAmounts {
                observed_committed: committed,
                observed_utilized: utilized,
            })
        } else {
            None
        }
    }

    pub closed spec fn exact_amounts_spec(
        charge: i128,
        committed: i128,
        utilized: i128,
        complete: bool,
    ) -> Option<ExactAmounts> {
        if complete && charge == committed && 0 < committed
            && 0 <= utilized && utilized <= committed {
            Some(ExactAmounts {
                committed,
                utilized,
                unused: (committed - utilized) as i128,
            })
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(charge: i128, committed: i128, utilized: i128) -> Option<PartialAmounts[committed, utilized]>[0 < charge && 0 <= committed && 0 <= utilized && utilized <= committed && utilized <= charge]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == partial_amounts_spec(charge, committed, utilized),
    result.is_some() == (0 < charge && 0 <= committed
        && 0 <= utilized && utilized <= committed && utilized <= charge),
    result.is_some() ==> result.unwrap().observed_committed == committed,
    result.is_some() ==> result.unwrap().observed_utilized == utilized,
))]
pub(super) fn partial_amounts(
    charge: i128,
    committed: i128,
    utilized: i128,
) -> Option<PartialAmounts> {
    if charge <= 0 || committed < 0 || utilized < 0 || utilized > committed || utilized > charge {
        return None;
    }
    Some(PartialAmounts {
        observed_committed: committed,
        observed_utilized: utilized,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(charge: i128, committed: i128, utilized: i128, complete: bool) -> Option<ExactAmounts[committed, utilized, committed - utilized]>[complete && charge == committed && 0 < committed && 0 <= utilized && utilized <= committed]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == exact_amounts_spec(charge, committed, utilized, complete),
    result.is_some() == (complete && charge == committed && 0 < committed
        && 0 <= utilized && utilized <= committed),
    result.is_some() ==> result.unwrap().committed == committed,
    result.is_some() ==> result.unwrap().utilized == utilized,
    result.is_some() ==> result.unwrap().unused as int
        == committed as int - utilized as int,
    result.is_some() ==> result.unwrap().utilized as int
        + result.unwrap().unused as int == committed as int,
))]
pub(super) fn exact_amounts(
    charge: i128,
    committed: i128,
    utilized: i128,
    complete: bool,
) -> Option<ExactAmounts> {
    if !complete || charge != committed || committed <= 0 || utilized < 0 || utilized > committed {
        return None;
    }
    let unused = committed.checked_sub(utilized)?;
    Some(ExactAmounts {
        committed,
        utilized,
        unused,
    })
}

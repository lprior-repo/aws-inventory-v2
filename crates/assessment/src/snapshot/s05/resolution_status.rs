#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum ResolutionStatus {
    Unresolved,
    UnverifiedClaim,
    VerifiedResolved,
    VerifiedAmbiguous,
}

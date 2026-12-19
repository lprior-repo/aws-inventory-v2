#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! edge_type {
    ($($item:tt)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! edge_type {
    ($($item:tt)*) => { verus! { $($item)* } };
}

edge_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub enum ScopeState {
        #[cfg_attr(flux, flux::variant(ScopeState[0]))]
        Complete,
        #[cfg_attr(flux, flux::variant(ScopeState[1]))]
        Incomplete,
        #[cfg_attr(flux, flux::variant(ScopeState[2]))]
        Missing,
    }
}

edge_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ReferenceState {
        Complete,
        Ambiguous,
        Unresolved,
        UnverifiedClaim,
    }
}
edge_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub enum NeighborhoodDecision {
        #[cfg_attr(flux, flux::variant(NeighborhoodDecision[0]))]
        ReferenceClaimsObserved,
        #[cfg_attr(flux, flux::variant(NeighborhoodDecision[1]))]
        Isolated,
        #[cfg_attr(flux, flux::variant(NeighborhoodDecision[2]))]
        Indeterminate,
    }
}

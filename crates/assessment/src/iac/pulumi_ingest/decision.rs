#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryDecision {
    #[cfg_attr(flux, flux::variant(DeliveryDecision[0]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(DeliveryDecision[1]))]
    Failed,
    #[cfg_attr(flux, flux::variant(DeliveryDecision[2]))]
    Partial,
    #[cfg_attr(flux, flux::variant(DeliveryDecision[3]))]
    Complete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    supplied: bool,
    read_succeeded: bool,
    parse_succeeded: bool,
    inventory_complete: bool,
) -> DeliveryDecision[if !supplied {
    0
} else if !read_succeeded || !parse_succeeded {
    1
} else if inventory_complete {
    3
} else {
    2
}]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !supplied {
        DeliveryDecision::Unobserved
    } else if !read_succeeded || !parse_succeeded {
        DeliveryDecision::Failed
    } else if inventory_complete {
        DeliveryDecision::Complete
    } else {
        DeliveryDecision::Partial
    },
    matches!(result, DeliveryDecision::Complete) ==> (supplied && read_succeeded && parse_succeeded && inventory_complete),
    matches!(result, DeliveryDecision::Failed) ==> (supplied && (!read_succeeded || !parse_succeeded)),
    matches!(result, DeliveryDecision::Unobserved) ==> !supplied,
    matches!(result, DeliveryDecision::Partial) ==> (supplied && read_succeeded && parse_succeeded && !inventory_complete),
))]
pub fn classify_delivery(
    supplied: bool,
    read_succeeded: bool,
    parse_succeeded: bool,
    inventory_complete: bool,
) -> DeliveryDecision {
    if !supplied {
        DeliveryDecision::Unobserved
    } else if !read_succeeded || !parse_succeeded {
        DeliveryDecision::Failed
    } else if inventory_complete {
        DeliveryDecision::Complete
    } else {
        DeliveryDecision::Partial
    }
}

#[cfg_attr(flux, flux::sig(fn(DeliveryDecision[@code]) -> bool[code == 2 || code == 3]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == true) == ((decision == DeliveryDecision::Complete) || (decision == DeliveryDecision::Partial)),
    result == (decision == DeliveryDecision::Complete || decision == DeliveryDecision::Partial),
))]
pub fn publishes_export(decision: DeliveryDecision) -> bool {
    match decision {
        DeliveryDecision::Complete | DeliveryDecision::Partial => true,
        DeliveryDecision::Unobserved | DeliveryDecision::Failed => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(DeliveryDecision[@code]) -> bool[code == 3]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == true) == (decision == DeliveryDecision::Complete),
    result == (decision == DeliveryDecision::Complete),
))]
pub fn has_complete_coverage(decision: DeliveryDecision) -> bool {
    match decision {
        DeliveryDecision::Complete => true,
        DeliveryDecision::Unobserved | DeliveryDecision::Failed | DeliveryDecision::Partial => {
            false
        }
    }
}

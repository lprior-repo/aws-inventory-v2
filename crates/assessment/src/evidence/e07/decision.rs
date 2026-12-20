#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn evidence_complete_spec(unknown_scopes: usize, rule_skips: usize) -> bool {
        unknown_scopes == 0 && rule_skips == 0
    }

    pub open spec fn publishable_spec(
        rule_complete: bool,
        opportunity_verified: bool,
        eligible: bool,
        rule_covered: bool,
    ) -> bool {
        rule_complete && opportunity_verified && eligible && rule_covered
    }

    pub open spec fn positive_amount_spec(amount: i128) -> bool {
        amount > 0
    }

    pub open spec fn executive_precedes_spec(amount_left: i128, amount_right: i128) -> bool {
        amount_left > amount_right
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(evidence_complete_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == (unknown_scopes == 0 && rule_skips == 0),
    )
)]
pub(crate) fn evidence_complete(unknown_scopes: usize, rule_skips: usize) -> bool {
    unknown_scopes == 0 && rule_skips == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(publishable_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == (rule_complete && opportunity_verified && eligible && rule_covered),
    )
)]
pub(crate) fn publishable(
    rule_complete: bool,
    opportunity_verified: bool,
    eligible: bool,
    rule_covered: bool,
) -> bool {
    rule_complete && opportunity_verified && eligible && rule_covered
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(positive_amount_spec))]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == (amount > 0),
    )
)]
pub(crate) fn positive_amount(amount: i128) -> bool {
    amount > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == executive_precedes_spec(amount_left, amount_right),
    )
)]
pub(crate) fn executive_precedes(amount_left: i128, amount_right: i128) -> bool {
    amount_left > amount_right
}

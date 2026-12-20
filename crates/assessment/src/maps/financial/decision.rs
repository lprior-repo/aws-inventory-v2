#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinancialAvailability {
    Available,
    Unavailable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    #[cfg_attr(not(inventory_verus), error("CUR amount is missing"))]
    Missing,
    #[cfg_attr(not(inventory_verus), error("CUR amount is invalid"))]
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmountInput {
    Missing,
    Invalid,
    Valid(i128),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinancialClass {
    Attributed,
    Unattributed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurLineAttribution {
    Matched,
    Unresolved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match attribution {
        CurLineAttribution::Matched => FinancialClass::Attributed,
        CurLineAttribution::Unresolved => FinancialClass::Unattributed,
    },
))]
pub(crate) const fn class_for_attribution(attribution: CurLineAttribution) -> FinancialClass {
    match attribution {
        CurLineAttribution::Matched => FinancialClass::Attributed,
        CurLineAttribution::Unresolved => FinancialClass::Unattributed,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FinancialDelta {
    pub(crate) attributed: i128,
    pub(crate) unattributed: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if line_count == 0 {
        FinancialAvailability::Unavailable
    } else {
        FinancialAvailability::Available
    },
))]
pub(crate) const fn availability(line_count: usize) -> FinancialAvailability {
    if line_count == 0 {
        FinancialAvailability::Unavailable
    } else {
        FinancialAvailability::Available
    }
}

/// A valid line changes exactly one side of the financial topology.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(delta => ensures
    match class {
        FinancialClass::Attributed =>
            delta.attributed == amount && delta.unattributed == 0,
        FinancialClass::Unattributed =>
            delta.attributed == 0 && delta.unattributed == amount,
    },
))]
pub(crate) const fn valid_delta(amount: i128, class: FinancialClass) -> FinancialDelta {
    match class {
        FinancialClass::Attributed => FinancialDelta {
            attributed: amount,
            unattributed: 0,
        },
        FinancialClass::Unattributed => FinancialDelta {
            attributed: 0,
            unattributed: amount,
        },
    }
}

/// The single pure classification shared by production projection, rejected
/// amount errors, and the proof of the accepted transformation. Missing and
/// invalid amounts never become zero spend.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match input {
        AmountInput::Missing => result == Err(AmountError::Missing),
        AmountInput::Invalid => result == Err(AmountError::Invalid),
        AmountInput::Valid(amount) => match class {
            FinancialClass::Attributed => result == Ok(FinancialDelta {
                attributed: amount,
                unattributed: 0,
            }),
            FinancialClass::Unattributed => result == Ok(FinancialDelta {
                attributed: 0,
                unattributed: amount,
            }),
        },
    },
))]
pub(crate) const fn classify_amount(
    input: AmountInput,
    class: FinancialClass,
) -> Result<FinancialDelta, AmountError> {
    let amount = match input {
        AmountInput::Missing => return Err(AmountError::Missing),
        AmountInput::Invalid => return Err(AmountError::Invalid),
        AmountInput::Valid(amount) => amount,
    };
    Ok(valid_delta(amount, class))
}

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
#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(not(any(inventory_verus, flux)), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    #[cfg_attr(not(inventory_verus), error("CUR amount is missing"))]
    #[cfg_attr(flux, flux::variant(AmountError[0]))]
    #[cfg_attr(not(any(inventory_verus, flux)), error("CUR amount is missing"))]
    Missing,
    #[cfg_attr(not(inventory_verus), error("CUR amount is invalid"))]
    #[cfg_attr(flux, flux::variant(AmountError[1]))]
    #[cfg_attr(not(any(inventory_verus, flux)), error("CUR amount is invalid"))]
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmountInput {
    #[cfg_attr(flux, flux::variant(AmountInput[0, 0]))]
    Missing,
    #[cfg_attr(flux, flux::variant(AmountInput[1, 0]))]
    Invalid,
    #[cfg_attr(flux, flux::variant((i128) -> AmountInput[2, amount]))]
    Valid(i128),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinancialClass {
    #[cfg_attr(flux, flux::variant(FinancialClass[0]))]
    Attributed,
    #[cfg_attr(flux, flux::variant(FinancialClass[1]))]
    Unattributed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurLineAttribution {
    #[cfg_attr(flux, flux::variant(CurLineAttribution[0]))]
    Matched,
    #[cfg_attr(flux, flux::variant(CurLineAttribution[1]))]
    Unresolved,
}

#[cfg_attr(flux, flux::sig(fn(CurLineAttribution[@code]) -> FinancialClass[code]))]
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
#[cfg_attr(flux, flux::refined_by(attributed: int, unattributed: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FinancialDelta {
    #[cfg_attr(flux, flux::field(i128[attributed]))]
    pub(crate) attributed: i128,
    #[cfg_attr(flux, flux::field(i128[unattributed]))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(amount: i128, FinancialClass[@class]) -> FinancialDelta[if class == 0 { amount } else { 0 }, if class == 1 { amount } else { 0 }]))]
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
#[cfg_attr(flux, flux::sig(fn(
    AmountInput[@kind, @amount],
    FinancialClass[@class],
) -> Result<
    FinancialDelta[if class == 0 { amount } else { 0 }, if class == 1 { amount } else { 0 }],
    AmountError[if kind == 0 { 0 } else { 1 }],
>[kind == 2]))]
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

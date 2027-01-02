use crate::finance::charge_category::ChargeCategory;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitmentComponent {
    #[cfg_attr(flux, flux::variant(CommitmentComponent[0]))]
    Unclassified,
    #[cfg_attr(flux, flux::variant(CommitmentComponent[1]))]
    CommitmentFee,
    #[cfg_attr(flux, flux::variant(CommitmentComponent[2]))]
    CoveredUsage,
    #[cfg_attr(flux, flux::variant(CommitmentComponent[3]))]
    UnusedCommitment,
    #[cfg_attr(flux, flux::variant(CommitmentComponent[4]))]
    CoveredUsageOffset,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == 1) == (kind@ == "RIFee"@ || kind@ == "CommitmentFee"@ || kind@ == "Fee"@ || kind@ == "SavingsPlanUpfrontFee"@),
    (result == 2) == (kind@ == "SavingsPlanCoveredUsage"@ || kind@ == "DiscountedUsage"@),
    (result == 3) == (kind@ == "SavingsPlanRecurringFee"@),
    (result == 4) == (kind@ == "SavingsPlanNegation"@),
    result <= 4,
))]
#[cfg_attr(flux, flux::sig(fn(&str) -> u8{code: code <= 4}))]
fn kind_code(kind: &str) -> u8 {
    if kind == "RIFee"
        || kind == "CommitmentFee"
        || kind == "Fee"
        || kind == "SavingsPlanUpfrontFee"
    {
        return 1;
    }
    if kind == "SavingsPlanCoveredUsage" || kind == "DiscountedUsage" {
        return 2;
    }
    if kind == "SavingsPlanRecurringFee" {
        return 3;
    }
    if kind == "SavingsPlanNegation" {
        return 4;
    }
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == CommitmentComponent::CommitmentFee) == (category == ChargeCategory::Commitment && (code == 1 || (code == 3 && !all_upfront))),
    (result == CommitmentComponent::CoveredUsage) == (category == ChargeCategory::Usage && code == 2),
    (result == CommitmentComponent::UnusedCommitment) == (category == ChargeCategory::Commitment && code == 3 && all_upfront),
    (result == CommitmentComponent::CoveredUsageOffset) == (category == ChargeCategory::Discount && code == 4),
    code == 0 ==> result == CommitmentComponent::Unclassified,
))]
#[cfg_attr(flux, flux::sig(fn(code: u8, category: ChargeCategory[@c], all_upfront: bool) -> CommitmentComponent[
    if c == 7 && code == 3 && all_upfront { 3 }
    else if c == 7 && (code == 1 || code == 3) { 1 }
    else if c == 1 && code == 2 { 2 }
    else if c == 6 && code == 4 { 4 }
    else { 0 }
]))]
fn classify_codes(code: u8, category: ChargeCategory, all_upfront: bool) -> CommitmentComponent {
    match category {
        ChargeCategory::Commitment => {
            if code == 3 && all_upfront {
                return CommitmentComponent::UnusedCommitment;
            }
            if code == 1 || code == 3 {
                return CommitmentComponent::CommitmentFee;
            }
        }
        ChargeCategory::Usage => {
            if code == 2 {
                return CommitmentComponent::CoveredUsage;
            }
        }
        ChargeCategory::Discount => {
            if code == 4 {
                return CommitmentComponent::CoveredUsageOffset;
            }
        }
        ChargeCategory::Unclassified
        | ChargeCategory::Credit
        | ChargeCategory::Refund
        | ChargeCategory::Tax
        | ChargeCategory::Fee => {}
    }
    CommitmentComponent::Unclassified
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == CommitmentComponent::CommitmentFee) == (category == ChargeCategory::Commitment &&
        (kind@ == "RIFee"@ || kind@ == "CommitmentFee"@ || kind@ == "Fee"@ || kind@ == "SavingsPlanUpfrontFee"@ ||
        (kind@ == "SavingsPlanRecurringFee"@ && (payment_option@ == "No Upfront"@ || payment_option@ == "Partial Upfront"@)))),
    kind@ == "SavingsPlanRecurringFee"@ && payment_option@ != "All Upfront"@
        && payment_option@ != "No Upfront"@ && payment_option@ != "Partial Upfront"@
        ==> result == CommitmentComponent::Unclassified,
    (result == CommitmentComponent::CoveredUsage) == (category == ChargeCategory::Usage &&
        (kind@ == "SavingsPlanCoveredUsage"@ || kind@ == "DiscountedUsage"@)),
    (result == CommitmentComponent::UnusedCommitment) == (category == ChargeCategory::Commitment &&
        kind@ == "SavingsPlanRecurringFee"@ && payment_option@ == "All Upfront"@),
    (result == CommitmentComponent::CoveredUsageOffset) == (category == ChargeCategory::Discount && kind@ == "SavingsPlanNegation"@),
    category == ChargeCategory::Unclassified ==> result == CommitmentComponent::Unclassified,
    kind@ == "CommitmentFeeX"@ ==> result == CommitmentComponent::Unclassified,
))]
#[cfg_attr(flux, flux::sig(fn(&str, ChargeCategory, &str) -> CommitmentComponent{code: 0 <= code && code <= 4}))]
pub(super) fn classify(
    kind: &str,
    category: ChargeCategory,
    payment_option: &str,
) -> CommitmentComponent {
    let code = kind_code(kind);
    let all_upfront = payment_option == "All Upfront";
    if code == 3
        && !all_upfront
        && payment_option != "No Upfront"
        && payment_option != "Partial Upfront"
    {
        return CommitmentComponent::Unclassified;
    }
    classify_codes(code, category, all_upfront)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (value > 0 && value <= 10000000000),))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value > 0 && value <= 10000000000]))]
pub(super) fn utilization_valid(value: i128) -> bool {
    value > 0 && value <= 10_000_000_000
}

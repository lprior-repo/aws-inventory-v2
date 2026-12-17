#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum Category {
    #[cfg_attr(flux, flux::variant(Category[0]))]
    Unclassified,
    #[cfg_attr(flux, flux::variant(Category[1]))]
    Usage,
    #[cfg_attr(flux, flux::variant(Category[2]))]
    Credit,
    #[cfg_attr(flux, flux::variant(Category[3]))]
    Refund,
    #[cfg_attr(flux, flux::variant(Category[4]))]
    Tax,
    #[cfg_attr(flux, flux::variant(Category[5]))]
    Fee,
    #[cfg_attr(flux, flux::variant(Category[6]))]
    Discount,
    #[cfg_attr(flux, flux::variant(Category[7]))]
    Commitment,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(charge_code: u8, reservation_evidence: u8) -> Category[if charge_code == 0 { 0 } else if charge_code == 1 { 1 } else if charge_code == 2 { 2 } else if charge_code == 3 { 3 } else if charge_code == 4 { 4 } else if charge_code == 5 && reservation_evidence == 1 { 7 } else if charge_code == 5 { 5 } else if charge_code == 6 { 6 } else if charge_code == 7 { 7 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (charge_code == 0 || charge_code > 7) ==> result == Category::Unclassified,
    charge_code == 1 ==> result == Category::Usage,
    charge_code == 2 ==> result == Category::Credit,
    charge_code == 3 ==> result == Category::Refund,
    charge_code == 4 ==> result == Category::Tax,
    (charge_code == 5 && reservation_evidence == 1) ==> result == Category::Commitment,
    (charge_code == 5 && reservation_evidence != 1) ==> result == Category::Fee,
    charge_code == 6 ==> result == Category::Discount,
    charge_code == 7 ==> result == Category::Commitment,
))]
pub fn classify_codes(charge_code: u8, reservation_evidence: u8) -> Category {
    if charge_code == 1 {
        Category::Usage
    } else if charge_code == 2 {
        Category::Credit
    } else if charge_code == 3 {
        Category::Refund
    } else if charge_code == 4 {
        Category::Tax
    } else if charge_code == 5 && reservation_evidence == 1 {
        Category::Commitment
    } else if charge_code == 5 {
        Category::Fee
    } else if charge_code == 6 {
        Category::Discount
    } else if charge_code == 7 {
        Category::Commitment
    } else {
        Category::Unclassified
    }
}

macro_rules! charge_types {
    ($($code:literal => $first:literal $(| $alias:literal)*),+ $(,)?) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            (result == 0) == (true $(&& kind@ != $first@ $(&& kind@ != $alias@)*)+),
            $((result == $code) == (kind@ == $first@ $(|| kind@ == $alias@)*)),+
        ))]
        #[cfg_attr(flux, flux::sig(fn(&str) -> u8{code: code == 0 $(|| code == $code)+}))]
        fn line_code(kind: &str) -> u8 {
            $(if kind == $first $(|| kind == $alias)* {
                return $code;
            })+
            0
        }
    };
}

charge_types! {
    1 => "Usage" | "DiscountedUsage" | "SavingsPlanCoveredUsage",
    2 => "Credit",
    3 => "Refund",
    4 => "Tax",
    5 => "Fee" | "FlatRateSubscription",
    6 => "Discount" | "EdpDiscount" | "PrivateRateDiscount" | "BundledDiscount" | "SavingsPlanNegation",
    7 => "RIFee" | "SavingsPlanRecurringFee" | "SavingsPlanUpfrontFee" | "CommitmentFee",
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Category::Usage) == (kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@),
    (result == Category::Credit) == (kind@ == "Credit"@),
    (result == Category::Refund) == (kind@ == "Refund"@),
    (result == Category::Tax) == (kind@ == "Tax"@),
    (result == Category::Discount) == (kind@ == "Discount"@ || kind@ == "EdpDiscount"@
        || kind@ == "PrivateRateDiscount"@ || kind@ == "BundledDiscount"@ || kind@ == "SavingsPlanNegation"@),
    (result == Category::Commitment) == ((kind@ == "Fee"@ && has_reservation)
        || kind@ == "RIFee"@ || kind@ == "SavingsPlanRecurringFee"@
        || kind@ == "SavingsPlanUpfrontFee"@ || kind@ == "CommitmentFee"@),
    (result == Category::Fee) == ((kind@ == "Fee"@ && !has_reservation) || kind@ == "FlatRateSubscription"@),
    (result == Category::Unclassified) == (
        kind@ != "Usage"@ && kind@ != "DiscountedUsage"@ && kind@ != "SavingsPlanCoveredUsage"@
        && kind@ != "Credit"@ && kind@ != "Refund"@ && kind@ != "Tax"@
        && kind@ != "Fee"@ && kind@ != "FlatRateSubscription"@
        && kind@ != "Discount"@ && kind@ != "EdpDiscount"@ && kind@ != "PrivateRateDiscount"@
        && kind@ != "BundledDiscount"@ && kind@ != "SavingsPlanNegation"@
        && kind@ != "RIFee"@ && kind@ != "SavingsPlanRecurringFee"@
        && kind@ != "SavingsPlanUpfrontFee"@ && kind@ != "CommitmentFee"@
    ),
))]
#[cfg_attr(flux, flux::sig(fn(&str, bool) -> Category{code: 0 <= code && code <= 7}))]
pub(crate) fn classify(kind: &str, has_reservation: bool) -> Category {
    let charge_code = line_code(kind);
    let reservation = if has_reservation && charge_code == 5 && kind == "Fee" {
        1
    } else {
        0
    };
    classify_codes(charge_code, reservation)
}

#[cfg(kani)]
mod verification {
    use super::{Category, classify_codes};

    #[kani::proof]
    fn symbolic_charge_and_reservation_evidence_classifies_valid_and_invalid_inputs() {
        let charge_code: u8 = kani::any();
        let reservation_evidence: u8 = kani::any();
        let result = classify_codes(charge_code, reservation_evidence);
        if charge_code == 1 {
            assert_eq!(result, Category::Usage);
        } else if charge_code == 2 {
            assert_eq!(result, Category::Credit);
        } else if charge_code == 3 {
            assert_eq!(result, Category::Refund);
        } else if charge_code == 4 {
            assert_eq!(result, Category::Tax);
        } else if charge_code == 5 && reservation_evidence == 1 {
            assert_eq!(result, Category::Commitment);
        } else if charge_code == 5 {
            assert_eq!(result, Category::Fee);
        } else if charge_code == 6 {
            assert_eq!(result, Category::Discount);
        } else if charge_code == 7 {
            assert_eq!(result, Category::Commitment);
        } else {
            assert_eq!(result, Category::Unclassified);
        }
        kani::cover!(
            charge_code == 5 && reservation_evidence == 1,
            "commitment fee combination"
        );
        kani::cover!(
            charge_code == 5 && reservation_evidence == 0,
            "ordinary fee combination"
        );
        kani::cover!(charge_code == 4, "tax adjacent to fee");
        kani::cover!(charge_code == 6, "discount adjacent to fee");
        kani::cover!(charge_code == 8, "invalid code adjacent to commitment");
        kani::cover!(charge_code == u8::MAX, "invalid maximal charge code");
        kani::cover!(
            charge_code == 5 && reservation_evidence == 2,
            "nonmatching reservation evidence on fee branch"
        );
    }
}

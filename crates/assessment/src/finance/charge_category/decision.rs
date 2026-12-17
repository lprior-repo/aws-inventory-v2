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
#[cfg_attr(flux, flux::sig(fn(charge_code: u8, usage_code: u8) -> Category[if charge_code == 0 { 0 } else if charge_code == 1 { 1 } else if charge_code == 2 { 2 } else if charge_code == 3 { 3 } else if charge_code == 4 { 4 } else if charge_code == 5 && usage_code == 1 { 7 } else if charge_code == 5 { 5 } else if charge_code == 6 { 6 } else if charge_code == 7 { 7 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (charge_code == 0 || charge_code > 7) ==> result == Category::Unclassified,
    charge_code == 1 ==> result == Category::Usage,
    charge_code == 2 ==> result == Category::Credit,
    charge_code == 3 ==> result == Category::Refund,
    charge_code == 4 ==> result == Category::Tax,
    (charge_code == 5 && usage_code == 1) ==> result == Category::Commitment,
    (charge_code == 5 && usage_code != 1) ==> result == Category::Fee,
    charge_code == 6 ==> result == Category::Discount,
    charge_code == 7 ==> result == Category::Commitment,
))]
pub fn classify_codes(charge_code: u8, usage_code: u8) -> Category {
    if charge_code == 1 {
        Category::Usage
    } else if charge_code == 2 {
        Category::Credit
    } else if charge_code == 3 {
        Category::Refund
    } else if charge_code == 4 {
        Category::Tax
    } else if charge_code == 5 && usage_code == 1 {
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

#[cfg(kani)]
mod verification {
    use super::{Category, classify_codes};

    #[kani::proof]
    fn symbolic_charge_and_usage_codes_classify_valid_and_invalid_inputs() {
        let charge_code: u8 = kani::any();
        let usage_code: u8 = kani::any();
        let result = classify_codes(charge_code, usage_code);
        if charge_code == 1 {
            assert_eq!(result, Category::Usage);
        } else if charge_code == 2 {
            assert_eq!(result, Category::Credit);
        } else if charge_code == 3 {
            assert_eq!(result, Category::Refund);
        } else if charge_code == 4 {
            assert_eq!(result, Category::Tax);
        } else if charge_code == 5 && usage_code == 1 {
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
        kani::cover!(charge_code == 5 && usage_code == 1, "commitment fee combination");
        kani::cover!(charge_code == 5 && usage_code == 0, "ordinary fee combination");
        kani::cover!(charge_code == 4, "tax adjacent to fee");
        kani::cover!(charge_code == 6, "discount adjacent to fee");
        kani::cover!(charge_code == 8, "invalid code adjacent to commitment");
        kani::cover!(charge_code == u8::MAX, "invalid maximal charge code");
        kani::cover!(charge_code == 5 && usage_code == 2, "invalid usage code on fee branch");
    }
}

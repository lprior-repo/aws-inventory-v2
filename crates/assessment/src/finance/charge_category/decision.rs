#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind@ == expected@),))]
fn charge_kind_matches(kind: &str, expected: &str) -> bool {
    let kind_bytes = kind.as_bytes();
    let expected_bytes = expected.as_bytes();
    if kind_bytes.len() != expected_bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(kind@);
            vstd::utf8::encode_utf8_valid_utf8(expected@);
            assert(kind_bytes.len() != expected_bytes.len());
            assert(kind_bytes@ != expected_bytes@);
            assert(kind@ != expected@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= kind_bytes.len(),
            kind_bytes.len() == expected_bytes.len(),
            forall|i: int| 0 <= i < index ==> kind_bytes@[i] == expected_bytes@[i],
            kind_bytes@ =~= kind.spec_bytes(),
            expected_bytes@ =~= expected.spec_bytes(),
        decreases kind_bytes.len() - index,
    ))]
    while index < kind_bytes.len() {
        if kind_bytes.get(index) != expected_bytes.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(kind_bytes@[index as int] != expected_bytes@[index as int]);
                assert(kind_bytes@ != expected_bytes@);
                assert(kind.spec_bytes() != expected.spec_bytes());
                assert(kind@ != expected@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(kind@);
        vstd::utf8::encode_utf8_valid_utf8(expected@);
        assert(kind.spec_bytes() =~= expected.spec_bytes());
        vstd::utf8::decode_utf8_encode_utf8(kind.spec_bytes());
        assert(
            vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(kind@))
                == vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(expected@))
        );
        vstd::utf8::encode_utf8_decode_utf8(kind@);
        vstd::utf8::encode_utf8_decode_utf8(expected@);
        assert(kind@ == expected@);
    }
    true
}

#[cfg(inventory_verus)]
macro_rules! charge_literals_are_distinct {
    (@check [$($seen:literal,)*]) => {};
    (@check [$($seen:literal,)*] $next:literal, $($remaining:literal,)*) => {
        #[cfg(inventory_verus)]
        proof! {
            reveal_strlit($next);
            vstd::string::is_ascii_spec_bytes($next);
            $(
                reveal_strlit($seen);
                vstd::string::is_ascii_spec_bytes($seen);
                assert($next.spec_bytes().len() != $seen.spec_bytes().len()
                    || $next.spec_bytes()[0] != $seen.spec_bytes()[0]
                    || $next.spec_bytes()[1] != $seen.spec_bytes()[1]
                    || $next.spec_bytes()[2] != $seen.spec_bytes()[2]
                    || $next.spec_bytes()[3] != $seen.spec_bytes()[3]
                    || $next.spec_bytes()[4] != $seen.spec_bytes()[4]
                    || $next.spec_bytes()[5] != $seen.spec_bytes()[5]
                    || $next.spec_bytes()[6] != $seen.spec_bytes()[6]
                    || $next.spec_bytes()[7] != $seen.spec_bytes()[7]
                    || $next.spec_bytes()[8] != $seen.spec_bytes()[8]
                    || $next.spec_bytes()[9] != $seen.spec_bytes()[9]
                    || $next.spec_bytes()[10] != $seen.spec_bytes()[10]
                    || $next.spec_bytes()[11] != $seen.spec_bytes()[11]
                    || $next.spec_bytes()[12] != $seen.spec_bytes()[12]
                    || $next.spec_bytes()[13] != $seen.spec_bytes()[13]
                    || $next.spec_bytes()[14] != $seen.spec_bytes()[14]
                    || $next.spec_bytes()[15] != $seen.spec_bytes()[15]
                    || $next.spec_bytes()[16] != $seen.spec_bytes()[16]
                    || $next.spec_bytes()[17] != $seen.spec_bytes()[17]
                    || $next.spec_bytes()[18] != $seen.spec_bytes()[18]
                    || $next.spec_bytes()[19] != $seen.spec_bytes()[19]
                    || $next.spec_bytes()[20] != $seen.spec_bytes()[20]
                    || $next.spec_bytes()[21] != $seen.spec_bytes()[21]
                    || $next.spec_bytes()[22] != $seen.spec_bytes()[22]);
                assert($next@ != $seen@);
            )*
        }
        charge_literals_are_distinct!(@check [$($seen,)* $next,] $($remaining,)*);
    };
    ($($literal:literal,)+) => {
        charge_literals_are_distinct!(@check [] $($literal,)+);
    };
}

#[cfg(not(inventory_verus))]
macro_rules! charge_literals_are_distinct {
    ($($tokens:tt)*) => {};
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
            charge_literals_are_distinct!($($first, $($alias,)*)+);
            $(if charge_kind_matches(kind, $first) $(|| charge_kind_matches(kind, $alias))* {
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
    5 => "Fee" | "FlatRateSubscription" | "FlateRateSubscription",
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
    (result == Category::Fee) == ((kind@ == "Fee"@ && !has_reservation) || kind@ == "FlatRateSubscription"@
        || kind@ == "FlateRateSubscription"@),
    (result == Category::Unclassified) == (
        kind@ != "Usage"@ && kind@ != "DiscountedUsage"@ && kind@ != "SavingsPlanCoveredUsage"@
        && kind@ != "Credit"@ && kind@ != "Refund"@ && kind@ != "Tax"@
        && kind@ != "Fee"@ && kind@ != "FlatRateSubscription"@ && kind@ != "FlateRateSubscription"@
        && kind@ != "Discount"@ && kind@ != "EdpDiscount"@ && kind@ != "PrivateRateDiscount"@
        && kind@ != "BundledDiscount"@ && kind@ != "SavingsPlanNegation"@
        && kind@ != "RIFee"@ && kind@ != "SavingsPlanRecurringFee"@
        && kind@ != "SavingsPlanUpfrontFee"@ && kind@ != "CommitmentFee"@
    ),
    (kind@ == "RIFee"@ || kind@ == "SavingsPlanRecurringFee"@
        || kind@ == "SavingsPlanUpfrontFee"@ || kind@ == "CommitmentFee"@)
        ==> result == Category::Commitment,
    (kind@ == "Fee"@ && has_reservation) ==> result == Category::Commitment,
    (kind@ == "Fee"@ && !has_reservation) ==> result == Category::Fee,
    kind@ == "FlatRateSubscription"@ ==> result == Category::Fee,
    kind@ == "FlateRateSubscription"@ ==> result == Category::Fee,
))]
pub(crate) fn classify(kind: &str, has_reservation: bool) -> Category {
    #[cfg(inventory_verus)]
    proof! {
        reveal_strlit("Usage");
        vstd::string::is_ascii_spec_bytes("Usage");
        reveal_strlit("DiscountedUsage");
        vstd::string::is_ascii_spec_bytes("DiscountedUsage");
        reveal_strlit("SavingsPlanCoveredUsage");
        vstd::string::is_ascii_spec_bytes("SavingsPlanCoveredUsage");
        reveal_strlit("Credit");
        vstd::string::is_ascii_spec_bytes("Credit");
        reveal_strlit("Refund");
        vstd::string::is_ascii_spec_bytes("Refund");
        reveal_strlit("Tax");
        vstd::string::is_ascii_spec_bytes("Tax");
        reveal_strlit("Fee");
        vstd::string::is_ascii_spec_bytes("Fee");
        reveal_strlit("FlatRateSubscription");
        vstd::string::is_ascii_spec_bytes("FlatRateSubscription");
        reveal_strlit("FlateRateSubscription");
        vstd::string::is_ascii_spec_bytes("FlateRateSubscription");
        reveal_strlit("Discount");
        vstd::string::is_ascii_spec_bytes("Discount");
        reveal_strlit("EdpDiscount");
        vstd::string::is_ascii_spec_bytes("EdpDiscount");
        reveal_strlit("PrivateRateDiscount");
        vstd::string::is_ascii_spec_bytes("PrivateRateDiscount");
        reveal_strlit("BundledDiscount");
        vstd::string::is_ascii_spec_bytes("BundledDiscount");
        reveal_strlit("SavingsPlanNegation");
        vstd::string::is_ascii_spec_bytes("SavingsPlanNegation");
        reveal_strlit("RIFee");
        vstd::string::is_ascii_spec_bytes("RIFee");
        reveal_strlit("SavingsPlanRecurringFee");
        vstd::string::is_ascii_spec_bytes("SavingsPlanRecurringFee");
        reveal_strlit("SavingsPlanUpfrontFee");
        vstd::string::is_ascii_spec_bytes("SavingsPlanUpfrontFee");
        reveal_strlit("CommitmentFee");
        vstd::string::is_ascii_spec_bytes("CommitmentFee");
    }
    let charge_code = line_code(kind);
    let reservation = if has_reservation && charge_code == 5 && charge_kind_matches(kind, "Fee") {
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

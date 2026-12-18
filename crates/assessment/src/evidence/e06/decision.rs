#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! e06_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

e06_codes! {
pub(crate) const CHECK_SELECTED_ELIGIBLE: u8 = 0;
pub(crate) const CHECK_SELECTED_DEFAULT: u8 = 1;
pub(crate) const CHECK_ANY_SELECTED: u8 = 2;
pub(crate) const CHECK_ELIGIBILITY_IS: u8 = 3;
pub(crate) const ELIGIBLE: u8 = 0;
pub(crate) const DEFAULT_RESOURCE: u8 = 1;
pub(crate) const SELECTED_ELIGIBLE: u8 = 0;
pub(crate) const SELECTED_DEFAULT: u8 = 1;
pub(crate) const HELD: u8 = 2;
pub(crate) const SUPPRESSED: u8 = 3;
pub(crate) const UNKNOWN: u8 = 4;
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn selected_spec(status: u8) -> bool {
        status == SELECTED_ELIGIBLE || status == SELECTED_DEFAULT
    }

    pub(crate) open spec fn check_matches_spec(
        check: u8,
        eligibility: u8,
        expected_eligibility: u8,
        status: u8,
    ) -> bool {
        selected_spec(status)
            && match check {
                CHECK_SELECTED_ELIGIBLE => {
                    eligibility == ELIGIBLE && status == SELECTED_ELIGIBLE
                }
                CHECK_SELECTED_DEFAULT => {
                    eligibility == DEFAULT_RESOURCE && status == SELECTED_DEFAULT
                }
                CHECK_ANY_SELECTED => true,
                CHECK_ELIGIBILITY_IS => eligibility == expected_eligibility,
                _ => false,
            }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) proof fn matched_implies_selected(
        matches: bool,
        check: u8,
        eligibility: u8,
        expected_eligibility: u8,
        status: u8,
    )
        requires
            matches == check_matches_spec(check, eligibility, expected_eligibility, status),
        ensures
            matches ==> selected_spec(status),
    {
        if matches {
            assert(check_matches_spec(check, eligibility, expected_eligibility, status));
            assert(selected_spec(status));
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(selected => ensures
    selected == selected_spec(status),
))]
#[cfg_attr(flux, flux::sig(fn(status: u8{status <= UNKNOWN}) -> bool[
    status == SELECTED_ELIGIBLE || status == SELECTED_DEFAULT
]))]
pub(crate) fn selected(status: u8) -> bool {
    let selected = status == SELECTED_ELIGIBLE || status == SELECTED_DEFAULT;
    #[cfg(inventory_verus)]
    proof! {
        assert(selected == selected_spec(status));
    }
    selected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == check_matches_spec(check, eligibility, expected_eligibility, status),
))]
#[cfg_attr(flux, flux::sig(fn(
    check: u8{check <= CHECK_ELIGIBILITY_IS},
    eligibility: u8{eligibility <= DEFAULT_RESOURCE},
    expected_eligibility: u8{expected_eligibility <= DEFAULT_RESOURCE},
    status: u8{status <= UNKNOWN}
) -> bool[
    (status == SELECTED_ELIGIBLE || status == SELECTED_DEFAULT) &&
    if check == CHECK_SELECTED_ELIGIBLE {
        eligibility == ELIGIBLE && status == SELECTED_ELIGIBLE
    } else if check == CHECK_SELECTED_DEFAULT {
        eligibility == DEFAULT_RESOURCE && status == SELECTED_DEFAULT
    } else if check == CHECK_ANY_SELECTED {
        true
    } else {
        eligibility == expected_eligibility
    }
]))]
pub(crate) fn check_matches(
    check: u8,
    eligibility: u8,
    expected_eligibility: u8,
    status: u8,
) -> bool {
    let matches = if !selected(status) {
        false
    } else {
        match check {
            CHECK_SELECTED_ELIGIBLE => eligibility == ELIGIBLE && status == SELECTED_ELIGIBLE,
            CHECK_SELECTED_DEFAULT => eligibility == DEFAULT_RESOURCE && status == SELECTED_DEFAULT,
            CHECK_ANY_SELECTED => true,
            CHECK_ELIGIBILITY_IS => eligibility == expected_eligibility,
            _ => false,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(matches == check_matches_spec(check, eligibility, expected_eligibility, status));
    }
    matches
}


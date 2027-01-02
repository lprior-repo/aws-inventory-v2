#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! savings_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        while $($condition)* { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! savings_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while $($condition)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}

pub const MAX_SAVINGS_AMOUNT_BYTES: usize = 64;
pub const KNOWN_SAVINGS_COVERAGE: &str = "known";
pub const UNKNOWN_SAVINGS_COVERAGE: &str = "unknown";

#[cfg(inventory_verus)]
verus! {
    pub open spec fn amount_length_is_valid_spec(length: int) -> bool {
        0 < length && length <= 64
    }

    pub open spec fn currency_length_is_valid_spec(length: int) -> bool {
        length == 3
    }

    pub open spec fn savings_amount_text_spec<'a>(value: Option<&'a str>) -> &'a str {
        match value {
            Some(text) => text,
            None => "",
        }
    }

    pub open spec fn savings_coverage_text_spec(known: bool) -> &'static str {
        if known { "known" } else { "unknown" }
    }

    pub open spec fn recommendation_amount_is_visible_spec(
        recommendation_present: bool,
        cost_consent: bool,
    ) -> bool {
        recommendation_present && cost_consent
    }

    pub open spec fn recommendation_matches_finding_spec(
        stable_id_matches: bool,
        evidence_reference_matches: bool,
        period_matches: bool,
        finding_matches: bool,
        resource_matches: bool,
        rank_matches: bool,
    ) -> bool {
        stable_id_matches && evidence_reference_matches && period_matches
            && finding_matches && resource_matches && rank_matches
    }

    pub open spec fn is_digit(byte: u8) -> bool {
        48 <= byte <= 57
    }

    pub open spec fn decimal_index(bytes: Seq<u8>, index: int) -> bool {
        0 <= index < bytes.len() as int && bytes[index] == 46u8
            && forall|i: int| 0 <= i < index ==> #[trigger] bytes[i] != 46u8
    }

    pub open spec fn digits_in_range(bytes: Seq<u8>, start: int, end: int) -> bool {
        0 <= start <= end <= bytes.len() as int
            && forall|i: int| start <= i < end ==> #[trigger] is_digit(bytes[i])
    }


    pub open spec fn first_decimal_index_spec(bytes: Seq<u8>) -> Option<int> {
        if exists|index: int| decimal_index(bytes, index) {
            Some(choose|index: int| decimal_index(bytes, index))
        } else {
            None
        }
    }

    pub open spec fn amount_text_is_valid_spec(bytes: Seq<u8>) -> bool {
        match first_decimal_index_spec(bytes) {
            Some(index) => 0 < index && index + 1 < bytes.len() as int
                && digits_in_range(bytes, 0, index)
                && digits_in_range(bytes, index + 1, bytes.len() as int),
            None => 0 < bytes.len() as int
                && digits_in_range(bytes, 0, bytes.len() as int),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[0 < length && length <= 64]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == amount_length_is_valid_spec(length as int),
))]
pub(crate) fn amount_length_is_valid(length: usize) -> bool {
    0 < length && length <= 64
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length == 3]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == currency_length_is_valid_spec(length as int),
))]
pub(crate) fn currency_length_is_valid(length: usize) -> bool {
    length == 3
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == amount_text_is_valid_spec(bytes@),
))]
pub(crate) fn amount_text_is_valid(bytes: &[u8]) -> bool {
    match first_decimal_index(bytes) {
        Some(index) => {
            let Some(fraction_start) = index.checked_add(1) else {
                return false;
            };
            let leading_valid = decimal_digits_are_valid(bytes, 0, index);
            let fraction_valid = decimal_digits_are_valid(bytes, fraction_start, bytes.len());
            let valid =
                index > 0 && fraction_start < bytes.len() && leading_valid && fraction_valid;
            #[cfg(inventory_verus)]
            proof! {
                assert(decimal_index(bytes@, index as int)) by {
                    assert(index < bytes.len());
                    assert(bytes@[index as int] == 46);
                    assert forall|i: int| 0 <= i < index as int
                        implies #[trigger] bytes@[i] != 46 by {
                        assert(bytes@[i] != 46);
                    }
                }
                assert forall|candidate: int|
                    decimal_index(bytes@, candidate) implies candidate == index as int by {
                    if decimal_index(bytes@, candidate) {
                        assert(0 <= candidate < bytes@.len() as int);
                        assert(bytes@[candidate] == 46);
                        if candidate < (index as int) {
                            assert(bytes@[candidate] != 46) by {
                                assert(decimal_index(bytes@, index as int));
                            }
                        } else if (index as int) < candidate {
                            assert(0 <= (index as int) < candidate);
                            assert(bytes@[index as int] != 46) by {
                                assert(decimal_index(bytes@, candidate));
                            }
                            assert(bytes@[index as int] == 46);
                        }
                    }
                }
                assert(first_decimal_index_spec(bytes@) == Some(index as int));
                assert(index as int + 1 == fraction_start as int);
                assert(leading_valid == digits_in_range(bytes@, 0, index as int));
                assert(fraction_valid == digits_in_range(
                    bytes@, fraction_start as int, bytes@.len() as int));
                assert(valid == (0 < index as int
                    && index as int + 1 < bytes@.len()
                    && digits_in_range(bytes@, 0, index as int)
                    && digits_in_range(bytes@, index as int + 1, bytes@.len() as int)));
                assert(valid == amount_text_is_valid_spec(bytes@));
            }
            valid
        }
        None => {
            let digits_valid = decimal_digits_are_valid(bytes, 0, bytes.len());
            let valid = !bytes.is_empty() && digits_valid;
            #[cfg(inventory_verus)]
            proof! {
                assert(first_decimal_index_spec(bytes@) == None);
                assert(digits_valid == digits_in_range(bytes@, 0, bytes@.len() as int));
                assert(valid == amount_text_is_valid_spec(bytes@));
            }
            valid
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    start <= end <= bytes.len(),
    ensures result == digits_in_range(bytes@, start as int, end as int),
))]
fn decimal_digits_are_valid(bytes: &[u8], start: usize, end: usize) -> bool {
    let mut index = start;
    savings_loop!(
        (index < end),
        [
            start <= index <= end <= bytes.len(),
            digits_in_range(bytes@, start as int, index as int),
        ],
        [end - index],
        {
            let Some(byte) = bytes.get(index) else {
                return false;
            };
            if *byte < b'0' || *byte > b'9' {
                #[cfg(inventory_verus)]
                proof! {
                    assert(!is_digit(bytes@[index as int]));
                    assert((start as int) <= (index as int) && (index as int) < (end as int));
                    assert(exists|i: int| (start as int) <= i && i < (end as int)
                        && !is_digit(bytes@[i])) by {
                        let i = index as int;
                        assert((start as int) <= i && i < (end as int));
                        assert(!is_digit(bytes@[i]));
                    }
                    assert(!digits_in_range(bytes@, start as int, end as int)) by {
                        if digits_in_range(bytes@, start as int, end as int) {
                            let i = index as int;
                            assert(is_digit(bytes@[i]));
                        }
                    }
                }
                return false;
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(is_digit(bytes@[index as int]));
                assert forall|i: int| start as int <= i < index as int + 1 implies
                    is_digit(#[trigger] bytes@[i]) by {
                    if i < index as int {
                        assert(digits_in_range(bytes@, start as int, index as int));
                    } else {
                        assert(i == index as int);
                        assert(is_digit(bytes@[i]));
                    }
                }
                assert(digits_in_range(bytes@, start as int, index as int + 1));
            }
            index = index.saturating_add(1);
        }
    );
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(index) => index < bytes.len()
            && bytes@[index as int] == 46
            && forall|i: int| 0 <= i < index as int ==> #[trigger] bytes@[i] != 46,
        None => forall|i: int| 0 <= i < bytes@.len() ==> #[trigger] bytes@[i] != 46,
    },
))]
fn first_decimal_index(bytes: &[u8]) -> Option<usize> {
    let mut index = 0usize;
    savings_loop!(
        (index < bytes.len()),
        [
            index <= bytes.len(),
            forall|i: int| 0 <= i < index as int ==> #[trigger] bytes@[i] != 46,
        ],
        [bytes.len() - index],
        {
            if bytes.get(index) == Some(&b'.') {
                #[cfg(inventory_verus)]
                proof! {
                    assert(index < bytes.len());
                    assert(bytes@[index as int] == 46);
                    assert forall|i: int| 0 <= i < index as int implies #[trigger] bytes@[i] != 46 by {
                        assert(bytes@[i] != 46);
                    }
                }
                return Some(index);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert forall|i: int| 0 <= i < index as int + 1 implies #[trigger] bytes@[i] != 46 by {
                    if i < index as int {
                        assert(bytes@[i] != 46);
                    } else {
                        assert(i == index as int);
                        assert(bytes@[i] != 46);
                    }
                }
            }
            index = index.saturating_add(1);
        }
    );
    #[cfg(inventory_verus)]
    proof! {
        assert(index == bytes.len());
        assert forall|i: int| 0 <= i < bytes@.len() implies #[trigger] bytes@[i] != 46 by {
            assert(i < index as int);
            assert(bytes@[i] != 46);
        }
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (bytes@.len() == 3 && forall|i: int| 0 <= i < bytes@.len() ==> 65 <= #[trigger] bytes@[i] <= 90),
))]
pub(crate) fn currency_code_is_valid(bytes: &[u8]) -> bool {
    if !currency_length_is_valid(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    savings_loop!(
        (index < bytes.len()),
        [
            index <= bytes.len(),
            bytes.len() == 3,
            forall|i: int| 0 <= i < index as int ==> 65 <= #[trigger] bytes@[i] <= 90,
        ],
        [bytes.len() - index],
        {
            let Some(byte) = bytes.get(index) else {
                return false;
            };
            if *byte < b'A' || *byte > b'Z' {
                #[cfg(inventory_verus)]
                proof! {
                    let i = index as int;
                    assert(0 <= i < bytes@.len());
                    assert(!(65 <= bytes@[i] <= 90));
                    assert(!(forall|j: int| 0 <= j < bytes@.len()
                        ==> 65 <= #[trigger] bytes@[j] <= 90)) by {
                        if forall|j: int| 0 <= j < bytes@.len()
                            ==> 65 <= #[trigger] bytes@[j] <= 90 {
                            assert(65 <= bytes@[i] <= 90);
                        }
                    }
                }
                return false;
            }
            #[cfg(inventory_verus)]
            proof! {
                assert forall|i: int| 0 <= i < index as int + 1 implies
                    65 <= #[trigger] bytes@[i] <= 90 by {
                    if i < index as int {
                        assert(65 <= bytes@[i] <= 90);
                    } else {
                        assert(i == index as int);
                        assert(65 <= bytes@[i] <= 90);
                    }
                }
            }
            index = index.saturating_add(1);
        }
    );
    #[cfg(inventory_verus)]
    proof! {
        assert(index == bytes.len());
        assert forall|i: int| 0 <= i < bytes@.len() implies
            65 <= #[trigger] bytes@[i] <= 90 by {
            assert(i < index as int);
            assert(65 <= bytes@[i] <= 90);
        }
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result@ == savings_amount_text_spec(value)@,
))]
pub(crate) fn savings_amount_text(value: Option<&str>) -> &str {
    value.unwrap_or_default()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result@ == savings_coverage_text_spec(known)@,
))]
pub(crate) fn savings_coverage_text(known: bool) -> &'static str {
    if known { "known" } else { "unknown" }
}

#[cfg_attr(flux, flux::sig(fn(recommendation_present: bool, cost_consent: bool) -> bool[recommendation_present && cost_consent]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (recommendation_present && cost_consent),
))]
pub(crate) fn recommendation_amount_is_visible(
    recommendation_present: bool,
    cost_consent: bool,
) -> bool {
    recommendation_present && cost_consent
}

#[cfg_attr(flux, flux::refined_by(
    stable_id_matches: bool,
    evidence_reference_matches: bool,
    period_matches: bool,
    finding_matches: bool,
    resource_matches: bool,
    rank_matches: bool
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RecommendationMatch {
    #[cfg_attr(flux, flux::field(bool[stable_id_matches]))]
    pub(crate) stable_id_matches: bool,
    #[cfg_attr(flux, flux::field(bool[evidence_reference_matches]))]
    pub(crate) evidence_reference_matches: bool,
    #[cfg_attr(flux, flux::field(bool[period_matches]))]
    pub(crate) period_matches: bool,
    #[cfg_attr(flux, flux::field(bool[finding_matches]))]
    pub(crate) finding_matches: bool,
    #[cfg_attr(flux, flux::field(bool[resource_matches]))]
    pub(crate) resource_matches: bool,
    #[cfg_attr(flux, flux::field(bool[rank_matches]))]
    pub(crate) rank_matches: bool,
}

#[cfg_attr(
    flux,
    flux::sig(fn(matches: RecommendationMatch[@s, @e, @p, @f, @r, @k]) -> bool[s && e && p && f && r && k])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == recommendation_matches_finding_spec(
        matches.stable_id_matches,
        matches.evidence_reference_matches,
        matches.period_matches,
        matches.finding_matches,
        matches.resource_matches,
        matches.rank_matches,
    ),
))]
pub(crate) fn recommendation_matches_finding(matches: RecommendationMatch) -> bool {
    matches.stable_id_matches
        && matches.evidence_reference_matches
        && matches.period_matches
        && matches.finding_matches
        && matches.resource_matches
        && matches.rank_matches
}

#![forbid(unsafe_code)]

#[path = "crates/assessment/src/maps/svg/decision.rs"]
mod svg_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[flux::sig(fn(scalar: u32) -> u8[if scalar == 38 { 1 } else if scalar == 60 { 2 } else if scalar == 62 { 3 } else if scalar == 34 { 4 } else if scalar == 39 { 5 } else { 0 }])]
fn flux_escape_action(scalar: u32) -> u8 {
    svg_decision::markup_escape_action(scalar)
}
#[cfg(flux)]
#[flux::sig(fn(scalar: u32) -> bool[scalar == 9 || scalar == 10 || scalar == 13 || (32 <= scalar && scalar <= 55295) || (57344 <= scalar && scalar <= 65533) || (65536 <= scalar && scalar <= 1114111)])]
fn flux_xml_character_allowed(scalar: u32) -> bool {
    svg_decision::xml_character_allowed(scalar)
}

#[cfg(flux)]
#[flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit])]
fn flux_output_limit(actual: usize, limit: usize) -> bool {
    svg_decision::within_limit(actual, limit)
}

#[cfg(flux)]
#[flux::sig(fn(index: usize) -> usize[index])]
fn flux_element_ordinal(index: usize) -> usize {
    svg_decision::element_ordinal(index)
}

#[cfg(flux)]
#[flux::sig(fn(requested: usize, maximum: usize) -> usize{value: value <= maximum})]
fn flux_bounded_limit(requested: usize, maximum: usize) -> usize {
    svg_decision::bounded_limit(requested, maximum)
}

#[cfg(inventory_verus)]
verus! {

fn markup_action_matches_production(scalar: u32) {
    let action = svg_decision::markup_escape_action(scalar);
    proof {
        assert(action == if scalar == 38 {
            1u8
        } else if scalar == 60 {
            2u8
        } else if scalar == 62 {
            3u8
        } else if scalar == 34 {
            4u8
        } else if scalar == 39 {
            5u8
        } else {
            0u8
        });
    }
}

fn allowed_xml_scalar_matches_production(scalar: u32) {
    let allowed = svg_decision::xml_character_allowed(scalar);
    proof {
        assert(allowed == (scalar == 9 || scalar == 10 || scalar == 13 || (32 <= scalar && scalar
            <= 55295) || (57344 <= scalar && scalar <= 65533) || (65536 <= scalar && scalar
            <= 1114111)));
    }
}

fn output_limit_matches_production(actual: usize, limit: usize) {
    let accepted = svg_decision::within_limit(actual, limit);
    proof {
        assert(accepted == (actual <= limit));
    }
}

fn requested_output_budget_never_exceeds_production_cap(requested: usize, maximum: usize) {
    let bounded = svg_decision::bounded_limit(requested, maximum);
    proof {
        assert(bounded <= maximum);
        assert(bounded == if requested < maximum {
            requested
        } else {
            maximum
        });
    }
}

fn stable_enumerator_ordinals_are_injective(first: usize, second: usize) {
    let first_ordinal = svg_decision::element_ordinal(first);
    let second_ordinal = svg_decision::element_ordinal(second);
    proof {
        assert(first_ordinal == first);
        assert(second_ordinal == second);
        if first_ordinal == second_ordinal {
            assert(first == second);
        }
    }
}

} // verus!
#[cfg(inventory_verus)]
fn main() {
    markup_action_matches_production(38);
    allowed_xml_scalar_matches_production(9);
    output_limit_matches_production(8, 8);
    requested_output_budget_never_exceeds_production_cap(usize::MAX, 64);
    stable_enumerator_ordinals_are_injective(4, 4);
}

#[cfg(not(inventory_verus))]
fn main() {
    assert_eq!(svg_decision::markup_escape_action(38), 1);
    assert!(svg_decision::xml_character_allowed(9));
    assert!(svg_decision::within_limit(64, 64));
    assert_eq!(svg_decision::bounded_limit(usize::MAX, 64), 64);
    assert_eq!(svg_decision::element_ordinal(5), 5);
}

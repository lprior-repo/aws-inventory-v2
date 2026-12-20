use vstd::prelude::*;
#[path = "../../crates/assessment/src/maps/svg/decision.rs"]
mod decision;

verus! {

fn markup_characters_escape_to_distinct_entities() -> (answer: bool)
    ensures
        answer == true,
{
    let amp = decision::markup_escape_action(38);
    let lt = decision::markup_escape_action(60);
    let gt = decision::markup_escape_action(62);
    let quot = decision::markup_escape_action(34);
    let apos = decision::markup_escape_action(39);
    let plain = decision::markup_escape_action(65);
    amp == 1 && lt == 2 && gt == 3 && quot == 4 && apos == 5 && plain == 0
}

fn xml_control_characters_are_rejected() -> (answer: bool)
    ensures
        answer == true,
{
    !decision::xml_character_allowed(0) && !decision::xml_character_allowed(8)
        && !decision::xml_character_allowed(11) && !decision::xml_character_allowed(12)
        && !decision::xml_character_allowed(14) && !decision::xml_character_allowed(31)
}

fn xml_text_and_supplementary_characters_are_allowed() -> (answer: bool)
    ensures
        answer == true,
{
    decision::xml_character_allowed(9) && decision::xml_character_allowed(10)
        && decision::xml_character_allowed(13) && decision::xml_character_allowed(32)
        && decision::xml_character_allowed(0xD7FF) && decision::xml_character_allowed(0xE000)
        && decision::xml_character_allowed(0xFFFD) && decision::xml_character_allowed(0x10000)
        && decision::xml_character_allowed(0x10FFFF)
}

fn xml_surrogates_and_overlong_planes_are_rejected() -> (answer: bool)
    ensures
        answer == true,
{
    !decision::xml_character_allowed(0xD800) && !decision::xml_character_allowed(0xDFFF)
        && !decision::xml_character_allowed(0x110000)
}

spec fn escape_spec(scalar: u32) -> (code: u8) {
    if scalar == 38 {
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
    }
}

fn markup_escape_action_matches_production_spec(scalar: u32) -> (agrees: bool)
    ensures
        agrees == true,
{
    let action = decision::markup_escape_action(scalar);
    proof {
        assert(action == escape_spec(scalar));
    }
    true
}

proof fn non_markup_characters_pass_through_unescaped() {
    assert(forall|scalar: u32|
        #![trigger escape_spec(scalar)]
        scalar != 38 && scalar != 60 && scalar != 62 && scalar != 34 && scalar != 39
            ==> escape_spec(scalar) == 0);
}

proof fn markup_escape_codes_are_bounded() {
    assert(forall|scalar: u32| #![trigger escape_spec(scalar)] escape_spec(scalar) <= 5);
}

proof fn every_markup_scalar_escapes() {
    assert(forall|scalar: u32|
        #![trigger escape_spec(scalar)]
        escape_spec(scalar) != 0 ==> scalar == 38 || scalar == 60 || scalar == 62 || scalar == 34
            || scalar == 39);
}

spec fn allowed_spec(scalar: u32) -> (allowed: bool) {
    scalar == 9 || scalar == 10 || scalar == 13 || (32 <= scalar && scalar <= 55295) || (57344
        <= scalar && scalar <= 65533) || (65536 <= scalar && scalar <= 1114111)
}

fn xml_character_allowed_matches_production_spec(scalar: u32) -> (agrees: bool)
    ensures
        agrees == true,
{
    let allowed = decision::xml_character_allowed(scalar);
    proof {
        assert(allowed == allowed_spec(scalar));
    }
    true
}

spec fn limit_spec(actual: usize, limit: usize) -> (ok: bool) {
    actual <= limit
}

fn within_limit_matches_production_spec(actual: usize, limit: usize) -> (agrees: bool)
    ensures
        agrees == true,
{
    let accepted = decision::within_limit(actual, limit);
    proof {
        assert(accepted == limit_spec(actual, limit));
    }
    true
}

proof fn limit_check_is_exactly_the_closure_bound() {
    assert(forall|actual: usize, limit: usize|
        #![trigger limit_spec(actual, limit)]
        limit_spec(actual, limit) <==> actual <= limit);
}

spec fn clamped_limit_spec(requested: usize, maximum: usize) -> (value: usize) {
    if requested < maximum {
        requested
    } else {
        maximum
    }
}

fn bounded_limit_matches_production_spec(requested: usize, maximum: usize) -> (agrees: bool)
    ensures
        agrees == true,
{
    let bounded = decision::bounded_limit(requested, maximum);
    proof {
        assert(bounded == clamped_limit_spec(requested, maximum));
    }
    true
}

proof fn clamped_limits_never_exceed_their_maximum() {
    assert(forall|requested: usize, maximum: usize|
        #![trigger clamped_limit_spec(requested, maximum)]
        clamped_limit_spec(requested, maximum) <= maximum && clamped_limit_spec(requested, maximum)
            == (if requested < maximum {
            requested
        } else {
            maximum
        }));
}

spec fn ordinal_spec(index: usize) -> (ordinal: usize) {
    index
}

fn element_ordinal_matches_production_spec(index: usize) -> (agrees: bool)
    ensures
        agrees == true,
{
    let ordinal = decision::element_ordinal(index);
    proof {
        assert(ordinal == ordinal_spec(index));
    }
    true
}

proof fn element_ordinals_are_unique_per_index() {
    assert(forall|i: usize, j: usize|
        #![trigger ordinal_spec(i), ordinal_spec(j)]
        i != j ==> ordinal_spec(i) != ordinal_spec(j));
}

} // verus!
fn main() {
    let _ = markup_characters_escape_to_distinct_entities();
    let _ = xml_control_characters_are_rejected();
    let _ = xml_text_and_supplementary_characters_are_allowed();
    let _ = xml_surrogates_and_overlong_planes_are_rejected();
    let _ = markup_escape_action_matches_production_spec(60);
    let _ = xml_character_allowed_matches_production_spec(0x10FFFF);
    let _ = within_limit_matches_production_spec(128, 128);
    let _ = bounded_limit_matches_production_spec(usize::MAX, 64);
    let _ = element_ordinal_matches_production_spec(7);
    non_markup_characters_pass_through_unescaped();
    markup_escape_codes_are_bounded();
    every_markup_scalar_escapes();
    limit_check_is_exactly_the_closure_bound();
    clamped_limits_never_exceed_their_maximum();
    element_ordinals_are_unique_per_index();
}

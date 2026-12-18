#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "crates/assessment/src/query/q07/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[flux::sig(fn(value: u32) -> bool[value > 0])]
fn flux_query_id_is_valid(value: u32) -> bool {
    decision::query_id_is_valid(value)
}

#[cfg(flux)]
#[flux::sig(fn(version: u16) -> bool[version == 1])]
fn flux_version_is_supported(version: u16) -> bool {
    decision::version_is_supported(version)
}

#[cfg(inventory_verus)]
verus! {
    fn valid_id_is_nonzero(value: u32) {
        let valid = decision::query_id_is_valid(value);
        proof { assert(valid == (value > 0)); }
    }

    fn supported_version_is_exact(value: u16) {
        let supported = decision::version_is_supported(value);
        proof { assert(supported == (value == 1)); }
    }

    fn valid_identifier_has_bounded_shape(bytes: &[u8], maximum: usize) {
        let valid = decision::identifier_is_valid(bytes, maximum);
        proof {
            assert(valid == decision::identifier_is_valid_spec(bytes@, maximum as int));
            assert(valid == (bytes@.len() > 0 && bytes@.len() <= maximum as int
                && forall|i: int| 0 <= i < bytes@.len() ==>
                    if i == 0 {
                        (65 <= bytes@[i] && bytes@[i] <= 90) || (97 <= bytes@[i] && bytes@[i] <= 122)
                    } else {
                        (48 <= bytes@[i] && bytes@[i] <= 57) || (65 <= bytes@[i] && bytes@[i] <= 90)
                            || (97 <= bytes@[i] && bytes@[i] <= 122) || bytes@[i] == 95
                    }));
        }
    }

    fn valid_region_has_bounded_ascii_shape(bytes: &[u8]) {
        let valid = decision::region_is_valid(bytes);
        proof {
            assert(valid == decision::region_is_valid_spec(bytes@));
            assert(valid == (bytes@.len() > 0 && bytes@.len() <= 64
                && forall|i: int| 0 <= i < bytes@.len() ==>
                    ((97 <= bytes@[i] && bytes@[i] <= 122) || (48 <= bytes@[i] && bytes@[i] <= 57) || bytes@[i] == 45)));
        }
    }

    fn binding_decisions_match_example_and_missing_contract() {
        let accepted = decision::decide_parameter_binding(
            true, true, decision::parameter_names_match(b"region", b"region"), true,
        );
        let missing = decision::decide_parameter_binding(
            true, false, decision::parameter_names_match(b"region", b""), false,
        );
        let wrong_type = decision::decide_parameter_binding(
            true, true, decision::parameter_names_match(b"region", b"region"), false,
        );
        let wrong_name = decision::decide_parameter_binding(
            true, true, false, true,
        );
        let unknown = decision::decide_parameter_binding(
            false, true, true, true,
        );
        proof {
            assert(accepted == decision::ParameterBindingDecision::Bound);
            assert(missing == decision::ParameterBindingDecision::Missing);
            assert(wrong_type == decision::ParameterBindingDecision::WrongType);
            assert(wrong_name == decision::ParameterBindingDecision::Unexpected);
            assert(unknown == decision::ParameterBindingDecision::Unexpected);
        }
    }

    fn concrete_decision_examples() {
        let identifier = [b'a'];
        let accepted_identifier = decision::identifier_is_valid(&identifier, 1);
        let bad_identifier_start = [b'9'];
        let rejected_identifier_start = decision::identifier_is_valid(&bad_identifier_start, 64);
        let bad_identifier_tail = [b'a', b'-'];
        let rejected_identifier_tail = decision::identifier_is_valid(&bad_identifier_tail, 64);
        let region = [b'a'];
        let accepted_region = decision::region_is_valid(&region);
        let bad_region_case = [b'U'];
        let rejected_region_case = decision::region_is_valid(&bad_region_case);
        let accepted_region_at_limit = decision::region_is_valid(&[b'a'; 64]);
        let rejected_region_over_limit = decision::region_is_valid(&[b'a'; 65]);
        proof {
            assert(identifier@.len() == 1);
            assert(decision::identifier_start_byte_spec(identifier@[0]));
            assert forall|i: int| 1 <= i < identifier@.len() implies
                decision::identifier_tail_byte_spec(#[trigger] identifier@[i]) by {}
            assert(decision::identifier_is_valid_spec(identifier@, 1));
            assert(accepted_identifier);
            assert(bad_identifier_start@.len() == 1);
            assert(!decision::identifier_start_byte_spec(bad_identifier_start@[0]));
            assert(!decision::identifier_is_valid_spec(bad_identifier_start@, 64));
            assert(!rejected_identifier_start);
            assert(bad_identifier_tail@.len() == 2);
            assert(bad_identifier_tail@[1] == b'-');
            assert(!decision::identifier_tail_byte_spec(bad_identifier_tail@[1]));
            assert(!(forall|i: int| 1 <= i < bad_identifier_tail@.len() ==>
                decision::identifier_tail_byte_spec(bad_identifier_tail@[i]))) by {
                assert(!decision::identifier_tail_byte_spec(bad_identifier_tail@[1]));
            }
            assert(!decision::identifier_is_valid_spec(bad_identifier_tail@, 64));
            assert(!rejected_identifier_tail);
            assert(region@.len() == 1);
            assert(decision::region_byte_spec(region@[0]));
            assert forall|i: int| 0 <= i < region@.len() implies
                decision::region_byte_spec(#[trigger] region@[i]) by {}
            assert(decision::region_is_valid_spec(region@));
            assert(accepted_region);
            assert(bad_region_case@.len() == 1);
            assert(bad_region_case@[0] == b'U');
            assert(!decision::region_byte_spec(bad_region_case@[0]));
            assert(!(forall|i: int| 0 <= i < bad_region_case@.len() ==>
                decision::region_byte_spec(bad_region_case@[i]))) by {
                assert(!decision::region_byte_spec(bad_region_case@[0]));
            }
            assert(!decision::region_is_valid_spec(bad_region_case@));
            assert(!rejected_region_case);
            assert(accepted_region_at_limit);
            assert(!rejected_region_over_limit);
        }
    }
}

#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
verus! {
    #[path = "../../crates/assessment/src/cloud/m03/logic.rs"]
    mod production_logic;

    fn forbidden_is_denial() {
        let response = production_logic::response_class(403);
        proof { assert(response == production_logic::RESPONSE_FORBIDDEN); }
        let scope = production_logic::initial_scope_class(true, true);
        proof { assert(scope == production_logic::SCOPE_INACCESSIBLE); }
    }

    fn selected_scope_requires_twelve_ascii_digits()
        ensures
            production_logic::project_number_is_valid("123456789012"),
            !production_logic::project_number_is_valid("12345678901"),
            !production_logic::project_number_is_valid("12345678901x"),
    {
        let valid = production_logic::project_number_valid("123456789012");
        let short = production_logic::project_number_valid("12345678901");
        let non_digit = production_logic::project_number_valid("12345678901x");
        proof {
            reveal_strlit("123456789012");
            reveal_strlit("12345678901");
            reveal_strlit("12345678901x");
            vstd::string::is_ascii_spec_bytes("123456789012");
            vstd::string::is_ascii_spec_bytes("12345678901");
            vstd::string::is_ascii_spec_bytes("12345678901x");
            assert("123456789012"@ =~= seq!['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1', '2']);
            assert("12345678901"@ =~= seq!['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1']);
            assert("12345678901x"@ =~= seq!['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1', 'x']);
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            reveal(production_logic::project_number_is_valid);
            assert("123456789012".spec_bytes() =~= seq![49u8, 50u8, 51u8, 52u8, 53u8, 54u8, 55u8, 56u8, 57u8, 48u8, 49u8, 50u8]);
            assert("12345678901".spec_bytes() =~= seq![49u8, 50u8, 51u8, 52u8, 53u8, 54u8, 55u8, 56u8, 57u8, 48u8, 49u8]);
            assert("12345678901x".spec_bytes() =~= seq![49u8, 50u8, 51u8, 52u8, 53u8, 54u8, 55u8, 56u8, 57u8, 48u8, 49u8, 120u8]);
            assert(production_logic::project_number_is_valid("123456789012"));
            assert(!production_logic::project_number_is_valid("12345678901"));
            assert(!production_logic::project_number_is_valid("12345678901x"));
            assert(valid == production_logic::project_number_is_valid("123456789012"));
            assert(short == production_logic::project_number_is_valid("12345678901"));
            assert(non_digit == production_logic::project_number_is_valid("12345678901x"));
        }
        assert(valid);
        assert(!short);
        assert(!non_digit);
    }

    fn two_hundred_is_success() {
        let response = production_logic::response_class(200);
        proof { assert(response == production_logic::RESPONSE_SUCCESS); }
    }

    fn success_status_helper_agrees_with_http_class() {
        let success = production_logic::response_class(200);
        proof { assert(success == production_logic::RESPONSE_SUCCESS); }
        let forbidden = production_logic::response_class(403);
        proof { assert(forbidden == production_logic::RESPONSE_FORBIDDEN); }
    }

    fn empty_token_rejected() {
        let token = production_logic::token_class(true, 0, false);
        proof { assert(token == production_logic::TOKEN_EMPTY); }
    }

    fn oversized_token_rejected() {
        let token = production_logic::token_class(true, 4097, false);
        proof { assert(token == production_logic::TOKEN_TOO_LONG); }
    }

    fn absent_token_allowed() {
        let token = production_logic::token_class(false, 0, false);
        proof { assert(token == production_logic::TOKEN_ABSENT); }
    }

    fn bounded_nonempty_token_is_accepted() {
        let token = production_logic::token_class(true, 1, false);
        proof { assert(token == production_logic::TOKEN_VALID); }
    }

    fn repeated_production_token_is_rejected() {
        let token = production_logic::token_class(true, 6, true);
        proof { assert(token == production_logic::TOKEN_REPEATED); }
    }

    fn valid_nonrepeated_token_allowed() {
        let token = production_logic::token_class(true, 6, false);
        proof { assert(token == production_logic::TOKEN_VALID); }
    }

    fn invalid_or_denied_or_stopped_page_is_not_admitted() {
        let invalid = production_logic::admit_page(false, false, false);
        proof { assert(!invalid); }
        let denied = production_logic::admit_page(true, true, false);
        proof { assert(!denied); }
        let stopped = production_logic::admit_page(true, false, true);
        proof { assert(!stopped); }
    }

    fn final_page_completes() {
        let page = production_logic::page_class(true, 2, 4);
        proof { assert(page == production_logic::PAGE_COMPLETE); }
    }

    fn project_width_rule_is_twelve_bytes()
        ensures
            production_logic::project_number_is_valid("123456789012"),
            !production_logic::project_number_is_valid("12345678901"),
    {
        let valid = production_logic::project_number_valid("123456789012");
        let short = production_logic::project_number_valid("12345678901");
        proof {
            reveal_strlit("123456789012");
            reveal_strlit("12345678901");
            vstd::string::is_ascii_spec_bytes("123456789012");
            vstd::string::is_ascii_spec_bytes("12345678901");
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            reveal(production_logic::project_number_is_valid);
            assert("123456789012"@ =~= seq!['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1', '2']);
            assert("12345678901"@ =~= seq!['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1']);
            assert("123456789012".spec_bytes() =~= seq![49u8, 50u8, 51u8, 52u8, 53u8, 54u8, 55u8, 56u8, 57u8, 48u8, 49u8, 50u8]);
            assert("12345678901".spec_bytes() =~= seq![49u8, 50u8, 51u8, 52u8, 53u8, 54u8, 55u8, 56u8, 57u8, 48u8, 49u8]);
            assert(production_logic::project_number_is_valid("123456789012"));
            assert(!production_logic::project_number_is_valid("12345678901"));
            assert(valid == production_logic::project_number_is_valid("123456789012"));
            assert(short == production_logic::project_number_is_valid("12345678901"));
        }
        assert(valid);
        assert(!short);
    }

    fn page_limit_with_token_is_partial() {
        let page = production_logic::page_class(false, 2, 2);
        proof { assert(page == production_logic::PAGE_PARTIAL); }
    }
}

#[cfg(flux)]
#[path = "../../crates/assessment/src/cloud/m03/logic.rs"]
mod production_flux_logic;

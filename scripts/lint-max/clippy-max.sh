#!/bin/sh
# LINT MAX: pedantic + nursery + perf + style + complexity + restriction (individual)
# Restriction is NOT a group: -D clippy::restriction errors as blanket_clippy_restriction_lints.
# Enable the restriction lints that are actually wanted, individually.
# Unknown lints (future_incompatibilities, rust_2021_idioms) and deprecated
# -D unreachable were removed; they broke every run with E0602.
set -e
cargo clippy --locked --workspace --all-targets --all-features --no-deps -- \
  -D warnings -D clippy::all -D clippy::pedantic -D clippy::nursery \
  -D clippy::perf -D clippy::style -D clippy::complexity \
  -D clippy::question_mark_used -D clippy::implicit_return \
  -D clippy::missing_docs_in_private_items -D clippy::arbitrary_source_item_ordering \
  -D clippy::missing_inline_in_public_items -D clippy::single_call_fn \
  -D clippy::missing_errors_doc -D clippy::pub_with_shorthand \
  -D clippy::absolute_paths -D clippy::single_char_lifetime_names \
  -D clippy::must_use_candidate -D clippy::pattern_type_mismatch \
  -D clippy::missing_const_for_fn -D clippy::shadow_reuse \
  -D clippy::map_err_ignore -D clippy::rest_pattern_accessible_field \
  -D clippy::wildcard_enum_match_arm -D clippy::field_scoped_visibility_modifiers \
  -D clippy::missing_trait_methods -D clippy::std_instead_of_core \
  -D clippy::exhaustive_enums -D clippy::min_ident_chars -D clippy::pub_use \
  -D clippy::shadow_unrelated -D clippy::exhaustive_structs \
  -D clippy::decimal_literal_representation -D clippy::std_instead_of_alloc \
  -D clippy::self_named_module_files -D clippy::separated_literal_suffix \
  -D clippy::redundant_pub_crate -D clippy::use_self \
  -D clippy::unseparated_literal_suffix -D clippy::module_name_repetitions \
  -D clippy::unused_trait_names -D clippy::option_if_let_else \
  -D clippy::elidable_lifetime_names -D clippy::or_fun_call \
  -D clippy::impl_trait_in_params -D clippy::multiple_inherent_impl \
  -D clippy::match_same_arms -D clippy::partial_pub_fields \
  -D clippy::too_many_lines -D clippy::shadow_same \
  -D clippy::default_numeric_fallback -D clippy::explicit_iter_loop \
  -D clippy::renamed_function_params -D clippy::clone_on_ref_ptr \
  -D clippy::inline_trait_bounds -D clippy::needless_pass_by_value \
  -D clippy::semicolon_if_nothing_returned -D clippy::return_and_then \
  -D clippy::return_self_not_must_use -D clippy::else_if_without_else \
  -D clippy::decimal_bitwise_operands -D clippy::wildcard_imports \
  -D clippy::integer_division -D clippy::integer_division_remainder_used \
  -D clippy::iter_not_returning_iterator \
  -D dead_code -D unused -D rust_2018_idioms

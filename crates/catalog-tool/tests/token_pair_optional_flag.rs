#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use catalog_tool::overlay::{MemberPath, NameError, TokenPair};

#[test]
fn token_pair_optional_flag_is_exactly_a_bool() -> Result<(), NameError> {
    let pin: fn(&mut TokenPair) -> &mut bool = |pair| &mut pair.optional;
    let mut pair = TokenPair::new(MemberPath::new("Start")?, MemberPath::new("Next")?);
    assert!(!pair.optional);
    *pin(&mut pair) = true;
    assert!(pair.optional);
    Ok(())
}

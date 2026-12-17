use super::*;
use proptest::prelude::*;

#[test]
fn decoder_rejects_trailing_and_wrong_version_data() -> Result<(), Box<dyn Error>> {
    let mut encoded = fixture_bytes()?;
    encoded.push(0);
    assert_eq!(
        AuthoritySnapshot::decode(&encoded),
        Err(AuthorityCodecError::TrailingBytes)
    );
    assert_eq!(
        AuthoritySnapshot::decode(&[0x85, 0x01, 0, 0x80, 0x80, 0x80]),
        Err(AuthorityCodecError::Invalid("unsupported version"))
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_truncation_and_varied_invalid_scope_indices_are_rejected(
        endpoint in 0usize..2,
        invalid_index in 2u8..24,
    ) {
        let encoded = fixture_bytes()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        if encoded.is_empty() {
            return Err(TestCaseError::fail("encoded fixture unexpectedly empty"));
        }
        for end in 0..encoded.len() {
            let Some(prefix) = encoded.get(..end) else {
                return Err(TestCaseError::fail("truncation range invalid"));
            };
            if AuthoritySnapshot::decode(prefix).is_ok() {
                return Err(TestCaseError::fail("truncated fixture decoded successfully"));
            }
        }

        let mut invalid = encoded;
        let locator = [0x81, 0x82, 0, 1];
        let occurrences = invalid
            .windows(locator.len())
            .filter(|window| *window == locator)
            .count();
        if occurrences != 1 {
            return Err(TestCaseError::fail("parent-child locator was not unique"));
        }
        let link_offset = invalid
            .windows(locator.len())
            .position(|window| *window == locator)
            .ok_or_else(|| TestCaseError::fail("parent-child locator missing"))?;
        let index_offset = link_offset
            .checked_add(2)
            .and_then(|offset| offset.checked_add(endpoint))
            .ok_or_else(|| TestCaseError::fail("scope index offset overflow"))?;
        let scope_index = invalid
            .get_mut(index_offset)
            .ok_or_else(|| TestCaseError::fail("scope index byte missing"))?;
        *scope_index = invalid_index;
        if AuthoritySnapshot::decode(&invalid)
            != Err(AuthorityCodecError::Invalid("parent link scope index out of range"))
        {
            return Err(TestCaseError::fail("decoder accepted an invalid scope index"));
        }
    }
}

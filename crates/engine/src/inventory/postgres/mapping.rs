use super::{MAX_CATALOG_BYTES, StoreError, UnobservedScope, decode_scope_key};
use sha2::{Digest, Sha256};

pub(super) fn validate_catalog(catalog: &[u8], digest: &[u8; 32]) -> Result<(), StoreError> {
    if catalog.len() > MAX_CATALOG_BYTES {
        return Err(StoreError::Invalid("catalog size exceeds bounds"));
    }
    if Sha256::digest(catalog).as_slice() != digest {
        return Err(StoreError::CatalogMismatch);
    }
    Ok(())
}

fn age_ms(now: i64, last: i64) -> i64 {
    now.saturating_sub(last).max(0)
}

pub(super) fn unobserved(
    bytes: &[u8],
    last_observed_ms: i64,
    now_ms: i64,
) -> Result<UnobservedScope, StoreError> {
    Ok(UnobservedScope {
        scope: decode_scope_key(bytes)?,
        last_observed_ms,
        age_ms: age_ms(now_ms, last_observed_ms),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_clamps_future_observations_and_saturates_overflow() {
        assert_eq!(age_ms(5000, 3000), 2000);
        assert_eq!(age_ms(3000, 5000), 0);
        assert_eq!(age_ms(i64::MAX, -1), i64::MAX);
        assert!(unobserved(&[], 0, 1).is_err());
    }

    #[test]
    fn catalog_must_match_the_immutable_digest() {
        let digest = Sha256::digest(b"fixture").into();
        assert!(validate_catalog(b"fixture", &digest).is_ok());
        assert!(matches!(
            validate_catalog(b"changed", &digest),
            Err(StoreError::CatalogMismatch)
        ));
    }
}

use super::{MAX_OUTCOME_DETAIL_BYTES, StoreError};

pub(super) fn validate_detail(detail: Option<&str>) -> Result<(), StoreError> {
    match detail {
        Some(text) if text.len() > MAX_OUTCOME_DETAIL_BYTES => {
            Err(StoreError::Invalid("scope outcome detail exceeds bounds"))
        }
        Some(_) => Ok(()),
        None => Ok(()),
    }
}

#![forbid(unsafe_code)]
#![deny(unused_must_use)]
#![recursion_limit = "256"]

pub mod model_credentials;

#[cfg(feature = "discovery")]
mod common;
#[cfg(feature = "discovery")]
pub mod discovery;

#[cfg(feature = "discovery")]
use inventory_engine::limiter::ApiError;
#[cfg(feature = "discovery")]
use thiserror::Error;

#[cfg(feature = "discovery")]
#[derive(Debug, Error)]
pub enum AwsScanError {
    #[error("invalid discovery options: {0}")]
    InvalidOptions(String),
    #[error("invalid AWS response: {0}")]
    InvalidData(String),
    #[error(transparent)]
    Api(#[from] ApiError),
}

#[cfg(feature = "discovery")]
fn validate_region(region: &str) -> Result<(), AwsScanError> {
    if region.is_empty()
        || region.len() > 64
        || !region
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(AwsScanError::InvalidOptions(format!(
            "invalid region: {region}"
        )));
    }
    Ok(())
}

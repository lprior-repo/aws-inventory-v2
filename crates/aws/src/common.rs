use std::fmt::Debug;
use std::time::{Duration, SystemTime};

use aws_sdk_sts::error::{ProvideErrorMetadata, SdkError};
use aws_smithy_types::retry::ProvideErrorKind;
use aws_smithy_types::{DateTime, date_time::Format};
use inventory_engine::limiter::{ApiError, MAX_RETRY_AFTER_MS, RetryAfter, RetryKind};

use crate::AwsScanError;

const MAX_RETRY_HINT_BYTES: usize = 128;
const MAX_RETRY_HEADER_VALUES: usize = 8;

pub(crate) fn required(value: Option<&str>, field: &str) -> Result<String, AwsScanError> {
    value
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| AwsScanError::InvalidData(format!("AWS response lacks {field}")))
}
#[cfg(test)]
mod property_tests;

#[cfg(test)]
mod tests;

mod retry_hints;
pub(crate) use retry_hints::sdk_error;
mod error_classification;
use error_classification::classify_sdk_error;
pub(crate) use error_classification::error_category;

#[cfg(test)]
use retry_hints::{
    attach_hint, combine_hints, header_hints, parse_retry_after_seconds, parse_standard_retry_after,
};

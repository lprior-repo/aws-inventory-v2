use super::{
    MAX_RETRY_HEADER_VALUES, attach_hint, header_hints, parse_retry_after_seconds,
    parse_standard_retry_after, sdk_error,
};
use aws_sdk_sts::{
    config::http::HttpResponse, error::SdkError,
    operation::get_caller_identity::GetCallerIdentityError,
};
use aws_smithy_types::body::SdkBody;
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};
use std::time::{Duration, UNIX_EPOCH};

mod unsupported_endpoint_does_not_retry_and_decode_failure_does_not_expose_body;

#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod context;
pub mod dispatch;
mod error;
mod input;
mod latency;
mod page;
mod response_body;
mod response_metadata;
mod stats;
mod transport;
mod wire_presence;

pub use aws_smithy_runtime_api::client::http::SharedHttpClient;
pub use aws_types::region::Region;
pub use context::{
    Context, ContextOptions, DEFAULT_MAX_BODY_BYTES, StatisticsHandle, WireResponse,
};
pub use error::{
    CREDENTIAL_PROVIDER_THROTTLED, SdkErrorKind, SdkServiceError, exact_f32, exact_f64,
    header_body_codes_disagree, map_sdk_error, narrow_f32,
};
pub use input::{operation_input_fields, operation_input_fields_sorted, operation_text_input};
pub use latency::{ApiLatencySummary, LatencySummary, ServiceLatencySummary, duration_ns};
pub use page::{InvokeFuture, Page};
pub use response_metadata::{
    ResponseBodyEof, ResponseCapture, ResponseCaptureInterceptor, ResponseMetadata,
    drops_endpoint_prefix, local_control_uri, response_capture,
};
pub use stats::Statistics;
pub use transport::{
    BodyLimitError, DEFAULT_CONNECT_TIMEOUT, HttpClientOptions, IDLE_TIMEOUT_RANGE,
    prefetch_dns, shared_http_client,
};
pub use wire_presence::{WirePresence, WirePresenceInterceptor, WireProtocol, wire_presence};

#[cfg(feature = "turnstile-bench")]
pub async fn benchmark_turnstile_8000() -> u64 {
    transport::benchmark_turnstile_8000().await
}

#[cfg(test)]
#[track_caller]
fn check_eq<T: std::fmt::Debug + PartialEq>(actual: T, expected: T) -> std::io::Result<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "{} expected {expected:?}, got {actual:?}",
            std::panic::Location::caller()
        )))
    }
}

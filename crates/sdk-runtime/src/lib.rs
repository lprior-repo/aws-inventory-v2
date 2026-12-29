#![cfg_attr(
    test,
    allow(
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
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod context;
pub mod dispatch;
mod error;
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
    ClockOffset, Context, ContextOptions, DEFAULT_MAX_BODY_BYTES, RegionalCallScope,
    StatisticsHandle, WireResponse,
};
pub use error::{
    CREDENTIAL_PROVIDER_THROTTLED, SdkErrorKind, SdkServiceError, exact_f32, exact_f64,
    header_body_codes_disagree, map_sdk_error, narrow_f32,
};
pub use latency::{ApiLatencySummary, LatencySummary, ServiceLatencySummary, duration_ns};
pub use page::Page;
pub use response_metadata::{ResponseBodyEof, drops_endpoint_prefix, local_control_uri};
pub use stats::{EndpointPhaseHistogram, Statistics};
pub use transport::{
    BodyLimitError, DEFAULT_CONNECT_TIMEOUT, HttpClientOptions, IDLE_TIMEOUT_RANGE, prefetch_dns,
    shared_http_client,
};
pub use wire_presence::WireProtocol;

#[cfg(feature = "test-dns-confirmation")]
pub mod test_support {
    pub async fn confirmed_dns_absence() -> Result<inventory_engine::limiter::ApiError, String> {
        crate::transport::confirmed_absent_api_error().await
    }
}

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

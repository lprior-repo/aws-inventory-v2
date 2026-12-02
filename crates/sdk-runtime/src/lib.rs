#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod context;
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
pub use context::{Context, ContextOptions, StatisticsHandle, DEFAULT_MAX_BODY_BYTES};
pub use error::{
    header_body_codes_disagree, map_sdk_error, narrow_f32, SdkErrorKind, SdkServiceError,
};
pub use latency::{ApiLatencySummary, LatencySummary, ServiceLatencySummary};
pub use page::{InvokeFuture, Page};
pub use response_metadata::{
    response_capture, ResponseBodyEof, ResponseCapture, ResponseCaptureInterceptor,
    ResponseMetadata,
};
pub use stats::Statistics;
pub use transport::{
    shared_http_client, BodyLimitError, HttpClientOptions, DEFAULT_CONNECT_TIMEOUT,
    DEFAULT_MAX_CONNECTIONS, IDLE_TIMEOUT_RANGE,
};
pub use wire_presence::{wire_presence, WirePresence, WirePresenceInterceptor, WireProtocol};

#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod context;
mod error;
mod latency;
mod page;
mod response_metadata;
mod stats;
mod transport;

pub use aws_smithy_runtime_api::client::http::SharedHttpClient;
pub use aws_types::region::Region;
pub use context::{Context, ContextOptions, DEFAULT_MAX_BODY_BYTES, StatisticsHandle};
pub use error::{SdkErrorKind, SdkServiceError, header_body_codes_disagree, map_sdk_error};
pub use latency::{ApiLatencySummary, LatencySummary, ServiceLatencySummary};
pub use page::Page;
pub use response_metadata::{
    ResponseCapture, ResponseCaptureInterceptor, ResponseMetadata, response_capture,
};
pub use stats::Statistics;
pub use transport::{BodyLimitError, HttpClientOptions, shared_http_client};

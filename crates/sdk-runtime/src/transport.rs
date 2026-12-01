use std::fmt;
use std::time::Duration;

use aws_smithy_http_client::{Builder, tls};
use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::client::{
    http::{
        HttpClient, HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpClient,
        SharedHttpConnector,
    },
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::body::SdkBody;
use futures_util::stream;
use http_body::Frame;
use http_body_util::{BodyExt, StreamBody};
use inventory_engine::limiter::ApiError;
use thiserror::Error;

use crate::stats::SharedStatistics;

#[derive(Clone, Debug)]
pub struct HttpClientOptions {
    pub pool_idle_timeout: Option<Duration>,
    pub max_idle_per_host: usize,
    pub native_roots: bool,
    pub extra_ca_pem: Option<Vec<u8>>,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            pool_idle_timeout: Some(Duration::from_secs(90)),
            max_idle_per_host: 50,
            native_roots: true,
            extra_ca_pem: None,
        }
    }
}

pub fn shared_http_client(options: HttpClientOptions) -> Result<SharedHttpClient, ApiError> {
    let mut trust_store = if options.native_roots {
        tls::TrustStore::default()
    } else {
        tls::TrustStore::empty()
    };
    if let Some(ca_bundle) = options.extra_ca_pem {
        trust_store.add_pem_certificate(ca_bundle);
    }
    let context = tls::TlsContext::builder()
        .with_trust_store(trust_store)
        .build()
        .map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
    Ok(Builder::new()
        .pool_idle_timeout(options.pool_idle_timeout)
        .pool_max_idle_per_host(options.max_idle_per_host)
        .tls_provider(tls::Provider::Rustls(
            tls::rustls_provider::CryptoMode::AwsLc,
        ))
        .tls_context(context)
        .build_https())
}

#[derive(Debug, Error)]
pub enum BodyLimitError {
    #[error("SDK response body exceeds configured maximum of {limit} bytes")]
    TooLarge { limit: usize },
}

#[derive(Clone)]
pub(crate) struct CappedHttpClient {
    inner: SharedHttpClient,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl CappedHttpClient {
    pub(crate) fn new(
        inner: SharedHttpClient,
        max_body_bytes: usize,
        stats: SharedStatistics,
    ) -> Self {
        Self {
            inner,
            max_body_bytes,
            stats,
        }
    }
}

impl fmt::Debug for CappedHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedHttpClient")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpClient for CappedHttpClient {
    fn http_connector(
        &self,
        settings: &HttpConnectorSettings,
        components: &RuntimeComponents,
    ) -> SharedHttpConnector {
        SharedHttpConnector::new(CappedConnector {
            inner: self.inner.http_connector(settings, components),
            max_body_bytes: self.max_body_bytes,
            stats: self.stats.clone(),
        })
    }
}

struct CappedConnector {
    inner: SharedHttpConnector,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl fmt::Debug for CappedConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedConnector")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpConnector for CappedConnector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        self.stats.request_sent();
        let stats = self.stats.clone();
        let max_body_bytes = self.max_body_bytes;
        let inner = self.inner.call(request);
        HttpConnectorFuture::new(async move {
            let response = match inner.await {
                Ok(response) => response,
                Err(error) => {
                    stats.request_error();
                    return Err(error);
                }
            };
            let http_error = u16::from(response.status()) >= 400;
            if http_error {
                stats.request_error();
            }
            match bounded_response(response, max_body_bytes, stats.clone(), http_error) {
                Ok(response) => Ok(response),
                Err(error) => {
                    if !http_error {
                        stats.request_error();
                    }
                    Err(ConnectorError::other(Box::new(error), None))
                }
            }
        })
    }
}

fn bounded_response(
    mut response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
) -> Result<HttpResponse, BodyLimitError> {
    let body = response.take_body();
    let maximum = u64_or_max(limit);
    if body.content_length().is_some_and(|size| size > maximum) {
        return Err(BodyLimitError::TooLarge { limit });
    }
    let capped_body = stream::try_unfold((body, 0_u64), move |(mut body, total)| {
        let stats = stats.clone();
        async move {
            match body.frame().await {
                None => Ok(None),
                Some(Err(error)) => {
                    if !http_error {
                        stats.request_error();
                    }
                    Err(error)
                }
                Some(Ok(frame)) => match frame.into_data() {
                    Ok(bytes) => {
                        let chunk_size = u64_or_max(bytes.len());
                        stats.bytes_read(chunk_size);
                        let next_total = match total.checked_add(chunk_size) {
                            Some(total) if total <= maximum => total,
                            _ => {
                                if !http_error {
                                    stats.request_error();
                                }
                                let error: BoxError = Box::new(BodyLimitError::TooLarge { limit });
                                return Err(error);
                            }
                        };
                        Ok(Some((Frame::data(bytes), (body, next_total))))
                    }
                    Err(frame) => Ok(Some((frame, (body, total)))),
                },
            }
        }
    });
    *response.body_mut() = SdkBody::from_body_1_x(StreamBody::new(capped_body));
    Ok(response)
}

fn u64_or_max(value: usize) -> u64 {
    u64::try_from(value).map_or(u64::MAX, preserve)
}
fn preserve<T>(value: T) -> T {
    value
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use aws_smithy_runtime_api::http::{Response, StatusCode};
    use aws_smithy_types::body::SdkBody;
    use bytes::Bytes;
    use http_body_util::{BodyExt, StreamBody};

    use super::{BodyLimitError, bounded_response};
    use crate::stats::SharedStatistics;

    type TestResult<T = ()> = Result<T, Box<dyn Error>>;

    fn ensure(condition: bool, message: &str) -> TestResult {
        if condition {
            Ok(())
        } else {
            Err(std::io::Error::other(message.to_owned()).into())
        }
    }

    fn response(body: SdkBody) -> TestResult<Response> {
        let status = StatusCode::try_from(200_u16).map_err(std::io::Error::other)?;
        Ok(Response::new(status, body))
    }

    #[tokio::test]
    async fn chunked_body_is_capped_while_sdk_consumes_it() -> TestResult {
        let chunks = [
            Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"ab"))),
            Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"cd"))),
        ];
        let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
        ensure(
            body.content_length().is_none(),
            "stream content length should be unknown",
        )?;
        let statistics = SharedStatistics::default();
        let mut response = bounded_response(response(body)?, 3, statistics.clone(), false)?;
        let result = response.body_mut().collect().await;
        ensure(
            matches!(
                result,
                Err(error) if error
                    .downcast_ref::<BodyLimitError>()
                    .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 3 }))
            ),
            "chunked response should exceed the body limit",
        )?;
        ensure(
            statistics.snapshot().bytes_read == 4,
            "bytes read should be four",
        )?;
        ensure(
            statistics.snapshot().request_errors == 1,
            "request errors should be one",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn body_at_limit_is_forwarded_without_a_second_buffer() -> TestResult {
        let chunks = [Ok::<_, std::convert::Infallible>(http_body::Frame::data(
            Bytes::from_static(b"abc"),
        ))];
        let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
        let statistics = SharedStatistics::default();
        let mut response = bounded_response(response(body)?, 3, statistics.clone(), false)?;
        let output = response
            .body_mut()
            .collect()
            .await
            .map_err(std::io::Error::other)?;
        ensure(
            output.to_bytes().as_ref() == b"abc",
            "body bytes should be forwarded",
        )?;
        ensure(
            statistics.snapshot().bytes_read == 3,
            "bytes read should be three",
        )?;
        Ok(())
    }

    #[test]
    fn known_oversized_body_is_rejected_without_reading() -> TestResult {
        let body = SdkBody::from(Bytes::from_static(b"abcd"));
        let statistics = SharedStatistics::default();
        ensure(
            matches!(
                bounded_response(response(body)?, 3, statistics.clone(), false),
                Err(BodyLimitError::TooLarge { limit: 3 })
            ),
            "known oversized body should be rejected",
        )?;
        ensure(
            statistics.snapshot().bytes_read == 0,
            "bytes read should remain zero",
        )?;
        Ok(())
    }

    #[test]
    fn valid_extra_ca_is_accepted_by_https_client_builder() -> TestResult {
        let _client = super::shared_http_client(super::HttpClientOptions {
            native_roots: false,
            extra_ca_pem: Some(
                include_bytes!("../../harness/tests/proxy/amazon-root-ca-1.crt").to_vec(),
            ),
            ..Default::default()
        })?;
        Ok(())
    }
}

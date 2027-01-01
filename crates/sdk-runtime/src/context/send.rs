use std::error::Error;
use std::fmt;
use std::future::Future;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime};

use aws_smithy_runtime::client::auth::no_auth::{NO_AUTH_SCHEME_ID, NoAuthScheme};
use aws_smithy_runtime::client::identity::IdentityCache;
use aws_smithy_runtime::client::identity::no_auth::NoAuthIdentityResolver;
use aws_smithy_runtime::client::orchestrator::endpoints::StaticUriEndpointResolver;
use aws_smithy_runtime::client::retries::strategy::NeverRetryStrategy;
use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::auth::static_resolver::StaticAuthSchemeOptionResolver;
use aws_smithy_runtime_api::client::http::{
    HttpClient, HttpConnector, HttpConnectorSettings, SharedHttpConnector,
};
use aws_smithy_runtime_api::client::interceptors::error::InterceptorError;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::{ConnectorError, SdkError};
use aws_smithy_runtime_api::client::runtime_components::{
    RuntimeComponents, RuntimeComponentsBuilder,
};
use aws_smithy_types::body::SdkBody;
use aws_smithy_types::error::ErrorMetadata;
use aws_smithy_types::error::metadata::{EMPTY_ERROR_METADATA, ProvideErrorMetadata};
use aws_smithy_types::retry::{ErrorKind, ProvideErrorKind};
use aws_types::SdkConfig;
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Version};
use http_body_util::BodyExt;
use inventory_engine::limiter::ApiError;

use super::Context;
use crate::BodyLimitError;
use crate::error::{SdkErrorKind, SdkServiceError, map_sdk_error};
use crate::response_metadata::ResponseBodyEof;
use crate::wire_presence::{PRESENCE_INTERCEPTOR, WireProtocol, scan};

#[derive(Debug)]
pub(crate) struct Unmodeled;

impl fmt::Display for Unmodeled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("unhandled error")
    }
}

impl Error for Unmodeled {}

impl ProvideErrorMetadata for Unmodeled {
    fn meta(&self) -> &ErrorMetadata {
        &EMPTY_ERROR_METADATA
    }
}

impl ProvideErrorKind for Unmodeled {
    fn retryable_error_kind(&self) -> Option<ErrorKind> {
        None
    }

    fn code(&self) -> Option<&str> {
        None
    }
}

#[derive(Debug)]
struct Coded {
    meta: ErrorMetadata,
    retry: Option<ErrorKind>,
}

impl fmt::Display for Coded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.meta, formatter)
    }
}

impl Error for Coded {}

impl ProvideErrorMetadata for Coded {
    fn meta(&self) -> &ErrorMetadata {
        &self.meta
    }
}

impl ProvideErrorKind for Coded {
    fn retryable_error_kind(&self) -> Option<ErrorKind> {
        self.retry
    }

    fn code(&self) -> Option<&str> {
        self.meta.code()
    }
}

type WireError = SdkError<Unmodeled, HttpResponse>;

#[derive(Debug)]
pub struct WireResponse {
    response: HttpResponse,
    body: Bytes,
}

impl WireResponse {
    pub fn status(&self) -> u16 {
        self.response.status().as_u16()
    }

    pub fn body(&self) -> &Bytes {
        &self.body
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.response.headers().get(name)
    }

    pub fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::with_capacity(self.response.headers().len());
        self.response
            .headers()
            .iter_bytes()
            .for_each(|(name, value)| {
                if let (Ok(resolved_name), Ok(resolved_value)) = (
                    HeaderName::from_bytes(name.as_bytes()),
                    HeaderValue::from_bytes(value),
                ) {
                    headers.append(resolved_name, resolved_value);
                }
            });
        headers
    }

    pub fn http_version(&self) -> Option<Version> {
        self.response.extension::<Version>().copied()
    }

    pub fn body_complete(&self) -> Option<Instant> {
        self.response
            .extension::<ResponseBodyEof>()
            .and_then(ResponseBodyEof::completed_at)
    }

    pub fn undecodable(self) -> SdkServiceError {
        map_sdk_error(&WireError::service_error(Unmodeled, self.response))
    }

    pub fn malformed(self, source: BoxError) -> SdkServiceError {
        map_sdk_error(&WireError::response_error(source, self.response))
    }

    pub fn service_error(self, meta: ErrorMetadata, retry: Option<ErrorKind>) -> SdkServiceError {
        map_sdk_error(&SdkError::service_error(
            Coded { meta, retry },
            self.response,
        ))
    }

    pub fn presence(
        self,
        protocol: WireProtocol,
        names: &[String],
    ) -> Result<(Self, Vec<bool>), SdkServiceError> {
        match scan(protocol, names, &self.body, true) {
            Ok(present) => Ok((self, present)),
            Err(error) => {
                let source =
                    InterceptorError::read_after_deserialization(PRESENCE_INTERCEPTOR, error);
                Err(map_sdk_error(&WireError::response_error(
                    source,
                    self.response,
                )))
            }
        }
    }
}

fn components() -> Result<&'static RuntimeComponents, ApiError> {
    static COMPONENTS: OnceLock<Result<RuntimeComponents, String>> = OnceLock::new();
    COMPONENTS
        .get_or_init(|| {
            RuntimeComponentsBuilder::new("inventory-wire")
                .with_auth_scheme_option_resolver(Some(StaticAuthSchemeOptionResolver::new(vec![
                    NO_AUTH_SCHEME_ID,
                ])))
                .with_endpoint_resolver(Some(StaticUriEndpointResolver::http_localhost(0)))
                .with_auth_scheme(NoAuthScheme::new())
                .with_identity_cache(Some(IdentityCache::no_cache()))
                .with_identity_resolver(NO_AUTH_SCHEME_ID, NoAuthIdentityResolver::new())
                .with_retry_strategy(Some(NeverRetryStrategy::new()))
                .build()
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|detail| ApiError::InvalidConfig(detail.clone()))
}

pub(super) fn connector(config: &SdkConfig) -> Result<SharedHttpConnector, ApiError> {
    let client = config.http_client().ok_or_else(|| {
        ApiError::InvalidConfig("AWS SDK config did not provide an HTTP client".into())
    })?;
    Ok(client.http_connector(&HttpConnectorSettings::default(), components()?))
}

impl SdkServiceError {
    #[must_use]
    pub fn dispatch_failure(source: BoxError) -> Self {
        map_sdk_error(&WireError::dispatch_failure(ConnectorError::other(
            source, None,
        )))
    }

    #[must_use]
    pub fn construction_failure(source: BoxError) -> Self {
        map_sdk_error(&WireError::construction_failure(source))
    }
}

impl Context {
    pub async fn send_signed<F>(&self, signed: F) -> Result<WireResponse, SdkServiceError>
    where
        F: Future<Output = Result<http::Request<Bytes>, SdkServiceError>>,
    {
        let scope = self.metric_scope.clone();
        self.await_sdk(async {
            let mut request = HttpRequest::try_from(signed.await?.map(SdkBody::from))
                .map_err(|error| SdkServiceError::dispatch_failure(BoxError::from(error)))?;
            if let Some(present_scope) = scope {
                request.add_extension(present_scope);
            }
            let mut response = self
                .connector
                .call(request)
                .await
                .map_err(|error| map_sdk_error(&WireError::dispatch_failure(error)))?;
            self.shared
                .clock
                .observe(response.headers().get("date"), SystemTime::now());
            let body = std::mem::replace(response.body_mut(), SdkBody::taken());
            match body.collect().await {
                Ok(collected) => {
                    let next_body = collected.to_bytes();
                    *response.body_mut() = SdkBody::from(next_body.clone());
                    Ok(WireResponse {
                        response,
                        body: next_body,
                    })
                }
                Err(error) => {
                    let interrupted = response.status().is_success()
                        && error.downcast_ref::<BodyLimitError>().is_none();
                    let mut mapped = map_sdk_error(&WireError::response_error(error, response));
                    if interrupted && mapped.kind == SdkErrorKind::Permanent {
                        mapped.kind = SdkErrorKind::Transient;
                    }
                    Err(mapped)
                }
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests;

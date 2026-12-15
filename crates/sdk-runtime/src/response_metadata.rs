use std::net::IpAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::{
    endpoint::EndpointPrefix,
    interceptors::{
        Intercept,
        context::{
            AfterDeserializationInterceptorContextRef, BeforeTransmitInterceptorContextMut,
            FinalizerInterceptorContextRef,
        },
    },
    orchestrator::Metadata,
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::config_bag::ConfigBag;
use aws_types::endpoint_config::EndpointUrl;
use http::{HeaderMap, HeaderName, HeaderValue, Uri, Version};

use inventory_core::record::Record;

use crate::{error::SdkServiceError, page::Page};

#[derive(Clone, Debug, Default)]
pub struct ResponseBodyEof(Arc<OnceLock<Instant>>);

impl ResponseBodyEof {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_complete(&self) {
        self.0.get_or_init(Instant::now);
    }

    pub fn completed_at(&self) -> Option<Instant> {
        self.0.get().copied()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResponseMetadata {
    pub headers: HeaderMap,
    pub http_version: Option<Version>,
}

#[derive(Clone, Debug, Default)]
struct CapturedResponseState {
    metadata: Option<ResponseMetadata>,
    decode_started: Option<Instant>,
    decode_ns: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ResponseCapture {
    state: Arc<Mutex<CapturedResponseState>>,
}

impl ResponseCapture {
    pub fn take(&self) -> Result<ResponseMetadata, SdkServiceError> {
        let metadata = lock_capture_state(&self.state).metadata.take();
        metadata.ok_or_else(|| {
            SdkServiceError::internal("successful SDK response metadata was not captured")
        })
    }

    /// Convert the captured SDK output after taking its response metadata.
    pub fn finish_page(
        &self,
        convert: impl FnOnce() -> Result<Record, SdkServiceError>,
    ) -> Result<Page, SdkServiceError> {
        let response = self
            .take()
            .map_err(|error| error.with_decode_ns(self.decode_ns()))?;
        let conversion_started = Instant::now();
        let record_result = convert();
        let conversion_ns = crate::latency::duration_ns(conversion_started.elapsed());
        let decode_ns = self
            .decode_ns()
            .map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
        let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
        Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
    }

    pub fn decode_started(&self) -> Option<Instant> {
        lock_capture_state(&self.state).decode_started
    }

    pub fn decode_ns(&self) -> Option<u64> {
        lock_capture_state(&self.state).decode_ns
    }
}

fn lock_capture_state(
    state: &Mutex<CapturedResponseState>,
) -> std::sync::MutexGuard<'_, CapturedResponseState> {
    match state.lock() {
        Ok(state) => state,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[derive(Debug)]
pub struct ResponseCaptureInterceptor {
    state: Arc<Mutex<CapturedResponseState>>,
}

pub fn response_capture() -> (ResponseCapture, ResponseCaptureInterceptor) {
    let state = Arc::new(Mutex::new(CapturedResponseState::default()));
    (
        ResponseCapture {
            state: Arc::clone(&state),
        },
        ResponseCaptureInterceptor { state },
    )
}
pub fn drops_endpoint_prefix(service: &str, prefix: &str, endpoint: &str) -> bool {
    fixed_prefix(service, prefix) && loopback_https_override(endpoint)
}

fn loopback_https_override(endpoint: &str) -> bool {
    let Ok(uri) = endpoint.parse::<Uri>() else {
        return false;
    };
    uri.scheme_str() == Some("https")
        && uri.authority().is_some_and(|authority| {
            let host = authority.host();
            let literal = host
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap_or(host);
            !authority.as_str().contains('@')
                && (host.eq_ignore_ascii_case("localhost")
                    || literal.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
        })
}

// Only fixed Smithy labels for services in the inventory catalog. Dynamic
// prefixes (notably bucket names) must retain their routing semantics.
fn fixed_prefix(service: &str, prefix: &str) -> bool {
    matches!(
        (service, prefix),
        ("IoTSiteWise", "api." | "data." | "monitor.")
            | ("IoTTwinMaker" | "MWAA" | "WorkSpaces Thin Client", "api.")
            | ("deadline", "management.")
            | ("DevOps Agent", "cp." | "dp.")
            | ("HealthLake", "datatransformation.")
            | (
                "Omics",
                "analytics-" | "control-storage-" | "tags-" | "workflows-"
            )
            | (
                "Location",
                "cp.geofencing."
                    | "cp.maps."
                    | "cp.metadata."
                    | "cp.places."
                    | "cp.routes."
                    | "cp.tracking."
                    | "geofencing."
                    | "metadata."
                    | "tracking."
            )
    )
}

// S3 Control resolves the account subdomain itself, outside EndpointPrefix.
// The signed account header still identifies the account on the emulator.
pub fn local_control_uri(endpoint: &str, request: &str, account: &str) -> Option<String> {
    if account.len() != 12
        || !account.bytes().all(|byte| byte.is_ascii_digit())
        || !loopback_https_override(endpoint)
    {
        return None;
    }
    let base = endpoint.parse::<Uri>().ok()?;
    let mut parts = request.parse::<Uri>().ok()?.into_parts();
    let authority = base.authority()?;
    let suffix = parts
        .authority
        .as_ref()?
        .as_str()
        .strip_prefix(account)?
        .strip_prefix('.')?;
    if parts.scheme != base.scheme().cloned() || suffix != authority.as_str() {
        return None;
    }
    parts.authority = Some(authority.clone());
    Some(Uri::from_parts(parts).ok()?.to_string())
}

impl Intercept for ResponseCaptureInterceptor {
    fn name(&self) -> &'static str {
        "inventory-response-metadata-capture"
    }

    fn modify_before_retry_loop(
        &self,
        _context: &mut BeforeTransmitInterceptorContextMut<'_>,
        _runtime_components: &RuntimeComponents,
        cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if let (Some(prefix), Some(metadata)) =
            (cfg.load::<EndpointPrefix>(), cfg.load::<Metadata>())
            && fixed_prefix(metadata.service(), prefix.as_str())
            && cfg
                .load::<EndpointUrl>()
                .is_some_and(|endpoint| loopback_https_override(&endpoint.0))
        {
            cfg.interceptor_state().unset::<EndpointPrefix>();
        }
        Ok(())
    }

    fn modify_before_signing(
        &self,
        context: &mut BeforeTransmitInterceptorContextMut<'_>,
        _runtime_components: &RuntimeComponents,
        cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if cfg
            .load::<Metadata>()
            .is_some_and(|metadata| metadata.service() == "S3 Control")
            && let Some(endpoint) = cfg.load::<EndpointUrl>()
            && let Some(account) = context.request().headers().get("x-amz-account-id")
            && let Some(uri) = local_control_uri(&endpoint.0, context.request().uri(), account)
        {
            context.request_mut().set_uri(uri)?;
        }
        Ok(())
    }

    fn read_after_deserialization(
        &self,
        context: &AfterDeserializationInterceptorContextRef<'_>,
        _runtime_components: &RuntimeComponents,
        _cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let Some(body_eof) = context
            .response()
            .extension::<ResponseBodyEof>()
            .and_then(ResponseBodyEof::completed_at)
        else {
            return Ok(());
        };
        let decode_started = body_eof;
        let elapsed = crate::latency::duration_ns(body_eof.elapsed());
        let mut state = lock_capture_state(&self.state);
        state.decode_started = Some(decode_started);
        state.decode_ns = Some(elapsed);
        Ok(())
    }
    fn read_after_execution(
        &self,
        context: &FinalizerInterceptorContextRef<'_>,
        _runtime_components: &RuntimeComponents,
        _cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if !matches!(context.output_or_error(), Some(Ok(_))) {
            return Ok(());
        }
        let Some(response) = context.response() else {
            return Ok(());
        };
        let captured = ResponseMetadata {
            headers: capture_headers(response.headers())?,
            http_version: response.extension::<Version>().copied(),
        };
        lock_capture_state(&self.state).metadata = Some(captured);
        Ok(())
    }
}
fn capture_headers(headers: &aws_smithy_runtime_api::http::Headers) -> Result<HeaderMap, BoxError> {
    headers
        .iter_bytes()
        .try_fold(HeaderMap::new(), |mut result, (name, value)| {
            result.append(
                HeaderName::from_bytes(name.as_bytes())?,
                HeaderValue::from_bytes(value)?,
            );
            Ok(result)
        })
}

#[cfg(test)]
mod tests {
    use aws_smithy_runtime_api::box_error::BoxError;

    use aws_smithy_runtime_api::client::{
        interceptors::{
            Intercept,
            context::{
                AfterDeserializationInterceptorContextRef, FinalizerInterceptorContextRef, Input,
                InterceptorContext, Output,
            },
        },
        runtime_components::RuntimeComponentsBuilder,
    };
    use aws_smithy_runtime_api::http::{Response, StatusCode};
    use aws_smithy_types::{body::SdkBody, config_bag::ConfigBag};
    use http::{HeaderMap, HeaderValue, Version};
    use inventory_core::record::{Record, Value};

    use super::{
        CapturedResponseState, ResponseBodyEof, ResponseCapture, ResponseMetadata, response_capture,
    };
    use crate::error::SdkServiceError;
    use std::fmt::Debug;
    use std::{
        cell::Cell,
        sync::{Arc, Mutex},
    };

    fn ensure_eq<T: Debug + PartialEq>(
        actual: T,
        expected: T,
        message: &str,
    ) -> Result<(), BoxError> {
        if actual == expected {
            Ok(())
        } else {
            Err(
                std::io::Error::other(format!("{message}: expected {expected:?}, got {actual:?}"))
                    .into(),
            )
        }
    }

    #[test]
    fn finish_page_retains_headers_version_and_optional_decode_timing() -> Result<(), BoxError> {
        let record = Record::encode(&Value::Map(Default::default()))?;
        let mut headers = HeaderMap::new();
        headers.insert("x-amz-request-id", HeaderValue::from_static("captured-123"));
        for sdk_ns in [None, Some(u64::MAX)] {
            let metadata = ResponseMetadata {
                headers: headers.clone(),
                http_version: Some(Version::HTTP_2),
            };
            let capture = ResponseCapture {
                state: Arc::new(Mutex::new(CapturedResponseState {
                    metadata: Some(metadata),
                    decode_ns: sdk_ns,
                    ..CapturedResponseState::default()
                })),
            };
            let page = capture.finish_page(|| {
                if capture.take().is_ok() {
                    return Err(SdkServiceError::internal(
                        "metadata must be taken before conversion",
                    ));
                }
                Ok(record.clone())
            })?;
            ensure_eq(&page.record, &record, "record retained")?;
            ensure_eq(&page.headers, &headers, "headers retained")?;
            ensure_eq(
                page.http_version,
                Some(Version::HTTP_2),
                "HTTP version retained",
            )?;
            ensure_eq(
                page.decode_ns(),
                sdk_ns,
                "unknown or saturated timing retained",
            )?;
        }
        Ok(())
    }

    #[test]
    fn finish_page_reports_missing_metadata_without_converting() -> Result<(), BoxError> {
        let capture = ResponseCapture {
            state: Arc::new(Mutex::new(CapturedResponseState {
                decode_ns: Some(7),
                ..CapturedResponseState::default()
            })),
        };
        let converted = Cell::new(false);
        let failure = capture.finish_page(|| {
            converted.set(true);
            Err(SdkServiceError::internal("converter should not be called"))
        });
        let error = failure
            .err()
            .ok_or_else(|| std::io::Error::other("missing capture error"))?;
        ensure_eq(converted.get(), false, "converter not called")?;
        ensure_eq(
            error.decode_ns(),
            Some(7),
            "capture error preserves SDK-only timing",
        )?;
        ensure_eq(
            error.message.as_str(),
            "successful SDK response metadata was not captured",
            "capture error retained",
        )
    }

    #[test]
    fn finish_page_keeps_converter_error_with_saturated_decode_timing() -> Result<(), BoxError> {
        let capture = ResponseCapture {
            state: Arc::new(Mutex::new(CapturedResponseState {
                metadata: Some(ResponseMetadata {
                    headers: HeaderMap::new(),
                    http_version: None,
                }),
                decode_ns: Some(u64::MAX),
                ..CapturedResponseState::default()
            })),
        };
        let converter_error = SdkServiceError::internal("converter failure");
        let failure = capture.finish_page(|| Err(converter_error.clone()));
        ensure_eq(
            failure,
            Err(converter_error.with_decode_ns(Some(u64::MAX))),
            "converter error consumed metadata and retains combined timing",
        )
    }

    #[test]
    fn successful_execution_captures_real_response_headers() -> Result<(), BoxError> {
        let (capture, interceptor) = response_capture();
        let mut response = Response::new(StatusCode::try_from(200_u16)?, SdkBody::empty());
        response
            .headers_mut()
            .try_insert("x-amz-request-id", "captured-123")?;
        response.add_extension(Version::HTTP_2);
        let mut context = InterceptorContext::new(Input::erase(()));
        context.set_response(response);
        context.set_output_or_error(Ok(Output::erase(())));
        let context = FinalizerInterceptorContextRef::from(&context);
        let runtime_components = RuntimeComponentsBuilder::for_tests()
            .build()
            .map_err(std::io::Error::other)?;

        interceptor.read_after_execution(&context, &runtime_components, &mut ConfigBag::base())?;
        let metadata = capture.take()?;
        ensure_eq(
            metadata
                .headers
                .get("x-amz-request-id")
                .map(|value| value.as_bytes()),
            Some(b"captured-123".as_slice()),
            "captured request ID",
        )?;
        ensure_eq(metadata.http_version, Some(Version::HTTP_2), "HTTP version")?;
        Ok(())
    }

    #[test]
    fn response_capture_records_sdk_parse_duration_after_body_eof() -> Result<(), BoxError> {
        let (capture, interceptor) = response_capture();
        let body_eof = ResponseBodyEof::new();
        body_eof.mark_complete();
        let mut response = Response::new(StatusCode::try_from(200_u16)?, SdkBody::empty());
        response.add_extension(body_eof.clone());
        let mut context = InterceptorContext::new(Input::erase(()));
        context.set_response(response);
        let context = AfterDeserializationInterceptorContextRef::from(&context);
        let runtime_components = RuntimeComponentsBuilder::for_tests()
            .build()
            .map_err(std::io::Error::other)?;

        interceptor.read_after_deserialization(
            &context,
            &runtime_components,
            &mut ConfigBag::base(),
        )?;
        ensure_eq(
            capture.decode_started(),
            body_eof.completed_at(),
            "decode start is body EOF",
        )?;
        ensure_eq(
            capture.decode_ns().is_some(),
            true,
            "decode duration captured",
        )?;
        Ok(())
    }

    #[test]
    fn capture_take_is_once_and_poisoned_state_remains_readable() -> Result<(), BoxError> {
        let (capture, _) = response_capture();
        {
            let mut state = capture
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.metadata = Some(ResponseMetadata {
                headers: HeaderMap::new(),
                http_version: None,
            });
            state.decode_started = Some(std::time::Instant::now());
            state.decode_ns = Some(23);
        }
        capture.take()?;
        ensure_eq(capture.take().is_err(), true, "metadata is taken once")?;

        let poisoned = Arc::clone(&capture.state);
        ensure_eq(poisoned.is_poisoned(), false, "initial capture mutex")?;
        let outcome = std::panic::catch_unwind(move || {
            let _guard = poisoned.lock().unwrap_or_else(|error| error.into_inner());
            std::panic::resume_unwind(Box::new("poison test state"));
        });
        ensure_eq(outcome.is_err(), true, "unwound while holding the lock")?;
        ensure_eq(capture.state.is_poisoned(), true, "capture mutex poisoned")?;
        ensure_eq(capture.decode_ns(), Some(23), "poisoned state recovers")?;
        ensure_eq(
            capture.decode_started().is_some(),
            true,
            "decode timestamp retained",
        )
    }
}

#[cfg(test)]
mod loopback_endpoint_tests {
    use super::*;
    use aws_smithy_runtime_api::client::{
        interceptors::context::{Input, InterceptorContext},
        orchestrator::HttpRequest,
        runtime_components::RuntimeComponentsBuilder,
    };

    #[test]
    fn before_signing_preserves_account_evidence_and_non_emulator_routing() -> Result<(), BoxError>
    {
        let (_, interceptor) = response_capture();
        let runtime = RuntimeComponentsBuilder::for_tests()
            .build()
            .map_err(std::io::Error::other)?;
        let original = "https://123456789012.127.0.0.1:8443/jobs?token=%2B";
        for (service, endpoint, expected) in [
            (
                "S3 Control",
                "https://127.0.0.1:8443",
                "https://127.0.0.1:8443/jobs?token=%2B",
            ),
            ("S3", "https://127.0.0.1:8443", original),
            ("S3 Control", "https://example.org", original),
        ] {
            let mut cfg = ConfigBag::base();
            cfg.interceptor_state()
                .store_put(Metadata::new("ListJobs", service));
            cfg.interceptor_state()
                .store_put(EndpointUrl(endpoint.to_owned()));
            let mut request = HttpRequest::empty();
            request.set_uri(original)?;
            request
                .headers_mut()
                .try_insert("x-amz-account-id", "123456789012")?;
            let mut context = InterceptorContext::new(Input::erase(()));
            context.set_request(request);
            let mut request = BeforeTransmitInterceptorContextMut::from(&mut context);
            interceptor.modify_before_signing(&mut request, &runtime, &mut cfg)?;
            crate::check_eq(request.request().uri(), expected)?;
            crate::check_eq(
                request.request().headers().get("x-amz-account-id"),
                Some("123456789012"),
            )?;
        }
        Ok(())
    }

    proptest::proptest! {
        #[test]
        fn only_valid_accounts_rewrite_and_preserve_the_exact_path(
            account in "[0-9]{10,14}|[a-z]{12}",
            token in "[a-zA-Z0-9_-]{1,32}",
            port in 1024_u16..=65535,
        ) {
            let endpoint = format!("https://127.0.0.1:{port}");
            let path = format!("/jobs/%2F?token={token}%2B");
            let request = format!("https://{account}.127.0.0.1:{port}{path}");
            let expected = (account.len() == 12 && account.parse::<u64>().is_ok())
                .then(|| format!("{endpoint}{path}"));
            proptest::prop_assert_eq!(local_control_uri(&endpoint, &request, &account), expected);
        }
    }

    #[test]
    fn fixed_prefix_requires_the_modeled_service_and_literal() {
        for (service, prefix) in [
            ("IoTSiteWise", "monitor."),
            ("Location", "cp.maps."),
            ("Omics", "workflows-"),
            ("deadline", "management."),
            ("MWAA", "api."),
        ] {
            assert!(fixed_prefix(service, prefix));
            assert!(!fixed_prefix("S3", prefix));
            assert!(!fixed_prefix(service, "bucket."));
        }
    }

    #[test]
    fn control_rewrites_only_the_exact_loopback_origin_and_matching_account() {
        let endpoint = "https://127.0.0.1:8443";
        let request = "https://123456789012.127.0.0.1:8443/jobs?token=%2B";
        let account = "123456789012";
        assert_eq!(
            local_control_uri(endpoint, request, account).as_deref(),
            Some("https://127.0.0.1:8443/jobs?token=%2B")
        );
        assert_eq!(local_control_uri(endpoint, request, "123456789013"), None);
        assert_eq!(
            local_control_uri("https://127.0.0.1:8444", request, account),
            None
        );
        assert_eq!(
            local_control_uri(
                "https://example.org",
                "https://123456789012.example.org/jobs",
                account
            ),
            None
        );
        assert_eq!(
            local_control_uri(endpoint, "http://123456789012.127.0.0.1:8443/jobs", account),
            None
        );
    }

    #[test]
    fn only_explicit_https_loopback_endpoints_qualify() {
        for endpoint in [
            "https://127.0.0.1:8443",
            "https://localhost:8443/path",
            "https://[::1]:8443",
            "https://LOCALHOST",
        ] {
            assert!(loopback_https_override(endpoint), "{endpoint}");
        }
        for endpoint in [
            "https://monitor.iotsitewise.us-east-1.amazonaws.com",
            "https://localhost.example",
            "https://127.1.example",
            "https://10.0.0.1",
            "https://example.com@127.0.0.1",
            "http://127.0.0.1",
            "127.0.0.1",
            "https://[::]",
        ] {
            assert!(!loopback_https_override(endpoint), "{endpoint}");
        }
    }
}

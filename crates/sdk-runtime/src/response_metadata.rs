use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::{
    interceptors::{
        Intercept,
        context::{AfterDeserializationInterceptorContextRef, FinalizerInterceptorContextRef},
    },
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::config_bag::ConfigBag;
use http::{HeaderMap, HeaderName, HeaderValue, Version};

use crate::error::SdkServiceError;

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

#[derive(Debug, Default)]
struct CaptureState {
    metadata: Option<ResponseMetadata>,
    decode_started: Option<Instant>,
    decode_ns: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ResponseCapture {
    state: Arc<Mutex<CaptureState>>,
}

impl ResponseCapture {
    pub fn take(&self) -> Result<ResponseMetadata, SdkServiceError> {
        let metadata = match self.state.lock() {
            Ok(mut state) => state.metadata.take(),
            Err(poisoned) => poisoned.into_inner().metadata.take(),
        };
        metadata.ok_or_else(|| {
            SdkServiceError::internal("successful SDK response metadata was not captured")
        })
    }

    pub fn decode_started(&self) -> Option<Instant> {
        match self.state.lock() {
            Ok(state) => state.decode_started,
            Err(poisoned) => poisoned.into_inner().decode_started,
        }
    }

    pub fn decode_ns(&self) -> Option<u64> {
        match self.state.lock() {
            Ok(state) => state.decode_ns,
            Err(poisoned) => poisoned.into_inner().decode_ns,
        }
    }
}

#[derive(Debug)]
pub struct ResponseCaptureInterceptor {
    state: Arc<Mutex<CaptureState>>,
}

pub fn response_capture() -> (ResponseCapture, ResponseCaptureInterceptor) {
    let state = Arc::new(Mutex::new(CaptureState::default()));
    (
        ResponseCapture {
            state: Arc::clone(&state),
        },
        ResponseCaptureInterceptor { state },
    )
}
impl Intercept for ResponseCaptureInterceptor {
    fn name(&self) -> &'static str {
        "inventory-response-metadata-capture"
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
        // The transport stamps at body EOF, excluding network/body download time.
        let decode_started = body_eof;
        let elapsed = match u64::try_from(body_eof.elapsed().as_nanos()) {
            Ok(elapsed) => elapsed,
            Err(_) => u64::MAX,
        };
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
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
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.metadata = Some(captured);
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
    use http::Version;

    use super::{ResponseBodyEof, response_capture};
    use std::fmt::Debug;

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
}

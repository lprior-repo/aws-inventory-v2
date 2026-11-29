use aws_sdk_sts::config::http::HttpResponse;
use aws_smithy_types::retry::ErrorKind;
use aws_smithy_types::{body::SdkBody, error::ErrorMetadata};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestCaseError};

use super::*;

fn configuration() -> Config {
    Config {
        cases: 128,
        max_shrink_iters: 4_096,
        rng_seed: RngSeed::Fixed(0x4157_535f_5245_5452),
        ..Config::default()
    }
}

fn hints() -> impl Strategy<Value = Option<RetryAfter>> {
    prop_oneof![
        Just(None),
        Just(Some(RetryAfter::Invalid)),
        Just(Some(RetryAfter::Excessive)),
        (0..=MAX_RETRY_AFTER_MS)
            .prop_map(|value| Some(RetryAfter::Delay(Duration::from_millis(value)))),
    ]
}

#[derive(Debug)]
struct ModeledError {
    metadata: ErrorMetadata,
    kind: Option<ErrorKind>,
}

impl ProvideErrorMetadata for ModeledError {
    fn meta(&self) -> &ErrorMetadata {
        &self.metadata
    }
}

impl ProvideErrorKind for ModeledError {
    fn retryable_error_kind(&self) -> Option<ErrorKind> {
        self.kind
    }

    fn code(&self) -> Option<&str> {
        self.metadata.code()
    }
}

fn modeled(
    status: u16,
    code: Option<&str>,
    kind: Option<ErrorKind>,
    message: &str,
) -> Result<SdkError<ModeledError>, TestCaseError> {
    let response = HttpResponse::new(
        status
            .try_into()
            .map_err(|error| TestCaseError::fail(format!("invalid fixture status: {error:?}")))?,
        SdkBody::empty(),
    );
    let builder = ErrorMetadata::builder().message(message);
    let metadata = match code {
        Some(code) => builder.code(code).build(),
        None => builder.build(),
    };
    Ok(SdkError::service_error(
        ModeledError { metadata, kind },
        response,
    ))
}

fn varied_case(value: &str, mask: u64) -> String {
    value
        .bytes()
        .enumerate()
        .map(|(index, byte)| {
            char::from(if mask & (1_u64 << (index % 64)) == 0 {
                byte.to_ascii_lowercase()
            } else {
                byte.to_ascii_uppercase()
            })
        })
        .collect()
}

#[test]
fn foreign_type_not_found_codes_are_not_unsupported_type_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    for code in [
        "TypeNotFoundException",
        "SOME_TYPENOTFOUND_ERROR",
        "typenotfound",
    ] {
        let error = match modeled(400, Some(code), None, "fixture") {
            Ok(error) => error,
            Err(error) => return Err(format!("fixture status: {error}").into()),
        };
        assert!(
            matches!(classify_sdk_error(error), ApiError::Permanent(_)),
            "code {code} must not be downgraded to UnsupportedType"
        );
    }
    Ok(())
}

mod seconds_are_exact_with_bounded_optional_whitespace;
mod success_status_decode_failure_is_terminal_and_does_not_disclose_the_error_body;

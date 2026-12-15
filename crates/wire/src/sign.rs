use std::str::Utf8Error;
use std::time::SystemTime;

use aws_credential_types::Credentials;
use aws_sigv4::http_request::{
    PayloadChecksumKind, PercentEncodingMode, SessionTokenMode, SignableBody, SignableRequest,
    SignatureLocation, SigningParams, SigningSettings, UriPathNormalizationMode,
};
use aws_sigv4::sign::v4;
use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::identity::Identity;
use bytes::Bytes;
use http::Request;

use crate::WireError;
use crate::ir::ServiceIr;

pub const S3: &str = "S3";
pub const S3_CONTROL: &str = "S3 Control";

fn settings(service: &ServiceIr) -> SigningSettings {
    let sdk_id = service.sdk_id.as_deref();
    let object_store = sdk_id == Some(S3);
    let hashed = object_store || sdk_id == Some(S3_CONTROL);
    let mut settings = SigningSettings::default();
    settings.percent_encoding_mode = if object_store {
        PercentEncodingMode::Single
    } else {
        PercentEncodingMode::Double
    };
    settings.payload_checksum_kind = if hashed {
        PayloadChecksumKind::XAmzSha256
    } else {
        PayloadChecksumKind::NoHeader
    };
    settings.uri_path_normalization_mode = if object_store {
        UriPathNormalizationMode::Disabled
    } else {
        UriPathNormalizationMode::Enabled
    };
    settings.session_token_mode = SessionTokenMode::Include;
    settings.signature_location = SignatureLocation::Headers;
    settings
}

pub fn sign(
    service: &ServiceIr,
    region: &str,
    credentials: Credentials,
    request: &mut Request<Bytes>,
) -> Result<(), BoxError> {
    let name = service
        .signing_name
        .as_deref()
        .ok_or_else(|| WireError::SigningName {
            service: service.name.clone(),
        })?;
    let identity = Identity::from(credentials);
    let params = SigningParams::V4(
        v4::SigningParams::builder()
            .identity(&identity)
            .region(region)
            .name(name)
            .time(SystemTime::now())
            .settings(settings(service))
            .build()?,
    );
    let uri = request.uri().to_string();
    let headers = request
        .headers()
        .iter()
        .map(|(name, value)| Ok((name.as_str(), std::str::from_utf8(value.as_bytes())?)))
        .collect::<Result<Vec<_>, Utf8Error>>()?;
    let signable = SignableRequest::new(
        request.method().as_str(),
        uri,
        headers.into_iter(),
        SignableBody::Bytes(request.body()),
    )?;
    let (instructions, _signature) = aws_sigv4::http_request::sign(signable, &params)?.into_parts();
    instructions.apply_to_request_http1x(request);
    Ok(())
}

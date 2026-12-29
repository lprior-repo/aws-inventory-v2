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
use inventory_core::catalog::runtime::{EndpointPathMode, PayloadHeaderPolicy, SigningMode};

fn settings(
    signing_mode: SigningMode,
    payload_header_policy: PayloadHeaderPolicy,
    path_mode: EndpointPathMode,
) -> SigningSettings {
    let mut settings = SigningSettings::default();
    settings.percent_encoding_mode = match path_mode {
        EndpointPathMode::Standard | EndpointPathMode::NoNormalization => {
            PercentEncodingMode::Double
        }
        EndpointPathMode::S3 | EndpointPathMode::S3Control => PercentEncodingMode::Single,
    };
    settings.uri_path_normalization_mode = match path_mode {
        EndpointPathMode::S3 | EndpointPathMode::NoNormalization => {
            UriPathNormalizationMode::Disabled
        }
        EndpointPathMode::Standard | EndpointPathMode::S3Control => {
            UriPathNormalizationMode::Enabled
        }
    };
    settings.payload_checksum_kind = match (signing_mode, payload_header_policy) {
        (SigningMode::SigV4, PayloadHeaderPolicy::Omit) => PayloadChecksumKind::NoHeader,
        (SigningMode::SigV4, PayloadHeaderPolicy::Sha256) => PayloadChecksumKind::XAmzSha256,
    };
    settings.session_token_mode = SessionTokenMode::Include;
    settings.signature_location = SignatureLocation::Headers;
    settings
}

pub fn sign(
    signing_mode: SigningMode,
    payload_header_policy: PayloadHeaderPolicy,
    path_mode: EndpointPathMode,
    signing_name: &str,
    region: &str,
    credentials: Credentials,
    request: &mut Request<Bytes>,
) -> Result<(), BoxError> {
    sign_at(
        SigningConfig {
            signing_mode,
            payload_header_policy,
            path_mode,
            signing_name,
            region,
        },
        credentials,
        SystemTime::now(),
        request,
    )
}

pub(crate) struct SigningConfig<'a> {
    pub(crate) signing_mode: SigningMode,
    pub(crate) payload_header_policy: PayloadHeaderPolicy,
    pub(crate) path_mode: EndpointPathMode,
    pub(crate) signing_name: &'a str,
    pub(crate) region: &'a str,
}

pub(crate) fn sign_at(
    config: SigningConfig<'_>,
    credentials: Credentials,
    time: SystemTime,
    request: &mut Request<Bytes>,
) -> Result<(), BoxError> {
    let identity = Identity::from(credentials);
    let params = SigningParams::V4(
        v4::SigningParams::builder()
            .identity(&identity)
            .region(config.region)
            .name(config.signing_name)
            .time(time)
            .settings(settings(
                config.signing_mode,
                config.payload_header_policy,
                config.path_mode,
            ))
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

#[cfg(test)]
mod tests {
    #![allow(clippy::panic_in_result_fn)]

    use super::*;
    use std::time::Duration;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

    fn credentials() -> Credentials {
        Credentials::new(
            "AKIDEXAMPLE",
            "secret",
            Some("token".to_owned()),
            None,
            "test",
        )
    }

    fn signed(path_mode: EndpointPathMode, payload: &'static [u8]) -> TestResult<(String, String)> {
        let mut request = Request::builder()
            .method("GET")
            .uri("https://s3-control.us-east-1.amazonaws.com/a%2Fb//./c?key=a%2Fb")
            .body(Bytes::from_static(payload))?;
        let uri = request.uri().to_string();
        sign_at(
            SigningConfig {
                signing_mode: SigningMode::SigV4,
                payload_header_policy: PayloadHeaderPolicy::Sha256,
                path_mode,
                signing_name: "s3",
                region: "us-east-1",
            },
            credentials(),
            SystemTime::UNIX_EPOCH
                .checked_add(Duration::from_secs(1_440_938_160))
                .ok_or("signing time is out of range")?,
            &mut request,
        )?;
        assert_eq!(request.uri().to_string(), uri);
        let authorization = request
            .headers()
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or("authorization missing")?
            .to_owned();
        let payload_hash = request
            .headers()
            .get("x-amz-content-sha256")
            .and_then(|value| value.to_str().ok())
            .ok_or("payload hash missing")?
            .to_owned();
        assert_eq!(
            payload_hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(authorization.starts_with(
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/s3/aws4_request, "
        ));
        let signature = match path_mode {
            EndpointPathMode::Standard => {
                "f0bae48ba1fa4ac1c1cce633f209a2d39104320fb146a45085a0f939fefc5fb0"
            }
            EndpointPathMode::S3 => {
                "fc04b9dc70895e9f21b52e82e8232f33a7e59f56d1eaaf1ddb8bda0d7f54f7cd"
            }
            EndpointPathMode::S3Control => {
                "294eef26f5896a9cdf17c2ce27a84bd2756da603efce266ade88c24d0d982d25"
            }
            EndpointPathMode::NoNormalization => {
                "0153cef548673df07fc4becb00d0f51abd82bf45926308373315ccca4b979dc8"
            }
        };
        assert_eq!(
            authorization,
            format!(
                "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-security-token, Signature={signature}"
            )
        );
        Ok((authorization, payload_hash))
    }

    #[test]
    fn signing_vectors_cover_all_endpoint_path_modes() -> TestResult {
        let payload = b"abc";
        let standard = signed(EndpointPathMode::Standard, payload)?;
        let s3 = signed(EndpointPathMode::S3, payload)?;
        let s3_control = signed(EndpointPathMode::S3Control, payload)?;
        let no_normalization = signed(EndpointPathMode::NoNormalization, payload)?;

        assert_eq!(standard.1, s3.1);
        assert_eq!(standard.1, s3_control.1);
        assert_eq!(standard.1, no_normalization.1);
        assert_ne!(standard.0, s3.0);
        assert_ne!(standard.0, s3_control.0);
        assert_ne!(standard.0, no_normalization.0);
        assert_ne!(s3.0, s3_control.0);
        assert_ne!(s3.0, no_normalization.0);
        assert_ne!(s3_control.0, no_normalization.0);
        Ok(())
    }
}

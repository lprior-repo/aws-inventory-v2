use super::{Key, MemberExclusions, TestResult, Value, ensure, key, same, services};
use http::{HeaderMap, HeaderValue, header::CONTENT_LENGTH};
use inventory_wire::decode::{DecodeContext, DecodeError, rest};

#[test]
fn excluded_rest_header_is_skipped_before_parsing() -> TestResult {
    let call = services()?.call("medialive", "DescribeInputDeviceThumbnail")?;
    let output = call.service.shape(call.operation.output)?;
    let length = match key(output, "ContentLength")? {
        Key::Field(field) => field,
        Key::Name(_) => return Err("length key is not a field".into()),
    };
    let payload = key(output, "Body")?;
    let mut headers = HeaderMap::new();
    headers.append(CONTENT_LENGTH, HeaderValue::from_static("not-a-length"));
    let response = rest::Response {
        status: 200,
        headers: &headers,
        body: b"preview",
    };
    let plain = DecodeContext::new(call.service, MemberExclusions::default());
    ensure(
        matches!(
            rest::decode_root(&plain, call.operation, &response),
            Err(DecodeError::Malformed(_))
        ),
        "malformed content-length was accepted without exclusion",
    )?;
    let excluded = DecodeContext::new(call.service, MemberExclusions::new([length])?);
    let decoded = rest::decode_root(&excluded, call.operation, &response)?;
    ensure(
        !decoded.contains_key(&Key::Field(length)),
        "excluded ContentLength was materialized",
    )?;
    same(
        &decoded.get(&payload),
        &Some(&Value::Bytes(b"preview".to_vec())),
        "streaming payload survives an excluded malformed header",
    )
}

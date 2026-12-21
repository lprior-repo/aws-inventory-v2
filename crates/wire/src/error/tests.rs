use aws_smithy_types::retry::ErrorKind as RetryKind;
use http::Method;
use inventory_core::catalog::ErrorKind;
use inventory_core::catalog::runtime::RuntimeProtocol;

use super::{Reply, Verdict, forced, verdict};
use crate::ir::{ErrorIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Coded = (String, Option<String>, Option<RetryKind>);

const NO_CODE: &str = "Unhandled(Unhandled { source: ErrorMetadata { code: None, message: \
                       Some(\"x\"), extras: None }, meta: ErrorMetadata { code: None, message: \
                       None, extras: None } })";

fn same<T: PartialEq + std::fmt::Debug>(left: &T, right: &T, label: &str) -> TestResult {
    if left == right {
        Ok(())
    } else {
        Err(format!("{label}: {left:?} != {right:?}").into())
    }
}

fn modeled(name: &str, error: ErrorIr) -> ShapeIr {
    ShapeIr {
        name: name.into(),
        kind: ShapeKind::Structure,
        xml_name: None,
        xml_namespace: None,
        timestamp_format: None,
        media_type: None,
        streaming: false,
        members: Box::default(),
        error: Some(error),
        always_emitted: Box::default(),
        by_name: Box::default(),
        by_json_name: Box::default(),
        by_xml_name: Box::default(),
    }
}

fn fault(kind: ErrorKind, code: Option<&str>, retryable: bool, throttling: bool) -> ErrorIr {
    ErrorIr {
        kind,
        code: code.map(Into::into),
        http_status: None,
        aws_query_status: None,
        retryable,
        throttling,
    }
}

fn service(protocol: RuntimeProtocol, legacy: bool) -> ServiceIr {
    let operation = OperationIr {
        name: "Op".into(),
        input: ShapeId::new(0),
        output: ShapeId::new(0),
        method: Method::POST,
        uri: UriPattern::default(),
        success_code: 200,
        host_prefix: Box::default(),
        http_bound: false,
        checksum_required: false,
        s3_unwrapped_xml_output: false,
        request_compression_gzip: false,
        errors: vec![ShapeId::new(0), ShapeId::new(1), ShapeId::new(2)].into_boxed_slice(),
    };
    let shapes = vec![
        modeled("Throttled", fault(ErrorKind::Client, None, true, true)),
        modeled("Broken", fault(ErrorKind::Server, None, true, false)),
        modeled(
            "Denied",
            fault(ErrorKind::Client, Some("Query.Denied"), true, false),
        ),
    ];
    ServiceIr {
        name: "test".into(),
        protocol,
        version: "2010-05-08".into(),
        target_prefix: "".into(),
        sdk_id: None,
        legacy,
        signing_name: None,
        endpoint_prefix: None,
        xml_namespace: None,
        aws_query_compatible: false,
        no_error_wrapping: false,
        operations: vec![operation].into_boxed_slice(),
        shapes: shapes.into_boxed_slice(),
    }
}

fn reply(status: u16, body: &[u8]) -> Reply<'_> {
    Reply {
        status,
        body,
        error_type: None,
        query_error: None,
        request_id: None,
    }
}

fn judge(service: &ServiceIr, reply: &Reply<'_>) -> TestResult<Verdict> {
    let operation = service.operation("Op").ok_or("operation is missing")?;
    Ok(verdict(service, operation, reply))
}

fn coded(service: &ServiceIr, reply: &Reply<'_>) -> TestResult<Coded> {
    match judge(service, reply)? {
        Verdict::Service { meta, retry } => Ok((
            meta.code().unwrap_or_default().to_owned(),
            meta.message().map(str::to_owned),
            retry,
        )),
        other => Err(format!("expected a coded service error, found {other:?}").into()),
    }
}

fn expect(service: &ServiceIr, reply: &Reply<'_>, code: &str, message: Option<&str>) -> TestResult {
    let (found, text, _) = coded(service, reply)?;
    same(&found.as_str(), &code, "code")?;
    same(&text.as_deref(), &message, "message")
}

fn undecodable(service: &ServiceIr, reply: &Reply<'_>) -> TestResult {
    match judge(service, reply)? {
        Verdict::Undecodable => Ok(()),
        other => Err(format!("expected an undecodable error, found {other:?}").into()),
    }
}

fn uncoded(service: &ServiceIr, reply: &Reply<'_>) -> TestResult<String> {
    match judge(service, reply)? {
        Verdict::Uncoded(failure) => Ok(format!("{failure:?}")),
        other => Err(format!("expected an uncoded error, found {other:?}").into()),
    }
}

fn unparsed(service: &ServiceIr, reply: &Reply<'_>) -> TestResult<String> {
    match judge(service, reply)? {
        Verdict::Unparsed(failure) => Ok(format!("{failure:?}")),
        other => Err(format!("expected an unparsed error, found {other:?}").into()),
    }
}

fn text(out: &mut Vec<u8>, value: &str) -> TestResult {
    let length = u8::try_from(value.len())?;
    if length > 23 {
        return Err("test text exceeds the single-byte CBOR length".into());
    }
    out.push(0x60 | length);
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

#[test]
fn json_code_is_sanitized_and_classified() -> TestResult {
    let body = br#"{"__type":"com.amazonaws.test#Throttled:http://x/","message":"slow"}"#;
    for legacy in [true, false] {
        let service = service(RuntimeProtocol::AwsJson11, legacy);
        let found = coded(&service, &reply(400, body))?;
        let expected = (
            "Throttled".to_owned(),
            Some("slow".to_owned()),
            Some(RetryKind::ThrottlingError),
        );
        same(&found, &expected, "throttled")?;
    }
    let service = service(RuntimeProtocol::RestJson1, true);
    let (_, _, retry) = coded(
        &service,
        &reply(500, br#"{"code":"Broken","__type":"Other"}"#),
    )?;
    same(&retry, &Some(RetryKind::ServerError), "server retry")?;
    let (_, _, retry) = coded(&service, &reply(400, br#"{"__type":"Unmodeled"}"#))?;
    same(&retry, &None, "unmodeled retry")
}

#[test]
fn json_header_code_wins_over_the_body() -> TestResult {
    let mut wire = reply(400, br#"{"code":"BodyCode","Message":"m"}"#);
    wire.error_type = Some("HeaderCode:http://internal.amazon.com/coral/");
    for legacy in [true, false] {
        let service = service(RuntimeProtocol::RestJson1, legacy);
        expect(&service, &wire, "HeaderCode", Some("m"))?;
    }
    Ok(())
}

#[test]
fn json_dialects_differ_on_trailing_tokens_and_missing_codes() -> TestResult {
    let legacy = service(RuntimeProtocol::AwsJson10, true);
    let schema = service(RuntimeProtocol::AwsJson10, false);
    let trailing = reply(400, br#"{"__type":"A"} {}"#);
    undecodable(&legacy, &trailing)?;
    expect(&schema, &trailing, "A", None)?;
    let bare = reply(400, br#"{"message":"x"}"#);
    undecodable(&legacy, &bare)?;
    same(&uncoded(&schema, &bare)?.as_str(), &NO_CODE, "uncoded")?;
    let broken = reply(400, br#"{"__type":"#);
    undecodable(&legacy, &broken)?;
    let detail = unparsed(&schema, &broken)?;
    if detail.starts_with("InvalidInput { message: \"malformed JSON error body") {
        Ok(())
    } else {
        Err(detail.into())
    }
}

#[test]
fn query_compatible_header_replaces_the_code() -> TestResult {
    let mut service = service(RuntimeProtocol::AwsJson10, false);
    service.aws_query_compatible = true;
    let mut wire = reply(400, br#"{"__type":"com.amazonaws.test#Denied"}"#);
    wire.query_error = Some("Query.Denied;Sender");
    let found = coded(&service, &wire)?;
    let expected = (
        "Query.Denied".to_owned(),
        None,
        Some(RetryKind::ClientError),
    );
    same(&found, &expected, "query compatible")?;
    wire.query_error = Some("NoSeparator");
    let (code, _, retry) = coded(&service, &wire)?;
    same(&code.as_str(), &"Denied", "header without a separator")?;
    same(&retry, &None, "shape name is not the match name")
}

#[test]
fn query_protocols_read_their_envelopes() -> TestResult {
    let query = service(RuntimeProtocol::AwsQuery, false);
    let body = b"<ErrorResponse><Error><Type>Sender</Type><Code>Query.Denied</Code>\
                 <Message>Rate exceeded</Message></Error><RequestId>r</RequestId></ErrorResponse>";
    let found = coded(&query, &reply(400, body))?;
    let expected = (
        "Query.Denied".to_owned(),
        Some("Rate exceeded".to_owned()),
        Some(RetryKind::ClientError),
    );
    same(&found, &expected, "awsQuery")?;
    undecodable(
        &query,
        &reply(400, b"<ErrorResponse><Code>X</Code></ErrorResponse>"),
    )?;
    undecodable(&query, &reply(400, b"not xml"))?;
    let ec2 = service(RuntimeProtocol::Ec2Query, true);
    let body = b"<Response><Errors><Error><Code>UnauthorizedOperation</Code>\
                 <Message>no</Message></Error></Errors><RequestID>x</RequestID></Response>";
    expect(&ec2, &reply(403, body), "UnauthorizedOperation", Some("no"))
}

#[test]
fn unwrapped_rest_xml_follows_s3() -> TestResult {
    let mut s3 = service(RuntimeProtocol::RestXml, true);
    s3.no_error_wrapping = true;
    let body = b"<Error><Code>NoSuchBucket</Code><Message>gone</Message></Error>";
    expect(&s3, &reply(404, body), "NoSuchBucket", Some("gone"))?;
    expect(&s3, &reply(404, b""), "NotFound", None)?;
    undecodable(&s3, &reply(403, b""))?;
    same(&forced(&s3, body), &true, "error body on a success status")?;
    same(&forced(&s3, b"<ListAllMyBucketsResult/>"), &false, "output")?;
    same(&forced(&s3, b""), &false, "empty body")?;
    let wrapped = service(RuntimeProtocol::RestXml, true);
    same(
        &forced(&wrapped, body),
        &false,
        "wrapped services never force",
    )?;
    undecodable(&wrapped, &reply(404, body))
}

#[test]
fn schema_rest_xml_keeps_the_request_id_and_reports_bad_text() -> TestResult {
    let schema = service(RuntimeProtocol::RestXml, false);
    let body = b"<ErrorResponse><Error><Code>Broken</Code><Message>m</Message></Error>\
                 <RequestId>abc</RequestId></ErrorResponse>";
    match judge(&schema, &reply(500, body))? {
        Verdict::Service { meta, retry } => {
            same(&meta.code(), &Some("Broken"), "code")?;
            same(&meta.extra("request_id"), &Some("abc"), "request id")?;
            same(&retry, &Some(RetryKind::ServerError), "retry")?;
        }
        other => return Err(format!("unexpected verdict {other:?}").into()),
    }
    let empty = uncoded(&schema, &reply(500, b""))?;
    if !empty.contains("source: ErrorMetadata { code: None, message: None, extras: None }") {
        return Err(empty.into());
    }
    let detail = unparsed(&schema, &reply(500, &[0x3c, 0xff, 0x3e]))?;
    if detail.starts_with("Custom { message: \"invalid UTF-8: ") {
        Ok(())
    } else {
        Err(detail.into())
    }
}

#[test]
fn schema_request_id_header_is_an_extra() -> TestResult {
    let schema = service(RuntimeProtocol::AwsJson11, false);
    let mut wire = reply(400, br#"{"message":"x"}"#);
    wire.request_id = Some("req-1");
    let detail = uncoded(&schema, &wire)?;
    if detail.contains("extras: Some({\"aws_request_id\": \"req-1\"})") {
        Ok(())
    } else {
        Err(detail.into())
    }
}

#[test]
fn cbor_envelopes_follow_each_dialect() -> TestResult {
    let legacy = service(RuntimeProtocol::RpcV2Cbor, true);
    let schema = service(RuntimeProtocol::RpcV2Cbor, false);
    let mut definite = vec![0xa3];
    text(&mut definite, "__type")?;
    text(&mut definite, "ns#Broken:u")?;
    text(&mut definite, "other")?;
    definite.extend_from_slice(&[0x82, 0x01, 0x02]);
    text(&mut definite, "message")?;
    text(&mut definite, "m")?;
    for service in [&legacy, &schema] {
        let found = coded(service, &reply(500, &definite))?;
        let expected = (
            "Broken".to_owned(),
            Some("m".to_owned()),
            Some(RetryKind::ServerError),
        );
        same(&found, &expected, "definite map")?;
    }
    let mut chunked = vec![0xbf];
    text(&mut chunked, "__type")?;
    chunked.push(0x7f);
    text(&mut chunked, "Thrott")?;
    text(&mut chunked, "led")?;
    chunked.extend_from_slice(&[0xff, 0xff]);
    expect(&legacy, &reply(400, &chunked), "Throttled", None)?;
    expect(&schema, &reply(400, &chunked), "Throttled", None)
}

#[test]
fn cbor_dialects_differ_on_bad_codes_and_empty_bodies() -> TestResult {
    let legacy = service(RuntimeProtocol::RpcV2Cbor, true);
    let schema = service(RuntimeProtocol::RpcV2Cbor, false);
    let mut numeric = vec![0xa2];
    text(&mut numeric, "__type")?;
    numeric.push(0x05);
    text(&mut numeric, "message")?;
    text(&mut numeric, "x")?;
    undecodable(&legacy, &reply(400, &numeric))?;
    same(
        &uncoded(&schema, &reply(400, &numeric))?.as_str(),
        &NO_CODE,
        "numeric code",
    )?;
    undecodable(&legacy, &reply(400, b""))?;
    let empty = uncoded(&schema, &reply(400, b""))?;
    if !empty.contains("source: ErrorMetadata { code: None, message: None, extras: None }") {
        return Err(empty.into());
    }
    let detail = unparsed(&schema, &reply(400, &[0x01]))?;
    if detail.starts_with("InvalidInput { message: ") {
        Ok(())
    } else {
        Err(detail.into())
    }
}

#[test]
fn cbor_non_text_message_is_skipped_whole() -> TestResult {
    let legacy = service(RuntimeProtocol::RpcV2Cbor, true);
    let schema = service(RuntimeProtocol::RpcV2Cbor, false);
    // {"message": 1000, "__type": "Throttled"}: the integer takes three bytes.
    let mut body = vec![0xa2];
    text(&mut body, "message")?;
    body.extend_from_slice(&[0x19, 0x03, 0xe8]);
    text(&mut body, "__type")?;
    text(&mut body, "Throttled")?;
    expect(&legacy, &reply(400, &body), "Throttled", None)?;
    expect(&schema, &reply(400, &body), "Throttled", None)?;
    // A multi-byte non-text code is skipped by the lenient schema dialect.
    let mut code = vec![0xa2];
    text(&mut code, "__type")?;
    code.extend_from_slice(&[0x82, 0x01, 0x02]);
    text(&mut code, "message")?;
    text(&mut code, "x")?;
    same(
        &uncoded(&schema, &reply(400, &code))?.as_str(),
        &NO_CODE,
        "array code",
    )
}

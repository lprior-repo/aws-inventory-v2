#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::as_conversions
)]

use std::time::{Duration, UNIX_EPOCH};

use aws_wire::cbor::{CborDecoder, CborValue};
use aws_wire::creds::Credentials;
use aws_wire::error::{
    AwsProtocol, WireError, WireErrorKind, classify_http_error, classify_http_error_at,
    classify_status_and_code, header_body_codes_disagree,
};
use aws_wire::http2::{HpackDecoder, HpackEncoder, X_AMZ_SECURITY_TOKEN};
use aws_wire::json::{self, JsonCursor, WirePresenceMask};
use aws_wire::sigv4::{SigV4Signer, SignableRequest};
use aws_wire::xml::{self, XmlCursor};
use http::{HeaderMap, HeaderValue, StatusCode};
use sdk_services_fastpath::{
    FIELD_REGISTRY_DIGEST, RetryAfter, SdkErrorKind, SdkServiceError, hot_path_operations, supports,
};
use uring_net::pacer::{DialGate, EPOCH, MIN_RATE};

#[test]
fn xml_decode_and_presence_parity_scalar_vs_simd() {
    let payload = br#"<?xml version="1.0" encoding="UTF-8"?>
<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
    <requestId>req-ec2-001</requestId>
    <reservationSet>
        <item>
            <reservationId>r-0123456789abcdef0</reservationId>
            <ownerId>123456789012</ownerId>
        </item>
    </reservationSet>
    <nextToken>page&amp;token=&lt;2&gt;</nextToken>
</DescribeInstancesResponse>"#;

    let members: &[&[u8]] = &[
        b"requestId",
        b"reservationSet",
        b"nextToken",
        b"absentField",
    ];

    let scanned_mask = xml::scan_presence(payload, members, false).expect("xml scan_presence");
    assert!(scanned_mask.contains(0), "requestId present");
    assert!(scanned_mask.contains(1), "reservationSet present");
    assert!(scanned_mask.contains(2), "nextToken present");
    assert!(!scanned_mask.contains(3), "absentField not present");
    assert_eq!(scanned_mask.count(), 3);

    fn decode_xml<const SIMD: bool>(
        src: &[u8],
        members: &[&[u8]],
    ) -> (String, String, WirePresenceMask) {
        let mut cur = XmlCursor::<SIMD>::new(src);
        let root = cur.root().expect("xml root");
        assert_eq!(cur.local_name(root), b"DescribeInstancesResponse");

        let mut req_id_json = Vec::new();
        let mut next_tok_json = Vec::new();

        loop {
            let lt = cur.lt().expect("next tag");
            if cur.is_close(lt) {
                cur.close_tag(lt, root).expect("close root");
                break;
            }
            let tag = cur.open_and_track(lt, members).expect("open child");
            match cur.local_name(tag) {
                b"requestId" => {
                    let span = cur.text(tag).expect("requestId text");
                    cur.json_str(&mut req_id_json, span).expect("json_str");
                }
                b"nextToken" => {
                    let span = cur.text(tag).expect("nextToken text");
                    cur.json_str(&mut next_tok_json, span).expect("json_str");
                }
                _ => cur.skip(tag).expect("skip nested"),
            }
        }

        let req_id: String = serde_json::from_slice(&req_id_json).expect("valid json str");
        let next_tok: String = serde_json::from_slice(&next_tok_json).expect("valid json str");
        (req_id, next_tok, cur.presence())
    }

    let (req_s, tok_s, mask_s) = decode_xml::<false>(payload, members);
    let (req_v, tok_v, mask_v) = decode_xml::<true>(payload, members);

    assert_eq!(req_s, "req-ec2-001");
    assert_eq!(tok_s, "page&token=<2>");
    assert_eq!(req_s, req_v, "scalar and SIMD requestId must match");
    assert_eq!(tok_s, tok_v, "scalar and SIMD nextToken must match");
    assert_eq!(mask_s, scanned_mask);
    assert_eq!(mask_v, scanned_mask);
}

#[test]
fn json_decode_and_presence_parity_scalar_vs_simd() {
    let payload = br#"{
        "Functions": [
            {"FunctionName": "inv-worker", "MemorySize": 512, "Runtime": "provided.al2023"},
            {"FunctionName": "inv-writer", "MemorySize": 1024, "Runtime": "provided.al2023"}
        ],
        "NextMarker": "marker-\"quoted\"-1"
    }"#;

    let members: &[&[u8]] = &[b"Functions", b"NextMarker", b"Truncated"];

    let scanned_mask = json::scan_presence(payload, members).expect("json scan_presence");
    assert!(scanned_mask.contains(0));
    assert!(scanned_mask.contains(1));
    assert!(!scanned_mask.contains(2));
    assert_eq!(scanned_mask.count(), 2);

    fn decode_json<const SIMD: bool>(
        src: &[u8],
        members: &[&[u8]],
    ) -> (serde_json::Value, String, WirePresenceMask) {
        let mut cur = JsonCursor::<SIMD>::new(src);
        cur.expect(b'{').expect("open object");

        let mut functions_val = serde_json::Value::Null;
        let mut next_marker = String::new();

        if !cur.try_close(b'}').expect("try_close") {
            loop {
                let key = cur.key_and_track(members).expect("key_and_track");
                match key {
                    b"Functions" => {
                        let span = cur.capture().expect("capture Functions");
                        functions_val = serde_json::from_slice(span.as_bytes(src))
                            .expect("Functions valid json");
                    }
                    b"NextMarker" => {
                        let mut buf = Vec::new();
                        let present = cur.string_into(&mut buf).expect("string_into");
                        assert!(present);
                        next_marker = String::from_utf8(buf).expect("utf8");
                    }
                    _ => cur.skip().expect("skip unknown"),
                }
                if !cur.comma_or_close(b'}').expect("comma_or_close") {
                    break;
                }
            }
        }
        cur.finish().expect("finish json");
        (functions_val, next_marker, cur.presence())
    }

    let (fns_s, marker_s, mask_s) = decode_json::<false>(payload, members);
    let (fns_v, marker_v, mask_v) = decode_json::<true>(payload, members);
    let reference: serde_json::Value = serde_json::from_slice(payload).expect("serde_json ref");

    assert_eq!(fns_s, reference["Functions"]);
    assert_eq!(marker_s, "marker-\"quoted\"-1");
    assert_eq!(fns_s, fns_v, "scalar and SIMD JSON arrays must match");
    assert_eq!(
        marker_s, marker_v,
        "scalar and SIMD JSON strings must match"
    );
    assert_eq!(mask_s, scanned_mask);
    assert_eq!(mask_v, scanned_mask);
}

#[test]
fn cbor_decode_and_presence_parity_with_json_reference() {
    let mut cbor = Vec::new();
    cbor.push(0xa3);

    cbor.push(0x6c);
    cbor.extend_from_slice(b"MetricAlarms");
    cbor.push(0x82);
    cbor.push(0x68);
    cbor.extend_from_slice(b"cpu-high");
    cbor.push(0x68);
    cbor.extend_from_slice(b"mem-high");

    cbor.push(0x69);
    cbor.extend_from_slice(b"NextToken");
    cbor.push(0x6b);
    cbor.extend_from_slice(b"cbor-tok-99");

    cbor.push(0x65);
    cbor.extend_from_slice(b"Count");
    cbor.push(0x02);

    let members: &[&[u8]] = &[b"MetricAlarms", b"NextToken", b"Count", b"MissingField"];

    let mut jsonb_out = Vec::new();
    let mut dec_a = CborDecoder::new(&cbor);
    let mask_a = dec_a
        .root_map_to_jsonb(&mut jsonb_out, members)
        .expect("root_map_to_jsonb");
    assert!(dec_a.is_eof());

    let parsed_json: serde_json::Value =
        serde_json::from_slice(&jsonb_out).expect("emitted JSONB must be valid JSON");
    let expected_json = serde_json::json!({
        "MetricAlarms": ["cpu-high", "mem-high"],
        "NextToken": "cbor-tok-99",
        "Count": 2
    });
    assert_eq!(parsed_json, expected_json);

    let mut dec_b = CborDecoder::new(&cbor);
    let (fields, mask_b) = dec_b
        .decode_root_fields(members)
        .expect("decode_root_fields");
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[1].0.as_ref(), "NextToken");
    assert!(matches!(fields[1].1, CborValue::Str(ref s) if s == "cbor-tok-99"));
    assert_eq!(fields[2].0.as_ref(), "Count");
    assert!(matches!(fields[2].1, CborValue::U64(2)));

    let json_mask = json::scan_presence(&jsonb_out, members).expect("json presence");
    assert_eq!(mask_a, mask_b);
    assert_eq!(mask_a, json_mask);
    assert!(mask_a.contains(0));
    assert!(mask_a.contains(1));
    assert!(mask_a.contains(2));
    assert!(!mask_a.contains(3));
}

#[test]
fn sigv4_signing_and_hpack_security_token_dynamic_indexing() {
    let session_token = "IQoJb3JpZ2luX2VjECoaCXVzLWVhc3QtMSJHMEUCIQD".to_string()
        + &"A1B2C3D4E5F6G7H8I9J0K1L2M3N4O5P6".repeat(15);
    let creds = Credentials::new(
        "ASIAIOSFODNN7EXAMPLE",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        Some(session_token.clone()),
    );

    let mut signer = SigV4Signer::new();
    let req1 = SignableRequest {
        method: "POST",
        host: "ec2.us-east-1.amazonaws.com",
        path: "/",
        query: "",
        headers: &[("content-type", "application/x-www-form-urlencoded")],
        payload: b"Action=DescribeInstances&Version=2016-11-15",
        region: "us-east-1",
        service: "ec2",
        amz_date: "20261214T120000Z",
        sign_payload_hash_header: false,
    };
    let signed1 = signer.sign_request(&creds, &req1).expect("sign req1");
    assert!(signed1.authorization.starts_with(
        "AWS4-HMAC-SHA256 Credential=ASIAIOSFODNN7EXAMPLE/20261214/us-east-1/ec2/aws4_request"
    ));
    assert!(signed1.signed_header_names.contains(X_AMZ_SECURITY_TOKEN));
    assert_eq!(
        signed1.security_token.as_deref(),
        Some(session_token.as_str())
    );
    assert_eq!(signer.key_cache().len(), 1);

    let req2 = SignableRequest {
        payload: b"Action=DescribeVpcs&Version=2016-11-15",
        amz_date: "20261214T120005Z",
        ..req1
    };
    let signed2 = signer.sign_request(&creds, &req2).expect("sign req2");
    assert_eq!(signer.key_cache().len(), 1, "signing key must be cached");
    assert_ne!(signed1.signature, signed2.signature);

    let mut compressed_enc = HpackEncoder::with_compress_session_token(4096, true);
    let mut compressed_dec = HpackDecoder::new(4096);
    assert!(compressed_enc.compress_session_token());

    let pairs1 = signed1.as_header_pairs(false);
    let pairs2 = signed2.as_header_pairs(false);

    let mut block1 = Vec::new();
    compressed_enc
        .encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &pairs1,
            &mut block1,
        )
        .expect("encode block1");
    assert!(
        compressed_enc.dynamic_table_len() > 0,
        "x-amz-security-token must be inserted into HPACK dynamic table"
    );

    let mut block2 = Vec::new();
    compressed_enc
        .encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &pairs2,
            &mut block2,
        )
        .expect("encode block2");

    assert!(
        block2.len() + 300 < block1.len(),
        "expected dynamic indexing to save >300 bytes on request 2 (block1={}, block2={})",
        block1.len(),
        block2.len()
    );

    let decoded1 = compressed_dec.decode_block(&block1).expect("decode block1");
    let decoded2 = compressed_dec.decode_block(&block2).expect("decode block2");
    assert!(
        decoded1
            .iter()
            .any(|(k, v)| k == X_AMZ_SECURITY_TOKEN && v == &session_token),
        "block1 must round-trip x-amz-security-token"
    );
    assert!(
        decoded2
            .iter()
            .any(|(k, v)| k == X_AMZ_SECURITY_TOKEN && v == &session_token),
        "block2 must round-trip x-amz-security-token from dynamic table"
    );
    assert!(
        decoded2
            .iter()
            .any(|(k, v)| k == "authorization" && v == &signed2.authorization),
        "block2 must round-trip SigV4 Authorization header"
    );

    let mut literal_enc = HpackEncoder::with_compress_session_token(4096, false);
    assert!(!literal_enc.compress_session_token());
    let mut lit_block1 = Vec::new();
    let mut lit_block2 = Vec::new();
    literal_enc
        .encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &pairs1,
            &mut lit_block1,
        )
        .expect("literal block1");
    literal_enc
        .encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &pairs2,
            &mut lit_block2,
        )
        .expect("literal block2");

    assert!(
        lit_block2.len() > block2.len() + 300,
        "never-indexed mode should send full token on request 2 (lit={}, indexed={})",
        lit_block2.len(),
        block2.len()
    );
}

#[test]
fn dial_gate_halves_rate_on_slow_tcp_and_slow_tls_signals() {
    let wait_past_epoch = EPOCH + Duration::from_millis(30);

    let tcp_gate = DialGate::with_rate(1_000);
    assert!(!tcp_gate.is_pinned());
    assert_eq!(tcp_gate.rate(), 1_000);

    for _ in 0..4 {
        tcp_gate.sample(true);
    }
    std::thread::sleep(wait_past_epoch);
    tcp_gate.sample(false);
    assert_eq!(
        tcp_gate.rate(),
        500,
        "slow TCP signals above threshold must halve DialGate live rate"
    );

    let tls_gate = DialGate::with_rate(1_000);
    for _ in 0..4 {
        tls_gate.sample(false);
    }
    for _ in 0..3 {
        tls_gate.sample_slow_tls();
    }
    std::thread::sleep(wait_past_epoch);
    tls_gate.sample(false);
    assert_eq!(
        tls_gate.rate(),
        500,
        "slow TLS handshake signals must halve DialGate live rate"
    );

    let pinned_gate = DialGate::with_pinned_rate(800);
    assert!(pinned_gate.is_pinned());
    for _ in 0..4 {
        pinned_gate.sample(true);
        pinned_gate.sample_slow_tls();
    }
    std::thread::sleep(wait_past_epoch);
    pinned_gate.sample(true);
    assert_eq!(
        pinned_gate.rate(),
        800,
        "pinned DialGate must not change rate"
    );

    let floor_gate = DialGate::with_rate(MIN_RATE);
    for _ in 0..4 {
        floor_gate.sample(true);
    }
    std::thread::sleep(wait_past_epoch);
    floor_gate.sample(true);
    assert_eq!(
        floor_gate.rate(),
        MIN_RATE,
        "DialGate rate must never drop below MIN_RATE"
    );
}

#[test]
fn wire_error_classification_parity_across_protocols_and_fastpath() {
    let now = UNIX_EPOCH + Duration::from_secs(1_765_700_000);

    let json_throttled = classify_http_error_at(
        400,
        [
            ("x-amzn-requestid", "req-json-1"),
            ("retry-after", "5"),
        ],
        br#"{"__type":"com.amazonaws.dynamodb.v20120810#ThrottlingException","message":"Rate exceeded"}"#,
        AwsProtocol::AwsJson1_1,
        now,
    );
    assert_eq!(json_throttled.kind, WireErrorKind::Throttled);
    assert!(json_throttled.is_retryable());
    assert!(
        json_throttled
            .service_code()
            .is_some_and(|c| c.ends_with("ThrottlingException"))
    );
    assert_eq!(json_throttled.retry_after, Some(Duration::from_secs(5)));
    assert_eq!(json_throttled.request_id.as_deref(), Some("req-json-1"));

    let ec2_throttled = classify_http_error(
        503,
        [("x-amzn-requestid", "req-ec2-2")],
        br#"<Response><Errors><Error><Code>RequestLimitExceeded</Code><Message>Request limit exceeded.</Message></Error></Errors><RequestID>req-ec2-2</RequestID></Response>"#,
        AwsProtocol::Ec2Query,
    );
    assert_eq!(ec2_throttled.kind, WireErrorKind::Throttled);
    assert!(ec2_throttled.is_retryable());
    assert_eq!(ec2_throttled.service_code(), Some("RequestLimitExceeded"));

    let s3_denied = classify_http_error(
        403,
        [("x-amz-request-id", "req-s3-3")],
        br#"<Error><Code>AccessDenied</Code><Message>Access Denied</Message><RequestId>req-s3-3</RequestId></Error>"#,
        AwsProtocol::RestXml,
    );
    assert_eq!(s3_denied.kind, WireErrorKind::Denied);
    assert!(!s3_denied.is_retryable());
    assert_eq!(s3_denied.service_code(), Some("AccessDenied"));

    let disagree = classify_http_error(
        429,
        [(
            "x-amzn-errortype",
            "ThrottlingException:http://internal.amazon.com/coral/",
        )],
        br#"{"code":"AccessDeniedException","message":"mismatched"}"#,
        AwsProtocol::RestJson1,
    );
    assert!(header_body_codes_disagree(&disagree));
    assert!(
        disagree
            .header_code()
            .is_some_and(|c| c.starts_with("ThrottlingException"))
    );
    assert_eq!(disagree.kind, WireErrorKind::Throttled);

    assert_eq!(
        classify_status_and_code(Some(503), Some("ServiceUnavailable")),
        WireErrorKind::Transient
    );
    assert_eq!(
        classify_status_and_code(Some(400), Some("ValidationException")),
        WireErrorKind::Permanent
    );

    let mut headers = HeaderMap::new();
    headers.insert("retry-after", HeaderValue::from_static("7"));
    let sdk_throttled = SdkServiceError::from_http_response(
        StatusCode::TOO_MANY_REQUESTS,
        headers,
        br#"{"__type":"ThrottlingException","message":"Rate exceeded"}"#,
        AwsProtocol::RestJson1,
    );
    assert_eq!(sdk_throttled.kind, SdkErrorKind::Throttled);
    assert_eq!(
        sdk_throttled.retry_after,
        Some(RetryAfter::Delay(Duration::from_secs(7)))
    );

    let sdk_denied = SdkServiceError::from_http_response(
        StatusCode::FORBIDDEN,
        HeaderMap::new(),
        br#"{"__type":"AccessDeniedException","message":"Denied"}"#,
        AwsProtocol::RestJson1,
    );
    assert_eq!(sdk_denied.kind, SdkErrorKind::Denied);

    let from_wire = SdkServiceError::from_wire_error(WireError::timeout("connect timed out"));
    assert_eq!(from_wire.kind, SdkErrorKind::Timeout);

    assert!(
        FIELD_REGISTRY_DIGEST.iter().any(|&b| b != 0),
        "FIELD_REGISTRY_DIGEST must mirror inventory-sdk-services"
    );
    assert!(
        !hot_path_operations().is_empty(),
        "hot_path_operations must be populated"
    );
    assert!(supports("ec2", "DescribeInstances"));
}

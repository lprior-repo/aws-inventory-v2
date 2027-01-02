use bytes::Bytes;
use http::{HeaderValue, Uri};
use inventory_core::catalog::Catalog;
use inventory_core::record::{FieldId, Key, Value};
use inventory_sdk_runtime::Page;
use inventory_wire::{OperationIr, ServiceIr, Services};

use super::{Capture, MAX_CAPTURE, ReplayTransport, TestResult, body, request_context};

const REGISTRY: &str = "Body\nCount\nEcho\nName\nLimit\nTrace\nbody\ncount\n";

const JSON_BODY: &[u8] = br#"{"Body":"wire-body","Count":7}"#;
const XML_BODY: &[u8] = b"<Input><Body>wire-body</Body><Count>7</Count></Input>";
const CBOR_BODY: &[u8] = b"\xbf\x64Body\x69wire-body\x65Count\x07\xff";
const QUERY_BODY: &[u8] = b"Action=PutThing&Version=2020-01-01&Body=wire-body&Count=7";
const ABSENT_URI: &str = "http://wire-coverage.invalid/items/wire%20name?tag=fixed&limit=5";

#[path = "goldens/models.rs"]
mod models;

fn golden_catalog() -> TestResult<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    for (service, model) in models::GOLDEN_MODELS {
        let service_dir = directory
            .path()
            .join("models")
            .join(service)
            .join("service/2020-01-01");
        std::fs::create_dir_all(&service_dir)?;
        std::fs::write(service_dir.join("model.json"), model)?;
    }
    let registry = catalog_tool::smithy::Registry::parse(REGISTRY)?;
    Ok(catalog_tool::smithy::build_catalog(
        directory.path(),
        &registry,
        "wire-golden-parity",
    )?)
}

fn member_field(ir: &ServiceIr, operation: &OperationIr, name: &str) -> TestResult<FieldId> {
    let shape = ir.shape(operation.input)?;
    shape
        .members
        .iter()
        .find(|member| member.name.as_ref() == name)
        .map(|member| member.field)
        .ok_or_else(|| format!("input member {name} is absent from the pinned model").into())
}

fn input(ir: &ServiceIr, operation: &OperationIr, values: &[(&str, Value)]) -> TestResult<Value> {
    let mut fields = std::collections::BTreeMap::new();
    for (name, value) in values {
        fields.insert(
            Key::Field(member_field(ir, operation, name)?),
            value.clone(),
        );
    }
    Ok(Value::Map(fields))
}

fn without(
    ir: &ServiceIr,
    operation: &OperationIr,
    original: &Value,
    name: &str,
) -> TestResult<Value> {
    let field = member_field(ir, operation, name)?;
    let Value::Map(mut fields) = original.clone() else {
        return Err("golden input is not a field map".into());
    };
    fields
        .remove(&Key::Field(field))
        .ok_or_else(|| format!("golden input already lacked {name}"))?;
    Ok(Value::Map(fields))
}

fn replace(
    ir: &ServiceIr,
    operation: &OperationIr,
    original: &Value,
    name: &str,
    value: Value,
) -> TestResult<Value> {
    let field = member_field(ir, operation, name)?;
    let Value::Map(mut fields) = original.clone() else {
        return Err("golden input is not a field map".into());
    };
    if fields.insert(Key::Field(field), value).is_none() {
        return Err(format!("golden input lacked {name} before replacement").into());
    }
    Ok(Value::Map(fields))
}

async fn send(
    services: &Services<'_>,
    service: &str,
    operation_name: &str,
    input: Value,
) -> TestResult<(Capture, Page)> {
    let ir = services.get(service)?;
    let operation = ir
        .operation(operation_name)
        .ok_or_else(|| format!("operation {service}.{operation_name} is absent"))?;
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    use inventory_core::catalog::runtime::RuntimeProtocol;
    let mut response = super::response(ir, operation)?;
    response.body = Bytes::from_static(match ir.protocol {
        RuntimeProtocol::RestXml => b"<Output><Echo>parity</Echo></Output>",
        RuntimeProtocol::AwsQuery => b"<PutThingResponse><PutThingResult><Echo>parity</Echo></PutThingResult></PutThingResponse>",
        RuntimeProtocol::Ec2Query => b"<PutThingResponse><Echo>parity</Echo></PutThingResponse>",
        RuntimeProtocol::RpcV2Cbor => b"\xa1\x64Echo\x66parity",
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => br#"{"Echo":"parity"}"#,
    });
    transport.set_response(response)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result = inventory_wire::invoke(
        services,
        &scoped,
        inventory_wire::OperationTarget {
            service,
            operation: operation_name,
            signing_name: None,
        },
        input,
    )
    .await;
    let capture = transport.take_capture(&result)?;
    let page = result.map_err(|error| {
        format!("golden invocation for {service}.{operation_name} failed: {error:?}")
    })?;
    Ok((capture, page))
}

fn expect_signed(capture: &Capture) -> TestResult {
    if capture.headers.get("authorization").is_none() {
        return Err("golden request was not signed".into());
    }
    if capture.uri.scheme_str() != Some("http")
        || capture.uri.authority().map(|authority| authority.as_str())
            != Some("wire-coverage.invalid")
    {
        return Err(format!(
            "golden request URI {:?} is outside the replay host",
            capture.uri
        )
        .into());
    }
    Ok(())
}

fn expect_header(capture: &Capture, name: &str, expected: &str) -> TestResult {
    let value = capture
        .headers
        .get(name)
        .ok_or_else(|| format!("golden request is missing header {name}"))?;
    let text = value.to_str()?;
    if text != expected {
        return Err(format!("header {name} is {text:?}, expected {expected:?}").into());
    }
    Ok(())
}

fn expect_content_length(capture: &Capture, expected: &[u8]) -> TestResult {
    let length = expected.len().to_string();
    expect_header(capture, "content-length", &length)
}

fn expect_no_header(capture: &Capture, name: &str) -> TestResult {
    if capture.headers.contains_key(name) {
        return Err(format!("golden request unexpectedly carries header {name}").into());
    }
    Ok(())
}

fn expect_method(capture: &Capture, method: http::Method) -> TestResult {
    if capture.method != method {
        return Err(format!("golden method is {}, expected {method}", capture.method).into());
    }
    Ok(())
}

fn expect_uri(capture: &Capture, expected: &str) -> TestResult {
    let actual = capture.uri.to_string();
    if actual != expected {
        return Err(format!("golden URI is {actual:?}, expected {expected:?}").into());
    }
    Ok(())
}

fn expect_body(capture: &Capture, expected: &[u8]) -> TestResult {
    if capture.body.as_ref() != expected {
        return Err(format!(
            "golden body mismatch: got {:?}, expected {:?}",
            String::from_utf8_lossy(&capture.body),
            String::from_utf8_lossy(expected)
        )
        .into());
    }
    Ok(())
}

fn with_body(capture: &Capture, body: &[u8]) -> Capture {
    Capture {
        method: capture.method.clone(),
        uri: capture.uri.clone(),
        headers: capture.headers.clone(),
        body: Bytes::copy_from_slice(body),
    }
}

fn with_uri(capture: &Capture, uri: &str) -> TestResult<Capture> {
    let parsed: Uri = uri.parse()?;
    Ok(Capture {
        method: capture.method.clone(),
        uri: parsed,
        headers: capture.headers.clone(),
        body: capture.body.clone(),
    })
}

fn expect_echo(ir: &ServiceIr, operation: &OperationIr, page: &Page, expected: &str) -> TestResult {
    let output = ir.shape(operation.output)?;
    let echo = output
        .members
        .iter()
        .find(|member| member.name.as_ref() == "Echo")
        .ok_or("pinned output has no Echo member")?;
    let root = page.record.root();
    let count = root.count()?;
    if count != 1 {
        return Err(format!("decoded golden record has {count} fields, expected 1").into());
    }
    let decoded = root
        .get_field(echo.field)?
        .ok_or("decoded golden record omitted Echo")?
        .to_value()?;
    let text_expected = Value::Text(expected.to_owned());
    if decoded != text_expected {
        return Err(format!("decoded Echo is {decoded:?}, expected {text_expected:?}").into());
    }
    Ok(())
}

fn expect_verify_error(
    ir: &ServiceIr,
    operation: &OperationIr,
    input: &Value,
    capture: &Capture,
    needle: &str,
    label: &str,
) -> TestResult {
    match body::verify_request(ir, operation, input, capture) {
        Ok(()) => Err(format!("{label} mutation was accepted by body parity").into()),
        Err(error) => {
            let text = error.to_string();
            if !text.contains(needle) {
                return Err(format!("{label} rejected for unexpected reason: {text}").into());
            }
            Ok(())
        }
    }
}

fn expect_literal_body_rejection(
    capture: &Capture,
    mutated: &[u8],
    expected: &[u8],
    label: &str,
) -> TestResult {
    let altered = with_body(capture, mutated);
    if expect_body(&altered, expected).is_ok() {
        return Err(format!("{label} matched the golden literal body").into());
    }
    Ok(())
}

#[tokio::test]
async fn aws_json_1_0_golden_body_headers_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenjson10")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenjson10", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/")?;
    expect_header(&capture, "content-type", "application/x-amz-json-1.0")?;
    expect_header(&capture, "x-amz-target", "Json10Service.PutThing")?;
    expect_content_length(&capture, JSON_BODY)?;
    expect_body(&capture, JSON_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = br#"{"Body":"wire-body","Body":"wire-body","Count":7}"#;
    expect_literal_body_rejection(&capture, duplicate, JSON_BODY, "duplicate json member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "duplicate key",
        "duplicate json member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, br#"{"Body":7,"Count":"wire-body"}"#),
        "body value mismatch",
        "misbound json member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost json input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "body value mismatch",
        "wrong json input",
    )?;
    Ok(())
}

#[tokio::test]
async fn aws_json_1_1_golden_body_headers_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenjson11")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenjson11", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/")?;
    expect_header(&capture, "content-type", "application/x-amz-json-1.1")?;
    expect_header(&capture, "x-amz-target", "Json11Service.PutThing")?;
    expect_content_length(&capture, JSON_BODY)?;
    expect_body(&capture, JSON_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = br#"{"Body":"wire-body","Body":"wire-body","Count":7}"#;
    expect_literal_body_rejection(&capture, duplicate, JSON_BODY, "duplicate json member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "duplicate key",
        "duplicate json member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, br#"{"Body":7,"Count":"wire-body"}"#),
        "body value mismatch",
        "misbound json member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost json input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "body value mismatch",
        "wrong json input",
    )?;
    Ok(())
}

#[tokio::test]
async fn rest_json_golden_document_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenrestjson")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenrestjson", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/items")?;
    expect_header(&capture, "content-type", "application/json")?;
    expect_content_length(&capture, JSON_BODY)?;
    expect_body(&capture, JSON_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = br#"{"Body":"wire-body","Body":"wire-body","Count":7}"#;
    expect_literal_body_rejection(&capture, duplicate, JSON_BODY, "duplicate rest json member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "duplicate key Body",
        "duplicate rest json member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, br#"{"Body":7,"Count":"wire-body"}"#),
        "body value mismatch",
        "misbound rest json member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, br#"{"Count":7}"#),
        "keys",
        "lost rest json member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost rest json input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "body value mismatch",
        "wrong rest json input",
    )?;
    Ok(())
}

#[tokio::test]
async fn rest_xml_golden_document_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenrestxml")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenrestxml", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/items")?;
    expect_header(&capture, "content-type", "application/xml")?;
    expect_content_length(&capture, XML_BODY)?;
    expect_body(&capture, XML_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = b"<Input><Body>wire-body</Body><Body>wire-body</Body><Count>7</Count></Input>";
    expect_literal_body_rejection(&capture, duplicate, XML_BODY, "duplicate xml member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "occurs 2 times",
        "duplicate xml member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(
            &capture,
            b"<Input><Body>7</Body><Count>wire-body</Count></Input>",
        ),
        "xml text mismatch",
        "misbound xml member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, b"<Input><Count>7</Count></Input>"),
        "occurs 0 times",
        "lost xml member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost xml input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "xml text mismatch",
        "wrong xml input",
    )?;
    Ok(())
}

#[tokio::test]
async fn rpc_v2_cbor_golden_body_headers_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldencbor")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldencbor", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(
        &capture,
        "http://wire-coverage.invalid/service/GoldenCbor/operation/PutThing",
    )?;
    expect_header(&capture, "smithy-protocol", "rpc-v2-cbor")?;
    expect_header(&capture, "accept", "application/cbor")?;
    expect_header(&capture, "content-type", "application/cbor")?;
    expect_content_length(&capture, CBOR_BODY)?;
    expect_body(&capture, CBOR_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = b"\xbf\x64Body\x69wire-body\x65Count\x07\x64Body\x69wire-body\xff";
    expect_literal_body_rejection(&capture, duplicate, CBOR_BODY, "duplicate cbor member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "duplicate key",
        "duplicate cbor member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, b"\xbf\x64Body\x07\x65Count\x69wire-body\xff"),
        "cbor",
        "misbound cbor member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, b"\xbf\x64Body\x69wire-body\xff"),
        "unique members",
        "lost cbor member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost cbor input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "cbor string mismatch",
        "wrong cbor input",
    )?;
    Ok(())
}

#[tokio::test]
async fn aws_query_golden_form_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenquery")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Body", Value::Text("wire-body".into())),
            ("Count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenquery", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/")?;
    expect_header(
        &capture,
        "content-type",
        "application/x-www-form-urlencoded",
    )?;
    expect_content_length(&capture, QUERY_BODY)?;
    expect_body(&capture, QUERY_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = b"Action=PutThing&Version=2020-01-01&Body=wire-body&Body=wire-body&Count=7";
    expect_literal_body_rejection(&capture, duplicate, QUERY_BODY, "duplicate form member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "form body key Body has 2 values",
        "duplicate form member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(
            &capture,
            b"Action=PutThing&Version=2020-01-01&Body=7&Count=wire-body",
        ),
        "form value for Body",
        "misbound form member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, b"Action=PutThing&Version=2020-01-01&Count=7"),
        "form body has",
        "lost form member",
    )?;
    let lost = without(ir, operation, &value, "Body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Body",
        "lost form input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "Body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "form value for Body",
        "wrong form input",
    )?;
    Ok(())
}

#[tokio::test]
async fn ec2_query_golden_form_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenec2")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("body", Value::Text("wire-body".into())),
            ("count", Value::Int(7)),
        ],
    )?;
    let (capture, page) = send(&services, "goldenec2", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::POST)?;
    expect_uri(&capture, "http://wire-coverage.invalid/")?;
    expect_header(
        &capture,
        "content-type",
        "application/x-www-form-urlencoded",
    )?;
    expect_content_length(&capture, QUERY_BODY)?;
    expect_body(&capture, QUERY_BODY)?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate = b"Action=PutThing&Version=2020-01-01&Body=wire-body&Body=wire-body&Count=7";
    expect_literal_body_rejection(&capture, duplicate, QUERY_BODY, "duplicate ec2 form member")?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, duplicate),
        "form body key Body has 2 values",
        "duplicate ec2 form member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(
            &capture,
            b"Action=PutThing&Version=2020-01-01&Body=7&Count=wire-body",
        ),
        "form value for Body",
        "misbound ec2 form member",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &with_body(&capture, b"Action=PutThing&Version=2020-01-01&Count=7"),
        "form body has",
        "lost ec2 form member",
    )?;
    let lost = without(ir, operation, &value, "body")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member body",
        "lost ec2 input",
    )?;
    let wrong = replace(
        ir,
        operation,
        &value,
        "body",
        Value::Text("wrong-body".into()),
    )?;
    expect_verify_error(
        ir,
        operation,
        &wrong,
        &capture,
        "form value for Body",
        "wrong ec2 input",
    )?;
    Ok(())
}

#[tokio::test]
async fn rest_json_absent_body_golden_and_mutations() -> TestResult {
    let bytes = golden_catalog()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get("goldenabsent")?;
    let operation = ir.operation("PutThing").ok_or("missing PutThing")?;
    let value = input(
        ir,
        operation,
        &[
            ("Name", Value::Text("wire name".into())),
            ("Limit", Value::Int(5)),
            ("Trace", Value::Text("trace-value".into())),
        ],
    )?;
    let (capture, page) = send(&services, "goldenabsent", "PutThing", value.clone()).await?;
    expect_signed(&capture)?;
    expect_method(&capture, http::Method::GET)?;
    expect_uri(&capture, ABSENT_URI)?;
    expect_header(&capture, "x-trace", "trace-value")?;
    expect_no_header(&capture, "content-type")?;
    expect_no_header(&capture, "content-length")?;
    expect_body(&capture, b"")?;
    expect_echo(ir, operation, &page, "parity")?;
    body::verify_request(ir, operation, &value, &capture)?;
    let duplicate_uri = with_uri(
        &capture,
        "http://wire-coverage.invalid/items/wire%20name?tag=fixed&limit=5&limit=5",
    )?;
    if expect_uri(&duplicate_uri, ABSENT_URI).is_ok() {
        return Err("duplicate query parameter matched the golden URI".into());
    }
    expect_verify_error(
        ir,
        operation,
        &value,
        &duplicate_uri,
        "query member limit has 2 values",
        "duplicate absent query",
    )?;
    let duplicate = with_body(&capture, b"junk");
    if expect_body(&duplicate, b"").is_ok() {
        return Err("unexpected body matched the absent-body golden".into());
    }
    expect_verify_error(
        ir,
        operation,
        &value,
        &duplicate,
        "body expected empty",
        "nonempty absent body",
    )?;
    let mut headers = capture.headers.clone();
    headers.insert("x-trace", HeaderValue::from_static("wrong"));
    let misbound = Capture {
        method: capture.method.clone(),
        uri: capture.uri.clone(),
        headers,
        body: capture.body.clone(),
    };
    expect_verify_error(
        ir,
        operation,
        &value,
        &misbound,
        "header Trace value",
        "misbound absent header",
    )?;
    let bad_uri = with_uri(
        &capture,
        "http://wire-coverage.invalid/items/other?tag=fixed&limit=5",
    )?;
    expect_verify_error(
        ir,
        operation,
        &value,
        &bad_uri,
        "REST route path",
        "misbound absent label",
    )?;
    let lost = without(ir, operation, &value, "Trace")?;
    expect_verify_error(
        ir,
        operation,
        &lost,
        &capture,
        "missing required member Trace",
        "lost absent input",
    )?;
    let wrong_trace = replace(ir, operation, &value, "Trace", Value::Text("wrong".into()))?;
    expect_verify_error(
        ir,
        operation,
        &wrong_trace,
        &capture,
        "header Trace value",
        "wrong absent header input",
    )?;
    let wrong_limit = replace(ir, operation, &value, "Limit", Value::Int(6))?;
    expect_verify_error(
        ir,
        operation,
        &wrong_limit,
        &capture,
        "form numeric value for limit",
        "wrong absent query input",
    )?;
    let wrong_name = replace(ir, operation, &value, "Name", Value::Text("other".into()))?;
    expect_verify_error(
        ir,
        operation,
        &wrong_name,
        &capture,
        "REST route path",
        "wrong absent label input",
    )?;
    Ok(())
}

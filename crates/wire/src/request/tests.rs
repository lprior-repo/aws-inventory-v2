#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate request errors with `?`"
)]

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::ir::{Binding, ServiceIr};
use bytes::Bytes;
use http::{Method, Request};
use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Key, Value};

use super::build;
use crate::{Services, encode};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

static CATALOG: LazyLock<Result<Vec<u8>, String>> = LazyLock::new(|| {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    std::fs::read(path).map_err(|error| error.to_string())
});

fn request<const N: usize>(
    service_name: &str,
    operation_name: &str,
    fields: [(&str, Value); N],
) -> TestResult<Request<Bytes>> {
    let bytes = CATALOG.as_ref().map_err(String::as_str)?;
    let services = Services::new(Catalog::open(bytes)?)?;
    let service = services.get(service_name)?;
    modeled_request(service, operation_name, fields)
}

fn modeled_request<const N: usize>(
    service: &ServiceIr,
    operation_name: &str,
    fields: [(&str, Value); N],
) -> TestResult<Request<Bytes>> {
    let operation = service
        .operation(operation_name)
        .ok_or("operation missing")?;
    let input = service.shape(operation.input)?;
    let fields = fields
        .into_iter()
        .map(|(name, value)| {
            let (_, member) = input.member_by_name(name).ok_or("member missing")?;
            Ok((Key::Field(member.field), value))
        })
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    let members = encode::members(input, &fields, encode::UNKNOWN_MEMBER)?;
    Ok(build(
        service,
        operation,
        &members,
        "https://fixture.example",
    )?)
}

fn fixture(name: &str) -> TestResult<ServiceIr> {
    let catalog = Catalog::open(CATALOG.as_ref().map_err(String::as_str)?)?;
    for entry in catalog.services()? {
        let model = entry?;
        if model.name()? == name {
            return Ok(ServiceIr::compile(model)?);
        }
    }
    Err("service model missing".into())
}

fn binding<'a>(
    service: &'a ServiceIr,
    op: &str,
    field: &str,
    bound: bool,
) -> TestResult<&'a Binding> {
    let operation = service.operation(op).ok_or("operation missing")?;
    assert_eq!(operation.http_bound, bound);
    let (_, member) = service
        .shape(operation.input)?
        .member_by_name(field)
        .ok_or("member missing")?;
    Ok(&member.binding)
}

fn query_pairs(query: Option<&str>) -> Vec<&str> {
    let mut pairs: Vec<_> = query.into_iter().flat_map(|s| s.split('&')).collect();
    pairs.sort_unstable();
    pairs
}

fn rpc(
    request: &Request<Bytes>,
    target: &str,
    content_type: &str,
    uri: &str,
    body: &[u8],
) -> TestResult {
    assert_eq!(request.method(), Method::POST);
    let expected: http::Uri = uri.parse()?;
    assert_eq!(request.uri().scheme(), expected.scheme());
    assert_eq!(request.uri().authority(), expected.authority());
    assert_eq!(request.uri().path(), expected.path());
    assert_eq!(
        query_pairs(request.uri().query()),
        query_pairs(expected.query())
    );
    let headers = request.headers();
    assert_eq!(headers.get("x-amz-target").ok_or("target missing")?, target);
    assert_eq!(
        headers.get("content-type").ok_or("type missing")?,
        content_type
    );
    assert_eq!(
        headers
            .get("content-length")
            .ok_or("length missing")?
            .to_str()?
            .parse::<usize>()?,
        body.len()
    );
    assert_eq!(request.body().len(), body.len());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(request.body())?,
        serde_json::from_slice::<serde_json::Value>(body)?
    );
    Ok(())
}

#[test]
fn legacy_bound_json_matches_b2bi_query_and_rpc_document() -> TestResult {
    let req = request(
        "b2bi",
        "ListCapabilities",
        [
            ("nextToken", Value::Text("x y+z&=?".into())),
            ("maxResults", Value::Int(7)),
        ],
    )?;
    assert!(!req.headers().contains_key("x-amzn-query-mode"));
    rpc(
        &req,
        "B2BI.ListCapabilities",
        "application/x-amz-json-1.0",
        "https://fixture.example/?nextToken=x%20y%2Bz%26%3D%3F&maxResults=7",
        br#"{"nextToken":"x y+z&=?","maxResults":7}"#,
    )
}

#[test]
fn only_bound_legacy_json_routes_a_query_member() -> TestResult {
    let mut model = fixture("b2bi")?;
    let name = "ListCapabilities";
    assert!(model.legacy);
    assert!(
        matches!(binding(&model, name, "nextToken", true)?, Binding::Query(key) if key.as_ref() == "nextToken")
    );
    for (legacy, bound) in [(false, true), (true, false)] {
        model.legacy = legacy;
        model
            .operations
            .iter_mut()
            .find(|op| op.name.as_ref() == name)
            .ok_or("operation missing")?
            .http_bound = bound;
        let req = modeled_request(&model, name, [("nextToken", Value::Text("x".into()))])?;
        rpc(
            &req,
            "B2BI.ListCapabilities",
            "application/x-amz-json-1.0",
            "https://fixture.example/",
            br#"{"nextToken":"x"}"#,
        )?;
    }
    Ok(())
}

#[test]
fn rpc_cbor_retains_document_across_legacy_and_schema_query_dispatch() -> TestResult {
    let mut model = fixture("b2bi")?;
    model.protocol = RuntimeProtocol::RpcV2Cbor;
    for (legacy, query) in [(true, Some("nextToken=x")), (false, None)] {
        model.legacy = legacy;
        let req = modeled_request(
            &model,
            "ListCapabilities",
            [("nextToken", Value::Text("x".into()))],
        )?;
        assert_eq!(req.uri().path(), "/service/B2BI/operation/ListCapabilities");
        assert_eq!(req.uri().query(), query);
        assert_eq!(
            req.headers()
                .get("smithy-protocol")
                .ok_or("protocol missing")?,
            "rpc-v2-cbor"
        );
        assert_eq!(req.body().as_ref(), b"\xbfinextTokenax\xff");
    }
    Ok(())
}

#[test]
fn legacy_rpc_uses_a_document_even_with_http_header_label_and_payload_traits() -> TestResult {
    let mut synthetic = fixture("lambda")?;
    assert!(
        matches!(binding(&synthetic, "Invoke", "InvocationType", true)?, Binding::Header(name) if name == "x-amz-invocation-type")
    );
    assert_eq!(
        binding(&synthetic, "Invoke", "FunctionName", true)?,
        &Binding::Label
    );
    assert_eq!(
        binding(&synthetic, "Invoke", "Payload", true)?,
        &Binding::Payload
    );
    synthetic.protocol = RuntimeProtocol::AwsJson10;
    synthetic.target_prefix = "Fixture".into();
    synthetic.legacy = true;
    let req = modeled_request(
        &synthetic,
        "Invoke",
        [
            ("FunctionName", Value::Text("worker".into())),
            ("InvocationType", Value::Text("Event".into())),
            ("Payload", Value::Bytes(vec![0, 255, 128])),
        ],
    )?;
    assert!(!req.headers().contains_key("x-amz-invocation-type"));
    rpc(
        &req,
        "Fixture.Invoke",
        "application/x-amz-json-1.0",
        "https://fixture.example/",
        br#"{"FunctionName":"worker","InvocationType":"Event","Payload":"AP+A"}"#,
    )
}

#[test]
fn legacy_unbound_json_keeps_evs_query_and_label_traits_in_the_document_only() -> TestResult {
    let evs = fixture("evs")?;
    assert!(evs.legacy);
    assert!(
        matches!(binding(&evs, "ListEnvironmentConnectors", "nextToken", false)?, Binding::Query(name) if name.as_ref() == "nextToken")
    );
    assert_eq!(
        binding(&evs, "ListEnvironmentConnectors", "environmentId", false)?,
        &Binding::Label
    );
    let req = modeled_request(
        &evs,
        "ListEnvironmentConnectors",
        [
            ("nextToken", Value::Text("x y+z&=?".into())),
            ("environmentId", Value::Text("env-12345678".into())),
        ],
    )?;
    rpc(
        &req,
        "AmazonElasticVMwareService.ListEnvironmentConnectors",
        "application/x-amz-json-1.0",
        "https://fixture.example/",
        br#"{"nextToken":"x y+z&=?","environmentId":"env-12345678"}"#,
    )
}

#[test]
fn schema_json_uses_query_mode_only_when_modeled() -> TestResult {
    let lightsail = request(
        "lightsail",
        "GetContainerServices",
        [("serviceName", Value::Text("worker".into()))],
    )?;
    rpc(
        &lightsail,
        "Lightsail_20161128.GetContainerServices",
        "application/x-amz-json-1.1",
        "https://fixture.example/",
        br#"{"serviceName":"worker"}"#,
    )?;
    assert!(!lightsail.headers().contains_key("x-amzn-query-mode"));
    let sqs = request(
        "sqs",
        "ListQueues",
        [("QueueNamePrefix", Value::Text("jobs".into()))],
    )?;
    rpc(
        &sqs,
        "AmazonSQS.ListQueues",
        "application/x-amz-json-1.0",
        "https://fixture.example/",
        br#"{"QueueNamePrefix":"jobs"}"#,
    )?;
    assert_eq!(
        sqs.headers()
            .get("x-amzn-query-mode")
            .ok_or("query mode missing")?,
        "true"
    );
    Ok(())
}

#[test]
fn unbound_schema_header_trait_does_not_remove_the_json_member() -> TestResult {
    let dynamo = fixture("dynamodb")?;
    assert!(!dynamo.legacy);
    assert!(
        matches!(binding(&dynamo, "PutResourcePolicy", "ConfirmRemoveSelfResourceAccess", false)?, Binding::Header(name) if name == "x-amz-confirm-remove-self-resource-access")
    );
    let req = modeled_request(
        &dynamo,
        "PutResourcePolicy",
        [
            (
                "ResourceArn",
                Value::Text("arn:aws:dynamodb:us-east-1:123456789012:table/jobs".into()),
            ),
            ("Policy", Value::Text("{}".into())),
            ("ConfirmRemoveSelfResourceAccess", Value::Bool(true)),
        ],
    )?;
    assert!(
        !req.headers()
            .contains_key("x-amz-confirm-remove-self-resource-access")
    );
    rpc(&req, "DynamoDB_20120810.PutResourcePolicy", "application/x-amz-json-1.0",
        "https://fixture.example/", br#"{"ResourceArn":"arn:aws:dynamodb:us-east-1:123456789012:table/jobs","Policy":"{}","ConfirmRemoveSelfResourceAccess":true}"#)
}

#[test]
fn rest_json_separates_label_query_header_and_verbatim_payload() -> TestResult {
    let payload = br#"{"event":"a+b"}"#;
    let req = request(
        "lambda",
        "Invoke",
        [
            ("FunctionName", Value::Text("worker:region".into())),
            ("InvocationType", Value::Text("Event".into())),
            ("Qualifier", Value::Text("$LATEST".into())),
            ("Payload", Value::Bytes(payload.to_vec())),
        ],
    )?;
    assert_eq!(req.method(), Method::POST);
    assert_eq!(
        req.uri(),
        "https://fixture.example/2015-03-31/functions/worker%3Aregion/invocations?Qualifier=%24LATEST"
    );
    let headers = req.headers();
    assert_eq!(
        headers
            .get("x-amz-invocation-type")
            .ok_or("invocation type missing")?,
        "Event"
    );
    assert!(!headers.contains_key("x-amz-target"));
    assert_eq!(
        headers.get("content-type").ok_or("content type missing")?,
        "application/octet-stream"
    );
    assert_eq!(req.body().as_ref(), payload);
    Ok(())
}

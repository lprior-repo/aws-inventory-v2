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

#[path = "invoke_replay/xml_parity.rs"]
mod xml_parity;

#[path = "invoke_replay/rest_exclusions.rs"]
mod rest_exclusions;

#[path = "invoke_replay/clock_skew.rs"]
mod clock_skew;

use std::collections::BTreeMap;
use std::error::Error;
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{Key, MemberExclusions, Record, Value};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, Page, Region, SdkServiceError, shared_http_client,
};
use inventory_wire::{OperationTarget, ServiceIr, Services, ShapeIr, ShapeKind, invoke, supports};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Exchanges = Vec<(String, Vec<u8>)>;

const HEAD_END: &[u8] = b"\r\n\r\n";
const MAX_BODY: usize = 1_048_576;
const UNREACHABLE: &str = "http://127.0.0.1:9";

#[derive(Clone, Copy)]
struct Reply {
    status: &'static str,
    headers: &'static str,
    body: &'static [u8],
}

struct Outcome {
    result: Result<Page, SdkServiceError>,
    exchanges: Exchanges,
}

fn ensure(condition: bool, label: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(format!("check failed: {label}").into())
    }
}

fn same<T: PartialEq + std::fmt::Debug>(left: &T, right: &T, label: &str) -> TestResult {
    if left == right {
        Ok(())
    } else {
        Err(format!("{label}: {left:?} != {right:?}").into())
    }
}

fn catalog_bytes() -> TestResult<&'static [u8]> {
    static BYTES: LazyLock<Result<Vec<u8>, String>> = LazyLock::new(|| {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
        std::fs::read(path).map_err(|error| error.to_string())
    });
    BYTES
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| error.clone().into())
}

fn services() -> TestResult<&'static Services<'static>> {
    static SERVICES: LazyLock<Result<Services<'static>, String>> = LazyLock::new(|| {
        let bytes = catalog_bytes().map_err(|error| error.to_string())?;
        let runtime = RuntimeCatalog::from_bytes(bytes).map_err(|error| error.to_string())?;
        Services::from_runtime(&runtime).map_err(|error| error.to_string())
    });
    SERVICES.as_ref().map_err(|error| error.clone().into())
}

fn root(service: &str, operation: &str, output: bool) -> TestResult<&'static ShapeIr> {
    let ir = services()?.get(service)?;
    let resolved_operation = ir.operation(operation).ok_or("operation absent")?;
    let id = if output {
        resolved_operation.output
    } else {
        resolved_operation.input
    };
    Ok(ir.shape(id)?)
}

fn key(shape: &ShapeIr, member: &str) -> TestResult<Key> {
    let (_, resolved_member) = shape.member_by_name(member).ok_or("member absent")?;
    Ok(Key::Field(resolved_member.field))
}

fn limited_list_tables_input() -> TestResult<Value> {
    let shape = root("dynamodb", "ListTables", false)?;
    let limit = key(shape, "Limit")?;
    Ok(record([(limit, Value::Int(1))]))
}

fn child<'a>(ir: &'a ServiceIr, shape: &ShapeIr, member: &str) -> TestResult<&'a ShapeIr> {
    let (_, resolved_member) = shape.member_by_name(member).ok_or("member absent")?;
    let target = ir.shape(resolved_member.target)?;
    match &target.kind {
        ShapeKind::List(list) => Ok(ir.shape(list.element.target)?),
        _ => Ok(target),
    }
}

fn record(entries: impl IntoIterator<Item = (Key, Value)>) -> Value {
    Value::Map(entries.into_iter().collect::<BTreeMap<_, _>>())
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn content_length(head: &str) -> usize {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0)
}

async fn fill(socket: &mut TcpStream, pending: &mut Vec<u8>) -> Option<()> {
    let mut chunk = [0_u8; 4096];
    let read = socket
        .read(&mut chunk)
        .await
        .ok()
        .filter(|read| *read > 0)?;
    pending.extend_from_slice(chunk.get(..read)?);
    Some(())
}

async fn exchange(socket: &mut TcpStream, pending: &mut Vec<u8>) -> Option<(String, Vec<u8>)> {
    let end = loop {
        let found = pending
            .windows(HEAD_END.len())
            .position(|window| window == HEAD_END);
        if let Some(start) = found {
            break start.saturating_add(HEAD_END.len());
        }
        fill(socket, pending).await?;
    };
    let head = String::from_utf8(pending.drain(..end).collect()).ok()?;
    let length = content_length(&head);
    while pending.len() < length {
        fill(socket, pending).await?;
    }
    Some((head, pending.drain(..length).collect()))
}

async fn serve(mut socket: TcpStream, reply: Reply, seen: Arc<Mutex<Exchanges>>) {
    let mut pending = Vec::new();
    while let Some(request) = exchange(&mut socket, &mut pending).await {
        if let Ok(mut resolved_seen) = seen.lock() {
            resolved_seen.push(request);
        }
        let mut response = format!(
            "HTTP/1.1 {}\r\n{}content-length: {}\r\n\r\n",
            reply.status,
            reply.headers,
            reply.body.len()
        )
        .into_bytes();
        response.extend_from_slice(reply.body);
        if socket.write_all(&response).await.is_err() {
            return;
        }
    }
}

async fn replay(reply: Reply) -> TestResult<(SocketAddr, Arc<Mutex<Exchanges>>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(serve(socket, reply, Arc::clone(&shared)));
        }
    });
    Ok((address, seen))
}

async fn context(endpoint: &str, exclusions: MemberExclusions) -> TestResult<Context> {
    let client = shared_http_client(HttpClientOptions {
        native_roots: false,
        ..HttpClientOptions::default()
    })?;
    context_with_client(endpoint, exclusions, client).await
}

async fn context_with_client(
    endpoint: &str,
    exclusions: MemberExclusions,
    client: inventory_sdk_runtime::SharedHttpClient,
) -> TestResult<Context> {
    let provider =
        SharedCredentialsProvider::new(Credentials::new("access", "secret", None, None, "wire"));
    let options = ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: None,
        credentials_provider: provider.clone(),
        regional_call_scopes: Vec::new(),
        timeout: Duration::from_secs(10),
        max_body_bytes: MAX_BODY,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(client),
    };
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(provider)
        .build();
    let context = Context::new(options, config).await?;
    Ok(context.with_call_scope("us-east-1", endpoint, exclusions, MAX_BODY)?)
}

async fn call(
    service: &str,
    operation: &str,
    input: Value,
    reply: Reply,
    exclusions: MemberExclusions,
) -> TestResult<Outcome> {
    let (address, seen) = replay(reply).await?;
    let context = context(&format!("http://{address}"), exclusions).await?;
    let result = invoke(
        services()?,
        &context,
        OperationTarget {
            service,
            operation,
            signing_name: None,
        },
        input,
    )
    .await;
    let exchanges = seen
        .lock()
        .map_err(|_| "exchange log poisoned")?
        .drain(..)
        .collect();
    Ok(Outcome { result, exchanges })
}

fn sent(outcome: &Outcome) -> TestResult<(&str, &[u8])> {
    same(&outcome.exchanges.len(), &1, "request count")?;
    let (head, body) = outcome
        .exchanges
        .first()
        .ok_or("no request reached the server")?;
    ensure(
        head.to_ascii_lowercase()
            .contains("authorization: aws4-hmac-sha256 credential=access/"),
        "request carries a SigV4 authorization header",
    )?;
    ensure(
        head.lines()
            .any(|line| line.eq_ignore_ascii_case("user-agent: aws-inventory")),
        "signed request reached the server without a client identity",
    )?;
    Ok((head.as_str(), body.as_slice()))
}

fn page(outcome: Outcome, expected: &Value) -> TestResult {
    let page = outcome.result?;
    same(&page.record, &Record::encode(expected)?, "record")
}

fn ok(headers: &'static str, body: &'static [u8]) -> Reply {
    Reply {
        status: "200 OK",
        headers,
        body,
    }
}

fn take_exchanges(seen: &Arc<Mutex<Exchanges>>) -> TestResult<Exchanges> {
    let exchanges = seen
        .lock()
        .map_err(|_| "exchange log poisoned")?
        .drain(..)
        .collect::<Exchanges>();
    Ok(exchanges)
}

fn assert_list_tables(page: &Page, expected_name: &str) -> TestResult {
    let output = root("dynamodb", "ListTables", true)?;
    let expected = record([(
        key(output, "TableNames")?,
        Value::List(vec![text(expected_name)]),
    )]);
    same(
        &page.record,
        &Record::encode(&expected)?,
        "regional endpoint response",
    )
}

async fn unscoped_dispatch_context(
    endpoint: &str,
    provider: SharedCredentialsProvider,
) -> TestResult<Context> {
    let client = shared_http_client(HttpClientOptions {
        native_roots: false,
        ..HttpClientOptions::default()
    })?;
    let options = ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: Some(endpoint.to_owned()),
        credentials_provider: provider.clone(),
        regional_call_scopes: Vec::new(),
        timeout: Duration::from_secs(10),
        max_body_bytes: MAX_BODY,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(client),
    };
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(provider)
        .build();
    Ok(Context::new(options, config).await?)
}
async fn regional_dispatch_context(
    west_endpoint: &str,
    europe_endpoint: &str,
    home: SharedCredentialsProvider,
    west: SharedCredentialsProvider,
    europe: SharedCredentialsProvider,
) -> TestResult<Context> {
    let client = shared_http_client(HttpClientOptions {
        native_roots: false,
        ..HttpClientOptions::default()
    })?;
    let options = ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: None,
        credentials_provider: home.clone(),
        regional_call_scopes: vec![
            inventory_sdk_runtime::RegionalCallScope {
                region: "us-west-2".to_owned(),
                endpoint_url: west_endpoint.to_owned(),
                credentials_provider: west,
            },
            inventory_sdk_runtime::RegionalCallScope {
                region: "eu-west-1".to_owned(),
                endpoint_url: europe_endpoint.to_owned(),
                credentials_provider: europe,
            },
        ],
        timeout: Duration::from_secs(10),
        max_body_bytes: MAX_BODY,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(client),
    };
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(home)
        .build();
    Ok(Context::new(options, config).await?)
}

fn assert_regional_signatures(exchanges: &Exchanges, expected: &[(&str, &str)]) -> TestResult {
    same(
        &exchanges.len(),
        &expected.len(),
        "regional wire request count",
    )?;
    for (index, (issuer, region)) in expected.iter().enumerate() {
        let (head, _) = exchanges.get(index).ok_or("regional request absent")?;
        ensure(
            head.to_ascii_lowercase().contains("x-amz-date:"),
            "request was independently signed",
        )?;
        let authorization = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
            .map(|(_, value)| value)
            .ok_or("authorization absent")?;
        ensure(
            authorization.contains(&format!("Credential={issuer}/")),
            "request uses the issuer bound to its scope",
        )?;
        ensure(
            authorization.contains(&format!("/{region}/dynamodb/aws4_request")),
            "request is signed for its scoped region",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn regional_wire_dispatch_uses_each_bound_issuer_and_signing_region() -> TestResult {
    let (home_address, home_seen) = replay(ok(
        "content-type: application/x-amz-json-1.0\r\n",
        br#"{"TableNames":["home"]}"#,
    ))
    .await?;
    let (west_address, west_seen) = replay(ok(
        "content-type: application/x-amz-json-1.0\r\n",
        br#"{"TableNames":["west"]}"#,
    ))
    .await?;
    let (europe_address, europe_seen) = replay(ok(
        "content-type: application/x-amz-json-1.0\r\n",
        br#"{"TableNames":["europe"]}"#,
    ))
    .await?;
    let home_endpoint = format!("http://{home_address}");
    let west_endpoint = format!("http://{west_address}");
    let europe_endpoint = format!("http://{europe_address}");
    let context = regional_dispatch_context(
        &west_endpoint,
        &europe_endpoint,
        SharedCredentialsProvider::new(Credentials::new(
            "home-issuer",
            "home-secret",
            None,
            None,
            "home-fixture",
        )),
        SharedCredentialsProvider::new(Credentials::new(
            "regional-issuer",
            "regional-secret",
            None,
            None,
            "regional-fixture",
        )),
        SharedCredentialsProvider::new(Credentials::new(
            "cross-region-issuer",
            "cross-region-secret",
            None,
            None,
            "cross-region-fixture",
        )),
    )
    .await?;
    let scoped = context.with_call_scope(
        "us-west-2",
        "https://ignored.example",
        MemberExclusions::default(),
        MAX_BODY,
    )?;
    let west_page = invoke(
        services()?,
        &scoped,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: None,
        },
        limited_list_tables_input()?,
    )
    .await?;
    assert_list_tables(&west_page, "west")?;
    let alternate = SharedCredentialsProvider::new(Credentials::new(
        "alternate-regional-issuer",
        "alternate-secret",
        None,
        None,
        "alternate-fixture",
    ));
    let alternate_scope = context.with_call_scope_and_credentials(
        "us-west-2",
        &west_endpoint,
        MemberExclusions::default(),
        MAX_BODY,
        alternate,
    )?;
    let alternate_page = invoke(
        services()?,
        &alternate_scope,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: None,
        },
        limited_list_tables_input()?,
    )
    .await?;
    assert_list_tables(&alternate_page, "west")?;
    let cross_region = context.with_call_scope(
        "eu-west-1",
        "https://ignored.example",
        MemberExclusions::default(),
        MAX_BODY,
    )?;
    let europe_page = invoke(
        services()?,
        &cross_region,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: None,
        },
        limited_list_tables_input()?,
    )
    .await?;
    assert_list_tables(&europe_page, "europe")?;
    let home_context = unscoped_dispatch_context(
        &home_endpoint,
        SharedCredentialsProvider::new(Credentials::new(
            "home-issuer",
            "home-secret",
            None,
            None,
            "home-fixture",
        )),
    )
    .await?;
    let home_page = invoke(
        services()?,
        &home_context,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: None,
        },
        limited_list_tables_input()?,
    )
    .await?;
    assert_list_tables(&home_page, "home")?;
    let home_exchanges = take_exchanges(&home_seen)?;
    let west_exchanges = take_exchanges(&west_seen)?;
    let europe_exchanges = take_exchanges(&europe_seen)?;
    assert_regional_signatures(&home_exchanges, &[("home-issuer", "us-east-1")])?;
    assert_regional_signatures(
        &west_exchanges,
        &[
            ("regional-issuer", "us-west-2"),
            ("alternate-regional-issuer", "us-west-2"),
        ],
    )?;
    assert_regional_signatures(&europe_exchanges, &[("cross-region-issuer", "eu-west-1")])
}

#[tokio::test]
async fn aws_json_10_round_trip() -> TestResult {
    let input = root("dynamodb", "ListTables", false)?;
    let output = root("dynamodb", "ListTables", true)?;
    let reply = ok(
        "content-type: application/x-amz-json-1.0\r\n",
        br#"{"TableNames":["a","b"],"LastEvaluatedTableName":"b"}"#,
    );
    let request = record([(key(input, "Limit")?, Value::Int(5))]);
    let outcome = call(
        "dynamodb",
        "ListTables",
        request,
        reply,
        MemberExclusions::default(),
    )
    .await?;
    let (head, body) = sent(&outcome)?;
    ensure(head.starts_with("POST / HTTP/1.1\r\n"), head)?;
    ensure(
        head.contains("x-amz-target: DynamoDB_20120810.ListTables\r\n"),
        head,
    )?;
    ensure(
        head.contains("content-type: application/x-amz-json-1.0\r\n"),
        head,
    )?;
    same(&body, &br#"{"Limit":5}"#.as_slice(), "body")?;
    let expected = record([
        (
            key(output, "TableNames")?,
            Value::List(vec![text("a"), text("b")]),
        ),
        (key(output, "LastEvaluatedTableName")?, text("b")),
    ]);
    page(outcome, &expected)
}

#[tokio::test]
async fn aws_json_11_round_trip() -> TestResult {
    let input = root("ecs", "ListClusters", false)?;
    let output = root("ecs", "ListClusters", true)?;
    let reply = ok(
        "content-type: application/x-amz-json-1.1\r\n",
        br#"{"clusterArns":["arn:c"],"nextToken":"n"}"#,
    );
    let request = record([(key(input, "maxResults")?, Value::Int(7))]);
    let outcome = call(
        "ecs",
        "ListClusters",
        request,
        reply,
        MemberExclusions::default(),
    )
    .await?;
    let (head, body) = sent(&outcome)?;
    ensure(head.starts_with("POST / HTTP/1.1\r\n"), head)?;
    ensure(
        head.contains("x-amz-target: AmazonEC2ContainerServiceV20141113.ListClusters\r\n"),
        head,
    )?;
    ensure(
        head.contains("content-type: application/x-amz-json-1.1\r\n"),
        head,
    )?;
    same(&body, &br#"{"maxResults":7}"#.as_slice(), "body")?;
    let expected = record([
        (
            key(output, "clusterArns")?,
            Value::List(vec![text("arn:c")]),
        ),
        (key(output, "nextToken")?, text("n")),
    ]);
    page(outcome, &expected)
}

#[tokio::test]
async fn rest_json_round_trip() -> TestResult {
    let input = root("lambda", "ListFunctions", false)?;
    let output = root("lambda", "ListFunctions", true)?;
    let reply = ok(
        "content-type: application/json\r\n",
        br#"{"NextMarker":"m"}"#,
    );
    let request = record([(key(input, "MaxItems")?, Value::Int(5))]);
    let outcome = call(
        "lambda",
        "ListFunctions",
        request,
        reply,
        MemberExclusions::default(),
    )
    .await?;
    let (head, body) = sent(&outcome)?;
    ensure(
        head.starts_with("GET /2015-03-31/functions?MaxItems=5 HTTP/1.1\r\n"),
        head,
    )?;
    ensure(body.is_empty(), "GET request carries no body")?;
    page(outcome, &record([(key(output, "NextMarker")?, text("m"))]))
}

#[test]
fn rest_numeric_headers_distinguish_empty_values_and_duplicate_items() -> TestResult {
    use inventory_wire::decode::{DecodeContext, DecodeError, rest};
    let call = services()?.call("medialive", "DescribeInputDeviceThumbnail")?;
    let output = call.service.shape(call.operation.output)?;
    let length = key(output, "ContentLength")?;
    let payload = key(output, "Body")?;
    let decoder = DecodeContext::new(call.service, MemberExclusions::default());
    let decode = |first, second| {
        let mut headers = http::HeaderMap::new();
        for text in [first, second] {
            headers.append(
                http::header::CONTENT_LENGTH,
                http::HeaderValue::from_static(text),
            );
        }
        rest::decode_root(
            &decoder,
            call.operation,
            &rest::Response {
                status: 200,
                headers: &headers,
                body: b"preview",
            },
        )
    };
    same(
        &decode("", "7")?.get(&payload),
        &Some(&Value::Bytes(b"preview".to_vec())),
        "bounded streaming blob",
    )?;
    same(
        &decode("", "7")?.get(&length),
        &Some(&Value::Int(7)),
        "second header",
    )?;
    ensure(
        !decode("", "")?.contains_key(&length),
        "empty length was materialized",
    )?;
    ensure(
        matches!(decode("7", "8"), Err(DecodeError::Malformed(detail)) if detail.contains("expected one item but found 2")),
        "duplicate lengths were not rejected",
    )
}

#[tokio::test]
async fn rest_xml_round_trip_honours_call_exclusions() -> TestResult {
    let ir = services()?.get("s3")?;
    let output = root("s3", "ListBuckets", true)?;
    let bucket = child(ir, output, "Buckets")?;
    let owner = match key(output, "Owner")? {
        Key::Field(field) => field,
        Key::Name(_) => return Err("owner key is not a field".into()),
    };
    let reply = ok(
        "content-type: application/xml\r\n",
        b"<ListAllMyBucketsResult><Owner><ID>o</ID></Owner><Buckets><Bucket><Name>b</Name></Bucket></Buckets></ListAllMyBucketsResult>",
    );
    let exclusions = MemberExclusions::new([owner])?;
    let outcome = call("s3", "ListBuckets", record([]), reply, exclusions).await?;
    let (head, _) = sent(&outcome)?;
    ensure(head.starts_with("GET /"), head)?;
    let entry = record([(key(bucket, "Name")?, text("b"))]);
    page(
        outcome,
        &record([(key(output, "Buckets")?, Value::List(vec![entry]))]),
    )
}

#[tokio::test]
async fn aws_query_round_trip_drops_a_gated_member_absent_from_the_wire() -> TestResult {
    let input = root("iam", "ListRoles", false)?;
    let output = root("iam", "ListRoles", true)?;
    let reply = ok(
        "content-type: text/xml\r\n",
        b"<ListRolesResponse><ListRolesResult><Roles/><Marker>m</Marker></ListRolesResult></ListRolesResponse>",
    );
    let request = record([(key(input, "MaxItems")?, Value::Int(5))]);
    let outcome = call(
        "iam",
        "ListRoles",
        request,
        reply,
        MemberExclusions::default(),
    )
    .await?;
    let (head, body) = sent(&outcome)?;
    ensure(head.starts_with("POST / HTTP/1.1\r\n"), head)?;
    ensure(
        head.contains("content-type: application/x-www-form-urlencoded\r\n"),
        head,
    )?;
    same(
        &body,
        &b"Action=ListRoles&Version=2010-05-08&MaxItems=5".as_slice(),
        "body",
    )?;
    let expected = record([
        (key(output, "Roles")?, Value::List(Vec::new())),
        (key(output, "Marker")?, text("m")),
    ]);
    page(outcome, &expected)
}

#[tokio::test]
async fn ec2_query_round_trip() -> TestResult {
    let ir = services()?.get("ec2")?;
    let output = root("ec2", "DescribeVpcs", true)?;
    let vpc = child(ir, output, "Vpcs")?;
    let reply = ok(
        "content-type: text/xml;charset=UTF-8\r\n",
        b"<DescribeVpcsResponse><requestId>r</requestId><vpcSet><item><vpcId>vpc-1</vpcId></item></vpcSet></DescribeVpcsResponse>",
    );
    let outcome = call(
        "ec2",
        "DescribeVpcs",
        record([]),
        reply,
        MemberExclusions::default(),
    )
    .await?;
    let (head, body) = sent(&outcome)?;
    ensure(head.starts_with("POST / HTTP/1.1\r\n"), head)?;
    same(
        &body,
        &b"Action=DescribeVpcs&Version=2016-11-15".as_slice(),
        "body",
    )?;
    let entry = record([(key(vpc, "VpcId")?, text("vpc-1"))]);
    page(
        outcome,
        &record([(key(output, "Vpcs")?, Value::List(vec![entry]))]),
    )
}

#[tokio::test]
async fn rpc_v2_cbor_round_trip() -> TestResult {
    let output = root("cloudwatch", "ListMetrics", true)?;
    let reply = ok(
        "smithy-protocol: rpc-v2-cbor\r\ncontent-type: application/cbor\r\n",
        b"\xa1\x69NextToken\x61t",
    );
    let runtime = RuntimeCatalog::from_bytes(catalog_bytes()?)?;
    let ungated = Services::new(runtime.catalog())?;
    let (address, seen) = replay(reply).await?;
    let context = context(&format!("http://{address}"), MemberExclusions::default()).await?;
    let result = invoke(
        &ungated,
        &context,
        OperationTarget {
            service: "cloudwatch",
            operation: "ListMetrics",
            signing_name: None,
        },
        record([]),
    )
    .await;
    let exchanges = seen
        .lock()
        .map_err(|_| "exchange log poisoned")?
        .drain(..)
        .collect();
    let outcome = Outcome { result, exchanges };
    let (head, _) = sent(&outcome)?;
    ensure(
        head.starts_with(
            "POST /service/GraniteServiceVersion20100801/operation/ListMetrics HTTP/1.1\r\n",
        ),
        head,
    )?;
    ensure(head.contains("smithy-protocol: rpc-v2-cbor\r\n"), head)?;
    page(outcome, &record([(key(output, "NextToken")?, text("t"))]))
}

#[tokio::test]
async fn resolved_signing_scope_and_base_path_reach_the_transport() -> TestResult {
    let (address, seen) = replay(ok("content-type: application/x-amz-json-1.0\r\n", b"{}")).await?;
    let context = context(
        &format!("http://{address}/prefix/"),
        MemberExclusions::default(),
    )
    .await?;
    inventory_wire::invoke_at(
        services()?,
        &context,
        OperationTarget {
            service: "dynamodb",
            operation: "ListTables",
            signing_name: Some("resolved"),
        },
        record([]),
    )
    .await?;
    let requests = seen.lock().map_err(|_| "exchange log poisoned")?;
    let (head, _) = requests.first().ok_or("request missing")?;
    ensure(
        head.starts_with("POST /prefix/ HTTP/1.1\r\n"),
        "endpoint path was not preserved",
    )?;
    ensure(
        head.contains("/us-east-1/resolved/aws4_request"),
        "wrong signing scope",
    )
}

#[test]
fn s3_control_accounts_prefix_real_hosts_but_not_local_https() -> TestResult {
    let account = text("123456789012");
    for (operation, endpoint, expected) in [
        (
            "ListAccessPoints",
            "https://s3-control.us-east-1.amazonaws.com",
            "123456789012.s3-control.us-east-1.amazonaws.com",
        ),
        ("ListAccessPoints", "https://127.0.0.1:8443", "127.0.0.1"),
        (
            "ListAccessPointsForDirectoryBuckets",
            "https://s3express-control.us-east-1.amazonaws.com",
            "s3express-control.us-east-1.amazonaws.com",
        ),
        (
            "ListRegionalBuckets",
            "https://s3-outposts.us-east-2.amazonaws.com",
            "s3-outposts.us-east-2.amazonaws.com",
        ),
    ] {
        let call = services()?.call("s3-control", operation)?;
        let input = call.service.shape(call.operation.input)?;
        let (_, member) = input.member_by_name("AccountId").ok_or("missing account")?;
        let request = inventory_wire::request::build(
            call.service,
            call.operation,
            &[(member, &account)],
            endpoint,
        )?;
        same(&request.uri().host(), &Some(expected), "S3 Control host")?;
        let header = request
            .headers()
            .get("x-amz-account-id")
            .ok_or("account header missing")?;
        same(&header.to_str()?, &"123456789012", "account header")?;
    }
    Ok(())
}

#[derive(Debug)]
struct ControlReplay;

impl aws_smithy_runtime_api::client::http::HttpConnector for ControlReplay {
    fn call(
        &self,
        request: aws_smithy_runtime_api::client::orchestrator::HttpRequest,
    ) -> aws_smithy_runtime_api::client::http::HttpConnectorFuture {
        use aws_smithy_runtime_api::client::{
            http::HttpConnectorFuture, orchestrator::HttpResponse, result::ConnectorError,
        };
        use aws_smithy_runtime_api::http::StatusCode;
        use aws_smithy_types::body::SdkBody;

        HttpConnectorFuture::new(async move {
            assert_eq!(request.method(), "GET");
            assert_eq!(
                request.uri(),
                "https://123456789012.s3-control.us-east-1.amazonaws.com/v20180820/accesspoint"
            );
            let headers = request.headers();
            assert_eq!(headers.get("x-amz-account-id"), Some("123456789012"));
            assert_eq!(
                headers.get("x-amz-content-sha256"),
                Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            );
            let auth = headers
                .get("authorization")
                .ok_or_else(|| ConnectorError::user("S3 Control authorization absent".into()))?;
            assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=access/"));
            assert!(auth.contains("/us-east-1/s3/aws4_request"));
            assert!(auth.contains("x-amz-content-sha256;"));
            let mut response = HttpResponse::new(
                StatusCode::try_from(200).map_err(|err| ConnectorError::user(Box::new(err)))?,
                SdkBody::from(
                    "<ListAccessPointsResult><AccessPointList/></ListAccessPointsResult>",
                ),
            );
            response
                .headers_mut()
                .try_insert("content-type", "application/xml")
                .map_err(|err| ConnectorError::user(Box::new(err)))?;
            Ok(response)
        })
    }
}

#[tokio::test]
async fn s3_control_list_access_points_invokes_with_specialized_signing() -> TestResult {
    let service = services()?.get("s3-control")?;
    let operation = service
        .operation("ListAccessPoints")
        .ok_or("operation absent")?;
    let input_shape = service.shape(operation.input)?;
    let (_, account_id) = input_shape
        .member_by_name("AccountId")
        .ok_or("account ID absent")?;
    use aws_smithy_runtime_api::client::http::{SharedHttpConnector, http_client_fn};
    let client = http_client_fn(|_, _| SharedHttpConnector::new(ControlReplay));
    let context = context_with_client(
        "https://s3-control.us-east-1.amazonaws.com",
        MemberExclusions::default(),
        client,
    )
    .await?;
    let response = invoke(
        services()?,
        &context,
        OperationTarget {
            service: "s3-control",
            operation: "ListAccessPoints",
            signing_name: None,
        },
        record([(Key::Field(account_id.field), text("123456789012"))]),
    )
    .await?;
    let output = service.shape(operation.output)?;
    let (_, access_points) = output
        .member_by_name("AccessPointList")
        .ok_or("access point list absent")?;
    let expected = record([(Key::Field(access_points.field), Value::List(Vec::new()))]);
    same(
        &response.record,
        &Record::encode(&expected)?,
        "S3 Control page",
    )
}

#[test]
fn cbor_indefinite_keys_values_and_timestamp_rounding() -> TestResult {
    let call = services()?.call("cloudwatch", "GetMetricStatistics")?;
    let context =
        inventory_wire::decode::DecodeContext::new(call.service, MemberExclusions::default());
    let output = call.service.shape(call.operation.output)?;
    let point = child(call.service, output, "Datapoints")?;
    let mut body = b"\xbf\x7f\x64Data\x66points\xff\x9f\xa1\x69Timestamp\xc1\xfb".to_vec();
    body.extend_from_slice(&1.123_000_025_f64.to_be_bytes());
    body.extend_from_slice(b"\xff\x65Label\x7f\xff\xff");
    let decoded = inventory_wire::decode::cbor::decode_root(&context, call.operation, &body)?;
    let time = Value::Time(inventory_core::record::Time::new(1, 123_000_000)?);
    let expected = record([
        (
            key(output, "Datapoints")?,
            Value::List(vec![record([(key(point, "Timestamp")?, time)])]),
        ),
        (key(output, "Label")?, text("")),
    ]);
    same(&Value::Map(decoded), &expected, "indefinite CBOR")?;
    body.pop();
    ensure(
        inventory_wire::decode::cbor::decode_root(&context, call.operation, &body).is_err(),
        "unterminated CBOR map accepted",
    )
}

#[test]
fn s3_runtime_routes_preserve_independent_signing_header_and_endpoint_path_policies() -> TestResult
{
    use inventory_core::catalog::runtime::{EndpointPathMode, PayloadHeaderPolicy, SigningMode};

    for (service, operation, signing_name, path_mode) in [
        ("s3", "ListBuckets", "s3", EndpointPathMode::S3),
        (
            "s3-control",
            "ListAccessPoints",
            "s3",
            EndpointPathMode::S3Control,
        ),
        (
            "s3-control",
            "ListMultiRegionAccessPoints",
            "s3",
            EndpointPathMode::S3Control,
        ),
        (
            "s3-control",
            "ListRegionalBuckets",
            "s3",
            EndpointPathMode::S3Control,
        ),
        (
            "s3-control",
            "ListAccessPointsForDirectoryBuckets",
            "s3express",
            EndpointPathMode::S3Control,
        ),
    ] {
        let call = services()?.call(service, operation)?;
        same(&call.signing_mode, &SigningMode::SigV4, "signing scheme")?;
        same(
            &call.payload_header_policy,
            &PayloadHeaderPolicy::Sha256,
            "independent payload header policy",
        )?;
        same(&call.path_mode, &path_mode, "endpoint path options")?;
        same(
            &call.signing_name,
            &Some(signing_name),
            "modeled signing name",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn service_error_keeps_status_code_and_message() -> TestResult {
    let reply = Reply {
        status: "400 Bad Request",
        headers: "content-type: application/x-amz-json-1.0\r\nx-amzn-requestid: r1\r\n",
        body: br#"{"__type":"com.amazonaws.dynamodb.v20120810#ResourceNotFoundException","message":"no such table"}"#,
    };
    let outcome = call(
        "dynamodb",
        "ListTables",
        record([]),
        reply,
        MemberExclusions::default(),
    )
    .await?;
    sent(&outcome)?;
    let Err(error) = outcome.result else {
        return Err("a 400 response produced a page".into());
    };
    same(
        &error.status,
        &Some(http::StatusCode::BAD_REQUEST),
        "status",
    )?;
    same(
        &error.service_code.as_deref(),
        &Some("ResourceNotFoundException"),
        "service code",
    )?;
    ensure(error.message.contains("no such table"), &error.message)
}

#[tokio::test]
async fn malformed_success_body_is_an_error() -> TestResult {
    let reply = ok(
        "content-type: application/x-amz-json-1.0\r\n",
        b"{\"TableNames\":[",
    );
    let outcome = call(
        "dynamodb",
        "ListTables",
        record([]),
        reply,
        MemberExclusions::default(),
    )
    .await?;
    ensure(outcome.result.is_err(), "truncated JSON produced a page")
}

#[tokio::test]
async fn input_faults_are_reported_before_any_request() -> TestResult {
    let context = context(UNREACHABLE, MemberExclusions::default()).await?;
    let services = services()?;
    let foreign = key(root("ecs", "ListClusters", false)?, "maxResults")?;
    let cases = [
        (
            "dynamodb",
            "ListTables",
            Value::Null,
            "operation input must be a record map",
        ),
        (
            "dynamodb",
            "ListTables",
            record([(Key::Name("Limit".into()), Value::Int(1))]),
            "operation input contains an unknown field",
        ),
        (
            "dynamodb",
            "ListTables",
            record([(foreign, Value::Int(1))]),
            "operation input contains an unknown field",
        ),
        (
            "dynamodb",
            "Absent",
            record([]),
            "unsupported operation Absent for dynamodb",
        ),
        (
            "absent",
            "ListTables",
            record([]),
            "unsupported AWS SDK service absent",
        ),
    ];
    for (service, operation, input, message) in cases {
        let Err(error) = invoke(
            services,
            &context,
            OperationTarget {
                service,
                operation,
                signing_name: None,
            },
            input,
        )
        .await else {
            return Err(format!("{service}.{operation} accepted a faulty input").into());
        };
        same(&error.message.as_str(), &message, operation)?;
        same(&error.status, &None, "status")?;
    }
    Ok(())
}

#[test]
fn supports_follows_the_catalog() -> TestResult {
    let catalog = Catalog::open(catalog_bytes()?)?;
    ensure(
        supports(catalog, "dynamodb", "ListTables"),
        "dynamodb.ListTables",
    )?;
    ensure(supports(catalog, "s3", "ListBuckets"), "s3.ListBuckets")?;
    ensure(
        !supports(catalog, "dynamodb", "Absent"),
        "unknown operation",
    )?;
    ensure(
        !supports(catalog, "absent", "ListTables"),
        "unknown service",
    )
}

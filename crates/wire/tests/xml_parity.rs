use std::collections::BTreeMap;
use std::error::Error;
use std::net::SocketAddr;
use std::time::Duration;

use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{Key, MemberExclusions, Record, Value};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, Page, Region, shared_http_client,
};
use inventory_wire::{Services, invoke};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

const MAX_BODY: usize = 1_048_576;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn catalog_bytes() -> TestResult<&'static [u8]> {
    static BYTES: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();
    BYTES
        .get_or_init(|| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../catalog/aws-api.catalog");
            std::fs::read(path).map_err(|error| error.to_string())
        })
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| error.clone().into())
}

fn field(shape: &inventory_wire::ShapeIr, name: &str) -> TestResult<Key> {
    let (_, member) = shape
        .member_by_name(name)
        .ok_or_else(|| format!("member {name} absent from {}", shape.name))?;
    Ok(Key::Field(member.field))
}

fn record(entries: impl IntoIterator<Item = (Key, Value)>) -> Value {
    Value::Map(entries.into_iter().collect::<BTreeMap<_, _>>())
}

async fn reply(body: &'static [u8]) -> TestResult<(SocketAddr, tokio::task::JoinHandle<TestResult<()>>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await?;
        let mut response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/xml\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(body);
        socket.write_all(&response).await?;
        Ok::<(), std::io::Error>(())
    });
    Ok((address, server))
}

async fn invoke_xml(
    services: &Services<'_>,
    service: &str,
    operation: &str,
    body: &'static [u8],
) -> TestResult<Page> {
    let (address, server) = reply(body).await?;
    let provider = SharedCredentialsProvider::new(Credentials::new(
        "access", "secret", None, None, "wire",
    ));
    let options = ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: None,
        credentials_provider: provider.clone(),
        credential_scope: "wire".to_owned(),
        timeout: Duration::from_secs(10),
        max_body_bytes: MAX_BODY,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(shared_http_client(HttpClientOptions {
            native_roots: false,
            ..HttpClientOptions::default()
        })?),
    };
    let config = aws_types::SdkConfig::builder()
        .region(options.region.clone())
        .credentials_provider(provider)
        .build();
    let context = Context::new(options, config)
        .await?
        .with_call_scope(
            "us-east-1",
            &format!("http://{address}"),
            MemberExclusions::default(),
            MAX_BODY,
        )?;
    let result = invoke(services, &context, service, operation, Value::Map(BTreeMap::new())).await;
    server.await??;
    Ok(result?)
}

fn test_services() -> TestResult<(RuntimeCatalog<'static>, Services<'static>)> {
    let runtime = RuntimeCatalog::from_bytes(catalog_bytes()?)?;
    let services = Services::from_runtime(&runtime)?;
    Ok((runtime, services))
}

#[tokio::test]
async fn query_xml_defaults_follow_converter_correction_and_presence_gates() -> TestResult {
    let (_runtime, services) = test_services()?;
    let iam = services.get("iam")?;
    let operation = iam
        .operation("GetAccountAuthorizationDetails")
        .ok_or("GetAccountAuthorizationDetails absent")?;
    let output = iam.shape(operation.output)?;
    let truncated = field(output, "IsTruncated")?;
    let ungated = Services::new(_runtime.catalog())?;
    let defaulted = invoke_xml(
        &ungated,
        "iam",
        "GetAccountAuthorizationDetails",
        b"<GetAccountAuthorizationDetailsResponse><GetAccountAuthorizationDetailsResult/></GetAccountAuthorizationDetailsResponse>",
    )
    .await?;
    let expected_default = record([(truncated, Value::Bool(false))]);
    if defaulted.record != Record::encode(&expected_default)? {
        return Err(format!("root SDK default was not filled: {:?}", defaulted.record).into());
    }
    let absent = invoke_xml(
        &services,
        "iam",
        "GetAccountAuthorizationDetails",
        b"<GetAccountAuthorizationDetailsResponse><GetAccountAuthorizationDetailsResult/></GetAccountAuthorizationDetailsResponse>",
    )
    .await?;
    if absent.record != Record::encode(&Value::Map(BTreeMap::new()))? {
        return Err(format!("absent pagination completion field was not gated: {:?}", absent.record).into());
    }
    let present = invoke_xml(
        &services,
        "iam",
        "GetAccountAuthorizationDetails",
        b"<GetAccountAuthorizationDetailsResponse><GetAccountAuthorizationDetailsResult><IsTruncated>false</IsTruncated></GetAccountAuthorizationDetailsResult></GetAccountAuthorizationDetailsResponse>",
    )
    .await?;
    let expected = record([(truncated, Value::Bool(false))]);
    if present.record != Record::encode(&expected)? {
        return Err(format!("present pagination completion field differed: {:?}", present.record).into());
    }
    Ok(())
}

#[tokio::test]
async fn query_xml_access_key_uses_generated_error_correction() -> TestResult {
    let (_runtime, services) = test_services()?;
    let iam = services.get("iam")?;
    let operation = iam
        .operation("CreateAccessKey")
        .ok_or("CreateAccessKey absent")?;
    let output = iam.shape(operation.output)?;
    let access_key = iam.shape(output.member_by_name("AccessKey").ok_or("AccessKey absent")?.1.target)?;
    let access_key_field = field(output, "AccessKey")?;
    let expected_key = record([
        (field(access_key, "UserName")?, Value::Text(String::new())),
        (field(access_key, "AccessKeyId")?, Value::Text("id".to_owned())),
        (field(access_key, "Status")?, Value::Text("Active".to_owned())),
        (field(access_key, "SecretAccessKey")?, Value::Text("secret".to_owned())),
    ]);
    let expected = record([(access_key_field, expected_key)]);
    let actual = invoke_xml(
        &services,
        "iam",
        "CreateAccessKey",
        b"<CreateAccessKeyResponse><CreateAccessKeyResult><AccessKey><AccessKeyId>id</AccessKeyId><Status>Active</Status><SecretAccessKey>secret</SecretAccessKey></AccessKey></CreateAccessKeyResult></CreateAccessKeyResponse>",
    )
    .await?;
    if actual.record != Record::encode(&expected)? {
        return Err(format!("converter correction differed: {:?}", actual.record).into());
    }
    Ok(())
}

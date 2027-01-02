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

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use inventory_assessment::evidence::edge::{
    EdgeIndex, NativeAuthorityEvidence, ReferenceState, ScopeEvidence, ScopeState,
};
use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cloudformation_stack::{StackRecord, parse_stack};
use inventory_assessment::iac::config_comparison::{
    CloudFormationReadOnlyOptIn, CloudFormationStackComparisonInput, CloudFormationTemplateCapture,
    ComparisonUnknownReason, ConfigComparisonInput, DeploymentScopedPreview, PropertyResult,
    compare_cloudformation_stack, compare_declared_configurations,
};
use inventory_assessment::iac::declared_config::DeclaredConfigPreviewInput;
use inventory_assessment::iac::declared_config::preview::preview_declared_configurations;
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::{
    RelationTargetMode, ResourceProjectionPlan, RuntimeCatalog,
};
use inventory_core::inventory::{
    EdgeSource, Observation, Region, ResourceKey, ScalarType, ScopeOutcome,
};
use inventory_core::record::{Exclusions, FieldId, Float, KeyRef, RecordBuilder, ValueRef};
use inventory_sdk_runtime::{Context, ContextOptions, HttpClientOptions, shared_http_client};
use serde_json::{Map, json};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

pub(crate) const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
pub(crate) const ACCOUNT: &str = "123456789012";
pub(crate) const REGION: &str = "us-east-1";
pub(crate) const RESOURCE_ID: &str = "bucket-1";
pub(crate) const STACK_ID: &str =
    "arn:aws:cloudformation:us-east-1:123456789012:stack/application/abc123";
pub(crate) const ARN_RESOURCE_ID: &str =
    "arn:aws:ec2:us-east-1:123456789012:instance/i-0123456789abcdef0";
pub(crate) const EVIDENCE_KEYS: &[&str] = &["evidence-a"];

macro_rules! verified_index {
    ($file:ident, $directory:ident, $entries:ident, $evidence:ident, $native:ident, $outcome:ident; $endpoint:expr, $observation:expr) => {
        let endpoint: Endpoint<'_> = $endpoint;
        let $entries = vec![EndpointEvidence::new($observation, &[])];
        let authority = reference_records::authority_for(&$entries)?;
        let ($directory, $file) = reference_records::committed_file(
            &$entries,
            RecordOutcome::Complete,
            None,
            None,
            Some(&authority),
        )?;
        let $evidence = EndpointEvidenceSet::new(&$entries, &$directory, &$file)?;
        let $native = NativeAuthorityEvidence::new(&$evidence)?;
        let target = Reference::new(
            &ReferenceScope::new(endpoint.account(), endpoint.region(), endpoint.kind()),
            RelationTargetMode::SelectedRootText,
            &[],
            endpoint.id(),
            &[endpoint.kind()],
        )?;
        let $outcome = ReferenceOutcome::resolved_with_evidence(
            endpoint,
            &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
            target,
            endpoint,
            &(&$evidence, EVIDENCE_KEYS),
        )?;
    };
}

macro_rules! compare_into {
    ($report:ident, $input:expr, $endpoints:expr, $properties:expr, $observations:expr, $index:expr, $catalog:expr $(,)?) => {
        let endpoints = $endpoints;
        let properties = $properties;
        let observations = $observations;
        let $report = compare_declared_configurations(
            $input,
            ConfigComparisonInput {
                declaration_endpoints: endpoints,
                properties,
                observations,
                index: $index,
                catalog: $catalog,
            },
        );
    };
}

#[path = "aii14/capture.rs"]
mod capture;
#[path = "aii14/deployment.rs"]
mod deployment;
#[path = "aii14/report.rs"]
mod report;
#[path = "aii14/scope.rs"]
mod scope;
#[path = "aii14/source.rs"]
mod source;
#[path = "aii14/value.rs"]
mod value;

#[path = "../test_support/reference_records.rs"]
mod reference_records;

pub(crate) struct Fixture {
    pub(crate) catalog: RuntimeCatalog<'static>,
    pub(crate) endpoint: Endpoint<'static>,
    pub(crate) property: String,
    pub(crate) scalar: ScalarType,
    pub(crate) source: String,
    pub(crate) observation: Observation,
    pub(crate) reference_observation: Observation,
}

pub(crate) fn scalar_fixture(
    physical_id: Option<&str>,
    matches: bool,
) -> Result<Fixture, Box<dyn Error>> {
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let (path, scalar, property) = leaf_column(&catalog, "AWS::EC2::Instance", &SUPPORTED_SCALARS)?;
    let value = scalar_fixture_value(scalar, true)?;
    let declared_value = scalar_fixture_value(scalar, matches)?;
    let source = scalar_preview(physical_id, &property, declared_value)?;
    let endpoint = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Instance", RESOURCE_ID)?;
    let observation = Observation::new(
        endpoint.resource_key()?,
        scalar_inventory_record(&path, scalar, value)?,
        &Exclusions::none(),
        None,
    )?;
    let reference_observation = Observation::new(
        endpoint.resource_key()?,
        inventory_core::record::scalar_record(ValueRef::Text(RESOURCE_ID))?,
        &Exclusions::none(),
        None,
    )?;
    Ok(Fixture {
        catalog,
        endpoint,
        property,
        scalar: scalar,
        source,
        observation,
        reference_observation,
    })
}

pub(crate) fn ec2_arn_fixture(matches: bool) -> Result<Fixture, Box<dyn Error>> {
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let (path, scalar, property) = leaf_column(&catalog, "AWS::EC2::Instance", &SUPPORTED_SCALARS)?;
    let value = scalar_fixture_value(scalar, true)?;
    let declared = scalar_fixture_value(scalar, matches)?;
    let endpoint = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Instance", ARN_RESOURCE_ID)?;
    let observation = Observation::new(
        endpoint.resource_key()?,
        scalar_inventory_record(&path, scalar, value)?,
        &Exclusions::none(),
        None,
    )?;
    let reference_observation = Observation::new(
        endpoint.resource_key()?,
        inventory_core::record::scalar_record(ValueRef::Text(ARN_RESOURCE_ID))?,
        &Exclusions::none(),
        None,
    )?;
    let source =
        serde_json::json!({"Properties": serde_json::Value::Object(nested(&property, declared))})
            .to_string();
    Ok(Fixture {
        catalog,
        endpoint,
        property,
        scalar,
        source,
        observation,
        reference_observation,
    })
}

pub(crate) fn scalar_preview(
    physical_id: Option<&str>,
    property: &str,
    declared_value: serde_json::Value,
) -> Result<String, Box<dyn Error>> {
    Ok(
        json!({"Resources":{"Bucket":cfn_resource(physical_id, property, declared_value)}})
            .to_string(),
    )
}

const SUPPORTED_SCALARS: [ScalarType; 4] = [
    ScalarType::Bool,
    ScalarType::Text,
    ScalarType::Integer,
    ScalarType::Real,
];

fn cfn_resource(
    physical_id: Option<&str>,
    property: &str,
    declared_value: serde_json::Value,
) -> serde_json::Value {
    let mut properties = Map::new();
    properties.extend(nested(property, declared_value));
    let mut resource = Map::new();
    resource.insert("Type".to_owned(), json!("AWS::EC2::Instance"));
    resource.insert("Properties".to_owned(), json!(properties));
    if let Some(physical_id) = physical_id {
        resource.insert("PhysicalResourceId".to_owned(), json!(physical_id));
    }
    serde_json::Value::Object(resource)
}

pub(crate) fn captured_stack() -> Result<StackRecord, Box<dyn Error>> {
    let summary = json!({
        "StackId": format!("arn:aws:cloudformation:{REGION}:{ACCOUNT}:stack/application/abc123"),
        "StackStatus": "CREATE_COMPLETE",
    });
    Ok(parse_stack(&summary, Region::parse(REGION)?)?)
}

pub(crate) async fn scoped_preview<'a>(
    input: DeclaredConfigPreviewInput<'a>,
) -> Result<DeploymentScopedPreview<'a>, Box<dyn Error>> {
    match input {
        DeclaredConfigPreviewInput::CloudFormation(bytes) => capture_template(bytes).await,
        input => Ok(DeploymentScopedPreview::from_unbound_input(input)),
    }
}

pub(crate) async fn capture_template(
    bytes: &[u8],
) -> Result<DeploymentScopedPreview<'static>, Box<dyn Error>> {
    capture_template_with_resources(
        bytes,
        &[
            "Bucket=bucket-1",
            "Subscription=subscription-1",
            "One=bucket-1",
            "Two=bucket-2",
        ],
    )
    .await
}

pub(crate) async fn capture_template_with_resources(
    bytes: &[u8],
    resources: &[&str],
) -> Result<DeploymentScopedPreview<'static>, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", listener.local_addr()?);
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "aii14-test",
        "aii14-secret",
        None,
        None,
        "aii14-loopback",
    ));
    let region = aws_types::region::Region::new(REGION);
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    let context = Context::new(
        ContextOptions {
            region,
            endpoint_url: Some(endpoint),
            credentials_provider: credentials,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(5),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(shared_http_client(HttpClientOptions::default())?),
        },
        config,
    )
    .await?;
    let stack = captured_stack()?;
    if stack.stack_id().as_str() != STACK_ID {
        return Err("loopback stack identifier differs from the exact expected ARN".into());
    }
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let source = bytes.to_vec();
    let resource_mappings = resources
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<Vec<_>>();
    let server =
        tokio::spawn(async move { serve_capture(listener, source, resource_mappings).await });
    let capture = CloudFormationTemplateCapture::capture(
        CloudFormationReadOnlyOptIn::explicitly_allow(),
        &context,
        &catalog,
        &stack,
    )
    .await?;
    server.await?.map_err(|error| -> Box<dyn Error> { error })?;
    Ok(DeploymentScopedPreview::from_cloudformation_capture(
        capture,
    ))
}

pub(crate) async fn serve_capture(
    listener: TcpListener,
    template: Vec<u8>,
    resource_mappings: Vec<String>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let template = std::str::from_utf8(&template)?;
    let escaped = xml_escape(template);
    for request_index in 0..3 {
        let action = if request_index == 0 {
            "GetTemplate"
        } else {
            "ListStackResources"
        };
        let (mut socket, _) =
            tokio::time::timeout(Duration::from_secs(3), listener.accept()).await??;
        let request = read_http_request(&mut socket).await?;
        if !request.contains(&format!("Action={action}"))
            || !request.contains("StackName=arn%3Aaws%3Acloudformation%3Aus-east-1%3A123456789012%3Astack%2Fapplication%2Fabc123")
            || (request_index == 1 && request.contains("NextToken="))
            || (request_index == 2 && !request.contains("NextToken=page-token"))
        {
            return Err(format!("unexpected CloudFormation request for {action} page {request_index}").into());
        }
        let body = match request_index {
            0 => format!(
                "<GetTemplateResponse><GetTemplateResult><TemplateBody>{escaped}</TemplateBody></GetTemplateResult></GetTemplateResponse>"
            ),
            1 => {
                let (first, _) = resource_mappings.split_at(resource_mappings.len() / 2);
                let resources = resource_summaries(first);
                format!(
                    "<ListStackResourcesResponse><ListStackResourcesResult><StackResourceSummaries>{resources}</StackResourceSummaries><NextToken>page-token</NextToken></ListStackResourcesResult></ListStackResourcesResponse>"
                )
            }
            _ => {
                let (_, last) = resource_mappings.split_at(resource_mappings.len() / 2);
                let resources = resource_summaries(last);
                format!(
                    "<ListStackResourcesResponse><ListStackResourcesResult><StackResourceSummaries>{resources}</StackResourceSummaries></ListStackResourcesResult></ListStackResourcesResponse>"
                )
            }
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await?;
        socket.shutdown().await?;
    }
    Ok(())
}

fn resource_summaries(resources: &[String]) -> String {
    let mut members = String::new();
    for resource in resources {
        let Some((logical, physical)) = resource.split_once('=') else {
            continue;
        };
        members.push_str(&format!(
            "<member><LogicalResourceId>{}</LogicalResourceId><PhysicalResourceId>{}</PhysicalResourceId></member>",
            xml_escape(logical), xml_escape(physical),
        ));
    }
    members
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

async fn read_http_request(
    socket: &mut tokio::net::TcpStream,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 1024];
    for _ in 0..128 {
        let count = tokio::time::timeout(Duration::from_secs(3), socket.read(&mut chunk)).await??;
        if count == 0 {
            return Err("CloudFormation request ended early".into());
        }
        bytes.extend_from_slice(chunk.get(..count).ok_or("request read bound")?);
        let Some(header_end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let header = std::str::from_utf8(bytes.get(..header_end).ok_or("request header bound")?)?;
        let length = header
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map(|(_, value)| value.trim().parse::<usize>())
            .transpose()?
            .unwrap_or(0);
        if bytes.len() >= header_end.saturating_add(4).saturating_add(length) {
            return Ok(String::from_utf8(bytes)?);
        }
    }
    Err("CloudFormation request exceeded its read bound".into())
}

async fn compare_input<'a>(
    input: DeclaredConfigPreviewInput<'_>,
    endpoint: Endpoint<'_>,
    property: &'a str,
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<PropertyResult, Box<dyn Error>> {
    match input {
        DeclaredConfigPreviewInput::CloudFormation(bytes) => {
            return compare_captured_stack(bytes, endpoint, property, observations, index, catalog)
                .await;
        }
        input => {
            let preview = DeploymentScopedPreview::from_unbound_input(input);
            compare_into!(
                report,
                &preview,
                &[endpoint],
                &[property],
                observations,
                index,
                catalog,
            );
            let report = report?;
            let comparison = report
                .comparisons()
                .first()
                .ok_or("report has no property result")?;
            Ok(comparison.result().clone())
        }
    }
}

async fn compare_captured_stack<'a>(
    bytes: &[u8],
    endpoint: Endpoint<'_>,
    property: &'a str,
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<PropertyResult, Box<dyn Error>> {
    let report = compare_captured_batch(
        bytes,
        &["Bucket=bucket-1"],
        &[endpoint],
        &[property],
        observations,
        index,
        catalog,
    )
    .await?;
    let comparison = report
        .comparisons()
        .first()
        .ok_or("report has no property result")?;
    Ok(comparison.result().clone())
}

pub(crate) async fn compare_captured_batch<'a>(
    bytes: &[u8],
    mappings: &[&str],
    endpoints: &[Endpoint<'_>],
    properties: &[&'a str],
    observations: &'a [&'a Observation],
    index: &EdgeIndex<'_, '_, '_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<inventory_assessment::iac::config_comparison::ConfigComparisonReport<'a>, Box<dyn Error>>
{
    let (context, stack, runtime, listener) = loopback_context().await?;
    if stack.stack_id().as_str() != STACK_ID {
        return Err("loopback stack identifier differs from the exact expected ARN".into());
    }
    let template = bytes.to_vec();
    let resources = mappings
        .iter()
        .map(|mapping| (*mapping).to_owned())
        .collect::<Vec<_>>();
    let response = tokio::spawn(async move { serve_capture(listener, template, resources).await });
    let report = compare_cloudformation_stack(CloudFormationStackComparisonInput {
        read_only: CloudFormationReadOnlyOptIn::explicitly_allow(),
        context: &context,
        runtime: &runtime,
        stack: &stack,
        comparison: ConfigComparisonInput {
            declaration_endpoints: endpoints,
            properties,
            observations,
            index,
            catalog,
        },
    })
    .await?;
    response
        .await?
        .map_err(|error| -> Box<dyn Error> { error })?;
    Ok(report)
}

async fn loopback_context()
-> Result<(Context, StackRecord, RuntimeCatalog<'static>, TcpListener), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", listener.local_addr()?);
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "aii14-test",
        "aii14-secret",
        None,
        None,
        "aii14-loopback",
    ));
    let region = aws_types::region::Region::new(REGION);
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    let context = Context::new(
        ContextOptions {
            region,
            endpoint_url: Some(endpoint),
            credentials_provider: credentials,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(5),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(shared_http_client(HttpClientOptions::default())?),
        },
        config,
    )
    .await?;
    Ok((
        context,
        captured_stack()?,
        RuntimeCatalog::from_bytes(CATALOG)?,
        listener,
    ))
}

fn sns_projected_observation(
    catalog: &RuntimeCatalog<'_>,
) -> Result<(ResourceKey, String, String, Observation), Box<dyn Error>> {
    let listing = catalog
        .lookup("sns", "ListSubscriptions")
        .ok_or("SNS listing plan is absent")?;
    let detail = catalog
        .lookup("sns", "GetSubscriptionAttributes")
        .ok_or("SNS detail plan is absent")?;
    let (kind, endpoint_path) = listing
        .resource_emissions()
        .iter()
        .find_map(|emission| match emission.projection() {
            Some(ResourceProjectionPlan::SensitiveDigest { path }) => Some((emission.kind(), path)),
            _ => None,
        })
        .ok_or("SNS listing projection policy is absent")?;
    let (detail_kind, attributes_path) = detail
        .resource_emissions()
        .iter()
        .find_map(|emission| match emission.projection() {
            Some(ResourceProjectionPlan::SensitiveMapDigest { path, key }) if key == "Endpoint" => {
                Some((emission.kind(), path))
            }
            _ => None,
        })
        .ok_or("SNS detail projection policy is absent")?;
    if kind != detail_kind || endpoint_path.len() != 1 || attributes_path.len() != 1 {
        return Err("SNS projection policies do not describe the expected resource fields".into());
    }
    let endpoint_field = *endpoint_path.first().ok_or("SNS Endpoint path is empty")?;
    let attributes_field = *attributes_path
        .first()
        .ok_or("SNS Attributes path is empty")?;
    let endpoint_property = catalog.catalog().field_name(endpoint_field)?.to_owned();
    let attributes_property = catalog.catalog().field_name(attributes_field)?.to_owned();
    let endpoint = Endpoint::new(ACCOUNT, REGION, kind.as_str(), "subscription-1")?;
    let key = endpoint.resource_key()?;
    let secret = "aii14-projected-sensitive-endpoint";
    let mut digest = String::from("sha256:");
    Sha256::digest(secret.as_bytes())
        .iter()
        .try_for_each(|byte| std::fmt::Write::write_fmt(&mut digest, format_args!("{byte:02x}")))?;
    let mut builder = RecordBuilder::new(4096, 16, 4)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(endpoint_field)), ValueRef::Text(&digest))?;
    builder.begin_map(Some(KeyRef::Field(attributes_field)))?;
    builder.scalar(Some(KeyRef::Name("Endpoint")), ValueRef::Text(&digest))?;
    builder.end()?;
    builder.end()?;
    let observation = Observation::new(key.clone(), builder.finish()?, &Exclusions::none(), None)?;
    Ok((key, endpoint_property, attributes_property, observation))
}

#[tokio::test]
async fn sns_sensitive_projection_policies_never_confirm_hashed_endpoint_values()
-> Result<(), Box<dyn Error>> {
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let (key, endpoint_property, attributes_property, observation) =
        sns_projected_observation(&catalog)?;
    let endpoint = Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )?;
    let reference_observation = Observation::new(
        endpoint.resource_key()?,
        inventory_core::record::scalar_record(ValueRef::Text(endpoint.id()))?,
        &Exclusions::none(),
        None,
    )?;
    verified_index!(file, directory, entries, evidence, native, outcome; endpoint, &reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let edge_scope = ScopeEvidence::new(endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&edge_scope))?;
    let secret = "aii14-projected-sensitive-endpoint";
    let map_property = format!("{attributes_property}.Endpoint");
    let properties = [endpoint_property.as_str(), map_property.as_str()];
    let mut declared_properties = Map::new();
    declared_properties.insert(endpoint_property.clone(), json!(secret));
    declared_properties.insert(attributes_property, json!({"Endpoint":secret}));
    let source = json!({"Resources":{"Subscription":{
        "Type":"AWS::SNS::Subscription","PhysicalResourceId":endpoint.id(),
        "Properties":declared_properties,
    }}})
    .to_string();
    let scoped =
        capture_template_with_resources(source.as_bytes(), &["Subscription=subscription-1"])
            .await?;
    compare_into!(
        report,
        &scoped,
        &[endpoint],
        &properties,
        &[&observation],
        &index,
        &catalog,
    );
    let report = report?;
    assert_eq!(report.comparisons().len(), 2);
    assert!(report.comparisons().iter().all(|comparison| {
        comparison.result() == &PropertyResult::Unknown(ComparisonUnknownReason::SensitiveValue)
            && comparison.observation().is_none()
    }));
    assert!(!format!("{report:?}").contains(secret));
    Ok(())
}

pub(crate) fn scalar_fixture_value(
    scalar: ScalarType,
    equal: bool,
) -> Result<serde_json::Value, Box<dyn Error>> {
    match (scalar, equal) {
        (ScalarType::Bool, true) => Ok(json!(true)),
        (ScalarType::Bool, false) => Ok(json!(false)),
        (ScalarType::Text, true) => Ok(json!("bucket-1")),
        (ScalarType::Text, false) => Ok(json!("other-bucket")),
        (ScalarType::Integer, true) => Ok(json!(7)),
        (ScalarType::Integer, false) => Ok(json!(8)),
        (ScalarType::Real, true) => Ok(json!(7.5)),
        (ScalarType::Real, false) => Ok(json!(8.5)),
        (ScalarType::Blob | ScalarType::Timestamp, _) => Err("unsupported scalar fixture".into()),
    }
}

fn scalar_inventory_record(
    path: &[FieldId],
    scalar: ScalarType,
    value: serde_json::Value,
) -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    for field in path.iter().take(path.len().saturating_sub(1)) {
        builder.begin_map(Some(KeyRef::Field(*field)))?;
    }
    let field = *path.last().ok_or("catalog field path is empty")?;
    match (scalar, value) {
        (ScalarType::Bool, serde_json::Value::Bool(value)) => {
            builder.scalar(Some(KeyRef::Field(field)), ValueRef::Bool(value))?
        }
        (ScalarType::Text, serde_json::Value::String(value)) => {
            builder.scalar(Some(KeyRef::Field(field)), ValueRef::Text(&value))?
        }
        (ScalarType::Integer, serde_json::Value::Number(value)) => builder.scalar(
            Some(KeyRef::Field(field)),
            ValueRef::Int(value.as_i64().ok_or("integer fixture is out of range")?),
        )?,
        (ScalarType::Real, serde_json::Value::Number(value)) => builder.scalar(
            Some(KeyRef::Field(field)),
            ValueRef::Float(Float::new(value.as_f64().ok_or("real fixture is invalid")?)),
        )?,
        _ => return Err("catalog schema scalar did not match fixture value".into()),
    }
    for _ in path.iter().take(path.len().saturating_sub(1)) {
        builder.end()?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}
#[tokio::test]
async fn exact_identity_and_verified_evidence_match_mismatch_then_recover()
-> Result<(), Box<dyn Error>> {
    let accepted = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; accepted.endpoint, &accepted.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(accepted.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    assert_eq!(
        index.reference_state(accepted.endpoint),
        ReferenceState::Complete
    );
    assert_eq!(
        index.neighborhood(accepted.endpoint).scope_state(),
        ScopeState::Complete
    );
    compare_into!(
        accepted_result,
        &capture_template(accepted.source.as_bytes()).await?,
        &[accepted.endpoint],
        &[accepted.property.as_str()],
        &[&accepted.observation],
        &index,
        &accepted.catalog,
    );
    let accepted_result = accepted_result?;
    let accepted_comparison = accepted_result
        .comparisons()
        .first()
        .ok_or("accepted comparison absent")?;
    assert_eq!(accepted_comparison.result(), &PropertyResult::Match);
    assert!(core::ptr::eq(
        accepted_comparison
            .observation()
            .ok_or("accepted observation absent")?,
        &accepted.observation
    ));
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::CloudFormation(accepted.source.as_bytes()),
            accepted.endpoint,
            &accepted.property,
            &[&accepted.observation],
            &index,
            &accepted.catalog,
        )
        .await?,
        PropertyResult::Match,
    );
    let rejected = scalar_fixture(Some(RESOURCE_ID), false)?;
    compare_into!(
        rejected_result,
        &capture_template(rejected.source.as_bytes()).await?,
        &[rejected.endpoint],
        &[rejected.property.as_str()],
        &[&rejected.observation],
        &index,
        &rejected.catalog,
    );
    let rejected_result = rejected_result?;
    let rejected_comparison = rejected_result
        .comparisons()
        .first()
        .ok_or("rejected comparison absent")?;
    assert_eq!(rejected_comparison.result(), &PropertyResult::Mismatch);
    assert!(core::ptr::eq(
        rejected_comparison
            .observation()
            .ok_or("mismatch observation absent")?,
        &rejected.observation
    ));
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::CloudFormation(rejected.source.as_bytes()),
            rejected.endpoint,
            &rejected.property,
            &[&rejected.observation],
            &index,
            &rejected.catalog,
        )
        .await?,
        PropertyResult::Mismatch,
    );
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::CloudFormation(accepted.source.as_bytes()),
            accepted.endpoint,
            &accepted.property,
            &[],
            &index,
            &accepted.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::MissingInventoryFact),
    );
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::CloudFormation(accepted.source.as_bytes()),
            accepted.endpoint,
            &accepted.property,
            &[&accepted.observation],
            &index,
            &accepted.catalog,
        )
        .await?,
        PropertyResult::Match,
    );
    Ok(())
}

#[tokio::test]
async fn batch_and_incompatible_comparisons_preserve_typed_results() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let requested = [fixture.property.as_str(), "not_documented"];
    let scoped = capture_template(fixture.source.as_bytes()).await?;
    compare_into!(
        report,
        &scoped,
        &[fixture.endpoint],
        &requested,
        &[&fixture.observation],
        &index,
        &fixture.catalog
    );
    let report = report?;
    let [first, second] = report.comparisons() else {
        return Err("expected two property comparisons".into());
    };
    assert_eq!(first.declaration_index(), 0);
    assert_eq!(first.result(), &PropertyResult::Match);
    assert_eq!(
        second.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::UndocumentedProperty)
    );
    assert_eq!(report.counts().evidence(), 1);
    assert_eq!(report.counts().unknown(), 1);
    assert_eq!(report.counts().conflict(), 0);
    assert_eq!(report.counts().missing(), 0);
    let value = scalar_fixture_value(fixture.scalar, true)?;
    let mut resources = Map::new();
    resources.insert(
        "One".to_owned(),
        cfn_resource(Some(RESOURCE_ID), &fixture.property, value.clone()),
    );
    resources.insert(
        "Two".to_owned(),
        cfn_resource(Some("bucket-2"), &fixture.property, value),
    );
    let source = json!({"Resources":resources}).to_string();
    let second_endpoint = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Instance", "bucket-2")?;
    let observations = [&fixture.observation];
    let endpoints = [fixture.endpoint, second_endpoint];
    let multi = compare_captured_batch(
        source.as_bytes(),
        &["One=bucket-1", "Two=bucket-2"],
        &endpoints,
        &[fixture.property.as_str()],
        &observations,
        &index,
        &fixture.catalog,
    )
    .await?;
    let first = multi
        .comparisons()
        .first()
        .ok_or("first declaration result missing")?;
    let second = multi
        .comparisons()
        .get(1)
        .ok_or("second declaration result missing")?;
    assert_eq!(multi.comparisons().len(), 2);
    assert_eq!(first.declaration_index(), 0);
    assert_eq!(second.declaration_index(), 1);
    assert_eq!(first.result(), &PropertyResult::Match);
    assert_eq!(
        second.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::MissingInventoryFact)
    );
    assert_eq!(multi.counts().evidence(), 1);
    assert_eq!(multi.counts().unknown(), 1);
    assert_eq!(multi.counts().missing(), 1);
    let incompatible_value = if fixture.scalar == ScalarType::Text {
        json!(true)
    } else {
        json!("wrong-scalar")
    };
    let incompatible = scalar_preview(Some(RESOURCE_ID), &fixture.property, incompatible_value)?;
    let incompatible_preview = capture_template(incompatible.as_bytes()).await?;
    compare_into!(
        incompatible_report,
        &incompatible_preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let incompatible_report = incompatible_report?;
    let incompatible_comparison = incompatible_report
        .comparisons()
        .first()
        .ok_or("incompatible result absent")?;
    assert_eq!(
        incompatible_comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::IncomparableType)
    );
    assert!(incompatible_comparison.observation().is_none());
    Ok(())
}

pub(crate) fn nested(property: &str, value: serde_json::Value) -> Map<String, serde_json::Value> {
    let mut segments = property.split('.');
    let head = segments.next().unwrap_or_default().to_owned();
    let rest: Vec<&str> = segments.collect();
    let inner = rest
        .iter()
        .rev()
        .fold(value, |acc, name| json!({ *name: acc }));
    Map::from_iter([(head, inner)])
}

fn leaf_column(
    catalog: &RuntimeCatalog<'_>,
    kind: &str,
    wanted: &[ScalarType],
) -> Result<(Vec<FieldId>, ScalarType, String), Box<dyn Error>> {
    let schema = catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == kind)
        .ok_or("catalog schema is absent for fixture kind")?;
    let column = schema
        .columns()
        .iter()
        .find(|column| !column.path().is_empty() && wanted.contains(&column.scalar()))
        .ok_or("catalog schema has no supported scalar leaf field")?;
    let names = column
        .path()
        .iter()
        .map(|field| catalog.catalog().field_name(*field).map(str::to_owned))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((column.path().to_vec(), column.scalar(), names.join(".")))
}

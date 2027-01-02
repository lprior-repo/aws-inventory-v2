mod hosted_zones;

use super::{cursor, request_fields};
use crate::{
    consumer_fixture, input,
    sdk_test_support::{ReplayResponse, SdkReplay, TestResult, value_from_record},
};
use inventory_core::catalog::runtime::{CallablePlan, RuntimeCatalog};
use serde_json::{Value, json};

async fn first_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    request_with_cursor(catalog, plan, &cursor::Cursor::default()).await
}

async fn request_with_cursor(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    cursor: &cursor::Cursor,
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    request_with_page_limit(catalog, plan, cursor, None).await
}

async fn request_with_page_limit(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    cursor: &cursor::Cursor,
    max_page_size: Option<u32>,
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    let base = input::root_bindings(plan, None, None)?;
    let fields = request_fields(cursor, plan, max_page_size)?;
    let record = input::merge_input(&base, &fields)?;
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        http::HeaderMap::new(),
        response_body(plan)?,
    )])
    .await?;
    let context = replay.context("us-east-1").await?;
    let value = value_from_record(&record)?;
    crate::sdk_test_support::invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        value,
    )
    .await?;
    let mut captured = replay.captured_requests()?.into_iter();
    let request = captured.next().ok_or("SDK issued no page-size request")?;
    assert!(
        captured.next().is_none(),
        "SDK retried the page-size request"
    );
    Ok(request)
}

fn response_body(plan: &CallablePlan<'_>) -> TestResult<bytes::Bytes> {
    let body = match (plan.service_name(), plan.operation_name()) {
        ("route-53", "ListHostedZones") => {
            "<ListHostedZonesResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><HostedZones/><Marker/><IsTruncated>false</IsTruncated><MaxItems>100</MaxItems></ListHostedZonesResponse>".to_owned()
        }
        ("route-53", "ListHealthChecks") => {
            "<ListHealthChecksResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><HealthChecks/><Marker/><IsTruncated>false</IsTruncated><MaxItems>50</MaxItems></ListHealthChecksResponse>".to_owned()
        }
        ("route-53", "ListQueryLoggingConfigs") => {
            "<ListQueryLoggingConfigsResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><QueryLoggingConfigs/></ListQueryLoggingConfigsResponse>".to_owned()
        }
        ("cloudfront", "ListCloudFrontOriginAccessIdentities") => {
            "<CloudFrontOriginAccessIdentityList xmlns='http://cloudfront.amazonaws.com/doc/2020-05-31/'><Marker/><MaxItems>100</MaxItems><IsTruncated>false</IsTruncated><Quantity>0</Quantity></CloudFrontOriginAccessIdentityList>".to_owned()
        }
        ("ec2", operation) => format!(
            "<{operation}Response xmlns='http://ec2.amazonaws.com/doc/2016-11-15/'><requestId>fixture</requestId></{operation}Response>"
        ),
        _ => "{}".to_owned(),
    };
    Ok(bytes::Bytes::from(body))
}

#[tokio::test]
async fn given_imagebuilder_lists_when_sdk_calls_are_captured_then_all_eleven_ask_for_25_items()
-> TestResult {
    let cases = [
        ("ListComponentBuildVersions", json!({"maxResults": 25})),
        ("ListComponents", json!({"maxResults": 25, "owner": "Self"})),
        (
            "ListContainerRecipes",
            json!({"maxResults": 25, "owner": "Self"}),
        ),
        ("ListDistributionConfigurations", json!({"maxResults": 25})),
        ("ListImagePipelines", json!({"maxResults": 25})),
        (
            "ListImageRecipes",
            json!({"maxResults": 25, "owner": "Self"}),
        ),
        ("ListImages", json!({"maxResults": 25, "owner": "Self"})),
        (
            "ListInfrastructureConfigurations",
            json!({"maxResults": 25}),
        ),
        ("ListLifecyclePolicies", json!({"maxResults": 25})),
        ("ListWorkflowBuildVersions", json!({"maxResults": 25})),
        ("ListWorkflows", json!({"maxResults": 25, "owner": "Self"})),
    ];
    let operations = cases.each_ref().map(|(operation, _)| *operation);
    let compiled = consumer_fixture::compile("imagebuilder", "2019-12-02", &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for (operation, expected) in cases {
        let plan = catalog.lookup("imagebuilder", operation).ok_or(operation)?;
        let request = first_request(&catalog, plan).await?;
        assert_eq!(
            serde_json::from_slice::<Value>(&request.body)?,
            expected,
            "{operation}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn given_chime_voice_phone_numbers_when_sdk_calls_are_captured_then_query_uses_the_99_item_limit()
-> TestResult {
    let compiled =
        consumer_fixture::compile("chime-sdk-voice", "2022-08-03", &["ListPhoneNumbers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("chime-sdk-voice", "ListPhoneNumbers")
        .ok_or("phone number plan missing")?;
    let request = first_request(&catalog, plan).await?;
    assert_eq!(
        request
            .uri
            .path_and_query()
            .map(http::uri::PathAndQuery::as_str),
        Some("/phone-numbers?max-results=99")
    );
    Ok(())
}

#[tokio::test]
async fn given_mediapackage_origin_endpoints_when_sdk_calls_are_captured_then_query_uses_50_items_and_no_channel_filter()
-> TestResult {
    let compiled =
        consumer_fixture::compile("mediapackage", "2017-10-12", &["ListOriginEndpoints"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("mediapackage", "ListOriginEndpoints")
        .ok_or("origin endpoint plan missing")?;
    let request = first_request(&catalog, plan).await?;
    assert_eq!(
        request
            .uri
            .path_and_query()
            .map(http::uri::PathAndQuery::as_str),
        Some("/origin_endpoints?maxResults=50")
    );
    Ok(())
}

#[tokio::test]
async fn given_cloudfront_string_page_size_when_sdk_calls_use_lower_equal_and_higher_caps_then_decimal_limits_are_preserved()
-> TestResult {
    let compiled = consumer_fixture::compile(
        "cloudfront",
        "2020-05-31",
        &["ListCloudFrontOriginAccessIdentities"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("cloudfront", "ListCloudFrontOriginAccessIdentities")
        .ok_or("CloudFront identity plan missing")?;
    for (configured, expected) in [
        (None, "100"),
        (Some(50), "50"),
        (Some(100), "100"),
        (Some(150), "100"),
    ] {
        let request =
            request_with_page_limit(&catalog, plan, &cursor::Cursor::default(), configured).await?;
        let query = request
            .uri
            .query()
            .ok_or("CloudFront request query absent")?;
        assert!(
            query
                .split('&')
                .any(|pair| pair.strip_prefix("MaxItems=") == Some(expected)),
            "wrong decimal CloudFront MaxItems for cap {configured:?}: {query}"
        );
    }
    Ok(())
}

async fn assert_ec2_cap_and_token(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    cap: u32,
) -> TestResult {
    let first = request_with_cursor(catalog, plan, &cursor::Cursor::default()).await?;
    let first_body = String::from_utf8_lossy(&first.body);
    let expected_cap = format!("MaxResults={cap}");
    let check_cap = |body: &str| -> TestResult {
        let mut fields = body
            .split('&')
            .filter(|part| part.starts_with("MaxResults="));
        if fields.next() != Some(expected_cap.as_str()) || fields.next().is_some() {
            return Err(format!(
                "{} expected exactly one {expected_cap}: {body}",
                plan.operation_name()
            )
            .into());
        }
        Ok(())
    };
    check_cap(&first_body)?;
    if first_body
        .split('&')
        .any(|field| field.starts_with("NextToken="))
    {
        return Err(format!(
            "{} sent a token on the initial request",
            plan.operation_name()
        )
        .into());
    }
    let token = plan
        .pagination()
        .tokens
        .first()
        .ok_or("EC2 page token binding missing")?;
    let token_field = token
        .response_path
        .first()
        .copied()
        .ok_or("EC2 page token response path missing")?;
    let response = inventory_core::record::Record::encode(&inventory_core::record::Value::Map(
        std::collections::BTreeMap::from([(
            inventory_core::record::Key::Field(token_field),
            inventory_core::record::Value::Text("next-cursor".to_owned()),
        )]),
    ))?;
    let next = cursor::Cursor::default()
        .next(plan.pagination(), &response, &http::HeaderMap::new(), 10)?
        .ok_or("expected EC2 continuation")?;
    let resumed = cursor::Cursor::decode(Some(next.cursor.as_bytes()))?;
    let continuation = request_with_cursor(catalog, plan, &resumed).await?;
    let continuation_body = String::from_utf8_lossy(&continuation.body);
    check_cap(&continuation_body)?;
    let mut tokens = continuation_body
        .split('&')
        .filter(|part| part.starts_with("NextToken="));
    if tokens.next() != Some("NextToken=next-cursor") || tokens.next().is_some() {
        return Err(format!(
            "{} did not resume with exactly one matching token",
            plan.operation_name()
        )
        .into());
    }
    Ok(())
}

#[tokio::test]
async fn given_ec2_page_caps_when_sdk_requests_are_captured_then_caps_and_next_tokens_reach_sdk()
-> TestResult {
    let cases = [
        ("DescribeAddressTransfers", 10),
        ("DescribeCoipPools", 255),
        ("DescribeIpamPools", 100),
        ("DescribeIpamPrefixListResolverTargets", 100),
        ("DescribeIpamPrefixListResolvers", 100),
        ("DescribeIpamResourceDiscoveries", 100),
        ("DescribeIpamResourceDiscoveryAssociations", 100),
        ("DescribeIpamScopes", 100),
        ("DescribeIpams", 100),
        ("DescribeIpv6Pools", 10),
        ("DescribeInstances", 1000),
        ("DescribeVpcs", 1000),
        ("DescribeSubnets", 1000),
        ("DescribeSecurityGroupRules", 1000),
        ("DescribeVerifiedAccessEndpoints", 200),
        ("DescribeVerifiedAccessGroups", 200),
    ];
    let operations = cases.each_ref().map(|(operation, _)| *operation);
    let compiled =
        crate::execution::test_catalog::compile("ec2", "2016-11-15", &operations, None, |_, _| {
            Ok(())
        })?;
    let catalog = RuntimeCatalog::from_bytes(&compiled)?;
    for (operation, cap) in cases {
        let plan = catalog.lookup("ec2", operation).ok_or(operation)?;
        assert_ec2_cap_and_token(&catalog, plan, cap).await?;
    }
    Ok(())
}

#[tokio::test]
async fn glue_requests_respect_provider_limits_and_resume_with_the_returned_token() -> TestResult {
    let cases = [
        ("ListDevEndpoints", 200),
        ("GetSecurityConfigurations", 200),
        ("ListUsageProfiles", 25),
        ("ListCrawlers", 1000),
    ];
    let operations = cases.each_ref().map(|(name, _)| *name);
    let compiled = consumer_fixture::compile("glue", "2017-03-31", &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for (name, max) in cases {
        let plan = catalog.lookup("glue", name).ok_or(name)?;
        let start = cursor::Cursor::default();
        let base = input::root_bindings(plan, None, None)?;
        let fields = request_fields(&start, plan, Some(1000))?;
        let (page, first) = crate::sdk_test_support::invoke_replay(
            &catalog,
            plan,
            "us-east-1",
            &input::merge_input(&base, &fields)?,
            br#"{"NextToken":"page-two"}"#.to_vec(),
        )
        .await?;
        assert_eq!(
            serde_json::from_slice::<Value>(&first.body)?,
            json!({"MaxResults":max}),
            "{name}"
        );
        let next = start
            .next(plan.pagination(), &page.record, &page.headers, 10)?
            .ok_or(name)?;
        let cursor = cursor::Cursor::decode(Some(next.cursor.as_bytes()))?;
        let resumed = request_with_cursor(&catalog, plan, &cursor).await?;
        assert_eq!(
            serde_json::from_slice::<Value>(&resumed.body)?,
            json!({"MaxResults":max,"NextToken":"page-two"}),
            "{name}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn allow_lists_and_voice_connector_groups_resume_with_provider_limits() -> TestResult {
    for (service, version, op, size_query, token_query, reply) in [
        (
            "macie2",
            "2020-01-01",
            "ListAllowLists",
            "maxResults=10",
            "nextToken=second",
            r#"{"nextToken":"second"}"#,
        ),
        (
            "chime-sdk-voice",
            "2022-08-03",
            "ListVoiceConnectorGroups",
            "max-results=99",
            "next-token=second",
            r#"{"NextToken":"second"}"#,
        ),
    ] {
        let compiled = consumer_fixture::compile(service, version, &[op])?;
        let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let plan = catalog.lookup(service, op).ok_or(op)?;
        let start = cursor::Cursor::default();
        let fields = request_fields(&start, plan, Some(1000))?;
        let base = input::root_bindings(plan, None, None)?;
        let (page, first) = crate::sdk_test_support::invoke_replay(
            &catalog,
            plan,
            "us-east-1",
            &input::merge_input(&base, &fields)?,
            reply.as_bytes().to_vec(),
        )
        .await?;
        assert_eq!(first.uri.query(), Some(size_query), "{op}");
        let next = start
            .next(plan.pagination(), &page.record, &page.headers, 10)?
            .ok_or(op)?;
        let resumed = request_with_cursor(
            &catalog,
            plan,
            &cursor::Cursor::decode(Some(next.cursor.as_bytes()))?,
        )
        .await?;
        let mut query: Vec<_> = resumed.uri.query().ok_or(op)?.split('&').collect();
        let mut expected = [size_query, token_query];
        query.sort_unstable();
        expected.sort_unstable();
        assert_eq!(query, expected, "{op}");
    }
    Ok(())
}

mod health_checks;
mod query_logging;

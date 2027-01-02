use super::*;

#[test]
fn given_chime_voice_connector_groups_not_permitted_when_classified_then_operation_is_unsupported()
-> TestResult {
    let compiled = fixture::compile(
        "chime-sdk-voice",
        "2022-08-03",
        &["ListVoiceConnectorGroups"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("chime-sdk-voice", "ListVoiceConnectorGroups")
        .ok_or("Chime plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::FORBIDDEN,
            Some("ForbiddenException"),
            "Request is not permitted",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::UnsupportedType(_))
    ));
    Ok(())
}

#[test]
fn given_fms_near_match_messages_when_classified_then_denial_is_preserved() -> TestResult {
    let compiled = fixture::compile("fms", "2018-01-01", &["ListPolicies"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("fms", "ListPolicies")
        .ok_or("FMS plan absent")?;
    for message in [
        "No default admin could be found for account 123456789012 in Region us-east-1 (access denied)",
        "No default admin could be found for account 1234567890123 in Region us-east-1",
        "No default admin could be found for account 123456789012 in Region us-east-10",
    ] {
        assert!(matches!(
            classify_at(
                plan,
                http::StatusCode::BAD_REQUEST,
                Some("AccessDeniedException"),
                message,
                "123456789012",
                "us-east-1",
            ),
            Err(ApiError::Denied(_))
        ));
    }
    Ok(())
}

#[test]
fn given_macie_absence_message_when_status_is_500_then_scope_is_transient() -> TestResult {
    let compiled = fixture::compile("macie2", "2020-01-01", &["ListMembers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("macie2", "ListMembers")
        .ok_or("Macie plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("AccessDeniedException"),
            "Macie is not enabled.",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Transient(_))
    ));
    Ok(())
}

#[test]
fn given_timestream_ambiguous_service_when_server_error_then_only_unknown_codes_are_transient()
-> TestResult {
    let bytes = crate::execution::test_catalog::compile(
        "timestream-query",
        "2018-11-01",
        &["DescribeEndpoints", "ListScheduledQueries"],
        None,
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("timestream-query", "DescribeEndpoints")
        .ok_or("Timestream plan absent")?;
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("AmbiguousService"),
            "ambiguous route",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Permanent(_))
    ));
    assert!(matches!(
        classify_at(
            plan,
            http::StatusCode::INTERNAL_SERVER_ERROR,
            Some("NewServerFailure"),
            "new failure",
            ACCOUNT,
            REGION,
        ),
        Err(ApiError::Transient(_))
    ));
    Ok(())
}

#[test]
fn given_conflicting_macie_error_codes_when_classified_then_absence_message_stays_denied()
-> TestResult {
    let compiled = fixture::compile("macie2", "2020-01-01", &["ListMembers"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("macie2", "ListMembers")
        .ok_or("Macie plan absent")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        "x-amzn-errortype",
        http::HeaderValue::from_static("OtherException"),
    );
    let disagreement = SdkServiceError::new(
        Some(http::StatusCode::FORBIDDEN),
        Some("AccessDeniedException".to_owned()),
        "Macie is not enabled.",
        headers,
    );
    assert!(matches!(
        validate_status(plan, disagreement),
        Err(ApiError::Denied(_))
    ));

    let mut duplicate_headers = http::HeaderMap::new();
    duplicate_headers.append(
        "x-amzn-errortype",
        http::HeaderValue::from_static("AccessDeniedException"),
    );
    duplicate_headers.append(
        "x-amzn-errortype",
        http::HeaderValue::from_static("ResourceNotFoundException"),
    );
    let duplicate = SdkServiceError::new(
        Some(http::StatusCode::FORBIDDEN),
        None,
        "HTTP 403 Forbidden: invalid response: invalid service error code",
        duplicate_headers,
    );
    assert!(matches!(
        validate_status(plan, duplicate),
        Err(ApiError::Denied(reason))
            if reason == "HTTP 403 Forbidden: invalid response: invalid service error code"
    ));
    Ok(())
}

#[test]
fn given_agent_registry_unknown_route_when_classified_then_operation_is_unsupported() -> TestResult
{
    let operations = ["ListPublishers", "ListPublisherAssociations"];
    let compiled = fixture::compile("agent-registry-control", "2025-12-01", &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for operation in operations {
        let plan = catalog
            .lookup("agent-registry-control", operation)
            .ok_or("agent registry plan absent")?;
        assert!(matches!(
            classify_at(
                plan,
                http::StatusCode::NOT_FOUND,
                Some("UnknownOperationException"),
                "unknown route",
                ACCOUNT,
                REGION,
            ),
            Err(ApiError::UnsupportedType(_))
        ));
    }
    Ok(())
}

#[tokio::test]
async fn given_retryable_sdk_response_when_request_is_retried_then_signed_bodies_match()
-> TestResult {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay};
    use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};

    let compiled = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("firehose", "ListDeliveryStreams")
        .ok_or("Firehose plan absent")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    let mut replay = SdkReplay::new([
        ReplayResponse::new(
            http::StatusCode::SERVICE_UNAVAILABLE,
            headers.clone(),
            br#"{"message":"retry"}"#.as_slice(),
        ),
        ReplayResponse::new(http::StatusCode::OK, headers, br#"{}"#.as_slice()),
    ])
    .await?;
    let context = replay.context(REGION).await?;
    let account = inventory_core::inventory::AccountId::parse(ACCOUNT)?;
    let region = inventory_core::inventory::Region::Regional(
        inventory_core::inventory::RegionId::parse(REGION)?,
    );
    let input = crate::input::root_bindings(plan, Some(&account), Some(&region))?;
    let resolved_input = crate::sdk_test_support::value_from_record(&input)?;
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 2,
        max_backoff_ms: 1,
        ..ExecutorConfig::default()
    })?;
    drop(
        executor
            .execute("firehose", || {
                let input_copy = resolved_input.clone();
                async {
                    crate::sdk_test_support::invoke(
                        &catalog,
                        &context,
                        "firehose",
                        "ListDeliveryStreams",
                        input_copy,
                    )
                    .await
                    .map_err(SdkServiceError::into_api_error)
                }
            })
            .await?,
    );
    let requests = replay.finish().await?;
    let [first, second] = requests.as_slice() else {
        return Err(format!("expected two SDK attempts, got {}", requests.len()).into());
    };
    assert_eq!(first.body, second.body);
    assert!(!second.headers.contains_key("x-amz-content-sha256"));
    Ok(())
}

#[tokio::test]
async fn given_apigatewayv2_json_tags_when_present_empty_or_populated_then_wire_presence_is_retained()
-> TestResult {
    use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};

    let compiled = fixture::compile("apigatewayv2", "2018-11-29", &["GetApis", "GetApi"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("apigatewayv2", "GetApi")
        .ok_or("GetApi plan absent")?;
    let input = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
        Key::Field(FieldId::new(1313)?),
        Value::Text("a123".to_owned()),
    )])))?;
    for (body, expected) in [
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP"}"#,
            None,
        ),
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP","tags":{}}"#,
            Some(None),
        ),
        (
            r#"{"apiId":"a123","name":"example","protocolType":"HTTP","tags":{"Team":"ops"}}"#,
            Some(Some("ops")),
        ),
    ] {
        let (result, _) = crate::sdk_test_support::invoke_replay_result(
            &catalog,
            plan,
            "us-east-1",
            &input,
            body.as_bytes().to_vec(),
        )
        .await?;
        let record = result?.record;
        let actual = team_tag(record.root())?;
        assert_eq!(actual, expected);
    }
    Ok(())
}

fn team_tag(root: inventory_core::record::MapRef<'_>) -> TestResult<Option<Option<&str>>> {
    use inventory_core::record::{FieldId, ValueRef};
    match root.get_field(FieldId::new(27120)?)? {
        Some(ValueRef::Map(map)) => team_tag_value(map),
        None => Ok(None),
        other => Err(format!("unexpected tags value: {other:?}").into()),
    }
}

fn team_tag_value(map: inventory_core::record::MapRef<'_>) -> TestResult<Option<Option<&str>>> {
    use inventory_core::record::ValueRef;
    match map.get_name("Team")? {
        Some(ValueRef::Text(value)) => Ok(Some(Some(value))),
        None => Ok(Some(None)),
        other => Err(format!("unexpected Team tag value: {other:?}").into()),
    }
}

#[tokio::test]
async fn given_cloudfront_http_payload_collection_when_empty_or_populated_then_payload_and_pagination_decode()
-> TestResult {
    use inventory_core::record::{FieldId, Record, Value, ValueRef};

    let compiled = fixture::compile("cloudfront", "2020-05-31", &["ListAnycastIpLists"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("cloudfront", "ListAnycastIpLists")
        .ok_or("ListAnycastIpLists plan absent")?;
    for (body, expected_items, expected_marker) in [
        (
            r#"<AnycastIpListCollection xmlns="http://cloudfront.amazonaws.com/doc/2020-05-31/"><Marker></Marker><MaxItems>100</MaxItems><Quantity>0</Quantity><IsTruncated>false</IsTruncated></AnycastIpListCollection>"#,
            0,
            None,
        ),
        (
            r#"<AnycastIpListCollection xmlns="http://cloudfront.amazonaws.com/doc/2020-05-31/"><Marker></Marker><MaxItems>100</MaxItems><Quantity>1</Quantity><IsTruncated>true</IsTruncated><NextMarker>page2</NextMarker><Items><AnycastIpListSummary><Id>example-id</Id><Name>example</Name><Status>Deployed</Status><Arn>arn:aws:cloudfront::123456789012:anycast-ip-list/example-id</Arn><IpCount>21</IpCount><LastModifiedTime>2026-12-04T00:00:00Z</LastModifiedTime></AnycastIpListSummary></Items></AnycastIpListCollection>"#,
            1,
            Some("page2"),
        ),
    ] {
        let input = Record::encode(&Value::Map(std::collections::BTreeMap::new()))?;
        let (result, _) = crate::sdk_test_support::invoke_replay_result(
            &catalog,
            plan,
            "us-east-1",
            &input,
            body.as_bytes().to_vec(),
        )
        .await?;
        let record = result?.record;
        let Some(ValueRef::Map(payload)) = record.root().get_field(FieldId::new(1291)?)? else {
            return Err("HTTP payload collection was absent".into());
        };
        let truncated = match payload.get_field(FieldId::new(13838)?)? {
            Some(ValueRef::Bool(value)) => value,
            other => return Err(format!("unexpected IsTruncated value: {other:?}").into()),
        };
        assert_eq!(truncated, expected_marker.is_some());
        let item_count = match payload.get_field(FieldId::new(13911)?)? {
            Some(ValueRef::List(items)) => items.count()?,
            None => 0,
            other => return Err(format!("unexpected payload Items value: {other:?}").into()),
        };
        assert_eq!(item_count, expected_items);
        let marker = match payload.get_field(FieldId::new(17452)?)? {
            Some(ValueRef::Text(value)) => Some(value),
            None => None,
            other => return Err(format!("unexpected NextMarker value: {other:?}").into()),
        };
        assert_eq!(marker, expected_marker);
    }
    Ok(())
}

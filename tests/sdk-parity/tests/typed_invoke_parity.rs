#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::error::Error;
use std::time::Duration;

use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_smithy_http_client::test_util::{ReplayEvent, StaticReplayClient};
use aws_smithy_types::body::SdkBody;
use aws_types::region::Region;
use inventory_core::catalog::{Catalog, Target};
use inventory_core::record::{FieldId, Key, MemberExclusions, Record, Value, ValueRef};
use inventory_engine::limiter::RetryAfter;
use inventory_sdk_runtime::{Context, ContextOptions, SharedHttpClient};
use tokio_util::sync::CancellationToken;
const ENDPOINT: &str = "https://s3.fixture.invalid";
const ORG_ENDPOINT: &str = "https://organizations.fixture.invalid";
const PAGE_BODY: &str = r#"<ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Buckets/><Owner><ID>fixture-owner</ID></Owner><ContinuationToken>fixture-next-page</ContinuationToken></ListAllMyBucketsResult>"#;
const THROTTLE_BODY: &str = r#"<Error><Code>SlowDown</Code><Message>fixture throttled</Message><RequestId>sdk-parity-fixture</RequestId></Error>"#;
const ORG_BODY: &str = r#"{"Accounts":[{"Id":"123456789012","Arn":"arn:aws:organizations::123456789012:account/o-example/123456789012","Email":"name@example.invalid","Name":"Parity Fixture Account"}]}"#;

type TestResult<T> = Result<T, Box<dyn Error>>;

#[tokio::test]
async fn invoke_decodes_page_token_and_preserves_retry_after() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let (input, _, next_token_field) = list_buckets_input_and_token_field(&catalog_bytes)?;
    let success_response = response(200, PAGE_BODY, None)?;
    let success_replay = replay_client(success_response)?;
    let sdk_context = context(ENDPOINT, success_replay.clone()).await?;
    let page =
        inventory_sdk_services::invoke(&sdk_context, "s3", "ListBuckets", input.clone()).await?;
    let token = page.record.root().get_field(next_token_field)?;
    if !matches!(token, Some(ValueRef::Text("fixture-next-page"))) {
        return Err("typed SDK output did not preserve the pagination token".into());
    }
    if page
        .headers
        .get("x-amz-request-id")
        .and_then(|value| value.to_str().ok())
        != Some("sdk-parity-fixture")
    {
        return Err("typed SDK page did not preserve response headers".into());
    }
    assert_request_count(&success_replay, 1)?;

    let throttle_response = response(503, THROTTLE_BODY, Some("2"))?;
    let throttle_replay = replay_client(throttle_response)?;
    let throttle_context = context(ENDPOINT, throttle_replay.clone()).await?;
    let error = inventory_sdk_services::invoke(&throttle_context, "s3", "ListBuckets", input)
        .await
        .err()
        .ok_or("typed SDK unexpectedly accepted a throttling response")?;
    if error.status != Some(http::StatusCode::SERVICE_UNAVAILABLE)
        || error.retry_after != Some(RetryAfter::Delay(Duration::from_secs(2)))
        || error
            .headers
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            != Some("2")
    {
        return Err("typed SDK error did not preserve structured Retry-After metadata".into());
    }
    assert_request_count(&throttle_replay, 1)?;
    Ok(())
}

#[tokio::test]
async fn typed_dispatch_decodes_ec2_query_protocol_output() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let fields = ec2_instance_fields(&catalog_bytes)?;
    let response = http::Response::builder()
        .status(200)
        .header("content-type", "text/xml")
        .body(SdkBody::from(
            "<DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>sdk-parity-fixture</requestId><reservationSet><item><reservationId>r-parity-1</reservationId><instancesSet><item><instanceId>i-parity-1</instanceId></item></instancesSet></item></reservationSet></DescribeInstancesResponse>".to_owned(),
        ))?;
    let request = http::Request::builder()
        .method("POST")
        .uri("https://ec2.fixture.invalid/")
        .body(SdkBody::from(String::from(
            "Action=DescribeInstances&Version=2016-11-15",
        )))?;
    let replay = StaticReplayClient::new(vec![ReplayEvent::new(request, response)]);
    let sdk_context = context("https://ec2.fixture.invalid", replay.clone()).await?;
    let output = inventory_sdk_services::invoke(
        &sdk_context,
        "ec2",
        "DescribeInstances",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_ec2_identity(&output.record, fields)?;
    assert_request_count(&replay, 1)?;
    Ok(())
}

#[tokio::test]
async fn invoke_uses_list_buckets_continuation_token_on_next_page() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let (first_input, continuation_field, next_token_field) =
        list_buckets_input_and_token_field(&catalog_bytes)?;
    let first_response = response(200, PAGE_BODY, None)?;
    let second_response = response(
        200,
        r#"<ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Buckets/><Owner><ID>fixture-owner</ID></Owner></ListAllMyBucketsResult>"#,
        None,
    )?;
    let replay = replay_client_pages(first_response, second_response)?;
    let sdk_context = context(ENDPOINT, replay.clone()).await?;
    let first_page =
        inventory_sdk_services::invoke(&sdk_context, "s3", "ListBuckets", first_input).await?;
    let token = first_page
        .record
        .root()
        .get_field(next_token_field)?
        .ok_or("first ListBuckets page omitted ContinuationToken")?;
    let token = match token {
        ValueRef::Text(token) => token,
        _ => return Err("ListBuckets returned a non-text continuation token".into()),
    };
    let next_input = Value::Map(BTreeMap::from([(
        Key::Field(continuation_field),
        Value::Text(token.to_owned()),
    )]));
    let next_page =
        inventory_sdk_services::invoke(&sdk_context, "s3", "ListBuckets", next_input).await?;
    if next_page
        .record
        .root()
        .get_field(next_token_field)?
        .is_some()
    {
        return Err("final ListBuckets fixture page unexpectedly has another token".into());
    }
    assert_request_count(&replay, 2)?;
    Ok(())
}

#[tokio::test]
async fn organizations_builtin_and_context_exclusions_preserve_account_id() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let fields = list_accounts_fields(&catalog_bytes)?;
    let builtin_replay = organizations_replay()?;
    let sdk_context = context(ORG_ENDPOINT, builtin_replay.clone()).await?;
    let builtin_page = inventory_sdk_services::invoke(
        &sdk_context,
        "organizations",
        "ListAccounts",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_account_members(&builtin_page.record, fields, false)?;
    assert_request_count(&builtin_replay, 1)?;

    let exclusions = MemberExclusions::new([fields.name])?;
    let runtime_replay = organizations_replay()?;
    let runtime_context = context(ORG_ENDPOINT, runtime_replay.clone())
        .await?
        .with_exclusions(exclusions);
    let runtime_page = inventory_sdk_services::invoke(
        &runtime_context,
        "organizations",
        "ListAccounts",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_account_members(&runtime_page.record, fields, true)?;
    assert_request_count(&runtime_replay, 1)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct AccountFields {
    accounts: FieldId,
    id: FieldId,
    email: FieldId,
    name: FieldId,
}

fn list_accounts_fields(catalog_bytes: &[u8]) -> TestResult<AccountFields> {
    let catalog = Catalog::borrow(catalog_bytes)?;
    let service = catalog
        .service("organizations")?
        .ok_or("organizations is absent from production catalog")?;
    let operation = find_operation(service, "ListAccounts")?;
    let (accounts, list_target) =
        shape_member_definition(service, operation.output()?, "Accounts")?;
    let Target::Shape(list_index) = list_target else {
        return Err("ListAccounts Accounts is not a modeled list".into());
    };
    let list_shape = service
        .shape(list_index)?
        .ok_or("Accounts shape is invalid")?;
    let Some(Target::Shape(account_index)) = list_shape.element()? else {
        return Err("ListAccounts Accounts has no structure element".into());
    };
    let account_target = Target::Shape(account_index);
    Ok(AccountFields {
        accounts,
        id: shape_member(service, account_target, "Id")?,
        email: shape_member(service, account_target, "Email")?,
        name: shape_member(service, account_target, "Name")?,
    })
}

fn assert_account_members(
    record: &Record,
    fields: AccountFields,
    name_excluded: bool,
) -> TestResult<()> {
    let accounts = record
        .root()
        .get_field(fields.accounts)?
        .ok_or("Organizations response omitted Accounts")?;
    let ValueRef::List(accounts) = accounts else {
        return Err("Organizations Accounts was not a list".into());
    };
    let mut accounts = accounts.iter()?;
    let account = accounts
        .next()
        .transpose()?
        .ok_or("Organizations response had no Account")?;
    let ValueRef::Map(account) = account else {
        return Err("Organizations Account was not a record".into());
    };
    if !matches!(
        account.get_field(fields.id)?,
        Some(ValueRef::Text("123456789012"))
    ) {
        return Err("Organizations response did not preserve Account.Id".into());
    }
    if account.get_field(fields.email)?.is_some() {
        return Err("built-in Organizations exclusion retained Account.Email".into());
    }
    if account.get_field(fields.name)?.is_some() != !name_excluded {
        return Err("context Organizations exclusion did not match Account.Name".into());
    }
    Ok(())
}

fn organizations_replay() -> TestResult<StaticReplayClient> {
    let response = http::Response::builder()
        .status(200)
        .header("content-type", "application/x-amz-json-1.0")
        .header("x-amzn-requestid", "sdk-parity-fixture")
        .body(SdkBody::from(ORG_BODY.to_owned()))?;
    let request = http::Request::builder()
        .method("POST")
        .uri(format!("{ORG_ENDPOINT}/"))
        .body(SdkBody::from("{}"))?;
    Ok(StaticReplayClient::new(vec![ReplayEvent::new(
        request, response,
    )]))
}

fn assert_request_count(replay: &StaticReplayClient, expected: usize) -> TestResult<()> {
    let actual = replay.actual_requests().count();
    if actual != expected {
        return Err(format!("SDK made {actual} requests; expected {expected}").into());
    }
    replay.assert_requests_match(&[]);
    Ok(())
}

fn read_sdk_parity_catalog() -> TestResult<Vec<u8>> {
    let path = std::env::var_os("SDK_PARITY_CATALOG")
        .ok_or("SDK_PARITY_CATALOG must name the exact current compiled catalog")?;
    Ok(std::fs::read(path)?)
}

fn list_buckets_input_and_token_field(
    catalog_bytes: &[u8],
) -> TestResult<(Value, FieldId, FieldId)> {
    let catalog = Catalog::borrow(catalog_bytes)?;
    let service = catalog
        .service("s3")?
        .ok_or("s3 is absent from production catalog")?;
    let operation = find_operation(service, "ListBuckets")?;
    let continuation_field = shape_member(service, operation.input()?, "ContinuationToken")?;
    let next_token_field = shape_member(service, operation.output()?, "ContinuationToken")?;
    Ok((
        Value::Map(BTreeMap::new()),
        continuation_field,
        next_token_field,
    ))
}

fn shape_member(
    service: inventory_core::catalog::Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<FieldId> {
    Ok(shape_member_definition(service, target, member_name)?.0)
}

fn shape_member_definition(
    service: inventory_core::catalog::Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<(FieldId, Target)> {
    let Target::Shape(index) = target else {
        return Err("operation shape unexpectedly refers to a prelude type".into());
    };
    let shape = service
        .shape(index)?
        .ok_or("operation shape index is invalid")?;
    shape
        .members()?
        .try_fold(None, |found, member| -> TestResult<_> {
            let member = member?;
            Ok(if member.name()? == member_name {
                Some((member.id, member.target))
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("catalog shape has no {member_name} member").into())
}

fn find_operation<'a>(
    service: inventory_core::catalog::Service<'a>,
    name: &str,
) -> TestResult<inventory_core::catalog::Operation<'a>> {
    service
        .operations()?
        .try_fold(None, |found, operation| -> TestResult<_> {
            let operation = operation?;
            Ok(if operation.name()? == name {
                Some(operation)
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("{name} is absent from production catalog").into())
}

#[derive(Clone, Copy)]
struct Ec2Fields {
    reservations: FieldId,
    reservation_id: FieldId,
    instances: FieldId,
    instance_id: FieldId,
}

fn ec2_instance_fields(catalog_bytes: &[u8]) -> TestResult<Ec2Fields> {
    let catalog = Catalog::borrow(catalog_bytes)?;
    let service = catalog
        .service("ec2")?
        .ok_or("ec2 is absent from production catalog")?;
    let operation = find_operation(service, "DescribeInstances")?;
    let (reservations, list_target) =
        shape_member_definition(service, operation.output()?, "Reservations")?;
    let Target::Shape(list_index) = list_target else {
        return Err("DescribeInstances Reservations is not a modeled list".into());
    };
    let list_shape = service
        .shape(list_index)?
        .ok_or("Reservations shape is invalid")?;
    let Some(Target::Shape(reservation_index)) = list_shape.element()? else {
        return Err("DescribeInstances Reservations has no structure element".into());
    };
    let reservation_id = shape_member(service, Target::Shape(reservation_index), "ReservationId")?;
    let (instances, instance_list) =
        shape_member_definition(service, Target::Shape(reservation_index), "Instances")?;
    let Target::Shape(instance_list_index) = instance_list else {
        return Err("Reservation Instances is not a modeled list".into());
    };
    let instance_list_shape = service
        .shape(instance_list_index)?
        .ok_or("Instances shape is invalid")?;
    let Some(Target::Shape(instance_index)) = instance_list_shape.element()? else {
        return Err("Reservation Instances has no structure element".into());
    };
    let instance_id = shape_member(service, Target::Shape(instance_index), "InstanceId")?;
    Ok(Ec2Fields {
        reservations,
        reservation_id,
        instances,
        instance_id,
    })
}

fn assert_ec2_identity(record: &Record, fields: Ec2Fields) -> TestResult<()> {
    let reservations = record
        .root()
        .get_field(fields.reservations)?
        .ok_or("EC2 response omitted Reservations")?;
    let ValueRef::List(reservations) = reservations else {
        return Err("EC2 Reservations was not a list".into());
    };
    let mut reservations = reservations.iter()?;
    let reservation = reservations
        .next()
        .transpose()?
        .ok_or("EC2 response had no Reservation")?;
    let ValueRef::Map(reservation) = reservation else {
        return Err("EC2 Reservation was not a record".into());
    };
    if !matches!(
        reservation.get_field(fields.reservation_id)?,
        Some(ValueRef::Text("r-parity-1"))
    ) {
        return Err("EC2 response did not preserve ReservationId".into());
    }
    let instances = reservation
        .get_field(fields.instances)?
        .ok_or("EC2 Reservation omitted Instances")?;
    let ValueRef::List(instances) = instances else {
        return Err("EC2 Instances was not a list".into());
    };
    let mut instances = instances.iter()?;
    let instance = instances
        .next()
        .transpose()?
        .ok_or("EC2 response had no Instance")?;
    let ValueRef::Map(instance) = instance else {
        return Err("EC2 Instance was not a record".into());
    };
    if !matches!(
        instance.get_field(fields.instance_id)?,
        Some(ValueRef::Text("i-parity-1"))
    ) {
        return Err("EC2 response did not preserve InstanceId".into());
    }
    Ok(())
}

fn response(
    status: u16,
    body: &str,
    retry_after: Option<&str>,
) -> TestResult<http::Response<SdkBody>> {
    let builder = http::Response::builder()
        .status(status)
        .header("content-type", "application/xml")
        .header("x-amz-request-id", "sdk-parity-fixture");
    let builder = match retry_after {
        Some(value) => builder.header("retry-after", value),
        None => builder,
    };
    Ok(builder.body(SdkBody::from(body.to_owned()))?)
}

fn replay_client(response: http::Response<SdkBody>) -> TestResult<StaticReplayClient> {
    let request = http::Request::builder()
        .method("GET")
        .uri(format!("{ENDPOINT}/?x-id=ListBuckets"))
        .body(SdkBody::empty())?;
    Ok(StaticReplayClient::new(vec![ReplayEvent::new(
        request, response,
    )]))
}

fn replay_client_pages(
    first: http::Response<SdkBody>,
    second: http::Response<SdkBody>,
) -> TestResult<StaticReplayClient> {
    let first_request = http::Request::builder()
        .method("GET")
        .uri(format!("{ENDPOINT}/?x-id=ListBuckets"))
        .body(SdkBody::empty())?;
    let second_request = http::Request::builder()
        .method("GET")
        .uri(format!(
            "{ENDPOINT}/?x-id=ListBuckets&continuation-token=fixture-next-page"
        ))
        .body(SdkBody::empty())?;
    Ok(StaticReplayClient::new(vec![
        ReplayEvent::new(first_request, first),
        ReplayEvent::new(second_request, second),
    ]))
}

async fn context(endpoint: &str, replay: StaticReplayClient) -> TestResult<Context> {
    let credentials = Credentials::new(
        "sdk-parity-fixture-access-key",
        "sdk-parity-fixture-secret",
        None,
        None,
        "sdk-parity-fixture",
    );
    Ok(Context::new(ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: Some(String::from(endpoint)),
        credentials_provider: SharedCredentialsProvider::new(credentials),
        credential_scope: String::from("sdk-parity-fixture"),
        timeout: Duration::from_secs(2),
        max_body_bytes: 1_048_576,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(SharedHttpClient::new(replay)),
    })
    .await?)
}

use super::{
    MemberExclusions, Page, Record, RuntimeCatalog, Services, TestResult, Value, catalog_bytes,
    context, invoke, key as field, ok, record, replay,
};

async fn invoke_xml(
    services: &Services<'_>,
    service: &str,
    operation: &str,
    body: &'static [u8],
) -> TestResult<Page> {
    let (address, _seen) = replay(ok("content-type: text/xml\r\n", body)).await?;
    let context = context(&format!("http://{address}"), MemberExclusions::default()).await?;
    Ok(invoke(
        services,
        &context,
        inventory_wire::OperationTarget {
            service,
            operation,
            signing_name: None,
        },
        record([]),
    )
    .await?)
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
    let operation = iam.operation("ListRoles").ok_or("ListRoles absent")?;
    let output = iam.shape(operation.output)?;
    let truncated = field(output, "IsTruncated")?;
    let ungated = Services::new(_runtime.catalog())?;
    let defaulted = invoke_xml(
        &ungated,
        "iam",
        "ListRoles",
        b"<ListRolesResponse><ListRolesResult/></ListRolesResponse>",
    )
    .await?;
    let roles = field(output, "Roles")?;
    let expected = Record::encode(&record([
        (roles.clone(), Value::List(Vec::new())),
        (truncated, Value::Bool(false)),
    ]))?;
    if defaulted.record != expected {
        return Err(format!("root SDK default was not filled: {:?}", defaulted.record).into());
    }
    let absent = invoke_xml(
        &services,
        "iam",
        "ListRoles",
        b"<ListRolesResponse><ListRolesResult/></ListRolesResponse>",
    )
    .await?;
    if absent.record != Record::encode(&record([(roles, Value::List(Vec::new()))]))? {
        return Err(format!(
            "absent pagination completion field was not gated: {:?}",
            absent.record
        )
        .into());
    }
    let present = invoke_xml(
        &services,
        "iam",
        "ListRoles",
        b"<ListRolesResponse><ListRolesResult><IsTruncated>false</IsTruncated></ListRolesResult></ListRolesResponse>",
    )
    .await?;
    if present.record != expected {
        return Err(format!(
            "present pagination completion field differed: {:?}",
            present.record
        )
        .into());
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
    let access_key = iam.shape(
        output
            .member_by_name("AccessKey")
            .ok_or("AccessKey absent")?
            .1
            .target,
    )?;
    let access_key_field = field(output, "AccessKey")?;
    let expected_key = record([
        (field(access_key, "UserName")?, Value::Text(String::new())),
        (
            field(access_key, "AccessKeyId")?,
            Value::Text("id".to_owned()),
        ),
        (
            field(access_key, "Status")?,
            Value::Text("Active".to_owned()),
        ),
        (
            field(access_key, "SecretAccessKey")?,
            Value::Text("secret".to_owned()),
        ),
    ]);
    let expected = record([(access_key_field, expected_key)]);
    let refused = invoke_xml(
        &services,
        "iam",
        "CreateAccessKey",
        b"<CreateAccessKeyResponse><CreateAccessKeyResult><AccessKey><AccessKeyId>id</AccessKeyId><Status>Active</Status><SecretAccessKey>secret</SecretAccessKey></AccessKey></CreateAccessKeyResult></CreateAccessKeyResponse>",
    )
    .await
    .err()
    .ok_or("CreateAccessKey was invoked without a read gate")?;
    if !refused
        .to_string()
        .contains("operation CreateAccessKey on service iam has no read gate")
    {
        return Err(format!("unexpected ungated refusal: {refused}").into());
    }
    let ungated = Services::new(_runtime.catalog())?;
    let actual = invoke_xml(
        &ungated,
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

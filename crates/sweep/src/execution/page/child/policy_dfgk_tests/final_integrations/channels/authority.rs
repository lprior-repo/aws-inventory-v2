use super::*;
#[test]
fn given_partition_scoped_summary_arns_when_identity_is_derived_then_foreign_scope_and_malformed_arns_fail_closed()
-> TestResult {
    let catalog = catalog()?;
    let fields = crate::sdk_test_support::production_fields()?;
    let account = AccountId::parse("123456789012")?;
    let check = ArnCheck {
        catalog: &catalog,
        fields: &fields,
        account: &account,
    };
    for shape in [
        ArnShape {
            service: "ivs",
            operation: "ListStreamKeys",
            items: "streamKeys",
            field: "arn",
            resource: "stream-key/test",
            arn_service: "ivs",
        },
        ArnShape {
            service: "ivs-realtime",
            operation: "ListPublicKeys",
            items: "publicKeys",
            field: "arn",
            resource: "public-key/test",
            arn_service: "ivs",
        },
        ArnShape {
            service: "iot-wireless",
            operation: "ListNetworkAnalyzerConfigurations",
            items: "NetworkAnalyzerConfigurationList",
            field: "Arn",
            resource: "NetworkAnalyzerConfiguration/test",
            arn_service: "iotwireless",
        },
    ] {
        check_arn_scope(&check, &shape)?;
    }
    Ok(())
}

struct ArnCheck<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    fields: &'a catalog_tool::smithy::Registry,
    account: &'a AccountId,
}

struct ArnShape<'a> {
    service: &'a str,
    operation: &'a str,
    items: &'a str,
    field: &'a str,
    resource: &'a str,
    arn_service: &'a str,
}

fn check_arn_scope(check: &ArnCheck<'_, '_>, shape: &ArnShape<'_>) -> TestResult {
    let plan = fixture::plan(check.catalog, shape.service, shape.operation)?;
    for (partition, region) in [
        ("aws", "us-east-1"),
        ("aws-cn", "cn-north-1"),
        ("aws-us-gov", "us-gov-west-1"),
    ] {
        check_partition_arns(check, &plan, shape, partition, region)?;
    }
    Ok(())
}

fn check_partition_arns(
    check: &ArnCheck<'_, '_>,
    plan: &CallablePlan<'_>,
    shape: &ArnShape<'_>,
    partition: &str,
    region: &str,
) -> TestResult {
    let parsed_region = RegionId::parse(region)?;
    let valid = format!(
        "arn:{partition}:{}:{}:123456789012:{}",
        shape.arn_service,
        parsed_region.as_str(),
        shape.resource
    );
    let body = page(
        shape.items,
        vec![json!({(shape.field):valid})],
        None,
        "nextToken",
    );
    let response = crate::sdk_test_support::record_from_json(check.fields, &body)?;
    let selected = record::item_records(&response, plan.items())?;
    let row = selected.first().ok_or("summary row absent")?;
    let identity = record::resource_id(
        row,
        plan.identity(),
        Some(record::IdentityContext {
            account: check.account,
            region: &parsed_region,
        }),
    )?;
    assert_eq!(identity.as_str(), valid);
    for hostile in [
        format!(
            "arn:{partition}:{}:{}:999999999999:{}",
            shape.arn_service,
            parsed_region.as_str(),
            shape.resource
        ),
        format!(
            "arn:{partition}:{}:eu-west-1:123456789012:{}",
            shape.arn_service, shape.resource
        ),
        format!(
            "arn:foreign:{}:{}:123456789012:{}",
            shape.arn_service,
            parsed_region.as_str(),
            shape.resource
        ),
        String::from("not-an-arn"),
    ] {
        check_hostile_arn(check, plan, shape, &parsed_region, hostile)?;
    }
    Ok(())
}

fn check_hostile_arn(
    check: &ArnCheck<'_, '_>,
    plan: &CallablePlan<'_>,
    shape: &ArnShape<'_>,
    parsed_region: &RegionId,
    hostile: String,
) -> TestResult {
    let next_body = page(
        shape.items,
        vec![json!({(shape.field):hostile})],
        None,
        "nextToken",
    );
    let resolved_response = crate::sdk_test_support::record_from_json(check.fields, &next_body)?;
    let resolved_selected = record::item_records(&resolved_response, plan.items())?;
    let resolved_row = resolved_selected.first().ok_or("hostile row absent")?;
    let error = record::resource_id(
        resolved_row,
        plan.identity(),
        Some(record::IdentityContext {
            account: check.account,
            region: parsed_region,
        }),
    )
    .err()
    .ok_or("hostile ARN accepted")?;
    assert!(error.to_string().contains("modeled ARN"));
    Ok(())
}

#[tokio::test]
async fn given_stream_key_summary_when_request_parent_is_forged_then_foreign_scope_cannot_be_repaired_by_output()
-> TestResult {
    let catalog = catalog()?;
    let scenario = Scenario::new(&catalog, "stream-key-parent-guard").await?;
    let root = fixture::plan(&catalog, "ivs", "ListChannels")?;
    let child = fixture::plan(&catalog, "ivs", "ListStreamKeys")?;
    let channel = "arn:aws:ivs:us-east-1:123456789012:channel/owner";
    scenario.seed(root).await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10000)
        .await?
        .ok_or("channel lease absent")?;
    let (request, _) = scenario.prepared_request(root, &lease).await?;
    scenario
        .apply(
            &catalog,
            root,
            lease,
            &request,
            json!({"channels":[{"arn":channel}]}),
        )
        .await?;
    let next_lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10000)
        .await?
        .ok_or("stream-key child absent")?;
    assert_eq!(next_lease.scope().operation().as_str(), "ListStreamKeys");
    let (resolved_request, _) = scenario.prepared_request(child, &next_lease).await?;
    let fields = crate::sdk_test_support::production_fields()?;
    let body = json!({"streamKeys":[{
        "arn":"arn:aws:ivs:us-east-1:123456789012:stream-key/metadata",
        "channelArn":channel
    }]});
    let response = crate::sdk_test_support::record_from_json(&fields, &body)?;
    let ancestry = DiscoveryContext::decode(next_lease.context())?;
    let context = Context::new(
        child,
        &scenario.sweep,
        &scenario.account,
        &scenario.home,
        &scenario.consumers,
    );
    let (observations, _) = project_children(
        &catalog,
        &context,
        next_lease.scope(),
        &resolved_request,
        &response,
        &ancestry,
    )?;
    let rows = record::item_records(&response, child.items())?;
    let rule = catalog
        .relationships()
        .iter()
        .find(|rule| {
            rule.source_kind == *child.kind()
                && rule.source == inventory_core::catalog::runtime::RelationSource::Request
        })
        .ok_or("request parent rule absent")?;
    let valid = page_rows::references(
        &page_rows::ReferenceScope {
            catalog: &catalog,
            plan: child,
            home: &scenario.home,
            request: &resolved_request,
            parent: None,
        },
        &rows,
        &observations,
    )?;
    assert_eq!(valid.len(), 1);
    assert_eq!(
        valid
            .first()
            .ok_or("channel relation absent")?
            .target
            .value()
            .as_str(),
        channel
    );
    for hostile in [
        inventory_core::record::Value::Text(
            "arn:aws:ivs:us-east-1:999999999999:channel/foreign".to_owned(),
        ),
        inventory_core::record::Value::Text(
            "arn:aws-cn:ivs:us-east-1:123456789012:channel/foreign".to_owned(),
        ),
        inventory_core::record::Value::Text(
            "arn:aws:ivs:eu-west-1:123456789012:channel/foreign".to_owned(),
        ),
        inventory_core::record::Value::Text("arn:broken".to_owned()),
        inventory_core::record::Value::Int(7),
    ] {
        let forged = input::merge_input(
            &resolved_request,
            &[input::InputField {
                path: rule.source_path.clone(),
                value: hostile,
            }],
        )?;
        assert!(
            page_rows::references(
                &page_rows::ReferenceScope {
                    catalog: &catalog,
                    plan: child,
                    home: &scenario.home,
                    request: &forged,
                    parent: None,
                },
                &rows,
                &observations,
            )
            .is_err()
        );
    }
    Ok(())
}

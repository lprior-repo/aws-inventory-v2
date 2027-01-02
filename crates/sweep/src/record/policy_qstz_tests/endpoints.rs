use super::super::super::{execution::routing, input};
use super::*;
use inventory_core::inventory::{
    DiscoveryContext, DiscoveryFrame, OperationId, Region, ScopeKey, ServiceId,
};
use inventory_core::record::Record;

#[test]
fn given_regional_and_cloudfront_waf_branches_when_requested_then_scope_region_cursors_and_detail_pairs_stay_distinct()
-> TestResult {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let list = catalog
        .lookup("wafv2", "ListWebACLs")
        .ok_or("WAF list absent")?;
    let detail = catalog
        .lookup("wafv2", "GetWebACL")
        .ok_or("WAF detail absent")?;
    let tags = catalog
        .lookup("wafv2", "ListTagsForResource")
        .ok_or("WAF tags absent")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("eu-west-1")?;
    let mut ids = Vec::new();
    for (branch_name, scope, expected_region, resource_scope) in [
        (
            "REGIONAL",
            Region::Regional(RegionId::parse("eu-west-1")?),
            "eu-west-1",
            "regional",
        ),
        (
            "REGIONAL",
            Region::Regional(RegionId::parse("us-west-2")?),
            "us-west-2",
            "regional",
        ),
        ("CLOUDFRONT", Region::Global, "us-east-1", "global"),
    ] {
        let branch = list
            .branches()
            .iter()
            .find(|branch| branch.discriminator == branch_name)
            .ok_or("WAF branch absent")?;
        let region = routing::request_region(list, &scope, &home, Some(branch_name))?;
        assert_eq!(region.as_str(), expected_region);
        let base = routing::branch_bindings(list, branch, &account, &scope)?;
        let endpoint = routing::resolve(list, &region)?;
        assert_eq!(
            endpoint.url.parse::<http::Uri>()?.host(),
            Some(format!("wafv2.{expected_region}.amazonaws.com").as_str())
        );
        let (_, first) = run_sdk_in_region(list, expected_region, &base, empty_response(list)?)?;
        let body: serde_json::Value = serde_json::from_slice(&first.body)?;
        assert_eq!(
            body.get("Scope").and_then(serde_json::Value::as_str),
            Some(branch_name)
        );
        let authorization = first
            .headers
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or("WAF SDK request was not SigV4 signed")?;
        assert!(authorization.contains(&format!("/{expected_region}/")));
        let arn = format!(
            "arn:aws:wafv2:{expected_region}:123456789012:{resource_scope}/webacl/shared/same-id"
        );
        let response = decode_with(
            list,
            &base,
            &serde_json::to_vec(
                &serde_json::json!({ "WebACLs": [{ "Name": "shared", "Id": "same-id", "ARN": arn }], "NextMarker": "page-two" }),
            )?,
        )?;
        let token = list
            .pagination()
            .tokens
            .first()
            .ok_or("WAF continuation absent")?;
        let value = path_value(response.root(), &token.response_path)?
            .ok_or("WAF next marker absent")?
            .to_value()?;
        let next_fields = [input::InputField {
            path: token.request_path.clone(),
            value,
        }];
        let next_input = input::merge_input(&base, &next_fields)?;
        let (_, second) =
            run_sdk_in_region(list, expected_region, &next_input, empty_response(list)?)?;
        let resolved_body: serde_json::Value = serde_json::from_slice(&second.body)?;
        assert_eq!(
            resolved_body
                .get("Scope")
                .and_then(serde_json::Value::as_str),
            Some(branch_name)
        );
        assert_eq!(
            resolved_body
                .get("NextMarker")
                .and_then(serde_json::Value::as_str),
            Some("page-two")
        );
        let row = item_records(&response, list.items())?
            .into_iter()
            .next()
            .ok_or("WAF summary absent")?;
        ids.push(
            resource_id(&row, list.identity(), None)?
                .as_str()
                .to_owned(),
        );
        let detail_branch = detail
            .branches()
            .iter()
            .find(|item_branch| item_branch.discriminator == branch_name)
            .ok_or("WAF detail branch absent")?;
        assert_eq!(detail_branch.discriminator, branch.discriminator);
        let parent_scope = ScopeKey::new(
            account.clone(),
            scope.clone(),
            ServiceId::parse(list.service_name())?,
            OperationId::parse(list.operation_name())?,
            None,
        )?
        .with_branch(branch_name.to_owned())?;
        let detail_input = input::merge_input(
            &base,
            &branched_child_fields(
                &catalog,
                list,
                detail,
                &row,
                &parent_scope,
                (&base, &response),
            )?,
        )?;
        let (_, encoded) = run_sdk_in_region(
            detail,
            expected_region,
            &detail_input,
            empty_response(detail)?,
        )?;
        let decoded_body: serde_json::Value = serde_json::from_slice(&encoded.body)?;
        assert_eq!(
            decoded_body
                .get("Scope")
                .and_then(serde_json::Value::as_str),
            Some(branch_name)
        );
        assert_eq!(
            decoded_body.get("Name").and_then(serde_json::Value::as_str),
            Some("shared")
        );
        assert_eq!(
            decoded_body.get("Id").and_then(serde_json::Value::as_str),
            Some("same-id")
        );
        let tag_region = routing::request_region(tags, &scope, &home, Some(branch_name))?;
        assert_eq!(tag_region.as_str(), expected_region);
        assert!(
            tags.branches()
                .iter()
                .find(|item_branch| item_branch.discriminator == branch_name)
                .ok_or("WAF tag branch absent")?
                .bindings
                .is_empty()
        );
    }
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3);
    assert_eq!(list.kind().as_str(), "AWS::WAFv2::WebACL");
    assert_eq!(list.kind(), detail.kind());
    assert!(routing::request_region(list, &Region::Global, &home, None).is_err());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_real_timestream_discovery_wire_when_lease_is_applied_then_query_and_write_hosts_remain_separate()
-> TestResult {
    use inventory_core::catalog::runtime::RequestRouting;
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    assert!(
        catalog
            .lookup("timestream-query", "DescribeScheduledQuery")
            .is_none(),
        "endpoint discovery must not authorize the customer SQL content response"
    );
    for (service, operation, host, response) in [
        ("timestream-write", "ListDatabases", "ingest-cell1.timestream.us-east-1.amazonaws.com", br#"{"Databases":[{"Arn":"arn:aws:timestream:us-east-1:123456789012:database/inventory","DatabaseName":"inventory"}]}"#.as_slice()),
        ("timestream-query", "ListScheduledQueries", "query-cell2.timestream.us-east-1.amazonaws.com", br#"{"ScheduledQueries":[{"Arn":"arn:aws:timestream:us-east-1:123456789012:scheduled-query/inventory","Name":"inventory"}]}"#.as_slice()),
    ] {
        let plan = catalog.lookup(service, operation).ok_or("Timestream inventory absent")?;
        let discovery = catalog.lookup(service, "DescribeEndpoints").ok_or("Timestream discovery absent")?;
        let RequestRouting::Discovered { endpoints_path, address_path, cache_minutes_path, trusted_dns_suffix, .. } = plan.routing() else { return Err("Timestream did not require discovered routing".into()); };
        let wire = serde_json::to_vec(&serde_json::json!({ "Endpoints": [{ "Address": host, "CachePeriodInMinutes": 1 }] }))?;
        let discovery_input = request_bindings(discovery, &[])?;
        let response_lease = decode_async(&catalog, discovery, &discovery_input, &wire).await?;
        let (url, ttl) = super::super::super::execution::discovery::lease(&response_lease, endpoints_path, address_path, cache_minutes_path, &trusted_dns_suffix.replace("{region}", "us-east-1"))?;
        assert_eq!(url, format!("https://{host}"));
        assert_eq!(
            http::Uri::try_from(url.as_str())?.host(),
            Some(host)
        );
        assert_eq!(ttl, std::time::Duration::from_secs(60));
        let account = AccountId::parse("123456789012")?;
        let scope = Region::Regional(RegionId::parse("us-east-1")?);
        let base = input::root_bindings(plan, Some(&account), Some(&scope))?;
        let (_, next_wire) = crate::sdk_test_support::invoke_replay(
            &catalog,
            plan,
            "us-east-1",
            &base,
            empty_response(plan)?,
        )
        .await?;
        assert_eq!(next_wire.method, http::Method::POST);
        let authorization = next_wire
            .headers
            .get(http::header::AUTHORIZATION)
            .ok_or("Timestream request was not SigV4 signed")?
            .to_str()?;
        assert!(authorization.contains("/us-east-1/timestream/aws4_request,"));
        let decoded = decode_async(&catalog, plan, &base, response).await?;
        let observations = observations_with_request(plan, item_records(&decoded, plan.items())?, &base)?;
        let (persisted, _) = persist(plan, vec![(plan, None, base, observations)]).await?;
        assert_eq!(persisted.len(), 1);
        assert_eq!(persisted.first().ok_or("Timestream resource absent")?.0, plan.kind().as_str());
    }
    Ok(())
}
async fn decode_async(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    bindings: &Record,
    body: &[u8],
) -> TestResult<Record> {
    let (page, _) =
        crate::sdk_test_support::invoke_replay(catalog, plan, "us-east-1", bindings, body.to_vec())
            .await?;
    Ok(page.record)
}

fn branched_child_fields<'catalog>(
    catalog: &RuntimeCatalog<'catalog>,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
    row: &Record,
    scope: &ScopeKey,
    page: (&Record, &Record),
) -> TestResult<Vec<input::InputField>> {
    use super::super::super::execution::page::{
        child::{Context, RowContext, resolve_binding},
        consumer_index::ConsumerIndex,
    };
    let home = RegionId::parse("us-east-1")?;
    let region = routing::request_region(parent, scope.region(), &home, scope.branch())?;
    let sweep = inventory_engine::inventory::SweepId::new("waf-bindings".to_owned())?;
    let consumers = ConsumerIndex::build(catalog)?;
    let context = Context::new(parent, &sweep, scope.account(), &home, &consumers);
    let ancestry = branch_context(parent, row, scope, page)?;
    let inner_row = RowContext {
        row,
        parent: None,
        scope,
        ancestry: &ancestry,
    };
    let branch = routing::execution_branch(child, scope.branch())?;
    let bindings = branch.map_or_else(|| child.bindings(), |inner_branch| &inner_branch.bindings);
    bindings
        .iter()
        .map(|binding| {
            let (_, value) = resolve_binding(&context, &region, &inner_row, &binding.source)?;
            Ok(input::InputField {
                path: binding.path.clone(),
                value: value.ok_or("required WAF branch binding absent")?,
            })
        })
        .collect()
}

fn branch_context(
    parent: &CallablePlan<'_>,
    row: &Record,
    scope: &ScopeKey,
    (request, response): (&Record, &Record),
) -> TestResult<DiscoveryContext> {
    let frame = DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: scope.service().clone(),
            operation: scope.operation().clone(),
            ordinal: 0,
            branch: scope.branch(),
        },
        parent.context_projection(),
        row,
        response,
        request,
    )?;
    Ok(DiscoveryContext::empty().push(frame)?)
}

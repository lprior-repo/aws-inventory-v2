pub(crate) mod fixture;
mod healthimaging;
mod license_tags;

use super::tag_observation;
use fixture::{TestResult, compiled, key, rows, rows_with_request};
use inventory_core::{
    catalog::runtime::{PlanPurpose, RuntimeCatalog, TagEndpointSource},
    inventory::{Kind, Tag, TagCoverage},
};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn given_pinpoint_configuration_name_when_list_and_detail_decode_then_key_and_inline_tags_are_preserved()
-> TestResult {
    let bytes = compiled(
        "pinpoint-email",
        "2018-07-26",
        &["ListConfigurationSets", "GetConfigurationSet"],
        "AWS::PinpointEmail::ConfigurationSet",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("pinpoint-email", "ListConfigurationSets")
        .ok_or("list absent")?;
    let detail = runtime
        .lookup("pinpoint-email", "GetConfigurationSet")
        .ok_or("detail absent")?;
    let listed = rows(
        &runtime,
        list,
        json!({"ConfigurationSets":["release:blue", "release|green"]}),
    )?;
    assert_eq!(listed.len(), 2);
    for (listed, name) in listed.iter().zip(["release:blue", "release|green"]) {
        let described = rows_with_request(
            &runtime,
            detail,
            json!({"ConfigurationSetName":name}),
            json!({"ConfigurationSetName":name,"Tags":[{"Key":"environment","Value":"nightly"},{"Key":"empty","Value":""}]}),
        )?;
        assert_eq!(described.len(), 1);
        let row = described.first().ok_or("detail row absent")?;
        let list_key = key(list, listed, "us-east-1")?;
        let detail_key = key(detail, row, "us-east-1")?;
        assert_eq!(list_key, detail_key);
        assert_eq!(detail_key.id.as_str(), name);
        let tags = tag_observation(
            row,
            &detail_key,
            detail.tags().ok_or("detail tag plan absent")?,
        )?;
        assert_eq!(tags.resource(), &list_key);
        assert_eq!(tags.coverage(), TagCoverage::Complete);
        assert_eq!(
            tags.tags(),
            [Tag::new("empty", "")?, Tag::new("environment", "nightly")?]
        );
    }
    Ok(())
}

#[test]
fn given_license_summary_when_detail_decodes_then_exact_arn_owns_populated_empty_and_missing_tags()
-> TestResult {
    let arn = "arn:aws:license-manager:us-east-1:123456789012:license-configuration:lic-123";
    let bytes = compiled(
        "license-manager",
        "2018-08-01",
        &["ListLicenseConfigurations", "GetLicenseConfiguration"],
        "AWS::LicenseManager::LicenseConfiguration",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("license-manager", "ListLicenseConfigurations")
        .ok_or("list absent")?;
    let detail = runtime
        .lookup("license-manager", "GetLicenseConfiguration")
        .ok_or("detail absent")?;
    let listed = rows(
        &runtime,
        list,
        json!({"LicenseConfigurations":[{"LicenseConfigurationArn":arn}]}),
    )?;
    let list_key = key(list, listed.first().ok_or("summary absent")?, "us-east-1")?;
    let tagged = json!({"LicenseConfigurationArn":arn,"Tags":[{"Key":"owner","Value":"platform"}]});
    let empty = json!({"LicenseConfigurationArn":arn,"Tags":[]});
    let missing = json!({"LicenseConfigurationArn":arn});
    for (response, coverage, expected) in [
        (
            tagged,
            TagCoverage::Complete,
            vec![Tag::new("owner", "platform")?],
        ),
        (empty, TagCoverage::Complete, vec![]),
        (missing, TagCoverage::Unobserved, vec![]),
    ] {
        let described = rows_with_request(
            &runtime,
            detail,
            json!({"LicenseConfigurationArn":arn}),
            response,
        )?;
        assert_eq!(described.len(), 1);
        let row = described.first().ok_or("detail row absent")?;
        let detail_key = key(detail, row, "us-east-1")?;
        assert_eq!(detail_key, list_key);
        assert_eq!(detail_key.id.as_str(), arn);
        let tags = tag_observation(
            row,
            &detail_key,
            detail.tags().ok_or("detail tag plan absent")?,
        )?;
        assert_eq!(tags.resource(), &list_key);
        assert_eq!(tags.coverage(), coverage);
        assert_eq!(tags.tags(), expected);
    }
    Ok(())
}

#[tokio::test]
async fn given_neptune_shared_cluster_api_when_sdk_request_is_sent_then_engine_filter_reaches_query_wire()
-> TestResult {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay, invoke, value_from_record};
    use http::{HeaderMap, HeaderValue, StatusCode};
    let bytes = compiled(
        "neptune",
        "2014-10-31",
        &["DescribeDBClusters"],
        "AWS::Neptune::DBCluster",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = runtime
        .lookup("neptune", "DescribeDBClusters")
        .ok_or("cluster list absent")?;
    let input = crate::input::root_bindings(plan, None, None)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("text/xml"),
    );
    let response = ReplayResponse::new(
        StatusCode::OK,
        headers,
        br#"<DescribeDBClustersResponse><DescribeDBClustersResult><DBClusters/></DescribeDBClustersResult></DescribeDBClustersResponse>"#.as_slice(),
    );
    let mut replay = SdkReplay::new([response]).await?;
    let context = replay
        .context("us-east-1", "neptune", "DescribeDBClusters")
        .await?
        .with_exclusions(plan.excluded_members());
    invoke(
        &runtime,
        &context,
        "neptune",
        "DescribeDBClusters",
        value_from_record(&input)?,
    )
    .await?;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or("SDK request absent")?;
    let body = std::str::from_utf8(&request.body)?;
    let pairs = body
        .split('&')
        .map(|pair| pair.split_once('=').ok_or("query pair missing value"))
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    assert_eq!(pairs.get("Action"), Some(&"DescribeDBClusters"));
    assert_eq!(pairs.get("Version"), Some(&"2014-10-31"));
    assert_eq!(pairs.get("Filters.Filter.1.Name"), Some(&"engine"));
    assert_eq!(
        pairs.get("Filters.Filter.1.Values.Value.1"),
        Some(&"neptune")
    );
    assert_eq!(pairs.len(), 4);
    Ok(())
}

async fn assert_license_sdk_request(
    catalog: &RuntimeCatalog<'_>,
    detail: &inventory_core::catalog::runtime::CallablePlan<'_>,
    input: &inventory_core::record::Record,
    arn: &str,
) -> TestResult {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay, invoke, value_from_record};
    use http::{HeaderMap, HeaderValue, StatusCode};
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    let response = ReplayResponse::new(
        StatusCode::OK,
        headers,
        json!({"LicenseConfigurationArn":arn,"Tags":[{"Key":"owner","Value":"platform"}]})
            .to_string(),
    );
    let mut replay = SdkReplay::new([response]).await?;
    let context = replay
        .context("us-east-1", "license-manager", "GetLicenseConfiguration")
        .await?
        .with_exclusions(detail.excluded_members());
    invoke(
        catalog,
        &context,
        "license-manager",
        "GetLicenseConfiguration",
        value_from_record(input)?,
    )
    .await?;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or("SDK detail request absent")?;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&request.body)?.get("LicenseConfigurationArn"),
        Some(&json!(arn))
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_persisted_license_summary_when_discovered_detail_tags_become_empty_then_durable_tags_are_removed_without_duplicate_resource()
-> TestResult {
    let arn = "arn:aws:license-manager:us-east-1:123456789012:license-configuration:lic-123";
    let bytes = compiled(
        "license-manager",
        "2018-08-01",
        &["ListLicenseConfigurations", "GetLicenseConfiguration"],
        "AWS::LicenseManager::LicenseConfiguration",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("license-manager", "ListLicenseConfigurations")
        .ok_or("list absent")?;
    let detail = runtime
        .lookup("license-manager", "GetLicenseConfiguration")
        .ok_or("detail absent")?;
    let summary = fixture::invoke_rows(
        &runtime,
        list,
        json!({}),
        json!({"LicenseConfigurations":[{"LicenseConfigurationArn":arn}]}),
    )
    .await?
    .into_iter()
    .next()
    .ok_or("summary absent")?;
    let input = fixture::discovered_input(detail, &summary)?;
    assert_license_sdk_request(&runtime, detail, &input, arn).await?;
    let (database, store) = fixture::listed_store(&bytes, &runtime, list, summary).await?;
    fixture::assert_snapshot(
        &runtime,
        &store,
        &database,
        detail,
        &input,
        json!({"LicenseConfigurationArn":arn}),
        (
            "license-tagged",
            11,
            json!({"LicenseConfigurationArn":arn,"Tags":[{"Key":"owner","Value":"platform"}]}),
            Some("owner=platform"),
        ),
    )
    .await?;
    fixture::assert_snapshot(
        &runtime,
        &store,
        &database,
        detail,
        &input,
        json!({"LicenseConfigurationArn":arn}),
        (
            "license-empty",
            21,
            json!({"LicenseConfigurationArn":arn,"Tags":[]}),
            None,
        ),
    )
    .await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[test]
fn given_crossaccount_oam_link_when_builtin_relation_projects_owner_then_sink_account_is_preserved_and_invalid_arns_fail_closed()
-> TestResult {
    use inventory_core::{
        inventory::{Observation, RegionId},
        record::Exclusions,
    };
    let bytes = compiled(
        "oam",
        "2022-06-10",
        &["ListLinks", "ListSinks"],
        "AWS::Oam::Link",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = runtime.lookup("oam", "ListLinks").ok_or("links absent")?;
    let relation = runtime
        .relationships()
        .iter()
        .find(|relation| relation.relation.as_str() == "TARGETS_SINK")
        .ok_or("builtin sink relation absent")?;
    let sink = "arn:aws:oam:us-east-1:210987654321:sink/00000000-0000-0000-0000-000000000001";
    let row = rows(&runtime, plan, json!({"Items":[{"Arn":"arn:aws:oam:us-east-1:123456789012:link/00000000-0000-0000-0000-000000000002","SinkArn":sink}]}))?
        .into_iter().next().ok_or("link row absent")?;
    let owner = key(plan, &row, "us-east-1")?;
    let observation = Observation::new(owner, row, &Exclusions::none(), None)?;
    let home = RegionId::parse("us-east-1")?;
    let (account, region) =
        crate::resource_projection::reference_owner(relation, &observation, sink, &home)?;
    assert_eq!(account.as_str(), "210987654321");
    assert_eq!(region, observation.key().region);
    assert_ne!(account, observation.key().account);
    for invalid in [
        "not-an-arn",
        "arn:aws-cn:oam:us-east-1:210987654321:sink/00000000-0000-0000-0000-000000000001",
        "arn:aws:sns:us-east-1:210987654321:sink/00000000-0000-0000-0000-000000000001",
        "arn:aws:oam:us-east-1:210987654321:link/00000000-0000-0000-0000-000000000001",
        "arn:aws:oam:us-west-2:210987654321:sink/00000000-0000-0000-0000-000000000001",
    ] {
        assert!(
            crate::resource_projection::reference_owner(relation, &observation, invalid, &home)
                .is_err()
        );
    }
    Ok(())
}

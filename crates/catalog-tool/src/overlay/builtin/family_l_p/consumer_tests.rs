mod marketplace;

use super::overlays;
use crate::{classes::DenyList, endpoints, kind_map, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{
        BindingSource, BindingValue, IdentityPlan, ItemPlan, RuntimeCatalog, TagPlan,
    },
    record::{FieldId, Key},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, fs, path::Path};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn compile_pinned(
    service: &str,
    version: &str,
    operations: &[&str],
    kind: &str,
) -> TestResult<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = tempfile::tempdir()?;
    let relative = format!("models/{service}/service/{version}/{service}-{version}.json");
    let destination = source.path().join(&relative);
    fs::create_dir_all(destination.parent().ok_or("model parent missing")?)?;
    fs::copy(root.join(".local/aws-models").join(relative), &destination)?;
    let policies = [overlays()?
        .into_iter()
        .find(|policy| policy.service() == service)
        .ok_or("pinned service policy missing")?];
    let checked = overlay::check_policies(source.path(), &policies, &DenyList::builtin())?;
    let registry =
        smithy::Registry::parse(&fs::read_to_string(root.join("catalog/field-ids.txt"))?)?;
    let base = smithy::build_catalog(source.path(), &registry, "lp-pinned-regression")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    let endpoints =
        BTreeMap::from([(service.to_owned(), fixture_endpoint(service, &destination)?)]);
    let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let first = operations.first().ok_or("fixture needs an operation")?;
    assert_eq!(
        runtime
            .lookup(service, first)
            .ok_or("compiled operation absent")?
            .kind()
            .as_str(),
        kind
    );
    Ok(bytes)
}

fn sigv4_name(model: &Value) -> TestResult<&str> {
    model
        .get("shapes")
        .and_then(Value::as_object)
        .and_then(|shapes| {
            shapes
                .values()
                .find(|shape| shape.get("type").and_then(Value::as_str) == Some("service"))
        })
        .and_then(|service| service.get("traits"))
        .and_then(Value::as_object)
        .and_then(|traits| traits.get("aws.auth#sigv4"))
        .and_then(|trait_value| trait_value.get("name"))
        .and_then(Value::as_str)
        .ok_or_else(|| "service aws.auth#sigv4.name missing".into())
}

fn fixture_endpoint(service: &str, model_path: &Path) -> TestResult<endpoints::VerifiedEndpoint> {
    let model: Value = serde_json::from_slice(&fs::read(model_path)?)?;
    let name = sigv4_name(&model)?;
    let url = format!("https://{service}.test");
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":name,"signingRegion":"us-east-1"}]});
    let rules = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},
        "rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":url,"properties":properties}}]});
    let cases =
        serde_json::from_value::<Vec<endpoints::Case>>(json!([{"params":{"Region":"us-east-1"},
        "expect":{"endpoint":{"url":url,"properties":properties}}}]))?;
    let parsed = endpoints::RuleSet::parse(Path::new("lp-regression-endpoint.json"), &rules)?;
    parsed
        .run_cases(&cases)?
        .verified_endpoint(Some(name))
        .map_err(|failure| format!("fixture endpoint failed: {failure:?}").into())
}

fn field(catalog: &RuntimeCatalog<'_>, service: &str, member: &str) -> TestResult<FieldId> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/field-ids.txt");
    let registry = smithy::Registry::parse(&fs::read_to_string(path)?)?;
    let id = registry
        .id(member)
        .ok_or_else(|| format!("field missing: {member}"))?;
    let plan = catalog
        .plans()
        .iter()
        .find(|plan| plan.service_name() == service)
        .ok_or("service plan missing")?;
    assert_eq!(plan.service().field_name(id)?, member);
    Ok(id)
}

#[test]
fn given_pinpoint_scalar_names_when_pinned_pair_compiles_then_detail_keeps_root_identity_and_tags()
-> TestResult {
    let bytes = compile_pinned(
        "pinpoint-email",
        "2018-07-26",
        &["ListConfigurationSets", "GetConfigurationSet"],
        "AWS::PinpointEmail::ConfigurationSet",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("pinpoint-email", "ListConfigurationSets")
        .ok_or("list missing")?;
    let detail = runtime
        .lookup("pinpoint-email", "GetConfigurationSet")
        .ok_or("detail missing")?;
    let name = field(&runtime, "pinpoint-email", "ConfigurationSetName")?;
    let tags = field(&runtime, "pinpoint-email", "Tags")?;
    assert_eq!(list.kind(), detail.kind());
    assert_eq!(
        list.identity(),
        &IdentityPlan::Key(vec![Box::<[FieldId]>::default()].into_boxed_slice())
    );
    assert_eq!(detail.items(), &ItemPlan::Root);
    assert_eq!(
        detail.identity(),
        &IdentityPlan::Key(vec![vec![name].into_boxed_slice()].into_boxed_slice())
    );
    assert!(matches!(detail.tags(), Some(TagPlan::List { path, .. }) if path.as_ref() == [tags]));
    assert!(
        matches!(&detail.bindings().first().ok_or("name binding missing")?.source,
        BindingSource::Operation { path, .. } if path.is_empty())
    );
    Ok(())
}

#[test]
fn given_license_summary_when_detail_compiles_then_arn_identity_and_tag_snapshot_share_kind()
-> TestResult {
    let bytes = compile_pinned(
        "license-manager",
        "2018-08-01",
        &["ListLicenseConfigurations", "GetLicenseConfiguration"],
        "AWS::LicenseManager::LicenseConfiguration",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("license-manager", "ListLicenseConfigurations")
        .ok_or("list missing")?;
    let detail = runtime
        .lookup("license-manager", "GetLicenseConfiguration")
        .ok_or("detail missing")?;
    let arn = field(&runtime, "license-manager", "LicenseConfigurationArn")?;
    let tags = field(&runtime, "license-manager", "Tags")?;
    assert_eq!(list.kind(), detail.kind());
    assert_eq!(
        list.identity(),
        &IdentityPlan::Arn(vec![arn].into_boxed_slice())
    );
    assert_eq!(list.identity(), detail.identity());
    assert_eq!(detail.items(), &ItemPlan::Root);
    assert!(matches!(detail.tags(), Some(TagPlan::List { path, .. }) if path.as_ref() == [tags]));
    assert_eq!(
        detail
            .bindings()
            .first()
            .ok_or("ARN binding missing")?
            .path
            .as_ref(),
        [arn]
    );
    assert!(
        matches!(&detail.bindings().first().ok_or("ARN binding missing")?.source,
        BindingSource::Operation { path, .. } if path.as_ref() == [arn])
    );
    Ok(())
}

#[test]
fn given_mixed_search_engines_when_pinned_opensearch_list_compiles_then_request_retains_all_engines()
-> TestResult {
    let bytes = compile_pinned(
        "opensearch",
        "2021-01-01",
        &["ListDomainNames"],
        "AWS::OpenSearchService::Domain",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = runtime
        .lookup("opensearch", "ListDomainNames")
        .ok_or("list missing")?;
    assert_eq!(plan.bindings(), []);
    let name = vec![field(&runtime, "opensearch", "DomainName")?].into_boxed_slice();
    assert_eq!(
        plan.identity(),
        &IdentityPlan::Key(vec![name].into_boxed_slice())
    );
    Ok(())
}

#[test]
fn given_firewall_policy_versions_when_compiled_then_each_lists_its_own_kind() -> TestResult {
    let service = "network-firewall";
    let list_v2 = "ListFirewallPoliciesV2";
    let bytes = compile_pinned(
        service,
        "2020-11-12",
        &[list_v2],
        "AWS::ApiOnly::NetworkFirewallPolicyV2",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let classic = runtime
        .lookup(service, "ListFirewallPolicies")
        .ok_or("classic policy listing missing")?;
    let next_gen = runtime
        .lookup(service, list_v2)
        .ok_or("V2 listing missing")?;
    let items = field(&runtime, service, "FirewallPoliciesV2")?;
    let arn = field(&runtime, service, "Arn")?;
    let next_token = field(&runtime, service, "NextToken")?;

    assert_eq!(
        classic.kind().as_str(),
        "AWS::NetworkFirewall::FirewallPolicy"
    );
    assert_eq!(
        next_gen.items(),
        &ItemPlan::Path(vec![items].into_boxed_slice())
    );
    assert_eq!(
        next_gen.identity(),
        &IdentityPlan::Arn(vec![arn].into_boxed_slice())
    );
    let [token] = next_gen.pagination().tokens.as_ref() else {
        return Err("V2 policy listing must have one pagination token".into());
    };
    assert_eq!(token.request_path.as_ref(), &[next_token]);
    assert_eq!(token.response_path.as_ref(), &[next_token]);
    Ok(())
}

#[test]
fn given_neptune_cluster_discovery_when_compiled_then_engine_filter_is_structured_and_endpoints_require_discovered_cluster()
-> TestResult {
    let bytes = compile_pinned(
        "neptune",
        "2014-10-31",
        &["DescribeDBClusters", "DescribeDBClusterEndpoints"],
        "AWS::Neptune::DBCluster",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let clusters = runtime
        .lookup("neptune", "DescribeDBClusters")
        .ok_or("clusters missing")?;
    let filters = field(&runtime, "neptune", "Filters")?;
    let name = field(&runtime, "neptune", "Name")?;
    let values = field(&runtime, "neptune", "Values")?;
    let filter = clusters
        .bindings()
        .iter()
        .find(|binding| binding.path.as_ref() == [filters])
        .ok_or("engine filter absent")?;
    let BindingSource::Fixed(BindingValue::List(entries)) = &filter.source else {
        return Err("Filters is not a modeled structure list".into());
    };
    let [BindingValue::Object(members)] = entries.as_ref() else {
        return Err("exactly one engine filter required".into());
    };
    assert_eq!(
        members.iter().cloned().collect::<BTreeMap<_, _>>(),
        BTreeMap::from([
            (Key::Field(name), BindingValue::String("engine".to_owned())),
            (
                Key::Field(values),
                BindingValue::Strings(vec!["neptune".to_owned()].into_boxed_slice())
            ),
        ])
    );
    let endpoints = runtime
        .lookup("neptune", "DescribeDBClusterEndpoints")
        .ok_or("endpoints missing")?;
    let cluster_id = field(&runtime, "neptune", "DBClusterIdentifier")?;
    let binding = endpoints
        .bindings()
        .iter()
        .find(|binding| binding.path.as_ref() == [cluster_id])
        .ok_or("endpoint parent binding absent")?;
    assert_eq!(
        binding.source,
        BindingSource::Operation {
            service: "neptune".into(),
            operation: "DescribeDBClusters".into(),
            path: vec![cluster_id].into_boxed_slice(),
        }
    );
    Ok(())
}

use crate::overlay::FixedValue;
use crate::{endpoints, kind_map, names, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{BindingSource, RuntimeCatalog},
    inventory::{Region, RegionId},
};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n.fixed#Service":{"type":"service","version":"1","operations":[{"target":"n.fixed#ListClusters"}],"traits":{"aws.api#service":{"sdkId":"Fixed","endpointPrefix":"fixed","arnNamespace":"fixed"},"aws.auth#sigv4":{"name":"fixed"},"aws.protocols#awsQuery":{}}},
"n.fixed#ListClusters":{"type":"operation","input":{"target":"n.fixed#Input"},"output":{"target":"n.fixed#Output"},"traits":{"smithy.api#http":{"method":"POST","uri":"/clusters"}}},
"n.fixed#Input":{"type":"structure","members":{"Filters":{"target":"n.fixed#Filters"}}},
"n.fixed#Filters":{"type":"list","member":{"target":"n.fixed#Filter","traits":{"smithy.api#xmlName":"Filter"}}},
"n.fixed#Filter":{"type":"structure","members":{"Name":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},"Values":{"target":"n.fixed#Values","traits":{"smithy.api#required":{}}}}},
"n.fixed#Values":{"type":"list","member":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"Value"}}},
"n.fixed#Output":{"type":"structure","members":{"Items":{"target":"n.fixed#Items"}}},
"n.fixed#Items":{"type":"list","member":{"target":"n.fixed#Cluster"}},
"n.fixed#Cluster":{"type":"structure","members":{"Id":{"target":"smithy.api#String"}}}
}}"#;

const KINDS: kind_map::MappingSource<'static> = kind_map::MappingSource {
    version: 1,
    reviewed: "2026-11-15",
    reviewer: "Fixed-input routing fixture",
    default_unmapped_reason: None,
    cfn: &[],
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    bootstraps: &[],
    api_only: &[kind_map::ApiOnlyMapping {
        kind: "AWS::ApiOnly::FixedCluster",
        reason: "Synthetic routing fixture",
    }],
    operations: &[kind_map::OperationMapping {
        service: "fixed",
        operation: "ListClusters",
        kind: "AWS::ApiOnly::FixedCluster",
    }],
};

fn filters() -> Result<FixedValue, overlay::NameError> {
    Ok(FixedValue::list([FixedValue::structure([
        ("Name", FixedValue::String("engine".into())),
        ("Values", FixedValue::Strings(vec!["neptune".to_owned()])),
    ])?]))
}

fn exception_endpoint() -> Result<endpoints::VerifiedEndpoint, Box<dyn std::error::Error>> {
    let document = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[
        {"type":"endpoint","conditions":[{"fn":"stringEquals","argv":[{"ref":"Region"},"eu-west-1"]}],"endpoint":{"url":"https://fixed-fips.eu-west-1.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"fixed","signingRegion":"eu-west-1"}]}}},
        {"type":"endpoint","conditions":[],"endpoint":{"url":"https://fixed.{Region}.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"fixed","signingRegion":"{Region}"}]}}}
    ]});
    let rules = endpoints::RuleSet::parse(Path::new("fixed-exception-endpoint.json"), &document)?;
    let cases: Vec<endpoints::Case> = serde_json::from_value(json!([
        {"params":{"Region":"us-west-2"},"expect":{"endpoint":{"url":"https://fixed.us-west-2.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"fixed","signingRegion":"us-west-2"}]}}}},
        {"params":{"Region":"eu-west-1"},"expect":{"endpoint":{"url":"https://fixed-fips.eu-west-1.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"fixed","signingRegion":"eu-west-1"}]}}}}
    ]))?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some("fixed"))
        .map_err(|error| format!("fixed-exception endpoint failed: {error:?}").into())
}

fn compiled() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let model = directory.path().join("models/fixed/service/2020-01-01");
    std::fs::create_dir_all(&model)?;
    std::fs::write(model.join("model.json"), MODEL)?;
    let mut policy = overlay::OperationOverlay::default();
    policy.class = Some(overlay::OverlayClass::Enumerate);
    policy.scope = Some(overlay::Scope::Region);
    policy.items = Some(overlay::ItemSelector::parse("Items")?);
    policy.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        "Id",
    )?]));
    policy.paginator = Some(overlay::Paginator::None);
    policy
        .fixed
        .insert(overlay::MemberPath::new("Filters")?, filters()?);
    let policies = [overlay::ServiceOverlay::new(
        "fixed",
        vec![("ListClusters", policy)],
    )?];
    let checked = overlay::check_policies(
        directory.path(),
        &policies,
        &crate::classes::DenyList::builtin(),
    )?;
    let registry = smithy::Registry::parse("Filters\nId\nItems\nName\nValues\n")?;
    let base = smithy::build_catalog(directory.path(), &registry, "fixed-routing-fixture")?;
    let kinds = KINDS.compile(&names::Exceptions::none())?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &BTreeMap::from([("fixed".to_owned(), exception_endpoint()?)]),
    )?)
}

fn resolved(
    catalog: &RuntimeCatalog<'_>,
    region: &str,
) -> Result<(String, String), Box<dyn std::error::Error>> {
    let plan = catalog
        .lookup("fixed", "ListClusters")
        .ok_or("missing plan")?;
    let parsed_region = RegionId::parse(region)?;
    let endpoint = plan.endpoint(&parsed_region, &Region::Regional(parsed_region.clone()))?;
    Ok((endpoint.url, endpoint.signing_region))
}

#[test]
fn given_fixed_input_with_regional_exception_when_resolved_then_only_its_region_is_overridden()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("fixed", "ListClusters")
        .ok_or("missing plan")?;
    assert!(
        plan.bindings()
            .iter()
            .any(|binding| matches!(binding.source, BindingSource::Fixed(_))),
        "fixed Filters literal was not compiled into the plan"
    );
    assert_eq!(
        resolved(&catalog, "eu-west-1")?,
        (
            "https://fixed-fips.eu-west-1.test".to_owned(),
            "eu-west-1".to_owned(),
        )
    );
    assert_eq!(
        resolved(&catalog, "us-west-2")?,
        (
            "https://fixed.us-west-2.test".to_owned(),
            "us-west-2".to_owned(),
        )
    );
    assert_eq!(
        resolved(&catalog, "eu-west-2")?,
        (
            "https://fixed.eu-west-2.test".to_owned(),
            "eu-west-2".to_owned(),
        )
    );
    Ok(())
}

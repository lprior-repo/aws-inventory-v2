use std::{collections::BTreeMap, path::Path};

use anyhow::{Context, Result, ensure};
use catalog_tool::{endpoints, kind_map, names, overlay, runtime_catalog, smithy};
use inventory_core::catalog::runtime::{ExecutionIndex, RuntimeCatalog};
use serde_json::json;

use super::REGION;

#[path = "catalog/parallel.rs"]
mod parallel;

pub(super) const KIND: &str = "AWS::ApiOnly::FleetFixtureItem";
const FIELDS: &str = "Account\nItemId\nItems\nNextToken\nRegionName\nRegions\nValue\n";

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n.fleet#Service":{"type":"service","version":"2026-01-01","operations":[{"target":"n.fleet#GetCallerIdentity"},{"target":"n.fleet#DescribeRegions"},{"target":"n.fleet#ListItems"}],"traits":{"aws.api#service":{"sdkId":"FleetFixture","endpointPrefix":"fleetfixture","arnNamespace":"fleetfixture"},"aws.auth#sigv4":{"name":"fleetfixture"},"aws.protocols#restJson1":{}}},
"n.fleet#GetCallerIdentity":{"type":"operation","output":{"target":"n.fleet#IdentityOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/identity"}}},
"n.fleet#IdentityOutput":{"type":"structure","members":{"Account":{"target":"smithy.api#String"}}},
"n.fleet#DescribeRegions":{"type":"operation","output":{"target":"n.fleet#RegionsOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/regions"}}},
"n.fleet#RegionsOutput":{"type":"structure","members":{"Regions":{"target":"n.fleet#RegionList"}}},
"n.fleet#RegionList":{"type":"list","member":{"target":"n.fleet#Region"}},
"n.fleet#Region":{"type":"structure","members":{"RegionName":{"target":"smithy.api#String"}}},
"n.fleet#ListItems":{"type":"operation","input":{"target":"n.fleet#ListInput"},"output":{"target":"n.fleet#ListOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/items"},"smithy.api#paginated":{"inputToken":"NextToken","outputToken":"NextToken","items":"Items"}}},
"n.fleet#ListInput":{"type":"structure","members":{"NextToken":{"target":"smithy.api#String","traits":{"smithy.api#httpQuery":"cursor"}}}},
"n.fleet#ListOutput":{"type":"structure","members":{"Items":{"target":"n.fleet#Items"},"NextToken":{"target":"smithy.api#String"}}},
"n.fleet#Items":{"type":"list","member":{"target":"n.fleet#Item"}},
"n.fleet#Item":{"type":"structure","members":{"ItemId":{"target":"smithy.api#String"},"Value":{"target":"smithy.api#String"}}}
}}"#;

pub(super) fn build(directory: &Path) -> Result<Vec<u8>> {
    build_roots(directory, 1)
}

pub(super) fn build_roots(directory: &Path, roots: u16) -> Result<Vec<u8>> {
    ensure!((1..=64).contains(&roots), "fixture root bound");
    let models = directory.join("models/fleetfixture/service/2026-01-01");
    std::fs::create_dir_all(&models)?;
    let extra_names = parallel::names(roots);
    std::fs::write(models.join("model.json"), parallel::model(&extra_names)?)?;
    let checked = overlay::check_policies(
        directory,
        &[parallel::policy(&extra_names)?],
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let fields = smithy::Registry::parse(FIELDS)?;
    let base = smithy::build_catalog(directory, &fields, "fleet-cli-e2e")?;
    let mappings = parallel::mappings(&extra_names);
    let source = kind_map::MappingSource {
        operations: &mappings,
        ..KINDS
    };
    let kinds = source.compile(&names::Exceptions::none())?;
    let endpoints = BTreeMap::from([("fleetfixture".to_owned(), endpoint()?)]);
    let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let selected = catalog.select_services(&selectors(roots))?;
    let index = ExecutionIndex::build(&selected)?;
    ensure!(
        !index.requires_region_discovery(),
        "fixture must contain only global enumeration roots"
    );
    selected
        .lookup("fleetfixture", "GetCallerIdentity")
        .context("identity bootstrap missing")?;
    Ok(bytes)
}

pub(super) fn selectors(roots: u16) -> Vec<String> {
    std::iter::once("fleetfixture:ListItems".to_owned())
        .chain(
            parallel::names(roots)
                .into_iter()
                .map(|name| format!("fleetfixture:{name}")),
        )
        .collect()
}

pub(super) fn field(name: &str) -> Result<inventory_core::record::FieldId> {
    smithy::Registry::parse(FIELDS)?
        .id(name)
        .with_context(|| format!("fixture field {name}"))
}

fn policy() -> Result<overlay::ServiceOverlay> {
    let operation = |scope, items, identity| -> Result<overlay::OperationOverlay> {
        let mut operation = overlay::OperationOverlay::default();
        operation.class = Some(overlay::OverlayClass::Enumerate);
        operation.scope = Some(scope);
        operation.items = Some(overlay::ItemSelector::parse(items)?);
        operation.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
            identity,
        )?]));
        operation.paginator = Some(overlay::Paginator::None);
        Ok(operation)
    };
    let mut items = operation(overlay::Scope::Account, "Items", "ItemId")?;
    items.paginator = Some(overlay::Paginator::Tokens {
        pairs: vec![overlay::TokenPair::new(
            overlay::MemberPath::new("NextToken")?,
            overlay::MemberPath::new("NextToken")?,
        )],
        truncated: None,
    });
    Ok(overlay::ServiceOverlay::new(
        "fleetfixture",
        vec![
            (
                "GetCallerIdentity",
                operation(overlay::Scope::Account, "$", "Account")?,
            ),
            (
                "DescribeRegions",
                operation(overlay::Scope::Region, "Regions", "RegionName")?,
            ),
            ("ListItems", items),
        ],
    )?)
}

fn endpoint() -> Result<endpoints::VerifiedEndpoint> {
    let endpoint = json!({
        "url":"https://fleetfixture.invalid",
        "properties":{"authSchemes":[{
            "name":"sigv4","signingName":"fleetfixture","signingRegion":REGION
        }]}
    });
    let document = json!({
        "version":"1.0","parameters":{"Region":{"type":"string"}},
        "rules":[{"type":"endpoint","conditions":[],"endpoint":endpoint}]
    });
    let rules = endpoints::RuleSet::parse(Path::new("fleet-endpoint.json"), &document)?;
    let cases = serde_json::from_value::<Vec<endpoints::Case>>(
        json!([{"params":{"Region":REGION},"expect":{"endpoint":endpoint}}]),
    )?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some("fleetfixture"))
        .map_err(|error| anyhow::anyhow!("fixture endpoint rejected: {error:?}"))
}

const KINDS: kind_map::MappingSource<'static> = kind_map::MappingSource {
    version: 1,
    reviewed: "2026-11-28",
    reviewer: "Fleet CLI fixture",
    default_unmapped_reason: None,
    cfn: &[],
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    api_only: &[
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::FleetFixtureAccount",
            reason: "Account identity bootstrap",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::FleetFixtureRegion",
            reason: "Unused regional bootstrap",
        },
        kind_map::ApiOnlyMapping {
            kind: KIND,
            reason: "Account-isolated native pagination fixture",
        },
    ],
    operations: &[
        kind_map::OperationMapping {
            service: "fleetfixture",
            operation: "GetCallerIdentity",
            kind: "AWS::ApiOnly::FleetFixtureAccount",
        },
        kind_map::OperationMapping {
            service: "fleetfixture",
            operation: "DescribeRegions",
            kind: "AWS::ApiOnly::FleetFixtureRegion",
        },
        kind_map::OperationMapping {
            service: "fleetfixture",
            operation: "ListItems",
            kind: KIND,
        },
    ],
    bootstraps: &[
        kind_map::BootstrapMapping::AccountIdentity {
            service: "fleetfixture",
            operation: "GetCallerIdentity",
            account_path: "Account",
        },
        kind_map::BootstrapMapping::RegionDiscovery {
            service: "fleetfixture",
            operation: "DescribeRegions",
            regions_path: "Regions",
            region_name_path: "RegionName",
            opt_in_status_path: None,
        },
    ],
};

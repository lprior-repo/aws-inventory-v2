use catalog_tool::{classes::DenyList, endpoints, kind_map, overlay, runtime_catalog, smithy};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(super) fn cognito_catalog() -> TestResult<Vec<u8>> {
    compile(
        "cognito-identity-provider",
        "cognito-identity-provider",
        "2016-04-18",
        &["ListUserPools", "ListUserPoolClients"],
        |_, _| Ok(()),
    )
}

pub(super) fn apprunner_compare_catalog() -> TestResult<Vec<u8>> {
    compile_services(
        &[
            ("sts", "sts", "2011-06-15", &["GetCallerIdentity"]),
            (
                "apprunner",
                "apprunner",
                "2020-05-15",
                &["ListVpcConnectors", "DescribeVpcConnector"],
            ),
        ],
        |_, _, _| Ok(()),
    )
}

pub(super) fn organizations_account_catalog() -> TestResult<Vec<u8>> {
    compile(
        "organizations",
        "organizations",
        "2016-11-28",
        &["DescribeAccount"],
        |_, plan| {
            plan.class = Some(overlay::OverlayClass::Enumerate);
            plan.defer_reason = None;
            plan.items = Some(overlay::ItemSelector::parse("Account")?);
            plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                "Id",
            )?]));
            plan.scope = Some(overlay::Scope::Account);
            plan.paginator = Some(overlay::Paginator::None);
            plan.bind.insert(
                overlay::MemberPath::new("AccountId")?,
                overlay::Binding::Account,
            );
            Ok(())
        },
    )
}

pub(super) fn resource_groups_tag_catalog() -> TestResult<Vec<u8>> {
    compile(
        "resource-groups",
        "resource-groups",
        "2017-11-27",
        &["ListGroups", "GetTags"],
        |operation, plan| match operation {
            "ListGroups" => {
                plan.class = Some(overlay::OverlayClass::Enumerate);
                plan.defer_reason = None;
                plan.items = Some(overlay::ItemSelector::parse("GroupIdentifiers")?);
                plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                    "GroupArn",
                )?]));
                plan.scope = Some(overlay::Scope::Region);
                Ok(())
            }
            "GetTags" => {
                *plan = overlay::TagEndpoint {
                    parents: vec![overlay::TagEndpointParent {
                        operation: overlay::OperationName::new("ListGroups")?,
                        request: overlay::TagEndpointRequest::Member {
                            input: overlay::MemberPath::new("Arn")?,
                            parent: overlay::MemberPath::new("GroupArn")?,
                        },
                    }],
                    selector: overlay::TagEndpointSelector::Map {
                        path: overlay::MemberPath::new("Tags")?,
                    },
                }
                .operation(overlay::Scope::Region, overlay::Paginator::None)?;
                Ok(())
            }
            _ => Err("unexpected resource-groups test operation".into()),
        },
    )
}

pub(super) fn cognito_outcomes_catalog() -> TestResult<Vec<u8>> {
    let operations = [
        "ListIdentityProviders",
        "ListResourceServers",
        "ListUserPoolClients",
        "ListUserPools",
    ];
    compile(
        "cognito-identity-provider",
        "cognito-identity-provider",
        "2016-04-18",
        &operations,
        |operation, plan| {
            let (items, identity) = match operation {
                "ListIdentityProviders" => ("Providers", "ProviderName"),
                "ListResourceServers" => ("ResourceServers", "Identifier"),
                "ListUserPoolClients" => ("UserPoolClients", "ClientId"),
                "ListUserPools" => ("UserPools", "Id"),
                _ => return Err("unexpected Cognito test operation".into()),
            };
            plan.class = Some(overlay::OverlayClass::Enumerate);
            plan.defer_reason = None;
            plan.items = Some(overlay::ItemSelector::parse(items)?);
            plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                identity,
            )?]));
            plan.scope = Some(overlay::Scope::Region);
            plan.bind.clear();
            plan.fixed.clear();
            if operation != "ListUserPools" {
                plan.fixed.insert(
                    overlay::MemberPath::new("UserPoolId")?,
                    overlay::FixedValue::String("us-east-1_EXAMPLE".to_owned()),
                );
            }
            Ok(())
        },
    )
}

pub(super) fn apigateway_catalog() -> TestResult<Vec<u8>> {
    let operations = ["GetApi", "GetApis"];
    compile(
        "apigatewayv2",
        "apigatewayv2",
        "2018-11-29",
        &operations,
        |operation, plan| match operation {
            "GetApis" => {
                plan.class = Some(overlay::OverlayClass::Enumerate);
                plan.defer_reason = None;
                plan.items = Some(overlay::ItemSelector::parse("Items")?);
                plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
                    "ApiId",
                )?]));
                plan.scope = Some(overlay::Scope::Region);
                plan.fixed.insert(
                    overlay::MemberPath::new("MaxResults")?,
                    overlay::FixedValue::String("20".to_owned()),
                );
                Ok(())
            }
            "GetApi" => configure_api_expansion(plan),
            _ => Err("unexpected API Gateway test operation".into()),
        },
    )
}

fn configure_api_expansion(plan: &mut overlay::OperationOverlay) -> TestResult<()> {
    plan.class = Some(overlay::OverlayClass::Expand);
    plan.defer_reason = None;
    plan.items = Some(overlay::ItemSelector::parse("$")?);
    plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        "ApiId",
    )?]));
    plan.scope = Some(overlay::Scope::Region);
    plan.bind.insert(
        overlay::MemberPath::new("ApiId")?,
        overlay::Binding::From {
            operation: overlay::OperationName::new("GetApis")?,
            path: overlay::MemberPath::new("ApiId")?,
        },
    );
    Ok(())
}

pub(super) fn compile(
    service: &str,
    model_service: &str,
    date: &str,
    operations: &[&str],
    mut customize: impl FnMut(&str, &mut overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<Vec<u8>> {
    compile_services(
        &[(service, model_service, date, operations)],
        |_, operation, plan| customize(operation, plan),
    )
}

pub(super) fn compile_services(
    services: &[(&str, &str, &str, &[&str])],
    customize: impl FnMut(&str, &str, &mut overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<Vec<u8>> {
    let kinds = kind_map::embedded(&fs::read(
        workspace().join("catalog/cloudcontrol-universal.json"),
    )?)?;
    compile_services_with_kinds(services, customize, &kinds)
}

pub(super) fn compile_services_with_kinds(
    services: &[(&str, &str, &str, &[&str])],
    mut customize: impl FnMut(&str, &str, &mut overlay::OperationOverlay) -> TestResult<()>,
    kinds: &kind_map::KindMap,
) -> TestResult<Vec<u8>> {
    let root = workspace();
    let temporary = tempfile::tempdir()?;
    let mut policies = Vec::new();
    let mut endpoints = BTreeMap::new();
    services
        .iter()
        .try_for_each(|&(service, model_service, date, operations)| {
            let model = selected_model(&workspace(), model_service, date, operations)?;
            let directory = temporary
                .path()
                .join(format!("models/{model_service}/service/{date}"));
            fs::create_dir_all(&directory)?;
            fs::write(
                directory.join(format!("{model_service}-{date}.json")),
                serde_json::to_vec(&model)?,
            )?;
            let policy = selected_policy(service, operations, &mut |operation, plan| {
                customize(service, operation, plan)
            })?;
            policies.push(policy);
            endpoints.insert(service.to_owned(), endpoint(service)?);
            Ok::<(), Box<dyn Error>>(())
        })?;
    let checked = overlay::check_policies(temporary.path(), &policies, &DenyList::builtin())?;
    let field_ids = fs::read_to_string(root.join("catalog/field-ids.txt"))?;
    let fields = smithy::Registry::parse(&field_ids)?;
    let base = smithy::build_catalog(temporary.path(), &fields, "sdk-probe-fixture")?;
    Ok(runtime_catalog::augment(
        &base, &checked, kinds, &endpoints,
    )?)
}

fn selected_model(
    root: &Path,
    service: &str,
    date: &str,
    operations: &[&str],
) -> TestResult<Value> {
    let file = root.join(format!(
        ".local/aws-models/models/{service}/service/{date}/{service}-{date}.json"
    ));
    let mut model: Value = serde_json::from_slice(&fs::read(file)?)?;
    let shapes = model
        .get_mut("shapes")
        .and_then(Value::as_object_mut)
        .ok_or("pinned model shapes are missing")?;
    shapes.retain(|name, shape| {
        shape.get("type").and_then(Value::as_str) != Some("operation")
            || name
                .rsplit('#')
                .next()
                .is_some_and(|name| operations.contains(&name))
    });
    let targets = shapes
        .iter()
        .filter(|(_, shape)| shape.get("type").and_then(Value::as_str) == Some("operation"))
        .map(|(name, _)| json!({"target":name}))
        .collect::<Vec<_>>();
    shapes
        .values_mut()
        .filter(|shape| shape.get("type").and_then(Value::as_str) == Some("service"))
        .try_for_each(|service| -> TestResult {
            let object = service
                .as_object_mut()
                .ok_or("pinned service shape is not an object")?;
            object.insert("operations".to_owned(), Value::Array(targets.clone()));
            object.remove("resources");
            Ok(())
        })?;
    Ok(model)
}

fn selected_policy(
    service: &str,
    operations: &[&str],
    customize: &mut impl FnMut(&str, &mut overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<overlay::ServiceOverlay> {
    let policy = overlay::embedded()?
        .into_iter()
        .find(|policy| policy.service() == service)
        .ok_or("embedded service policy is missing")?;
    let selected = operations
        .iter()
        .map(|operation| {
            let name = overlay::OperationName::new(operation)?;
            let mut decision = policy
                .operations()
                .get(&name)
                .ok_or("embedded operation policy is missing")?
                .clone();
            customize(operation, &mut decision)?;
            Ok((*operation, decision))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(overlay::ServiceOverlay::new(service, selected)?)
}

fn endpoint(service: &str) -> TestResult<endpoints::VerifiedEndpoint> {
    let signing_name = match service {
        "cognito-identity-provider" => "cognito-idp",
        "apigatewayv2" => "apigateway",
        "app-mesh" => "appmesh",
        _ => service,
    };
    let properties = json!({"authSchemes":[{"name":"sigv4","signingName":signing_name,"signingRegion":"us-east-1"}]});
    let document = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://fixture.example.test","properties":properties}}]});
    let rules = endpoints::RuleSet::parse(Path::new("sdk-probe-endpoint.json"), &document)?;
    let cases: Vec<endpoints::Case> = serde_json::from_value(
        json!([{"params":{"Region":"us-east-1"},"expect":{"endpoint":{"url":"https://fixture.example.test","properties":properties}}}]),
    )?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some(service))
        .map_err(|error| format!("fixture endpoint evidence failed: {error:?}").into())
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

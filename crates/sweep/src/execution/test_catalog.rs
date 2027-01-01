use catalog_tool::{classes::DenyList, endpoints, kind_map, overlay, runtime_catalog, smithy};
use std::{collections::BTreeMap, path::Path};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(crate) fn compile(
    service: &str,
    date: &str,
    operations: &[&str],
    resolved: Option<endpoints::VerifiedEndpoint>,
    mut customize: impl FnMut(&str, &mut overlay::OperationOverlay) -> TestResult<()>,
) -> TestResult<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    crate::pinned_model::install(&directory.path().join("models"), service, date, operations)?;
    let fields = smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let base = smithy::build_catalog(directory.path(), &fields, "ownership-regression")?;
    let embedded = overlay::embedded()?
        .into_iter()
        .find(|policy| policy.service() == service)
        .ok_or("embedded policy absent")?;
    let mut selected = Vec::new();
    for operation in operations {
        let key = overlay::OperationName::new(operation)?;
        let mut policy = embedded
            .operations()
            .get(&key)
            .ok_or("operation absent")?
            .clone();
        customize(operation, &mut policy)?;
        selected.push((*operation, policy));
    }
    let policies = [overlay::ServiceOverlay::new(service, selected)?];
    let checked = overlay::check_policies(directory.path(), &policies, &DenyList::builtin())?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    let inner_resolved = match resolved {
        Some(endpoint) => endpoint,
        None => endpoint(service)?,
    };
    let endpoints = BTreeMap::from([(service.to_owned(), inner_resolved)]);
    Ok(runtime_catalog::augment(
        &base, &checked, &kinds, &endpoints,
    )?)
}

pub(crate) fn compile_services(services: &[(&str, &str, &[&str])]) -> TestResult<Vec<u8>> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("source");
    let embedded = overlay::embedded()?;
    let policies = services
        .iter()
        .map(|(service, date, operations)| {
            crate::pinned_model::install(&source.join("models"), service, date, operations)?;
            let policy = embedded
                .iter()
                .find(|policy| policy.service() == *service)
                .ok_or("production service absent")?;
            let selected = operations
                .iter()
                .map(|operation| {
                    let key = overlay::OperationName::new(operation)?;
                    Ok((
                        *operation,
                        policy
                            .operations()
                            .get(&key)
                            .ok_or("production operation absent")?
                            .clone(),
                    ))
                })
                .collect::<TestResult<Vec<_>>>()?;
            Ok(overlay::ServiceOverlay::new(service, selected)?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let checked = overlay::check_policies(&source, &policies, &DenyList::builtin())?;
    let fields = smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let base = smithy::build_catalog(&source, &fields, "a1da0bc9d6861a87acff780146319b8a05e48b59")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &endpoints::verified_endpoints(&source)?,
    )?)
}

fn endpoint(service: &str) -> TestResult<endpoints::VerifiedEndpoint> {
    use serde_json::json;
    let auth = json!({"authSchemes":[{
        "name":"sigv4", "signingName":service, "signingRegion":"us-west-2"
    }]});
    let document = json!({"version":"1.0", "parameters":{"Region":{"type":"string"}},
    "rules":[
        {"type":"endpoint", "conditions":[{"fn":"isSet","argv":[{"ref":"Region"}]}],
         "endpoint":{"url":"https://regional.example.test", "properties":auth}},
        {"type":"endpoint", "conditions":[],
         "endpoint":{"url":"https://global.example.test", "properties":auth}}
    ]});
    let rules = endpoints::RuleSet::parse(Path::new("ownership-endpoints.json"), &document)?;
    let cases: Vec<endpoints::Case> = serde_json::from_value(json!([
        {"params":{"Region":"us-east-1"}, "expect":{"endpoint":{
            "url":"https://regional.example.test", "properties":auth}}},
        {"params":{"Region":"us-west-2"}, "expect":{"endpoint":{
            "url":"https://regional.example.test", "properties":auth}}},
        {"params":{}, "expect":{"endpoint":{
            "url":"https://global.example.test", "properties":auth}}}
    ]))?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some(service))
        .map_err(|error| format!("endpoint evidence failed: {error:?}").into())
}

pub(super) fn loopback_endpoint(
    signing_name: &str,
    address: std::net::SocketAddr,
) -> TestResult<endpoints::VerifiedEndpoint> {
    use serde_json::json;
    let url = format!("http://{address}/{{Region}}");
    let global = format!("http://{address}/global");
    let auth = |region| {
        json!({"authSchemes":[{
            "name":"sigv4", "signingName":signing_name, "signingRegion":region
        }]})
    };
    let document = json!({"version":"1.0", "parameters":{"Region":{"type":"string"}},
    "rules":[
        {"type":"endpoint", "conditions":[{"fn":"isSet","argv":[{"ref":"Region"}]}],
         "endpoint":{"url":url, "properties":auth("{Region}")}},
        {"type":"endpoint", "conditions":[],
         "endpoint":{"url":global, "properties":auth("us-east-1")}}
    ]});
    let rules = endpoints::RuleSet::parse(Path::new("loopback-endpoints.json"), &document)?;
    let cases: Vec<endpoints::Case> = serde_json::from_value(json!([
        {"params":{"Region":"us-east-1"}, "expect":{"endpoint":{
            "url":format!("http://{address}/us-east-1"), "properties":auth("us-east-1")}}},
        {"params":{"Region":"us-west-2"}, "expect":{"endpoint":{
            "url":format!("http://{address}/us-west-2"), "properties":auth("us-west-2")}}},
        {"params":{}, "expect":{"endpoint":{"url":global, "properties":auth("us-east-1")}}}
    ]))?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some(signing_name))
        .map_err(|error| format!("loopback endpoint evidence failed: {error:?}").into())
}

use anyhow::{Context, Result};
use catalog_tool::{kind_map, overlay};
use serde_json::{Value, json};

pub(super) fn names(roots: u16) -> Vec<String> {
    (1..roots)
        .map(|root| format!("ListItems{root:02}"))
        .collect()
}

pub(super) fn model(names: &[String]) -> Result<Vec<u8>> {
    let mut model: Value = serde_json::from_str(super::MODEL)?;
    let shapes = model
        .get_mut("shapes")
        .and_then(Value::as_object_mut)
        .context("fixture shapes")?;
    let template = shapes
        .get("n.fleet#ListItems")
        .context("fixture item operation")?
        .clone();
    for (index, name) in names.iter().enumerate() {
        let mut operation = template.clone();
        let uri = operation
            .pointer_mut("/traits/smithy.api#http/uri")
            .context("fixture operation URI")?;
        *uri = Value::String(format!(
            "/items/{}",
            index.checked_add(1).context("root overflow")?
        ));
        shapes.insert(format!("n.fleet#{name}"), operation);
    }
    let operations = shapes
        .get_mut("n.fleet#Service")
        .and_then(|service| service.get_mut("operations"))
        .and_then(Value::as_array_mut)
        .context("fixture service operations")?;
    operations.extend(
        names
            .iter()
            .map(|name| json!({"target":format!("n.fleet#{name}")})),
    );
    Ok(serde_json::to_vec(&model)?)
}

pub(super) fn policy(names: &[String]) -> Result<overlay::ServiceOverlay> {
    let base = super::policy()?;
    let item = base
        .operations()
        .get("ListItems")
        .context("fixture item policy")?;
    let operations = base
        .operations()
        .iter()
        .map(|(name, policy)| (name.as_str(), policy.clone()))
        .chain(names.iter().map(|name| (name.as_str(), item.clone())))
        .collect();
    Ok(overlay::ServiceOverlay::new("fleetfixture", operations)?)
}

pub(super) fn mappings(names: &[String]) -> Vec<kind_map::OperationMapping<'_>> {
    super::KINDS
        .operations
        .iter()
        .copied()
        .chain(names.iter().map(|name| kind_map::OperationMapping {
            service: "fleetfixture",
            operation: name,
            kind: super::KIND,
        }))
        .collect()
}

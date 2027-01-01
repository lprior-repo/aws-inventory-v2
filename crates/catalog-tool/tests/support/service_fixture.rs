use catalog_tool::smithy;
use serde_json::{Map, Value};
use std::{collections::BTreeSet, fs};

pub fn compile_service(
    fixture: &Value,
    service_id: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let shapes = fixture["shapes"].as_object().ok_or("fixture shapes")?;
    let selected = reachable_shapes(shapes, service_id);
    let registry = fixture_registry(&selected)?;
    let service_name = service_id.rsplit('#').next().ok_or("service name")?;
    let root = tempfile::tempdir()?;
    let model_dir = root
        .path()
        .join("models")
        .join(service_name.replace('.', "-"));
    fs::create_dir_all(&model_dir)?;
    let model = serde_json::json!({ "shapes": selected });
    fs::write(model_dir.join("model.json"), serde_json::to_vec(&model)?)?;
    smithy::build_catalog(root.path(), &registry, "response-fixture")
        .map_err(|error| format!("compile {service_id}: {error}").into())
}

fn fixture_registry(
    shapes: &Map<String, Value>,
) -> Result<smithy::Registry, Box<dyn std::error::Error>> {
    let names: BTreeSet<String> = shapes
        .values()
        .filter_map(|shape| shape.get("members").and_then(Value::as_object))
        .flat_map(|members| members.keys().cloned())
        .collect();
    let mut text = names.into_iter().collect::<Vec<_>>().join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    smithy::Registry::parse(&text)
        .map_err(|error| format!("fixture field registry: {error}").into())
}

fn reachable_shapes(shapes: &Map<String, Value>, service_id: &str) -> Map<String, Value> {
    let mut selected = Map::new();
    let mut pending = vec![service_id.to_owned()];
    while let Some(id) = pending.pop() {
        if selected.contains_key(&id) {
            continue;
        }
        if let Some(shape) = shapes.get(&id) {
            collect_targets(shape, &mut pending);
            selected.insert(id, shape.clone());
        }
    }
    selected
}

fn collect_targets(root: &Value, pending: &mut Vec<String>) {
    let mut values = vec![root];
    while let Some(value) = values.pop() {
        match value {
            Value::Object(object) => object.iter().for_each(|(name, matched_value)| {
                if name == "target" {
                    if let Some(target) = matched_value.as_str() {
                        pending.push(target.to_owned());
                    }
                } else {
                    values.push(matched_value);
                }
            }),
            Value::Array(array) => array
                .iter()
                .for_each(|matched_value| values.push(matched_value)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
}

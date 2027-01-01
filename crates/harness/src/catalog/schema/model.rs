use serde_json::Value;

use crate::HarnessError;
use crate::catalog::schema::target;

pub fn empty_model_valid(schema: &Value) -> Result<bool, HarnessError> {
    empty_valid(schema, schema, 0, &mut 16384)
}

fn empty_valid(
    node: &Value,
    root: &Value,
    current_depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    if current_depth >= 32 || *remaining == 0 {
        return Err(HarnessError::invalid(
            "list model exceeds schema traversal budget",
        ));
    }
    *remaining = remaining.saturating_sub(1);
    let depth = current_depth.saturating_add(1);

    match node {
        Value::Bool(value) => return Ok(*value),
        Value::Object(_) => {}
        Value::Null | Value::Number(_) | Value::String(_) | Value::Array(_) => return Ok(true),
    }
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        return resolve(reference, root)
            .and_then(|resolved| empty_valid(resolved, root, depth, remaining));
    }
    if !type_allows_empty(node) || !scalar_allows_empty(node) {
        return Ok(false);
    }
    if !combinators_allow_empty(node, root, depth, remaining)?
        || !conditional_allows_empty(node, root, depth, remaining)?
    {
        return Ok(false);
    }
    Ok(true)
}

fn resolve<'a>(reference: &str, root: &'a Value) -> Result<&'a Value, HarnessError> {
    if !reference.starts_with("#/") {
        return Err(HarnessError::invalid(
            "external schema reference cannot establish a local mapping",
        ));
    }
    target(root, reference)
}

fn type_allows_empty(node: &Value) -> bool {
    match node.get("type") {
        Some(declared) => accepts_object(declared),
        None => true,
    }
}

fn accepts_object(declared: &Value) -> bool {
    match declared {
        Value::String(value) => value == "object",
        Value::Array(values) => values.iter().any(|value| value.as_str() == Some("object")),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => true,
    }
}

fn scalar_allows_empty(node: &Value) -> bool {
    enum_allows_empty(node)
        && const_allows_empty(node)
        && required_allows_empty(node)
        && !node
            .get("minProperties")
            .and_then(Value::as_u64)
            .is_some_and(|minimum| minimum > 0)
}

fn enum_allows_empty(node: &Value) -> bool {
    match node.get("enum").and_then(Value::as_array) {
        Some(values) => values.contains(&Value::Object(serde_json::Map::new())),
        None => true,
    }
}

fn const_allows_empty(node: &Value) -> bool {
    match node.get("const") {
        Some(constant) => *constant == Value::Object(serde_json::Map::new()),
        None => true,
    }
}

fn required_allows_empty(node: &Value) -> bool {
    match node.get("required").and_then(Value::as_array) {
        Some(required) => required.is_empty(),
        None => true,
    }
}

fn combinators_allow_empty(
    node: &Value,
    root: &Value,
    depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    if !all_of_valid(node, root, depth, remaining)?
        || !any_of_valid(node, root, depth, remaining)?
        || !one_of_valid(node, root, depth, remaining)?
    {
        return Ok(false);
    }
    if let Some(negated) = node.get("not")
        && empty_valid(negated, root, depth, remaining)?
    {
        return Ok(false);
    }
    Ok(true)
}

fn all_of_valid(
    node: &Value,
    root: &Value,
    depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    let Some(branches) = node.get("allOf").and_then(Value::as_array) else {
        return Ok(true);
    };
    for branch in branches {
        if !empty_valid(branch, root, depth, remaining)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn any_of_valid(
    node: &Value,
    root: &Value,
    depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    let Some(branches) = node.get("anyOf").and_then(Value::as_array) else {
        return Ok(true);
    };
    let mut matched = false;
    for branch in branches {
        matched = matched || empty_valid(branch, root, depth, remaining)?;
    }
    Ok(matched)
}

fn one_of_valid(
    node: &Value,
    root: &Value,
    depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    let Some(branches) = node.get("oneOf").and_then(Value::as_array) else {
        return Ok(true);
    };
    let mut matched = 0_usize;
    for branch in branches {
        if empty_valid(branch, root, depth, remaining)? {
            matched = matched.saturating_add(1);
        }
    }
    Ok(matched == 1)
}

fn conditional_allows_empty(
    node: &Value,
    root: &Value,
    depth: usize,
    remaining: &mut usize,
) -> Result<bool, HarnessError> {
    let Some(condition) = node.get("if") else {
        return Ok(true);
    };
    let selected = if empty_valid(condition, root, depth, remaining)? {
        node.get("then")
    } else {
        node.get("else")
    };
    match selected {
        Some(branch) => empty_valid(branch, root, depth, remaining),
        None => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recursive_empty_model_is_rejected() {
        let schema = serde_json::json!({"$ref":"#/definitions/loop","definitions":{"loop":{"$ref":"#/definitions/loop"}}});
        assert!(empty_model_valid(&schema).is_err());
    }
}

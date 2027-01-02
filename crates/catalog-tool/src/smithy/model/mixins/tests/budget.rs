#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn resolver_enforces_step_limit_on_a_real_mixin_edge() -> TestResult {
    let source = r#"{"shapes":{"n#Base":{"type":"structure","traits":{"smithy.api#mixin":{}}},"n#Input":{"type":"structure","mixins":[{"target":"n#Base"}]}}}"#;
    let model = parse(source)?;
    let mut resolved = BTreeMap::new();
    let mut steps = MAX_MIXIN_STEPS - 1;
    let mut bytes = 0;
    let result = resolve("n#Input", &model, &mut resolved, &mut steps, &mut bytes);
    assert_eq!(
        result.err().map(|error| error.to_string()).as_deref(),
        Some("mixin traversal exceeds 1000000 steps")
    );
    assert_eq!(steps, MAX_MIXIN_STEPS);
    Ok(())
}

#[test]
fn expansion_stops_at_estimated_inherited_byte_budget() -> TestResult {
    let model = fibonacci_mixin_graph(32)?;
    assert_eq!(
        expand(model)
            .err()
            .map(|error| error.to_string())
            .as_deref(),
        Some("mixin expansion exceeds 268435456 bytes")
    );
    Ok(())
}

fn fibonacci_mixin_graph(levels: usize) -> TestResult<ModelFile> {
    let mut shapes = serde_json::Map::new();
    let payload = "x".repeat(1024);
    for level in 0..levels {
        let mut shape = serde_json::json!({"type":"structure","traits":{"smithy.api#mixin":{}},"members":{"value":{"target":"smithy.api#String","traits":{"smithy.api#default":payload.clone()}}}});
        if let Some(obj) = shape.as_object_mut() {
            add_mixin_references(obj, level);
        }
        shapes.insert(format!("n#M{level:02}"), shape);
    }
    Ok(parse(&serde_json::json!({"shapes":shapes}).to_string())?)
}

fn add_mixin_references(object: &mut serde_json::Map<String, serde_json::Value>, level: usize) {
    if level == 1 {
        object.insert("mixins".to_owned(), serde_json::json!([{"target":"n#M00"}]));
        return;
    }
    if level > 1 {
        let level1 = level.saturating_sub(1);
        let level2 = level.saturating_sub(2);
        object.insert("mixins".to_owned(), serde_json::json!([{"target":format!("n#M{:02}", level1)},{"target":format!("n#M{:02}", level2)}]));
    }
}

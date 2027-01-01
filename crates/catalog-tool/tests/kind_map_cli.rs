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

use catalog_tool::{
    classes::DenyList,
    overlay::{OperationName, ServiceOverlay, generate::Generator},
};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n#Service":{"type":"service","version":"2026-01-01","operations":[{"target":"n#ListWidgets"}],"traits":{
"aws.api#service":{"sdkId":"Example Service","cloudFormationName":"Example"},"aws.auth#sigv4":{"name":"example"},
"smithy.rules#endpointRuleSet":{"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://example.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"example","signingRegion":"us-east-1"}]}}}]},
"smithy.rules#endpointTests":{"testCases":[{"params":{"Region":"us-east-1"},"expect":{"endpoint":{"url":"https://example.test","properties":{"authSchemes":[{"name":"sigv4","signingName":"example","signingRegion":"us-east-1"}]}}}}]}}},
"n#ListWidgets":{"type":"operation","input":{"target":"n#Input"},"output":{"target":"n#Output"}},
"n#Input":{"type":"structure","members":{}},
"n#Output":{"type":"structure","members":{"Widgets":{"target":"n#Widgets"}}},
"n#Widgets":{"type":"list","member":{"target":"n#Widget"}},
"n#Widget":{"type":"structure","members":{"Arn":{"target":"smithy.api#String"},"Name":{"target":"smithy.api#String"}}}
}}"#;

fn given_root() -> Result<tempfile::TempDir> {
    let root = tempfile::tempdir()?;
    let model = root.path().join("models/example/service/2026-01-01");
    let overlay = root.path().join("catalog/overlay");
    fs::create_dir_all(&model)?;
    fs::create_dir_all(&overlay)?;
    fs::write(model.join("model.json"), MODEL)?;
    fs::write(overlay.join("generated.services"), "example\n")?;
    fs::write(
        root.path().join("catalog/cloudcontrol-universal.json"),
        include_bytes!("../../../catalog/cloudcontrol-universal.json"),
    )?;
    Ok(root)
}

fn when_generate(root: &Path, mode: &str) -> Result<Output> {
    Ok(Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
        .args(["kinds", "generate", "--root"])
        .arg(root)
        .arg("--source")
        .arg(root)
        .arg(mode)
        .output()?)
}

fn then_success(output: Output) -> Result {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8(output.stderr)?
    );
    Ok(())
}

#[test]
fn kind_map_given_model_and_policy_when_written_then_check_and_regeneration_are_identical() -> Result
{
    let root = given_root()?;
    then_success(when_generate(root.path(), "--write")?)?;
    let path = root.path().join("catalog/kinds.generated.tsv");
    let before = fs::read(&path)?;
    assert!(std::str::from_utf8(&before)?.contains("AWS::ApiOnly::ExampleServiceWidget"));
    then_success(when_generate(root.path(), "--check")?)?;
    then_success(when_generate(root.path(), "--write")?)?;
    assert_eq!(fs::read(path)?, before);
    Ok(())
}

#[test]
fn kind_map_given_changed_generated_file_when_checked_then_drift_is_not_overwritten() -> Result {
    let root = given_root()?;
    then_success(when_generate(root.path(), "--write")?)?;
    let path = root.path().join("catalog/kinds.generated.tsv");
    fs::write(&path, "changed\n")?;
    let output = when_generate(root.path(), "--check")?;
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)?.contains("generated kinds differ"));
    assert_eq!(fs::read(path)?, b"changed\n");
    Ok(())
}

fn add_conflicting_shapes(value: &mut serde_json::Value) -> Result {
    let shapes = value.pointer_mut("/shapes").ok_or("shapes absent")?;
    let resolved_shapes = shapes.as_object_mut().ok_or("shapes absent")?;
    for (name, shape) in [
        (
            "n#ListOtherWidgets",
            serde_json::json!({"type":"operation","input":{"target":"n#Input"},"output":{"target":"n#OtherOutput"}}),
        ),
        (
            "n#OtherOutput",
            serde_json::json!({"type":"structure","members":{"Widgets":{"target":"n#OtherWidgets"}}}),
        ),
        (
            "n#OtherWidgets",
            serde_json::json!({"type":"list","member":{"target":"n#WidgetDescription"}}),
        ),
        (
            "n#WidgetDescription",
            serde_json::json!({"type":"structure","members":{"Arn":{"target":"smithy.api#String"}}}),
        ),
    ] {
        resolved_shapes.insert(name.to_owned(), shape);
    }
    Ok(())
}

fn set_service_traits(value: &mut serde_json::Value) -> Result {
    let traits = value
        .pointer_mut("/shapes/n#Service/traits")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("traits absent")?;
    traits.insert(
        "aws.auth#sigv4".to_owned(),
        serde_json::json!({"name":"example"}),
    );
    traits.insert("smithy.rules#endpointRuleSet".to_owned(), serde_json::json!({
        "version":"1.0","parameters":{},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://example.test"}}]}));
    traits.insert(
        "smithy.rules#endpointTests".to_owned(),
        serde_json::json!({
        "testCases":[{"params":{},"expect":{"endpoint":{"url":"https://example.test"}}}]}),
    );
    Ok(())
}

fn given_conflicting_models(root: &Path) -> Result {
    let mut value: serde_json::Value = serde_json::from_str(MODEL)?;
    add_conflicting_shapes(&mut value)?;
    value
        .pointer_mut("/shapes/n#Service/operations")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or("operations absent")?
        .push(serde_json::json!({"target":"n#ListOtherWidgets"}));
    set_service_traits(&mut value)?;
    fs::write(
        root.join("models/example/service/2026-01-01/model.json"),
        serde_json::to_vec(&value)?,
    )?;
    Ok(())
}

fn then_conflict(policy: &ServiceOverlay, report: &str) -> Result {
    let deferred = policy
        .operations()
        .get(&OperationName::new("ListWidgets")?)
        .ok_or("operation absent")?;
    assert_eq!(
        deferred.defer_reason.as_deref(),
        Some(catalog_tool::kind_map::generate::CONFLICT),
        "{} {:?}",
        report,
        policy.operations()
    );
    assert!(report.contains("totals enumerate_candidates=2 callable=1 deferred=1"));
    Ok(())
}

#[test]
fn kind_map_given_conflicting_item_shapes_when_overlays_generated_then_second_is_deferred() -> Result
{
    let root = given_root()?;
    given_conflicting_models(root.path())?;
    let generator = Generator::read(root.path(), |_| {
        Ok(std::collections::BTreeSet::from(["example".to_owned()]))
    })?;
    let generated = generator.generate(&DenyList::builtin())?;
    let policy = generated
        .policies()
        .first()
        .ok_or("generated policy absent")?;
    then_conflict(policy, generated.report())?;
    Ok(())
}

#[test]
fn names_given_changed_name_report_when_checked_then_drift_is_not_overwritten() -> Result {
    let root = given_root()?;
    then_success(when_generate(root.path(), "--write")?)?;
    let path = root.path().join("catalog/aws-names.report");
    let report = fs::read_to_string(&path)?;
    assert!(report.lines().any(|line| line.starts_with("long ")));
    assert!(report.lines().any(|line| line.starts_with("names total=")));
    fs::write(&path, "changed\n")?;
    let output = when_generate(root.path(), "--check")?;
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)?.contains("line 1 differs:"));
    assert_eq!(fs::read(path)?, b"changed\n");
    Ok(())
}

#[path = "../src/smithy/compile/tests/git.rs"]
mod git;

#[test]
fn missing_kind_identifies_operation_and_bootstrap_restores_catalog_generation() -> Result {
    let root = given_root()?;
    let model = MODEL.replace(
        "\"aws.api#service\":",
        "\"smithy.protocols#rpcv2Cbor\":{},\"aws.api#service\":",
    );
    let source = git::repository(&model)?;
    let catalog = root.path().join("catalog");
    fs::write(catalog.join("field-ids.txt"), "Arn\nName\nWidgets\n")?;
    fs::write(root.path().join(catalog_tool::relations::ROWS_PATH), b"")?;

    let compile = || {
        Command::new(env!("CARGO_BIN_EXE_catalog-tool"))
            .args(["models", "compile", "--root"])
            .arg(root.path())
            .arg("--source")
            .arg(source.path())
            .arg("--write")
            .output()
    };
    let output = compile()?;
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr)?;
    assert!(
        error.contains("missing catalog kind mapping for example/ListWidgets"),
        "{error}"
    );
    assert!(
        error.contains("moon run aws-inventory:catalog-bootstrap"),
        "{error}"
    );
    assert!(!catalog.join("aws-api.catalog").exists());

    then_success(when_generate(root.path(), "--write")?)?;
    then_success(compile()?)?;
    let bytes = fs::read(catalog.join("aws-api.catalog"))?;
    let artifact = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
    assert!(
        artifact
            .plans()
            .iter()
            .any(|plan| plan.operation_name() == "ListWidgets")
    );
    Ok(())
}

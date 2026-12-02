use super::{TestResult, service_fixture};
use inventory_core::catalog::Catalog;
use serde_json::json;

#[test]
fn given_smithy_service_model_when_compiled_then_service_lists_its_operation() -> TestResult {
    let model = json!({"shapes": {
        "n#Probe": {"type": "service", "version": "1", "operations": [{"target": "n#Read"}]},
        "n#Read": {"type": "operation", "input": {"target": "n#Input"}, "output": {"target": "n#Output"}},
        "n#Input": {"type": "structure", "members": {"Id": {"target": "smithy.api#String"}}},
        "n#Output": {"type": "structure", "members": {"Id": {"target": "smithy.api#String"}}}
    }});
    let bytes = service_fixture::compile_service(&model, "n#Probe")?;
    let catalog = Catalog::borrow(&bytes)?;
    let service = catalog.service("Probe")?.ok_or("service missing")?;
    let operations = service
        .operations()?
        .map(|operation| Ok::<_, Box<dyn std::error::Error>>(operation?.name()?.to_owned()))
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(operations, ["Read"]);
    Ok(())
}

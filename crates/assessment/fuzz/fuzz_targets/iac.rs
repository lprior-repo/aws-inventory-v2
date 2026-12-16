#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::iac::cloudformation_resources::{PhysicalId, parse_template};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    if data.len() > 16_384 {
        return;
    }
    let Ok(items) = parse_template(data) else {
        return;
    };
    let source = serde_json::from_slice::<Value>(data);
    let resources = source
        .as_ref()
        .ok()
        .and_then(|root| root.get("Resources"))
        .and_then(Value::as_object);
    assert_eq!(resources.map(|map| map.len()), Some(items.len()));
    for item in &items {
        let raw = resources.and_then(|map| map.get(item.logical_id.as_str()));
        assert_eq!(
            raw.and_then(|entry| entry.get("Type"))
                .and_then(Value::as_str),
            Some(item.resource_type.as_str())
        );
        let physical = raw.and_then(|entry| entry.get("PhysicalResourceId"));
        assert_eq!(physical.is_some(), item.physical_id.is_some());
        assert_eq!(
            physical.and_then(Value::as_str),
            item.physical_id.as_ref().map(PhysicalId::as_str)
        );
    }
});

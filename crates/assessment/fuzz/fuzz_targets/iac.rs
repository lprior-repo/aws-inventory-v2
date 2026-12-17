#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::iac::cdk_assembly::{
    ArtifactFile, declared_stacks, parse_cloud_assembly,
};
use inventory_assessment::iac::cdk_declarations::{AssemblyCoverage, extract_declarations};
use inventory_assessment::iac::cloudformation_resources::{PhysicalId, parse_template};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    if data.len() > 16_384 {
        return;
    }
    let files = [ArtifactFile {
        path: "a.json",
        bytes: br#"{"Resources":{"A":{"Type":"AWS::S3::Bucket"}}}"#,
    }];
    if let Ok(records) = parse_cloud_assembly(data, &files) {
        let declared = declared_stacks(data, &files);
        let report = extract_declarations(data, &files);
        assert!(report.is_ok());
        if let Ok(report) = report {
            assert_eq!(report.stacks().len(), records.len());
            assert_eq!(
                report.coverage() == AssemblyCoverage::Complete,
                declared.is_ok()
            );
            let expected = records
                .iter()
                .filter_map(|record| record.as_ref().ok())
                .map(|stack| stack.artifact_id.as_str());
            assert!(
                report
                    .declarations()
                    .map(|entry| entry.artifact_id)
                    .eq(expected)
            );
        }
        assert_eq!(declared.is_ok(), records.iter().all(Result::is_ok));
        if let Ok(stacks) = declared {
            assert_eq!(stacks.len(), records.len());
            for stack in &stacks {
                assert_eq!(stack.artifact.template_path.as_str(), "a.json");
                assert_eq!(stack.resources.len(), 1);
                assert_eq!(
                    stack
                        .resources
                        .first()
                        .map(|resource| resource.logical_id.as_str()),
                    Some("A")
                );
            }
        }
    }
    let manifest = br#"{"artifacts":{"Z":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a.json"}},"M":{"type":"aws:cloudformation:stack","properties":{"templateFile":"m.json"}},"A":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a.json"}}}}"#;
    let mixed = [
        files[0],
        ArtifactFile {
            path: "m.json",
            bytes: data,
        },
    ];
    let Ok(report) = extract_declarations(manifest, &mixed) else {
        unreachable!("bounded three-stack assembly must yield a report");
    };
    let [first, middle, last] = report.stacks() else {
        unreachable!("every stack must be identifiable");
    };
    assert_eq!(
        (
            first.artifact_id(),
            middle.artifact_id(),
            last.artifact_id()
        ),
        ("Z", "M", "A")
    );
    let parsed = parse_template(data);
    assert_eq!(
        report.coverage() == AssemblyCoverage::Complete,
        parsed.is_ok()
    );
    let mut visible = report.declarations();
    assert_eq!(visible.next().map(|row| row.artifact_id), Some("Z"));
    match &parsed {
        Ok(items) => {
            assert_eq!(middle.resources(), Ok(items.as_ref()));
            for item in items {
                assert_eq!(
                    visible.next().map(|row| (row.artifact_id, row.resource)),
                    Some(("M", item))
                );
            }
        }
        Err(error) => assert!(
            matches!(middle.resources(), Err(inventory_assessment::iac::cdk_declarations::DeclarationError::Template(actual)) if actual == error)
        ),
    }
    assert_eq!(visible.next().map(|row| row.artifact_id), Some("A"));
    assert!(visible.next().is_none());
    let Ok(items) = parsed else {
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

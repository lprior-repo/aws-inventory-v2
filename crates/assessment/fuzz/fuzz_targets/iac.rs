#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::iac::cdk_assembly::{
    ArtifactFile, declared_stacks, parse_cloud_assembly,
};
use inventory_assessment::iac::cdk_declarations::{AssemblyCoverage, extract_declarations};
use inventory_assessment::iac::cloudformation_resources::{PhysicalId, parse_template};
use inventory_assessment::iac::cloudformation_stack::{
    CapturedField, MAX_STACKS_PER_RESPONSE, StackListPage, StackParseError, StackStatus,
    parse_stack, parse_stack_list_response,
};
use inventory_assessment::iac::git_source::{SourceKind, parse_source_provenance};
use inventory_core::inventory::Region;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

#[path = "iac/cloudformation_ingest.rs"]
mod cloudformation_ingest;
#[path = "iac/declarations.rs"]
mod declarations;
#[path = "iac/preview.rs"]
mod preview;
#[path = "iac/terraform.rs"]
mod terraform;
#[path = "iac/pulumi_ingest.rs"]
mod pulumi_ingest;

const STACK_REGION: &str = "us-east-1";
const FIRST_STACK_ID: &str = "arn:aws:cloudformation:us-east-1:111122223333:stack/worker/first";

fn assert_stack_list(
    page: &StackListPage,
    region: &Region,
    expected: &[(&str, &StackStatus)],
    token: Option<&str>,
) {
    assert_eq!(page.next_token(), token);
    assert_eq!(page.records().len(), expected.len());
    for (record, &(id, status)) in page.records().iter().zip(expected) {
        assert_eq!(record.stack_id().as_str(), id);
        assert_eq!(record.region(), region);
        assert_eq!(record.status(), status);
        assert_eq!(record.evidence().stack_id(), CapturedField::Present);
        assert_eq!(record.evidence().status(), CapturedField::Present);
    }
}

fn corrupt_stack_id(summary: &mut Value, selector: u8) -> StackParseError {
    let fields = summary.as_object_mut().expect("structured stack summary");
    let invalid = match selector & 3 {
        0 => {
            assert!(fields.remove("StackId").is_some());
            return StackParseError::MissingStackId;
        }
        1 => json!("arn:aws:cloudformation:us-east-1:111122223333:stack/app/*"),
        2 => Value::Null,
        _ => json!("arn:aws:cloudformation:us-west-2:111122223333:stack/app/other"),
    };
    *fields.get_mut("StackId").expect("structured stack ID") = invalid;
    StackParseError::MalformedStackId
}

fn structured_stack_list(data: &[u8], region: &Region) {
    let selector = data.first().copied().unwrap_or_default();
    let nonce = data.get(1).copied().unwrap_or_default();
    let second_id =
        format!("arn:aws:cloudformation:{STACK_REGION}:111122223333:stack/app/{nonce:02x}");
    let token = format!("resume-{nonce:02x}");
    let (wire_status, status) = match (selector >> 2) & 3 {
        0 => ("CREATE_COMPLETE", StackStatus::CreateComplete),
        1 => ("DELETE_IN_PROGRESS", StackStatus::DeleteInProgress),
        2 => ("DELETE_FAILED", StackStatus::DeleteFailed),
        _ => (
            "FUTURE_STATUS",
            StackStatus::Unknown("FUTURE_STATUS".into()),
        ),
    };
    let mut response = json!({
        "StackSummaries": [
            {"StackId": FIRST_STACK_ID, "StackStatus": "DELETE_COMPLETE"},
            {"StackId": second_id, "StackName": "app", "StackStatus": wire_status}
        ],
        "NextToken": token
    });
    let first = (FIRST_STACK_ID, &StackStatus::DeleteComplete);
    let accepted =
        parse_stack_list_response(&response, region.clone()).expect("valid structured stack list");
    assert_stack_list(
        &accepted,
        region,
        &[first, (second_id.as_str(), &status)],
        Some(token.as_str()),
    );

    let object = response.as_object_mut().expect("structured stack response");
    let rows = object
        .get_mut("StackSummaries")
        .and_then(Value::as_array_mut)
        .expect("structured stack summaries");
    let error = corrupt_stack_id(
        rows.get_mut(1).expect("second structured summary"),
        selector,
    );
    assert_eq!(
        parse_stack_list_response(&response, region.clone()),
        Err(error)
    );

    response["StackSummaries"]
        .as_array_mut()
        .expect("structured stack summaries")
        .truncate(1);
    response["NextToken"] = Value::Null;
    let recovered =
        parse_stack_list_response(&response, region.clone()).expect("valid recovery stack list");
    assert_stack_list(&recovered, region, &[first], None);
}

fn raw_stack_list(response: &Value, region: &Region) {
    let actual = parse_stack_list_response(response, region.clone());
    let Some(object) = response.as_object() else {
        assert_eq!(actual, Err(StackParseError::NotObject));
        return;
    };
    let Some(rows) = object.get("StackSummaries").and_then(Value::as_array) else {
        assert_eq!(actual, Err(StackParseError::MissingOrInvalidStackSummaries));
        return;
    };
    if rows.len() > MAX_STACKS_PER_RESPONSE {
        assert_eq!(actual, Err(StackParseError::TooManyStackSummaries));
        return;
    }
    let token = match object.get("NextToken") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if (1..=1024).contains(&text.chars().count()) => {
            Some(text.as_str())
        }
        Some(_) => {
            assert_eq!(actual, Err(StackParseError::InvalidNextToken));
            return;
        }
    };
    match actual {
        Ok(page) => {
            assert_eq!(page.next_token(), token);
            assert_eq!(page.records().len(), rows.len());
            for (row, record) in rows.iter().zip(page.records()) {
                assert_eq!(parse_stack(row, region.clone()).as_ref(), Ok(record));
            }
        }
        Err(error) => {
            let first_error = rows
                .iter()
                .find_map(|row| parse_stack(row, region.clone()).err());
            assert_eq!(first_error, Some(error));
        }
    }
}

fn provenance(text: &str) {
    const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
    const REPO: &str = "https://example.org/iac";
    let valid_revision = matches!(text.len(), 40 | 64)
        && text.bytes().any(|byte| byte != b'0')
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let candidate = parse_source_provenance(REPO, text, "main.tf", SourceKind::Terraform);
    assert_eq!(candidate.is_ok(), valid_revision);
    for (repository, path) in [(REPO, text), (text, "main.tf")] {
        if let Ok(source) =
            parse_source_provenance(repository, REVISION, path, SourceKind::Terraform)
        {
            let key = source.key();
            assert_eq!(source.kind(), SourceKind::Terraform);
            assert_eq!(
                (key.repository, key.revision, key.path),
                (repository, REVISION, path)
            );
            assert!(path.split('/').all(|part| !matches!(part, "" | "." | "..")));
            assert!(!path.contains('\\'));
            assert!(!repository.contains(['?', '#']));
            let authority = repository
                .split_once("://")
                .and_then(|(_, rest)| rest.split_once('/'));
            assert!(authority.is_some_and(|(host, dir)| {
                !host.is_empty() && !host.contains('@') && !dir.is_empty()
            }));
        }
    }
}

fuzz_target!(init: { declarations::seed(); preview::seed(); pulumi_ingest::seed(); }, |data: &[u8]| {
    if data.len() > 16_384 {
        return;
    }
    terraform::check(data);
    pulumi_ingest::check(data);
    if let Ok(text) = core::str::from_utf8(data) {
        provenance(text);
    }
    let region = Region::parse(STACK_REGION).expect("valid fixture region");
    structured_stack_list(data, &region);
    cloudformation_ingest::exercise(data, &region);
    declarations::exercise(data);
    preview::exercise(data);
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
    let source = serde_json::from_slice::<Value>(data);
    if let Ok(response) = &source {
        raw_stack_list(response, &region);
    }
    let Ok(items) = parsed else {
        return;
    };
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

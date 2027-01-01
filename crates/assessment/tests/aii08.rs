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

use inventory_assessment::iac::{
    cdk_assembly::{ArtifactError, ArtifactFile, AssemblyError, StackError, declared_stacks},
    cdk_declarations::{
        AssemblyCoverage, AssemblyDeclarations, DeclarationError, extract_declarations,
    },
    cloudformation_resources::TemplateError,
};
use proptest::prelude::*;
use std::error::Error;

const BUCKET: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
const QUEUE: &[u8] = br#"{"Resources":{"Queue":{"Type":"AWS::SQS::Queue"}}}"#;

fn declarations<'a>(
    output: &'a AssemblyDeclarations<'_>,
) -> Vec<(&'a str, &'a str, &'a str, &'a str)> {
    output
        .declarations()
        .map(|declaration| {
            (
                declaration.artifact_id,
                declaration.template_path,
                declaration.resource.logical_id.as_str(),
                declaration.resource.resource_type.as_str(),
            )
        })
        .collect()
}

fn unexpected_stack_count() -> Box<dyn Error> {
    std::io::Error::other("unexpected stack count").into()
}

#[test]
fn declarations_preserve_valid_stacks_around_malformed_template() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "a-before":{"type":"aws:cloudformation:stack","properties":{"templateFile":"before.json"}},
        "m-broken":{"type":"aws:cloudformation:stack","properties":{"templateFile":"broken.json"}},
        "z-after":{"type":"aws:cloudformation:stack","properties":{"templateFile":"after.json"}}
    }}"#;
    let files = [
        ArtifactFile {
            path: "before.json",
            bytes: BUCKET,
        },
        ArtifactFile {
            path: "broken.json",
            bytes: b"{",
        },
        ArtifactFile {
            path: "after.json",
            bytes: QUEUE,
        },
    ];

    let output = extract_declarations(manifest, &files)?;

    assert_eq!(output.coverage(), AssemblyCoverage::Partial);
    let [before, broken, after] = output.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(before.artifact_id(), "a-before");
    assert_eq!(before.resources().map(|rows| rows.len()), Ok(1));
    assert_eq!(broken.artifact_id(), "m-broken");
    assert_eq!(
        broken.resources(),
        Err(&DeclarationError::Template(TemplateError::MalformedJson))
    );
    assert_eq!(after.artifact_id(), "z-after");
    assert_eq!(after.resources().map(|rows| rows.len()), Ok(1));
    assert_eq!(
        declarations(&output),
        vec![
            ("a-before", "before.json", "Bucket", "AWS::S3::Bucket"),
            ("z-after", "after.json", "Queue", "AWS::SQS::Queue"),
        ]
    );
    Ok(())
}

#[test]
fn declarations_are_empty_and_complete_without_stack_artifacts() -> Result<(), Box<dyn Error>> {
    let no_artifacts = extract_declarations(br#"{"artifacts":{}}"#, &[])?;
    assert_eq!(no_artifacts.coverage(), AssemblyCoverage::Complete);
    assert!(no_artifacts.stacks().is_empty());
    assert_eq!(declarations(&no_artifacts), Vec::new());

    let non_stack = extract_declarations(
        br#"{"artifacts":{"asset":{"type":"cdk:asset-manifest","properties":{}}}}"#,
        &[],
    )?;
    assert_eq!(non_stack.coverage(), AssemblyCoverage::Complete);
    assert!(non_stack.stacks().is_empty());
    assert_eq!(declarations(&non_stack), Vec::new());
    Ok(())
}

#[test]
fn declarations_keep_artifact_identity_for_missing_and_ambiguous_templates()
-> Result<(), Box<dyn Error>> {
    let missing_manifest = br#"{"artifacts":{"missing-stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"absent.json"}}}}"#;
    let missing = extract_declarations(missing_manifest, &[])?;
    assert_eq!(missing.coverage(), AssemblyCoverage::Partial);
    let [missing_stack] = missing.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(missing_stack.artifact_id(), "missing-stack");
    assert_eq!(
        missing_stack.resources(),
        Err(&DeclarationError::Artifact(ArtifactError::MissingTemplate(
            "absent.json".into()
        )))
    );
    assert!(declarations(&missing).is_empty());

    let ambiguous_manifest = br#"{"artifacts":{"ambiguous-stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"same.json"}}}}"#;
    let files = [
        ArtifactFile {
            path: "same.json",
            bytes: BUCKET,
        },
        ArtifactFile {
            path: "same.json",
            bytes: QUEUE,
        },
    ];
    let ambiguous = extract_declarations(ambiguous_manifest, &files)?;
    assert_eq!(ambiguous.coverage(), AssemblyCoverage::Partial);
    let [ambiguous_stack] = ambiguous.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(ambiguous_stack.artifact_id(), "ambiguous-stack");
    assert_eq!(
        ambiguous_stack.resources(),
        Err(&DeclarationError::Artifact(
            ArtifactError::AmbiguousTemplate("same.json".into())
        ))
    );
    assert!(declarations(&ambiguous).is_empty());
    Ok(())
}

#[test]
fn declarations_preserve_per_stack_duplicate_logical_ids() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "local":{"type":"aws:cloudformation:stack","properties":{"templateFile":"local/template.json"}},
        "shared-a":{"type":"aws:cloudformation:stack","properties":{"templateFile":"shared\u002ftemplate.json"}},
        "shared-b":{"type":"aws:cloudformation:stack","properties":{"templateFile":"shared/template.json"}}
    }}"#;
    let local = br#"{"Resources":{"Shared":{"Type":"AWS::S3::Bucket"},"Local":{"Type":"AWS::SQS::Queue"}}}"#;
    let shared = br#"{"Resources":{"Shared":{"Type":"AWS::SNS::Topic"}}}"#;
    let local_path = String::from("local/template.json");
    let shared_path = String::from("shared/template.json");
    let files = [
        ArtifactFile {
            path: &local_path,
            bytes: local,
        },
        ArtifactFile {
            path: &shared_path,
            bytes: shared,
        },
    ];

    let output = extract_declarations(manifest, &files)?;

    assert_eq!(output.coverage(), AssemblyCoverage::Complete);
    let tagged = declarations(&output);
    assert_eq!(
        tagged,
        vec![
            ("local", "local/template.json", "Shared", "AWS::S3::Bucket"),
            ("local", "local/template.json", "Local", "AWS::SQS::Queue"),
            (
                "shared-a",
                "shared/template.json",
                "Shared",
                "AWS::SNS::Topic"
            ),
            (
                "shared-b",
                "shared/template.json",
                "Shared",
                "AWS::SNS::Topic"
            ),
        ]
    );
    let (inner_local_path, inner_shared_path) = (local_path.as_str(), shared_path.as_str());
    assert!(
        tagged
            .iter()
            .zip([
                inner_local_path,
                inner_local_path,
                inner_shared_path,
                inner_shared_path
            ])
            .all(|(row, path)| std::ptr::eq(row.1, path))
    );
    Ok(())
}

#[test]
fn manifest_failure_is_typed_and_does_not_become_partial_coverage() {
    assert!(matches!(
        extract_declarations(b"{", &[]),
        Err(AssemblyError::MalformedManifest)
    ));
}

#[test]
fn strict_declared_stacks_remains_all_or_error() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "a-valid":{"type":"aws:cloudformation:stack","properties":{"templateFile":"valid.json"}},
        "m-invalid":{"type":"aws:cloudformation:stack","properties":{"templateFile":"invalid.json"}},
        "z-valid":{"type":"aws:cloudformation:stack","properties":{"templateFile":"valid.json"}}
    }}"#;
    let files = [
        ArtifactFile {
            path: "valid.json",
            bytes: BUCKET,
        },
        ArtifactFile {
            path: "invalid.json",
            bytes: b"{",
        },
    ];

    assert!(matches!(
        declared_stacks(manifest, &files),
        Err(StackError::Template { id, source: TemplateError::MalformedJson }) if id.as_str() == "m-invalid"
    ));
    let output = extract_declarations(manifest, &files)?;
    assert_eq!(
        declarations(&output),
        vec![
            ("a-valid", "valid.json", "Bucket", "AWS::S3::Bucket"),
            ("z-valid", "valid.json", "Bucket", "AWS::S3::Bucket"),
        ]
    );
    Ok(())
}

#[test]
fn malformed_resource_after_valid_template_row_does_not_leak_declarations()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "a-valid":{"type":"aws:cloudformation:stack","properties":{"templateFile":"valid.json"}},
        "m-invalid":{"type":"aws:cloudformation:stack","properties":{"templateFile":"invalid.json"}}
    }}"#;
    let invalid = br#"{"Resources":{
        "AValid":{"Type":"AWS::S3::Bucket"},
        "ZBroken":{"Type":42}
    }}"#;
    let files = [
        ArtifactFile {
            path: "valid.json",
            bytes: BUCKET,
        },
        ArtifactFile {
            path: "invalid.json",
            bytes: invalid,
        },
    ];

    let output = extract_declarations(manifest, &files)?;

    assert_eq!(output.coverage(), AssemblyCoverage::Partial);
    let [valid, next_invalid] = output.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(valid.artifact_id(), "a-valid");
    assert_eq!(next_invalid.artifact_id(), "m-invalid");
    assert_eq!(
        next_invalid.resources(),
        Err(&DeclarationError::Template(
            TemplateError::InvalidResourceType
        ))
    );
    assert_eq!(
        declarations(&output),
        vec![("a-valid", "valid.json", "Bucket", "AWS::S3::Bucket")]
    );
    Ok(())
}

#[test]
fn repeated_success_then_duplicate_middle_key_preserves_only_healthy_rows()
-> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "Z":{"type":"aws:cloudformation:stack","properties":{"templateFile":"z"}},
        "M":{"type":"aws:cloudformation:stack","properties":{"templateFile":"m"}},
        "A":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a"}}
    }}"#;
    let mut files = [
        ArtifactFile { path: "a", bytes: QUEUE },
        ArtifactFile { path: "m", bytes: br#"{"Resources":{"Zed":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"prod-bucket"},"Alpha":{"Type":"AWS::SNS::Topic"}}}"# },
        ArtifactFile { path: "z", bytes: BUCKET },
    ];
    let accepted = extract_declarations(manifest, &files)?;
    assert_eq!(extract_declarations(manifest, &files)?, accepted);
    assert_eq!(accepted.coverage(), AssemblyCoverage::Complete);
    assert_eq!(
        accepted
            .declarations()
            .map(|row| (
                row.artifact_id,
                row.template_path,
                row.resource.logical_id.as_str(),
                row.resource.physical_id.as_ref().map(|id| id.as_str())
            ))
            .collect::<Vec<_>>(),
        [
            ("Z", "z", "Bucket", None),
            ("M", "m", "Zed", Some("prod-bucket")),
            ("M", "m", "Alpha", None),
            ("A", "a", "Queue", None)
        ]
    );
    let [_, middle, revised] = &mut files;
    revised.bytes = br#"{"Resources":{"Changed":{"Type":"AWS::SNS::Topic"}}}"#;
    middle.bytes = br#"{"Resources":{"Zed":{"Type":42},"\u005aed":{"Type":"AWS::S3::Bucket"}}}"#;
    let rejected = extract_declarations(manifest, &files)?;
    assert_eq!(rejected.coverage(), AssemblyCoverage::Partial);
    let [before, bad, after] = rejected.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(
        (before.artifact_id(), bad.artifact_id(), after.artifact_id()),
        ("Z", "M", "A")
    );
    assert_eq!(
        bad.resources(),
        Err(&DeclarationError::Template(TemplateError::MalformedJson))
    );
    assert_eq!(
        declarations(&rejected),
        [
            ("Z", "z", "Changed", "AWS::SNS::Topic"),
            ("A", "a", "Queue", "AWS::SQS::Queue")
        ]
    );
    Ok(())
}

#[test]
fn oversized_middle_template_never_consumes_healthy_stack_work() -> Result<(), Box<dyn Error>> {
    let manifest = br#"{"artifacts":{
        "Z":{"type":"aws:cloudformation:stack","properties":{"templateFile":"z"}},
        "M":{"type":"aws:cloudformation:stack","properties":{"templateFile":"m"}},
        "A":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a"}}
    }}"#;
    let oversized = vec![0; 16_777_217];
    let mut files = [
        ArtifactFile {
            path: "z",
            bytes: BUCKET,
        },
        ArtifactFile {
            path: "m",
            bytes: &oversized,
        },
        ArtifactFile {
            path: "a",
            bytes: QUEUE,
        },
    ];
    let report = extract_declarations(manifest, &files)?;
    assert_eq!(report.coverage(), AssemblyCoverage::Partial);
    assert!(
        matches!(report.stacks(), [_, bad, _] if bad.artifact_id() == "M" &&
        bad.resources() == Err(&DeclarationError::Template(TemplateError::LimitExceeded)))
    );
    assert_eq!(
        declarations(&report),
        [
            ("Z", "z", "Bucket", "AWS::S3::Bucket"),
            ("A", "a", "Queue", "AWS::SQS::Queue")
        ]
    );
    let [first, _, _] = &mut files;
    first.bytes = br#"{"Resources":{"Updated":{"Type":"Custom::Widget_v2@us-east-1"}}}"#;
    let revised = extract_declarations(manifest, &files)?;
    assert_eq!(
        declarations(&revised),
        [
            ("Z", "z", "Updated", "Custom::Widget_v2@us-east-1"),
            ("A", "a", "Queue", "AWS::SQS::Queue")
        ]
    );
    Ok(())
}

#[test]
fn custom_name_and_artifact_path_limits_apply_to_each_stack() -> Result<(), Box<dyn Error>> {
    let path = "a".repeat(4096);
    let over = format!("{path}b");
    let manifest = format!(
        r#"{{"artifacts":{{"valid":{{"type":"aws:cloudformation:stack","properties":{{"templateFile":"{path}"}}}},"bad":{{"type":"aws:cloudformation:stack","properties":{{"templateFile":"{over}"}}}}}}}}"#
    );
    for (name, valid) in [
        ("v".repeat(60), true),
        ("v".repeat(61), false),
        ("bad.name".to_owned(), false),
        ("a::b".to_owned(), false),
    ] {
        let body = format!(r#"{{"Resources":{{"Example":{{"Type":"Custom::{name}"}}}}}}"#);
        let report = extract_declarations(
            manifest.as_bytes(),
            &[
                ArtifactFile {
                    path: &path,
                    bytes: body.as_bytes(),
                },
                ArtifactFile {
                    path: &over,
                    bytes: QUEUE,
                },
            ],
        )?;
        let [first, second] = report.stacks() else {
            return Err(unexpected_stack_count());
        };
        assert!(
            matches!(second.resources(), Err(DeclarationError::Artifact(ArtifactError::InvalidTemplatePath(p))) if p == &over)
        );
        if valid {
            assert_eq!(
                declarations(&report),
                [(
                    "valid",
                    path.as_str(),
                    "Example",
                    format!("Custom::{name}").as_str(),
                )]
            );
        } else {
            assert_eq!(
                first.resources(),
                Err(&DeclarationError::Template(
                    TemplateError::InvalidResourceType
                ))
            );
            assert!(report.declarations().next().is_none());
        }
    }
    Ok(())
}

#[test]
fn shadowed_stack_or_reference_is_not_an_empty_success() {
    for manifest in [
        br#"{"artifacts":{"S":{"type":"aws:cloudformation:stack"},"S":{"type":"asset"}}}"#.as_slice(),
        br#"{"artifacts":{"S":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a","templateFile":"b"}}}}"#,
        br#"{"artifacts":{"S":{"type":"aws:cloudformation:stack"}},"artifacts":{}}"#,
    ] {
        assert_eq!(extract_declarations(manifest, &[]), Err(AssemblyError::MalformedManifest));
    }
}

#[test]
fn indexed_paths_keep_exact_matches_and_detect_separated_duplicates() -> Result<(), Box<dyn Error>>
{
    let prefix = "x".repeat(1800);
    let paths = (0..4095)
        .map(|n| format!("{prefix}{n:04}"))
        .collect::<Vec<_>>();
    let target = format!("{prefix}4095");
    let manifest = shared_manifest(12);
    let resolved_manifest = String::from_utf8(manifest)?.replace("\"t\"", &format!("\"{target}\""));
    let mut files = paths
        .iter()
        .map(|path| ArtifactFile { path, bytes: QUEUE })
        .collect::<Vec<_>>();
    files.push(ArtifactFile {
        path: &target,
        bytes: BUCKET,
    });
    let accepted = extract_declarations(resolved_manifest.as_bytes(), &files)?;
    assert_eq!(accepted.coverage(), AssemblyCoverage::Complete);
    assert_shared_bucket_declarations(&accepted, 12, &target)?;
    let first = files.first_mut().ok_or_else(unexpected_stack_count)?;
    first.path = &target;
    let rejected = extract_declarations(resolved_manifest.as_bytes(), &files)?;
    assert_eq!(rejected.coverage(), AssemblyCoverage::Partial);
    assert_eq!(rejected.stacks().len(), 12);
    assert!(rejected.declarations().next().is_none());
    assert!(rejected.stacks().iter().all(|row| matches!(row.resources(),
        Err(DeclarationError::Artifact(ArtifactError::AmbiguousTemplate(path))) if path == &target)));
    Ok(())
}

fn shared_manifest(count: usize) -> Vec<u8> {
    let entries = (0..count).map(|i| format!(r#""S{i}":{{"type":"aws:cloudformation:stack","properties":{{"templateFile":"t"}}}}"#)).collect::<Vec<_>>();
    format!(r#"{{"artifacts":{{{}}}}}"#, entries.join(",")).into_bytes()
}

fn assert_shared_bucket_declarations(
    report: &AssemblyDeclarations<'_>,
    count: usize,
    expected_path: &str,
) -> Result<(), Box<dyn Error>> {
    let mut rows = report.declarations();
    for i in 0..count {
        let Some(row) = rows.next() else {
            return Err(unexpected_stack_count());
        };
        assert_eq!(row.artifact_id, format!("S{i}"));
        assert_eq!(row.template_path, expected_path);
        assert_eq!(row.resource.logical_id.as_str(), "Bucket");
        assert_eq!(row.resource.resource_type.as_str(), "AWS::S3::Bucket");
    }
    assert!(rows.next().is_none());
    Ok(())
}

#[test]
fn input_limits_distinguish_empty_stack_from_empty_assembly() -> Result<(), Box<dyn Error>> {
    let empty = ArtifactFile {
        path: "t",
        bytes: br#"{"Resources":{}}"#,
    };
    let mut manifest = shared_manifest(1);
    manifest.resize(2_097_152, b' ');
    let report = extract_declarations(&manifest, &[empty])?;
    assert_eq!(report.coverage(), AssemblyCoverage::Complete);
    assert!(
        matches!(report.stacks(), [row] if row.artifact_id() == "S0" && row.resources() == Ok(&[][..]))
    );
    manifest.push(b' ');
    assert_eq!(
        extract_declarations(&manifest, &[empty]),
        Err(AssemblyError::LimitExceeded)
    );
    assert_eq!(
        extract_declarations(&shared_manifest(1024), &[empty])?
            .stacks()
            .len(),
        1024
    );
    assert_eq!(
        extract_declarations(&shared_manifest(1025), &[empty]),
        Err(AssemblyError::LimitExceeded)
    );
    let mut supplied = vec![
        ArtifactFile {
            path: "unused",
            bytes: &[]
        };
        4095
    ];
    supplied.push(empty);
    let one = shared_manifest(1);
    assert_eq!(
        extract_declarations(&one, &supplied)?.coverage(),
        AssemblyCoverage::Complete
    );
    supplied.push(empty);
    assert_eq!(
        extract_declarations(&one, &supplied),
        Err(AssemblyError::LimitExceeded)
    );
    Ok(())
}

#[test]
fn template_work_limit_preserves_healthy_declarations_and_paths() -> Result<(), Box<dyn Error>> {
    let mut bytes = BUCKET.to_vec();
    bytes.resize(1_048_576, b' ');
    let max = ArtifactFile {
        path: "t",
        bytes: &bytes,
    };
    assert_eq!(
        extract_declarations(&shared_manifest(16), &[max])?.coverage(),
        AssemblyCoverage::Complete
    );
    let manifest = shared_manifest(17);
    let overflow = extract_declarations(&manifest, &[max])?;
    assert_eq!(overflow.coverage(), AssemblyCoverage::Partial);
    assert_eq!(overflow.stacks().len(), 17);
    assert!(
        matches!(overflow.stacks().last(), Some(row) if row.artifact_id() == "S16"
            && row.resources() == Err(&DeclarationError::Template(TemplateError::LimitExceeded)))
    );
    assert_shared_bucket_declarations(&overflow, 16, "t")?;
    assert_eq!(
        declared_stacks(&manifest, &[max]),
        Err(StackError::Manifest(AssemblyError::LimitExceeded))
    );
    drop(overflow);
    bytes.push(b' ');
    let report = extract_declarations(
        &shared_manifest(1),
        &[ArtifactFile {
            path: "t",
            bytes: &bytes,
        }],
    )?;
    assert_eq!(report.coverage(), AssemblyCoverage::Partial);
    assert!(
        matches!(report.stacks(), [row] if row.resources() == Err(&DeclarationError::Template(TemplateError::LimitExceeded)))
    );
    Ok(())
}

#[test]
fn failed_decodes_consume_work_without_erasing_stack_outcomes() -> Result<(), Box<dyn Error>> {
    let mut healthy = BUCKET.to_vec();
    healthy.resize(1_048_576, b' ');
    let mut broken = vec![b'{'];
    broken.resize(1_048_576, b' ');
    let manifest = String::from_utf8(shared_manifest(17))?
        .replace(
            r#""S15":{"type":"aws:cloudformation:stack","properties":{"templateFile":"t""#,
            r#""Broken":{"type":"aws:cloudformation:stack","properties":{"templateFile":"b""#,
        )
        .replace(
            r#""S16":{"type":"aws:cloudformation:stack","properties":{"templateFile":"t""#,
            r#""Last":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a""#,
        );
    let report = extract_declarations(
        manifest.as_bytes(),
        &[
            ArtifactFile {
                path: "t",
                bytes: &healthy,
            },
            ArtifactFile {
                path: "b",
                bytes: &broken,
            },
            ArtifactFile {
                path: "a",
                bytes: QUEUE,
            },
        ],
    )?;
    assert_eq!(report.coverage(), AssemblyCoverage::Partial);
    let [verified @ .., failed, skipped] = report.stacks() else {
        return Err(unexpected_stack_count());
    };
    assert_eq!(verified.len(), 15);
    assert_shared_bucket_declarations(&report, 15, "t")?;
    assert_eq!(
        (failed.artifact_id(), failed.resources()),
        (
            "Broken",
            Err(&DeclarationError::Template(TemplateError::MalformedJson))
        )
    );
    assert_eq!(
        (skipped.artifact_id(), skipped.resources()),
        (
            "Last",
            Err(&DeclarationError::Template(TemplateError::LimitExceeded))
        )
    );
    Ok(())
}

#[test]
fn shared_templates_charge_output_per_artifact_before_publication() -> Result<(), Box<dyn Error>> {
    let resources = (0..4096)
        .map(|i| format!(r#""R{i}":{{"Type":"A::B"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let template = format!(r#"{{"Resources":{{{resources}}}}}"#);
    let report = extract_declarations(
        &shared_manifest(17),
        &[ArtifactFile {
            path: "t",
            bytes: template.as_bytes(),
        }],
    )?;
    assert_eq!(report.coverage(), AssemblyCoverage::Partial);
    assert_eq!(report.declarations().count(), 65_536);
    assert_eq!(
        report
            .declarations()
            .last()
            .map(|row| (row.artifact_id, row.template_path)),
        Some(("S15", "t"))
    );
    assert!(
        matches!(report.stacks().last(), Some(row) if row.artifact_id() == "S16" && row.resources() == Err(&DeclarationError::Template(TemplateError::LimitExceeded)))
    );
    let too_many = format!(r#"{{"Resources":{{{resources},"Last":{{"Type":"A::B"}}}}}}"#);
    assert_eq!(
        inventory_assessment::iac::cloudformation_resources::parse_template(too_many.as_bytes()),
        Err(TemplateError::LimitExceeded)
    );
    Ok(())
}

proptest! {
    #[test]
    fn declarations_keep_generated_stack_and_resource_identity(
        stack_id in "stack-[a-z]{1,12}",
        logical_id in "[A-Z][A-Za-z0-9]{0,15}",
    ) {
        let manifest = format!(
            r#"{{"artifacts":{{"{stack_id}":{{"type":"aws:cloudformation:stack","properties":{{"templateFile":"template.json"}}}}}}}}"#
        );
        let template = format!(
            r#"{{"Resources":{{"{logical_id}":{{"Type":"AWS::S3::Bucket"}}}}}}"#
        );
        let files = [ArtifactFile { path: "template.json", bytes: template.as_bytes() }];
        let output = extract_declarations(manifest.as_bytes(), &files)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        prop_assert_eq!(output.coverage(), AssemblyCoverage::Complete);
        let [stack] = output.stacks() else {
            return Err(TestCaseError::fail("unexpected stack count"));
        };
        prop_assert_eq!(stack.artifact_id(), stack_id.as_str());
        prop_assert_eq!(
            declarations(&output),
            vec![(
                stack_id.as_str(),
                "template.json",
                logical_id.as_str(),
                "AWS::S3::Bucket",
            )]
        );
    }

    #[test]
    fn distinct_siblings_survive_failure(
        failed in 0_usize..3,
        shape in 0_u8..4,
        suffix in "[A-Za-z0-9]{1,12}",
    ) {
        check_failure(failed, shape, &suffix)?;
    }
}

#[test]
fn no_declarations_leak_from_a_failed_stack_at_any_position() -> Result<(), TestCaseError> {
    for failed in 0..3 {
        for shape in 0..4 {
            check_failure(failed, shape, "Fixture")?;
        }
    }
    Ok(())
}

fn check_failure(failed: usize, shape: u8, suffix: &str) -> Result<(), TestCaseError> {
    let manifest = br#"{"artifacts":{
            "a":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a.json"}},
            "m":{"type":"aws:cloudformation:stack","properties":{"templateFile":"m.json"}},
            "z":{"type":"aws:cloudformation:stack","properties":{"templateFile":"z.json"}}
        }}"#;
    let (broken, expected): (&[u8], _) = match shape {
        0 => (b"{", TemplateError::MalformedJson),
        1 => (
            br#"{"Resources":{"Partial":{"Type":"AWS::S3::Bucket"},"Broken":{"Type":42}}}"#,
            TemplateError::InvalidResourceType,
        ),
        2 => (
            br#"{"Resources":{"Bad":{"Type":"AWS::S3::Bucket","PhysicalResourceId":null}}}"#,
            TemplateError::InvalidPhysicalId,
        ),
        _ => (
            br#"{"Resources":null}"#,
            TemplateError::MissingOrInvalidResources,
        ),
    };
    let paths = ["a.json", "m.json", "z.json"];
    let names = ["First", "Second", "Third"].map(|name| format!("{name}{suffix}"));
    let payloads = names
        .each_ref()
        .map(|name| format!(r#"{{"Resources":{{"{name}":{{"Type":"AWS::S3::Bucket"}}}}}}"#));
    let files: Vec<_> = paths
        .iter()
        .zip(&payloads)
        .enumerate()
        .map(|(i, (path, payload))| ArtifactFile {
            path,
            bytes: if i == failed {
                broken
            } else {
                payload.as_bytes()
            },
        })
        .collect();
    let output = extract_declarations(manifest, &files)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    prop_assert_eq!(output.coverage(), AssemblyCoverage::Partial);
    let ids = ["a", "m", "z"];
    prop_assert!(output.stacks().iter().map(|row| row.artifact_id()).eq(ids));
    prop_assert_eq!(
        output.stacks().get(failed).map(|s| s.resources()),
        Some(Err(&DeclarationError::Template(expected)))
    );
    let surviving: Vec<_> = ids
        .into_iter()
        .zip(paths)
        .zip(&names)
        .enumerate()
        .filter(|(i, _)| *i != failed)
        .map(|(_, ((id, path), name))| (id, path, name.as_str(), "AWS::S3::Bucket"))
        .collect();
    prop_assert_eq!(declarations(&output), surviving);
    Ok(())
}

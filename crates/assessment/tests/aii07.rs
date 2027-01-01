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

use inventory_assessment::iac::cdk_assembly::{
    ArtifactError, ArtifactFile, AssemblyError, StackArtifact, StackError, declared_stacks,
    parse_cloud_assembly,
};
use proptest::prelude::*;

const MANIFEST: &[u8] = br#"{
  "artifacts": {
    "Stack-app": {
      "type": "aws:cloudformation:stack",
      "properties": {"templateFile": "Stack-app.template.json"}
    },
    "Stack-missing": {
      "type": "aws:cloudformation:stack",
      "properties": {"templateFile": "missing.json"}
    },
    "Asset": {"type": "cdk:asset-manifest", "properties": {}}
  }
}"#;

fn stack_outcome<'result, 'data>(
    outcomes: &'result [Result<StackArtifact<'data>, ArtifactError>],
    artifact_id: &str,
) -> Option<&'result Result<StackArtifact<'data>, ArtifactError>> {
    outcomes.iter().find(
        |outcome| matches!(outcome, Ok(artifact) if artifact.artifact_id.as_str() == artifact_id),
    )
}

#[test]
fn cdk_assembly_resolves_each_supplied_stack_template_exactly() {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
    let files = [ArtifactFile {
        path: "Stack-app.template.json",
        bytes: template,
    }];

    let first = parse_cloud_assembly(MANIFEST, &files);
    let repeated = parse_cloud_assembly(MANIFEST, &files);
    assert_eq!(first, repeated);
    let outcomes = first.as_ref().ok();

    assert_eq!(outcomes.map(|item_outcomes| item_outcomes.len()), Some(2));
    let app = outcomes.and_then(|inner_outcomes| stack_outcome(inner_outcomes, "Stack-app"));
    assert_eq!(
        app.map(|outcome| outcome.as_ref().map(|artifact| (
            artifact.artifact_id.as_str(),
            artifact.template_path.as_str(),
            artifact.template_bytes
        ))),
        Some(Ok((
            "Stack-app",
            "Stack-app.template.json",
            template.as_slice()
        )))
    );
    let missing = outcomes.and_then(|inner_outcomes| {
        inner_outcomes.iter().find(|outcome| {
            matches!(outcome, Err(ArtifactError::MissingTemplate(path)) if path == "missing.json")
        })
    });
    assert_eq!(
        missing.map(|outcome| outcome.as_ref()),
        Some(Err(&ArtifactError::MissingTemplate(
            "missing.json".to_owned()
        )))
    );
}

#[test]
fn cdk_assembly_preserves_valid_result_when_later_reference_is_missing() {
    let template: &[u8] = b"template bytes";
    let files = [ArtifactFile {
        path: "Stack-app.template.json",
        bytes: template,
    }];

    let result = parse_cloud_assembly(MANIFEST, &files);
    let outcomes = result.as_ref().ok();

    assert_eq!(outcomes.map(|item_outcomes| item_outcomes.len()), Some(2));
    let app = outcomes.and_then(|inner_outcomes| stack_outcome(inner_outcomes, "Stack-app"));
    assert_eq!(
        app.map(|outcome| outcome.as_ref().map(|artifact| artifact.template_bytes)),
        Some(Ok(template))
    );
    let missing = outcomes.and_then(|inner_outcomes| {
        inner_outcomes.iter().find(|outcome| {
            matches!(outcome, Err(ArtifactError::MissingTemplate(path)) if path == "missing.json")
        })
    });
    assert_eq!(
        missing.map(|outcome| outcome.as_ref()),
        Some(Err(&ArtifactError::MissingTemplate(
            "missing.json".to_owned()
        )))
    );
}

#[test]
fn cdk_assembly_accepts_a_valid_manifest_with_no_stacks() {
    assert_eq!(
        parse_cloud_assembly(br#"{"artifacts":{}}"#, &[]),
        Ok(Vec::<Result<StackArtifact<'_>, ArtifactError>>::new().into_boxed_slice())
    );
    assert_eq!(
        parse_cloud_assembly(
            br#"{"artifacts":{"Asset":{"type":"cdk:asset-manifest"}}}"#,
            &[],
        ),
        Ok(Vec::<Result<StackArtifact<'_>, ArtifactError>>::new().into_boxed_slice())
    );
}

#[test]
fn declaration_consumer_requires_every_referenced_template() -> Result<(), StackError> {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
    let app = ArtifactFile {
        path: "Stack-app.template.json",
        bytes: template,
    };
    let extra = ArtifactFile {
        path: "missing.json",
        bytes: br#"{"Resources":{}}"#,
    };
    let stacks = declared_stacks(MANIFEST, &[app, extra])?;
    assert_eq!(stacks.len(), 2);
    let bucket = stacks
        .iter()
        .find(|s| s.artifact.artifact_id.as_str() == "Stack-app");
    assert_eq!(
        bucket
            .and_then(|s| s.resources.first())
            .map(|r| (r.logical_id.as_str(), r.resource_type.as_str())),
        Some(("Bucket", "AWS::S3::Bucket"))
    );
    assert_eq!(
        declared_stacks(MANIFEST, &[app]),
        Err(StackError::Artifact(ArtifactError::MissingTemplate(
            "missing.json".into()
        )))
    );
    assert!(matches!(
        declared_stacks(MANIFEST, &[app, ArtifactFile { bytes: b"{", ..extra }]),
        Err(StackError::Template { id, source: inventory_assessment::iac::cloudformation_resources::TemplateError::MalformedJson })
            if id.as_str() == "Stack-missing"
    ));
    assert_eq!(declared_stacks(MANIFEST, &[extra, app])?, stacks);
    assert!(declared_stacks(br#"{"artifacts":{}}"#, &[])?.is_empty());
    Ok(())
}

#[test]
fn cdk_assembly_rejects_malformed_top_level_manifest() {
    for manifest in [
        b"{".as_slice(),
        br#"{"artifacts":[]}"#.as_slice(),
        br#"{"artifacts":{"A":{}}}"#.as_slice(),
        br#"{"artifacts":{"A":3}}"#.as_slice(),
        br#"{"artifacts":{"A":{"type":""}}}"#.as_slice(),
        br#"{"artifacts":{"A":{"type":3}}}"#.as_slice(),
        br#"{}"#.as_slice(),
        b"[]".as_slice(),
        b"null".as_slice(),
    ] {
        assert_eq!(
            parse_cloud_assembly(manifest, &[]),
            Err(AssemblyError::MalformedManifest)
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn cdk_assembly_matches_manifest_and_supplied_file_facts(
        artifact_id in prop_oneof![Just(String::new()), "[a-z]{1,8}"],
        is_stack in any::<bool>(),
        reference_case in 0_u8..5,
        paths in prop::collection::vec(
            prop_oneof![Just("template.json".to_owned()), "[a-z]{1,8}\\.json"],
            0..8
        )
    ) {
        let files = paths
            .iter()
            .map(|path| ArtifactFile {
                path,
                bytes: b"template",
            })
            .collect::<Vec<_>>();
        let properties = match reference_case {
            0 => serde_json::json!({}),
            1 => serde_json::json!({"templateFile": "template.json"}),
            2 => serde_json::json!({"templateFile": ""}),
            3 => serde_json::json!({"templateFile": 7}),
            _ => serde_json::json!({"templateFile": "../invalid.json"}),
        };
        let artifact = serde_json::json!({
            "type": if is_stack {
                "aws:cloudformation:stack"
            } else {
                "cdk:asset-manifest"
            },
            "properties": properties,
        });
        let artifacts = [(artifact_id.clone(), artifact)]
            .into_iter()
            .collect::<serde_json::Map<_, _>>();
        let manifest_value = serde_json::json!({"artifacts": artifacts});
        let manifest = match serde_json::to_vec(&manifest_value) {
            Ok(manifest) => manifest,
            Err(error) => {
                prop_assert!(false, "generated manifest must serialize: {error}");
                return Ok(());
            }
        };
        let parsed = match parse_cloud_assembly(&manifest, &files) {
            Ok(parsed) => parsed,
            Err(error) => {
                prop_assert!(false, "generated manifest must parse: {error}");
                return Ok(());
            }
        };

        if !is_stack {
            prop_assert!(parsed.is_empty());
            return Ok(());
        }
        prop_assert_eq!(parsed.len(), 1);
        let outcome = match parsed.first() {
            Some(outcome) => outcome,
            None => {
                prop_assert!(false, "stack artifact result was omitted");
                return Ok(());
            }
        };
        let matches = paths
            .iter()
            .filter(|path| path.as_str() == "template.json")
            .count();
        let expected_error = if artifact_id.is_empty() {
            Some(ArtifactError::InvalidArtifactId)
        } else if reference_case == 0 || reference_case == 3 {
            Some(ArtifactError::MissingTemplateReference)
        } else if reference_case == 2 {
            Some(ArtifactError::InvalidTemplatePath(String::new()))
        } else if reference_case == 4 {
            Some(ArtifactError::InvalidTemplatePath("../invalid.json".to_owned()))
        } else if matches == 0 {
            Some(ArtifactError::MissingTemplate("template.json".to_owned()))
        } else if matches > 1 {
            Some(ArtifactError::AmbiguousTemplate("template.json".to_owned()))
        } else {
            None
        };

        match expected_error {
            Some(error) => prop_assert_eq!(outcome.as_ref(), Err(&error)),
            None => {
                let stack = match outcome {
                    Ok(stack) => stack,
                    Err(error) => {
                        prop_assert!(false, "valid reference rejected: {error}");
                        return Ok(());
                    }
                };
                prop_assert_eq!(stack.artifact_id.as_str(), artifact_id);
                prop_assert_eq!(stack.template_path.as_str(), "template.json");
                prop_assert_eq!(stack.template_bytes, b"template");
            }
        }
    }
}

#[test]
fn cdk_assembly_rejects_invalid_artifact_paths() {
    let invalid_references: &[(&[u8], ArtifactError)] = &[
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":""}}}}"#,
            ArtifactError::InvalidTemplatePath(String::new()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"/absolute/template.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("/absolute/template.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"./template.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("./template.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a//b.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("a//b.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a/../b.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("a/../b.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a/./b.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("a/./b.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a/"}}}}"#,
            ArtifactError::InvalidTemplatePath("a/".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"a\\b.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("a\\b.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"line\nbreak.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("line\nbreak.json".to_owned()),
        ),
        (
            br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"nul\u0000.json"}}}}"#,
            ArtifactError::InvalidTemplatePath("nul\0.json".to_owned()),
        ),
    ];
    for (manifest, expected) in invalid_references {
        assert_eq!(
            parse_cloud_assembly(manifest, &[]),
            Ok(vec![Err(expected.clone())].into_boxed_slice())
        );
    }
}

#[test]
fn cdk_assembly_rejects_missing_or_non_string_template_references() {
    for manifest in [
        br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{}}}}"#.as_slice(),
        br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":[]}}}"#.as_slice(),
        br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":7}}}}"#.as_slice(),
    ] {
        assert_eq!(
            parse_cloud_assembly(manifest, &[]),
            Ok(vec![Err(ArtifactError::MissingTemplateReference)].into_boxed_slice())
        );
    }
}

#[test]
fn cdk_assembly_rejects_empty_identity_and_ambiguous_template() {
    let empty_id =
        br#"{"artifacts":{"":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
    assert_eq!(
        parse_cloud_assembly(empty_id, &[]),
        Ok(vec![Err(ArtifactError::InvalidArtifactId)].into_boxed_slice())
    );

    let duplicate = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
    let files = [
        ArtifactFile {
            path: "template.json",
            bytes: b"first",
        },
        ArtifactFile {
            path: "template.json",
            bytes: b"second",
        },
    ];
    assert_eq!(
        parse_cloud_assembly(duplicate, &files),
        Ok(vec![Err(ArtifactError::AmbiguousTemplate(
            "template.json".to_owned()
        ))]
        .into_boxed_slice())
    );
}
#[test]
fn cdk_assembly_preserves_mixed_sibling_outcomes_and_error_priority() {
    let manifest = br#"{"artifacts":{
        "":{"type":"aws:cloudformation:stack","properties":{}},
        "Stack-reference":{"type":"aws:cloudformation:stack","properties":{}},
        "Stack-path":{"type":"aws:cloudformation:stack","properties":{"templateFile":"../unsafe.json"}},
        "Stack-missing":{"type":"aws:cloudformation:stack","properties":{"templateFile":"missing.json"}},
        "Stack-ambiguous":{"type":"aws:cloudformation:stack","properties":{"templateFile":"duplicate.json"}},
        "Stack-good":{"type":"aws:cloudformation:stack","properties":{"templateFile":"good.json"}}
    }}"#;
    let files = [
        ArtifactFile {
            path: "../unsafe.json",
            bytes: b"invalid path must not resolve",
        },
        ArtifactFile {
            path: "duplicate.json",
            bytes: b"first",
        },
        ArtifactFile {
            path: "duplicate.json",
            bytes: b"second",
        },
        ArtifactFile {
            path: "good.json",
            bytes: b"good",
        },
    ];
    let parsed = parse_cloud_assembly(manifest, &files);
    let outcomes = parsed.as_ref().ok();

    assert_eq!(outcomes.map(|item_outcomes| item_outcomes.len()), Some(6));
    let invalid_id = outcomes.and_then(|inner_outcomes| {
        inner_outcomes
            .iter()
            .find(|outcome| matches!(outcome, Err(ArtifactError::InvalidArtifactId)))
    });
    assert_eq!(
        invalid_id.map(|outcome| outcome.as_ref().err()),
        Some(Some(&ArtifactError::InvalidArtifactId))
    );
    let missing_reference = outcomes.and_then(|inner_outcomes| {
        inner_outcomes
            .iter()
            .find(|outcome| matches!(outcome, Err(ArtifactError::MissingTemplateReference)))
    });
    assert_eq!(
        missing_reference.map(|outcome| outcome.as_ref().err()),
        Some(Some(&ArtifactError::MissingTemplateReference))
    );
    let invalid_path = outcomes.and_then(|inner_outcomes| {
        inner_outcomes.iter().find(|outcome| {
            matches!(outcome, Err(ArtifactError::InvalidTemplatePath(path)) if path == "../unsafe.json")
        })
    });
    assert_eq!(
        invalid_path.map(|outcome| outcome.as_ref().err()),
        Some(Some(&ArtifactError::InvalidTemplatePath(
            "../unsafe.json".to_owned()
        )))
    );
    let missing = outcomes.and_then(|inner_outcomes| {
        inner_outcomes.iter().find(|outcome| {
            matches!(outcome, Err(ArtifactError::MissingTemplate(path)) if path == "missing.json")
        })
    });
    assert_eq!(
        missing.map(|outcome| outcome.as_ref().err()),
        Some(Some(&ArtifactError::MissingTemplate(
            "missing.json".to_owned()
        )))
    );
    let ambiguous = outcomes.and_then(|inner_outcomes| {
        inner_outcomes.iter().find(|outcome| {
            matches!(outcome, Err(ArtifactError::AmbiguousTemplate(path)) if path == "duplicate.json")
        })
    });
    assert_eq!(
        ambiguous.map(|outcome| outcome.as_ref().err()),
        Some(Some(&ArtifactError::AmbiguousTemplate(
            "duplicate.json".to_owned()
        )))
    );
    let good = outcomes.and_then(|inner_outcomes| stack_outcome(inner_outcomes, "Stack-good"));
    assert_eq!(
        good.map(|outcome| {
            outcome.as_ref().map(|artifact| {
                (
                    artifact.artifact_id.as_str(),
                    artifact.template_path.as_str(),
                    artifact.template_bytes,
                )
            })
        }),
        Some(Ok(("Stack-good", "good.json", b"good".as_slice())))
    );
}

use inventory_assessment::iac::cdk_assembly::{
    ArtifactError, ArtifactFile, AssemblyError, parse_cloud_assembly,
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
    let outcomes = match first {
        Ok(outcomes) => outcomes,
        Err(error) => panic!("valid manifest must produce per-stack outcomes: {error}"),
    };

    assert_eq!(outcomes.len(), 2);
    assert_eq!(
        outcomes[0].as_ref().map(|artifact| (
            artifact.artifact_id.as_str(),
            artifact.template_path.as_str(),
            artifact.template_bytes
        )),
        Ok(("Stack-app", "Stack-app.template.json", template))
    );
    assert_eq!(
        outcomes[1],
        Err(ArtifactError::MissingTemplate("missing.json".to_owned()))
    );
}

#[test]
fn cdk_assembly_preserves_valid_result_when_later_reference_is_missing() {
    let template = b"template bytes";
    let files = [ArtifactFile {
        path: "Stack-app.template.json",
        bytes: template,
    }];

    let result = parse_cloud_assembly(MANIFEST, &files);
    let outcomes = match result {
        Ok(outcomes) => outcomes,
        Err(error) => panic!("valid manifest must produce per-stack outcomes: {error}"),
    };

    assert_eq!(outcomes.len(), 2);
    assert_eq!(
        outcomes[0].as_ref().map(|artifact| artifact.template_bytes),
        Ok(template)
    );
    assert_eq!(
        outcomes[1],
        Err(ArtifactError::MissingTemplate("missing.json".to_owned()))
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
fn cdk_assembly_rejects_malformed_top_level_manifest() {
    assert_eq!(
        parse_cloud_assembly(b"{", &[]),
        Err(AssemblyError::MalformedManifest)
    );
    assert_eq!(
        parse_cloud_assembly(br#"{"artifacts":[]}"#, &[]),
        Err(AssemblyError::MalformedManifest)
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn cdk_assembly_matches_reference_only_to_one_supplied_path(
        paths in prop::collection::vec("[a-z]{1,8}\\.json", 0..8)
    ) {
        let files = paths
            .iter()
            .map(|path| ArtifactFile {
                path,
                bytes: b"template",
            })
            .collect::<Vec<_>>();
        let matches = paths
            .iter()
            .filter(|path| path.as_str() == "template.json")
            .count();
        let manifest = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
        let parsed = parse_cloud_assembly(manifest, &files);
        let outcomes = match parsed {
            Ok(outcomes) => outcomes,
            Err(error) => {
                prop_assert!(false, "valid manifest was rejected: {error}");
                return Ok(());
            }
        };
        prop_assert_eq!(outcomes.len(), 1);
        let outcome = match outcomes.first() {
            Some(outcome) => outcome,
            None => {
                prop_assert!(false, "stack outcome was omitted");
                return Ok(());
            }
        };

        match (matches, outcome) {
            (0, Err(ArtifactError::MissingTemplate(path))) => {
                prop_assert_eq!(path, "template.json");
            }
            (1, Ok(stack)) => {
                prop_assert_eq!(stack.artifact_id.as_str(), "Stack");
                prop_assert_eq!(stack.template_path.as_str(), "template.json");
                prop_assert_eq!(stack.template_bytes, b"template");
            }
            (count, Err(ArtifactError::AmbiguousTemplate(path))) if count > 1 => {
                prop_assert_eq!(path, "template.json");
            }
            _ => prop_assert!(false, "template resolution disagrees with path-count oracle"),
        }
    }
}

#[test]
fn cdk_assembly_rejects_unsafe_and_ambiguous_template_paths() {
    let empty_id =
        br#"{"artifacts":{"":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
    assert_eq!(
        parse_cloud_assembly(empty_id, &[]),
        Ok(vec![Err(ArtifactError::InvalidArtifactId)].into_boxed_slice())
    );

    let traversal = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"../outside.json"}}}}"#;
    assert_eq!(
        parse_cloud_assembly(traversal, &[]),
        Ok(vec![Err(ArtifactError::InvalidTemplatePath(
            "../outside.json".to_owned()
        ))]
        .into_boxed_slice())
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

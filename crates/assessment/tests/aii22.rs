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

use inventory_assessment::iac::cdk_assembly::ArtifactFile;
use inventory_assessment::iac::cdk_declarations::{
    AssemblyCoverage, AssemblyDeclarations, DeclarationError,
};
use inventory_assessment::iac::cdk_ingest::{
    CdkAssemblyEvidence, CdkIngestError, ingest_cdk_assembly,
};

const VALID_MANIFEST: &[u8] = br#"{"artifacts":{
    "ApiStack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/api.json"}},
    "DataStack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"templates/data.json"}}
}}"#;
const API_TEMPLATE: &[u8] = br#"{"Resources":{"ApiQueue":{"Type":"AWS::SQS::Queue"}}}"#;
const DATA_TEMPLATE: &[u8] = br#"{"Resources":{"DataBucket":{"Type":"AWS::S3::Bucket"}}}"#;
const DECOY_TEMPLATE: &[u8] = br#"{"Resources":{"Decoy":{"Type":"AWS::S3::Bucket"}}}"#;
const EXPECTED_DECLARATIONS: &[(&str, &str, &str, &str)] = &[
    (
        "ApiStack",
        "templates/api.json",
        "ApiQueue",
        "AWS::SQS::Queue",
    ),
    (
        "DataStack",
        "templates/data.json",
        "DataBucket",
        "AWS::S3::Bucket",
    ),
];

fn declaration_rows<'a>(
    report: &'a AssemblyDeclarations<'_>,
) -> Vec<(&'a str, &'a str, &'a str, &'a str)> {
    let mut rows = report
        .declarations()
        .map(|declaration| {
            (
                declaration.artifact_id,
                declaration.template_path,
                declaration.resource.logical_id.as_str(),
                declaration.resource.resource_type.as_str(),
            )
        })
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows
}

fn valid_files() -> [ArtifactFile<'static>; 3] {
    [
        ArtifactFile {
            path: "templates/data.json",
            bytes: DATA_TEMPLATE,
        },
        ArtifactFile {
            path: "templates/decoy.json",
            bytes: DECOY_TEMPLATE,
        },
        ArtifactFile {
            path: "templates/api.json",
            bytes: API_TEMPLATE,
        },
    ]
}

#[test]
fn absent_assembly_remains_unobserved() {
    assert!(matches!(ingest_cdk_assembly(None), Ok(None)));
}

#[test]
fn malformed_assembly_is_rejected_at_the_public_boundary() {
    for manifest in [b"{".as_slice(), br#"{"artifacts":[]}"#] {
        assert!(matches!(
            ingest_cdk_assembly(Some(CdkAssemblyEvidence {
                manifest,
                files: &[],
            })),
            Err(CdkIngestError::Assembly(
                inventory_assessment::iac::cdk_assembly::AssemblyError::MalformedManifest
            ))
        ));
    }
}

#[test]
fn valid_invalid_valid_ingestion_preserves_stack_identity_and_never_reuses_stale_results() {
    let valid_files = valid_files();
    let valid_evidence = CdkAssemblyEvidence {
        manifest: VALID_MANIFEST,
        files: &valid_files,
    };

    let accepted_before = ingest_cdk_assembly(Some(valid_evidence))
        .expect("valid supplied templates should be accepted")
        .expect("supplied assembly should produce a report");
    assert_eq!(accepted_before.coverage(), AssemblyCoverage::Complete);
    assert_eq!(declaration_rows(&accepted_before), EXPECTED_DECLARATIONS);

    let incomplete_files = [
        ArtifactFile {
            path: "templates/api.json",
            bytes: API_TEMPLATE,
        },
        ArtifactFile {
            path: "templates/other-data.json",
            bytes: DECOY_TEMPLATE,
        },
    ];
    let incomplete_evidence = CdkAssemblyEvidence {
        manifest: VALID_MANIFEST,
        files: &incomplete_files,
    };

    let Err(CdkIngestError::IncompleteCoverage(partial)) =
        ingest_cdk_assembly(Some(incomplete_evidence))
    else {
        panic!("missing template evidence should return its partial coverage report");
    };
    assert_eq!(partial.coverage(), AssemblyCoverage::Partial);
    assert_eq!(
        declaration_rows(&partial),
        vec![(
            "ApiStack",
            "templates/api.json",
            "ApiQueue",
            "AWS::SQS::Queue"
        )]
    );
    let [api_stack, data_stack] = partial.stacks() else {
        panic!("expected both manifest stacks in the partial report");
    };
    assert_eq!(api_stack.artifact_id(), "ApiStack");
    assert!(api_stack.resources().is_ok());
    assert_eq!(data_stack.artifact_id(), "DataStack");
    assert!(matches!(
        data_stack.resources(),
        Err(DeclarationError::Artifact(
            inventory_assessment::iac::cdk_assembly::ArtifactError::MissingTemplate(path)
        )) if path == "templates/data.json"
    ));

    let accepted_after = ingest_cdk_assembly(Some(valid_evidence))
        .expect("valid supplied templates should be accepted after rejection")
        .expect("the rejected assembly must not leave an empty or stale result");
    assert_eq!(accepted_after.coverage(), AssemblyCoverage::Complete);
    assert_eq!(declaration_rows(&accepted_after), EXPECTED_DECLARATIONS);
}

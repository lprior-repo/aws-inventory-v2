use super::{CdkAssemblyEvidence, CdkIngestError, ingest_cdk_assembly};
use crate::iac::cdk_assembly::ArtifactFile;
use crate::iac::cdk_declarations::AssemblyCoverage;

#[kani::proof]
#[kani::unwind(26)]
fn absent_invalid_and_partial_inputs_are_not_published() {
    let state: u8 = kani::any();
    let result = match state {
        0 => ingest_cdk_assembly(None),
        1 => ingest_cdk_assembly(Some(CdkAssemblyEvidence {
            manifest: b"{",
            files: &[],
        })),
        2 => ingest_cdk_assembly(Some(CdkAssemblyEvidence {
            manifest: b"[]",
            files: &[],
        })),
        _ => ingest_cdk_assembly(Some(CdkAssemblyEvidence {
            manifest: br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#,
            files: &[],
        })),
    };
    match state {
        0 => assert!(matches!(&result, Ok(None))),
        1 | 2 => assert!(matches!(
            &result,
            Err(CdkIngestError::Assembly(
                crate::iac::cdk_assembly::AssemblyError::MalformedManifest
            ))
        )),
        _ => assert!(matches!(
            &result,
            Err(CdkIngestError::IncompleteCoverage(report))
                if report.coverage() == AssemblyCoverage::Partial
                    && report.declarations().next().is_none()
        )),
    }
    kani::cover!(state == 0);
    kani::cover!(state == 1);
    kani::cover!(state == 2);
    kani::cover!(state == 3);
}

#[kani::proof]
#[kani::unwind(26)]
fn supplied_complete_assembly_publishes_all_declarations() {
    let file = ArtifactFile {
        path: "template.json",
        bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
    };
    let evidence = CdkAssemblyEvidence {
        manifest: br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#,
        files: &[file],
    };
    let result = ingest_cdk_assembly(Some(evidence));
    let Some(Some(report)) = result.as_ref().ok() else {
        assert!(false);
        return;
    };
    assert_eq!(report.coverage(), AssemblyCoverage::Complete);
    let mut declarations = report.declarations();
    let declaration = declarations.next();
    assert!(matches!(declaration, Some(row)
        if row.artifact_id == "Stack"
            && row.template_path == "template.json"
            && row.resource.logical_id.as_str() == "Bucket"
            && row.resource.resource_type.as_str() == "AWS::S3::Bucket"));
    assert!(declarations.next().is_none());
    kani::cover!(result.is_ok());
}

#[kani::proof]
#[kani::unwind(26)]
fn missing_template_fails_closed_after_a_valid_assembly() {
    let supplied = ArtifactFile {
        path: "template.json",
        bytes: br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#,
    };
    let valid = CdkAssemblyEvidence {
        manifest: br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#,
        files: &[supplied],
    };
    let accepted = ingest_cdk_assembly(Some(valid));
    assert!(
        matches!(accepted, Ok(Some(report)) if report.coverage() == AssemblyCoverage::Complete)
    );

    let missing = CdkAssemblyEvidence {
        manifest: br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#,
        files: &[],
    };
    let rejected = ingest_cdk_assembly(Some(missing));
    assert!(matches!(rejected,
        Err(CdkIngestError::IncompleteCoverage(report))
            if report.coverage() == AssemblyCoverage::Partial
                && report.declarations().next().is_none()
                && matches!(report.stacks(), [row]
                    if matches!(row.resources(), Err(crate::iac::cdk_declarations::DeclarationError::Artifact(
                        crate::iac::cdk_assembly::ArtifactError::MissingTemplate(path)
                    )) if path == "template.json"))));
    kani::cover!(rejected.is_err());
}

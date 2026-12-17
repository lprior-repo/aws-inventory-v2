use super::{
    AssemblyCoverage, AssemblyDeclarations, DeclarationError, TemplateError, project_stack,
};
use crate::iac::cdk_assembly::{ArtifactError, ArtifactFile, AssemblyError, resolve_references};
use crate::iac::cloudformation_resources::declaration_from_fields;

#[kani::proof]
#[kani::unwind(4)]
fn missing_references_report_the_exact_unresolved_stack() {
    let id = if kani::any::<bool>() { "A" } else { "B" };
    let path = if kani::any::<bool>() { "a" } else { "b" };
    let unresolved = Err(ArtifactError::MissingTemplate(path.to_owned()));
    let row = project_stack(id, unresolved, |_| {
        assert!(false);
        Ok(Box::default())
    });
    let report = AssemblyDeclarations::from_outcomes(vec![row]);
    assert!(report.declarations().next().is_none());
    assert!(report.coverage() == AssemblyCoverage::Partial);
    assert!(
        matches!(report.stacks(), [row] if row.artifact_id() == id && matches!(
            row.resources(), Err(DeclarationError::Artifact(ArtifactError::MissingTemplate(actual))) if actual == path
        ))
    );
    kani::cover!(report.coverage() == AssemblyCoverage::Partial && id == "A" && path == "b");
    kani::cover!(report.coverage() == AssemblyCoverage::Partial && id == "B" && path == "a");
}

#[kani::proof]
#[kani::unwind(4)]
fn no_stack_references_preserve_coverage_unless_the_kind_is_absent() {
    let kind = kani::any::<bool>().then_some("asset");
    let present = kani::any::<bool>();
    let entries = present.then_some(("A", kind, Some("a"))).into_iter();
    let result = resolve_references(entries, &[], |id, resolved| {
        assert!(false);
        Ok(project_stack(id, resolved, |_| Ok(Box::default())))
    });
    if present && kind.is_none() {
        assert!(matches!(result, Err(AssemblyError::MalformedManifest)));
        kani::cover!(result.is_err());
        return;
    }
    let Ok(stacks) = result else {
        assert!(false);
        return;
    };
    let report = AssemblyDeclarations::from_outcomes(stacks);
    assert!(report.declarations().next().is_none());
    assert!(report.stacks().is_empty());
    assert!(report.coverage() == AssemblyCoverage::Complete);
    kani::cover!(!present && report.coverage() == AssemblyCoverage::Complete);
    kani::cover!(present && report.coverage() == AssemblyCoverage::Complete);
}

#[kani::proof]
#[kani::unwind(4)]
fn empty_parsed_template_is_not_a_failed_template() {
    let failed = kani::any::<bool>();
    let parsed = if failed {
        Err(TemplateError::MalformedJson)
    } else {
        Ok(Box::default())
    };
    let row = project_stack(
        "A",
        Ok(ArtifactFile {
            path: "a",
            bytes: b"",
        }),
        |_| parsed,
    );
    let report = AssemblyDeclarations::from_outcomes(vec![row]);
    assert!(report.declarations().next().is_none());
    assert_eq!(report.coverage() == AssemblyCoverage::Partial, failed);
    assert!(
        matches!(report.stacks(), [row] if row.artifact_id() == "A" && row.resources().is_err() == failed)
    );
    kani::cover!(failed && report.coverage() == AssemblyCoverage::Partial);
    kani::cover!(!failed && report.coverage() == AssemblyCoverage::Complete);
}

#[kani::proof]
#[kani::unwind(26)]
fn supplied_stack_binds_decoded_declaration_to_its_own_manifest_id() {
    let id = if kani::any::<bool>() { "A" } else { "B" };
    let file = ArtifactFile {
        path: "a",
        bytes: br#"{"Resources":{"X":{"Type":"A::B"}}}"#,
    };
    let decoy = ArtifactFile {
        path: "b",
        bytes: br#"{"Resources":{"Y":{"Type":"A::B"}}}"#,
    };
    let entries = std::iter::once((id, Some("aws:cloudformation:stack"), Some("a")));
    let result = resolve_references(entries, &[decoy, file], |origin, resolved| {
        assert!(matches!(&resolved, Ok(found) if found.path == "a"));
        Ok(project_stack(origin, resolved, |bytes| {
            assert!(std::ptr::eq(bytes, file.bytes));
            declaration_from_fields("X", "A::B", None)
                .map(|row| Vec::from([row]).into_boxed_slice())
        }))
    });
    let Ok(rows) = result else {
        assert!(false);
        return;
    };
    let report = AssemblyDeclarations::from_outcomes(rows);
    assert_eq!(report.coverage(), AssemblyCoverage::Complete);
    let mut rows = report.declarations();
    let first = rows.next();
    assert!(
        matches!(&first, Some(row) if row.artifact_id == id && row.resource.logical_id.as_str() == "X" && row.resource.resource_type.as_str() == "A::B")
    );
    assert!(rows.next().is_none());
    kani::cover!(matches!(first, Some(row) if row.artifact_id == "B"));
}

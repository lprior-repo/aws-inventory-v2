use super::cdk_assembly::{
    ArtifactError, ArtifactFile, AssemblyError, MAX_DECLARATIONS, MAX_TEMPLATE_WORK,
    charge_template, map_assembly,
};
use super::cloudformation_resources::{CfnDeclaration, TemplateError, parse_with_budget};
use thiserror::Error;

mod decision;
#[cfg(kani)]
mod proofs;

pub use decision::AssemblyCoverage;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DeclarationError {
    #[error(transparent)]
    Artifact(#[from] ArtifactError),
    #[error(transparent)]
    Template(#[from] TemplateError),
}

pub type StackDeclarations = decision::Outcome<CfnDeclaration, DeclarationError>;
pub type TaggedDeclaration<'a> = decision::Tagged<'a, CfnDeclaration>;
pub type AssemblyDeclarations = decision::Report<CfnDeclaration, DeclarationError>;

impl AssemblyDeclarations {
    pub fn declarations(&self) -> impl Iterator<Item = TaggedDeclaration<'_>> {
        let mut cursor = (0, 0);
        std::iter::from_fn(move || {
            let (row, next) = self.next_declaration(cursor)?;
            cursor = next;
            Some(row)
        })
    }
}

pub fn extract_declarations(
    manifest: &[u8],
    files: &[ArtifactFile<'_>],
) -> Result<AssemblyDeclarations, AssemblyError> {
    let mut work = MAX_TEMPLATE_WORK;
    let mut remaining = MAX_DECLARATIONS;
    let rows = map_assembly(manifest, files, |id, artifact| {
        Ok(project_stack(id, artifact, |bytes| {
            charge_template(&mut work, bytes.len()).map_err(|_| TemplateError::LimitExceeded)?;
            let resources = parse_with_budget(bytes, remaining)?;
            remaining = remaining.saturating_sub(resources.len());
            Ok(resources)
        }))
    })?;
    Ok(AssemblyDeclarations::from_outcomes(rows))
}

fn project_stack(
    id: &str,
    artifact: Result<ArtifactFile<'_>, ArtifactError>,
    decode: impl FnOnce(&[u8]) -> Result<Box<[CfnDeclaration]>, TemplateError>,
) -> StackDeclarations {
    let parsed = artifact
        .map_err(DeclarationError::Artifact)
        .and_then(|file| {
            decode(file.bytes)
                .map(Vec::from)
                .map_err(DeclarationError::Template)
        });
    StackDeclarations::new(id.to_owned(), parsed)
}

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

pub type StackDeclarations<'a> = decision::Outcome<'a, CfnDeclaration, DeclarationError>;
pub type TaggedDeclaration<'a> = decision::Tagged<'a, CfnDeclaration>;
pub type AssemblyDeclarations<'a> = decision::Report<'a, CfnDeclaration, DeclarationError>;

struct DeclarationCursor<'r, 'a, R, E> {
    report: &'r decision::Report<'a, R, E>,
    cursor: (usize, usize),
}

impl<'r, 'a, R, E> Iterator for DeclarationCursor<'r, 'a, R, E> {
    type Item = decision::Tagged<'r, R>;

    fn next(&mut self) -> Option<Self::Item> {
        let (row, next) = self.report.next_declaration(self.cursor)?;
        self.cursor = next;
        Some(row)
    }
}

impl AssemblyDeclarations<'_> {
    pub fn declarations(&self) -> impl Iterator<Item = TaggedDeclaration<'_>> {
        DeclarationCursor {
            report: self,
            cursor: (0, 0),
        }
    }
}

pub fn extract_declarations<'a>(
    manifest: &[u8],
    files: &[ArtifactFile<'a>],
) -> Result<AssemblyDeclarations<'a>, AssemblyError> {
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

fn project_stack<'a>(
    id: &str,
    artifact: Result<ArtifactFile<'a>, ArtifactError>,
    decode: impl FnOnce(&[u8]) -> Result<Box<[CfnDeclaration]>, TemplateError>,
) -> StackDeclarations<'a> {
    let parsed = artifact
        .map_err(DeclarationError::Artifact)
        .and_then(|file| {
            decode(file.bytes)
                .map(|resources| (file.path, Vec::from(resources)))
                .map_err(DeclarationError::Template)
        });
    StackDeclarations::new(id.to_owned(), parsed)
}

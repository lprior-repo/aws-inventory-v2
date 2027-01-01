use super::cdk_assembly::{ArtifactFile, AssemblyError};
use super::cdk_declarations::{AssemblyDeclarations, extract_declarations};
use thiserror::Error;

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug)]
pub struct CdkAssemblyEvidence<'a> {
    pub manifest: &'a [u8],
    pub files: &'a [ArtifactFile<'a>],
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CdkIngestError<'a> {
    #[error("CDK assembly parsing failed: {0}")]
    Assembly(#[from] AssemblyError),
    #[error("CDK assembly does not have complete artifact coverage")]
    IncompleteCoverage(AssemblyDeclarations<'a>),
}

pub fn ingest_cdk_assembly<'a>(
    evidence: Option<CdkAssemblyEvidence<'a>>,
) -> Result<Option<AssemblyDeclarations<'a>>, CdkIngestError<'a>> {
    let Some(present_evidence) = evidence else {
        return Ok(None);
    };
    let declarations = extract_declarations(present_evidence.manifest, present_evidence.files)?;
    if decision::can_publish(declarations.coverage()) {
        Ok(Some(declarations))
    } else {
        Err(CdkIngestError::IncompleteCoverage(declarations))
    }
}

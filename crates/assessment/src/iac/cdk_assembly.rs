use super::cloudformation_resources::{CfnDeclaration, TemplateError, parse_template};
use decision::Rejection;
use serde_json::Value;
use thiserror::Error;

mod decision;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArtifactFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StackArtifactId(String);

impl StackArtifactId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArtifactPath(String);

impl ArtifactPath {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StackArtifact<'a> {
    pub artifact_id: StackArtifactId,
    pub template_path: ArtifactPath,
    pub template_bytes: &'a [u8],
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ArtifactError {
    #[error("stack artifact has an empty identity")]
    InvalidArtifactId,
    #[error("stack artifact has no templateFile reference")]
    MissingTemplateReference,
    #[error("template reference is not a safe relative artifact path: {0}")]
    InvalidTemplatePath(String),
    #[error("referenced template was not supplied: {0}")]
    MissingTemplate(String),
    #[error("more than one supplied file matches template path: {0}")]
    AmbiguousTemplate(String),
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum AssemblyError {
    #[error("cloud assembly manifest is malformed or has no artifacts object")]
    MalformedManifest,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DeclaredStack<'a> {
    pub artifact: StackArtifact<'a>,
    pub resources: Box<[CfnDeclaration]>,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum StackError {
    #[error(transparent)]
    Manifest(#[from] AssemblyError),
    #[error(transparent)]
    Artifact(#[from] ArtifactError),
    #[error("invalid template for {id:?}: {source}")]
    Template {
        id: StackArtifactId,
        source: TemplateError,
    },
}

pub fn declared_stacks<'a>(
    manifest: &[u8],
    files: &[ArtifactFile<'a>],
) -> Result<Box<[DeclaredStack<'a>]>, StackError> {
    parse_cloud_assembly(manifest, files)?
        .into_vec()
        .into_iter()
        .map(|resolved| {
            let artifact = resolved?;
            match parse_template(artifact.template_bytes) {
                Ok(resources) => Ok(DeclaredStack {
                    artifact,
                    resources,
                }),
                Err(source) => Err(StackError::Template {
                    id: artifact.artifact_id,
                    source,
                }),
            }
        })
        .collect()
}

pub fn parse_cloud_assembly<'a>(
    manifest: &[u8],
    files: &[ArtifactFile<'a>],
) -> Result<Box<[Result<StackArtifact<'a>, ArtifactError>]>, AssemblyError> {
    let value: Value =
        serde_json::from_slice(manifest).map_err(|_| AssemblyError::MalformedManifest)?;
    let artifacts = value
        .get("artifacts")
        .and_then(Value::as_object)
        .ok_or(AssemblyError::MalformedManifest)?;

    let references = artifacts.iter().map(|(id, artifact)| {
        let kind = artifact.get("type").and_then(Value::as_str);
        let path = artifact
            .get("properties")
            .and_then(|properties| properties.get("templateFile"))
            .and_then(Value::as_str);
        (id.as_str(), kind, path)
    });
    resolve_references(references, files)
}

fn resolve_references<'a, 'm>(
    references: impl Iterator<Item = (&'m str, Option<&'m str>, Option<&'m str>)>,
    files: &[ArtifactFile<'a>],
) -> Result<Box<[Result<StackArtifact<'a>, ArtifactError>]>, AssemblyError> {
    let mut artifacts = Vec::new();
    for (id, kind, path) in references {
        match kind {
            Some("aws:cloudformation:stack") => artifacts.push(resolve_stack(id, path, files)),
            Some(kind) if !kind.is_empty() => {}
            _ => return Err(AssemblyError::MalformedManifest),
        }
    }
    Ok(artifacts.into_boxed_slice())
}

fn resolve_stack<'a>(
    artifact_id: &str,
    template_path: Option<&str>,
    files: &[ArtifactFile<'a>],
) -> Result<StackArtifact<'a>, ArtifactError> {
    let identity = (!artifact_id.is_empty()).then_some(artifact_id);
    let safe = template_path.is_some_and(valid_artifact_path);
    let mut matches = files.iter().filter(|file| Some(file.path) == template_path);
    let file = if safe && identity.is_some() {
        matches.next()
    } else {
        None
    };
    let duplicate = file.is_some() && matches.next().is_some();
    match decision::resolve(identity, template_path, safe, file, duplicate) {
        Ok((id, path, file)) => Ok(StackArtifact {
            artifact_id: StackArtifactId(id.to_owned()),
            template_path: ArtifactPath(path.to_owned()),
            template_bytes: file.bytes,
        }),
        Err(Rejection::InvalidIdentity) => Err(ArtifactError::InvalidArtifactId),
        Err(Rejection::NoReference) => Err(ArtifactError::MissingTemplateReference),
        Err(Rejection::InvalidPath(path)) => {
            Err(ArtifactError::InvalidTemplatePath(path.to_owned()))
        }
        Err(Rejection::Missing(path)) => Err(ArtifactError::MissingTemplate(path.to_owned())),
        Err(Rejection::Ambiguous(path)) => Err(ArtifactError::AmbiguousTemplate(path.to_owned())),
    }
}

fn valid_artifact_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && !path.chars().any(char::is_control)
}

#[cfg(kani)]
mod verification {
    use super::{ArtifactError, ArtifactFile, AssemblyError, resolve_references};

    #[kani::proof]
    #[kani::unwind(26)]
    fn zero_and_single_manifest_entry_outcomes() {
        let empty = resolve_references(std::iter::empty(), &[]);
        assert!(matches!(&empty, Ok(items) if items.is_empty()));
        kani::cover!(empty.is_ok());
        let kind = match kani::any::<u8>() {
            0 => None,
            1 => Some("asset"),
            _ => Some("aws:cloudformation:stack"),
        };
        let supplied = kani::any::<bool>();
        let files = [ArtifactFile {
            path: "a",
            bytes: b"x",
        }];
        let refs = std::iter::once(("A", kind, Some("a")));
        let parsed = resolve_references(refs, if supplied { &files } else { &[] });
        match kind {
            None => {
                assert!(matches!(parsed, Err(AssemblyError::MalformedManifest)));
                kani::cover!(parsed.is_err());
            }
            Some("asset") => {
                assert!(matches!(&parsed, Ok(items) if items.is_empty()));
                kani::cover!(parsed.is_ok());
            }
            _ => {
                let outcome = parsed.as_deref().ok().and_then(|items| items.first());
                assert!(matches!(&parsed, Ok(items) if items.len() == 1));
                if supplied {
                    assert!(
                        matches!(outcome, Some(Ok(stack)) if stack.artifact_id.as_str() == "A"
                        && stack.template_path.as_str() == "a" && stack.template_bytes == b"x")
                    );
                    kani::cover!(supplied);
                } else {
                    assert!(
                        matches!(outcome, Some(Err(ArtifactError::MissingTemplate(p))) if p == "a")
                    );
                    kani::cover!(!supplied);
                }
            }
        }
    }
}

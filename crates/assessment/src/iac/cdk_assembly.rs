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

    Ok(artifacts
        .iter()
        .filter_map(|(artifact_id, artifact)| {
            (artifact.get("type").and_then(Value::as_str) == Some("aws:cloudformation:stack"))
                .then(|| resolve_stack(artifact_id, artifact, files))
        })
        .collect::<Vec<_>>()
        .into_boxed_slice())
}

fn resolve_stack<'a>(
    artifact_id: &str,
    artifact: &Value,
    files: &[ArtifactFile<'a>],
) -> Result<StackArtifact<'a>, ArtifactError> {
    if artifact_id.is_empty() {
        return Err(ArtifactError::InvalidArtifactId);
    }
    let template_path = artifact
        .get("properties")
        .and_then(|properties| properties.get("templateFile"))
        .and_then(Value::as_str)
        .ok_or(ArtifactError::MissingTemplateReference)?;
    if !valid_artifact_path(template_path) {
        return Err(ArtifactError::InvalidTemplatePath(template_path.to_owned()));
    }

    let matching_files = files
        .iter()
        .filter(|file| file.path == template_path)
        .count();
    if !decision::one_template_match(matching_files) {
        return match matching_files {
            0 => Err(ArtifactError::MissingTemplate(template_path.to_owned())),
            _ => Err(ArtifactError::AmbiguousTemplate(template_path.to_owned())),
        };
    }

    let file = files.iter().find(|file| file.path == template_path);
    match file {
        Some(file) => Ok(StackArtifact {
            artifact_id: StackArtifactId(artifact_id.to_owned()),
            template_path: ArtifactPath(template_path.to_owned()),
            template_bytes: file.bytes,
        }),
        None => Err(ArtifactError::MissingTemplate(template_path.to_owned())),
    }
}

#[cfg(kani)]
mod verification {
    use super::{ArtifactError, ArtifactFile, AssemblyError, parse_cloud_assembly};

    #[kani::proof]
    #[kani::unwind(256)]
    fn supplied_assembly_inputs_preserve_empty_valid_missing_and_invalid_outcomes() {
        let choice: u8 = kani::any();
        let valid_files = [ArtifactFile {
            path: "stack.json",
            bytes: b"template",
        }];
        let (manifest, files) = match choice {
            0 => (br#"{"artifacts":{}}"#.as_slice(), &[][..]),
            1 => (
                br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"stack.json"}}}}"#.as_slice(),
                &valid_files[..],
            ),
            2 => (
                br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"missing.json"}}}}"#.as_slice(),
                &valid_files[..],
            ),
            3 => (b"{".as_slice(), &[][..]),
            4 => (
                br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"../escape.json"}}}}"#.as_slice(),
                &[][..],
            ),
            _ => (b"{".as_slice(), &[][..]),
        };

        let outcome = parse_cloud_assembly(manifest, files);
        if choice == 0 {
            assert_eq!(
                outcome,
                Ok(
                    Vec::<Result<super::StackArtifact<'_>, ArtifactError>>::new()
                        .into_boxed_slice()
                )
            );
        } else if choice == 1 {
            let observed = outcome.map(|stacks| {
                (
                    stacks.len(),
                    stacks.first().map(|stack| {
                        stack.as_ref().map(|stack| {
                            (
                                stack.artifact_id.as_str(),
                                stack.template_path.as_str(),
                                stack.template_bytes,
                            )
                        })
                    }),
                )
            });
            assert_eq!(
                observed,
                Ok((1, Some(Ok(("Stack", "stack.json", b"template".as_slice())))))
            );
        } else if choice == 2 {
            assert_eq!(
                outcome,
                Ok(vec![Err(ArtifactError::MissingTemplate(
                    "missing.json".to_owned()
                ))]
                .into_boxed_slice())
            );
        } else if choice == 3 || choice > 4 {
            assert_eq!(outcome, Err(AssemblyError::MalformedManifest));
        } else {
            assert_eq!(
                outcome,
                Ok(vec![Err(ArtifactError::InvalidTemplatePath(
                    "../escape.json".to_owned()
                ))]
                .into_boxed_slice())
            );
        }

        kani::cover!(choice == 0, "zero-stack valid assembly");
        kani::cover!(choice == 1, "one resolved stack");
        kani::cover!(choice == 2, "missing referenced template");
        kani::cover!(choice == 3, "malformed manifest");
        kani::cover!(choice == 4, "unsafe template path");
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

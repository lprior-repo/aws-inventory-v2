use super::cloudformation_resources::{
    CfnDeclaration, MAX_TEMPLATE_BYTES, TemplateError, parse_with_budget,
};
use decision::Rejection;
use serde_json::Value;
use std::collections::BTreeMap;
use thiserror::Error;

mod decision;

pub(super) const MAX_DECLARATIONS: usize = 65_536;
const MAX_STACKS: usize = 1024;
const MAX_FILES: usize = 4096;
const MAX_PATH_BYTES: usize = 4096;
pub(super) const MAX_MANIFEST_BYTES: usize = 2_097_152;
pub(super) const MAX_TEMPLATE_WORK: usize = 16_777_216;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArtifactFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StackArtifactId(String);

impl StackArtifactId {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArtifactPath(String);

impl ArtifactPath {
    #[must_use]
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
    #[error("assembly exceeds the manifest, file, stack or template work budget")]
    LimitExceeded,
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
    let mut remaining = MAX_DECLARATIONS;
    parse_cloud_assembly(manifest, files)?
        .into_vec()
        .into_iter()
        .map(|resolved| {
            let artifact = resolved?;
            match parse_with_budget(artifact.template_bytes, remaining) {
                Ok(resources) => {
                    remaining = remaining.saturating_sub(resources.len());
                    Ok(DeclaredStack {
                        artifact,
                        resources,
                    })
                }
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
    let mut remaining = MAX_TEMPLATE_WORK;
    let stacks = map_assembly(manifest, files, |id, resolved| {
        if let Ok(file) = &resolved {
            charge_template(&mut remaining, file.bytes.len())?;
        }
        Ok(own_artifact(id, resolved))
    })?;
    Ok(stacks.into_boxed_slice())
}

pub(super) fn charge_template(remaining: &mut usize, bytes: usize) -> Result<(), AssemblyError> {
    if bytes <= MAX_TEMPLATE_BYTES {
        *remaining = remaining
            .checked_sub(bytes)
            .ok_or(AssemblyError::LimitExceeded)?;
    }
    Ok(())
}

fn own_artifact<'a>(
    id: &str,
    resolved: Result<ArtifactFile<'a>, ArtifactError>,
) -> Result<StackArtifact<'a>, ArtifactError> {
    resolved.map(|file| StackArtifact {
        artifact_id: StackArtifactId(id.to_owned()),
        template_path: ArtifactPath(file.path.to_owned()),
        template_bytes: file.bytes,
    })
}

pub(super) fn map_assembly<'a, T>(
    manifest: &[u8],
    files: &[ArtifactFile<'a>],
    project: impl FnMut(&str, Result<ArtifactFile<'a>, ArtifactError>) -> Result<T, AssemblyError>,
) -> Result<Vec<T>, AssemblyError> {
    if manifest.len() > MAX_MANIFEST_BYTES || files.len() > MAX_FILES {
        return Err(AssemblyError::LimitExceeded);
    }
    let value =
        super::evidence_json::decode(manifest).map_err(|_| AssemblyError::MalformedManifest)?;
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
    resolve_references(references, files, project)
}

pub(super) fn resolve_references<'a, 'm, T>(
    references: impl Iterator<Item = (&'m str, Option<&'m str>, Option<&'m str>)>,
    files: &[ArtifactFile<'a>],
    mut project: impl FnMut(&str, Result<ArtifactFile<'a>, ArtifactError>) -> Result<T, AssemblyError>,
) -> Result<Vec<T>, AssemblyError> {
    let mut artifacts = Vec::new();
    let mut index = None;
    for (id, kind, path) in references {
        if kind == Some("aws:cloudformation:stack") {
            ensure_stack_capacity(artifacts.len())?;
            let lookup = index.get_or_insert_with(|| TemplateIndex::new(files));
            let resolved = resolve_stack(id, path, lookup);
            artifacts.push(project(id, resolved)?);
            continue;
        }
        if !matches!(kind, Some(present_kind) if !present_kind.is_empty()) {
            return Err(AssemblyError::MalformedManifest);
        }
    }
    Ok(artifacts)
}

fn ensure_stack_capacity(stack_count: usize) -> Result<(), AssemblyError> {
    if stack_count >= MAX_STACKS {
        return Err(AssemblyError::LimitExceeded);
    }
    Ok(())
}

enum TemplateIndex<'files, 'a> {
    Inline(&'files [ArtifactFile<'a>]),
    ByPath(BTreeMap<&'a str, (&'files ArtifactFile<'a>, bool)>),
}

impl<'files, 'a> TemplateIndex<'files, 'a> {
    fn new(files: &'files [ArtifactFile<'a>]) -> Self {
        if files.len() <= 8 {
            return Self::Inline(files);
        }
        let mut paths = BTreeMap::<_, (_, bool)>::new();
        for file in files
            .iter()
            .filter(|file| file.path.len() <= MAX_PATH_BYTES)
        {
            paths
                .entry(file.path)
                .and_modify(|entry| entry.1 = true)
                .or_insert((file, false));
        }
        Self::ByPath(paths)
    }

    fn lookup(&self, path: &str) -> Option<(&'files ArtifactFile<'a>, bool)> {
        match self {
            Self::Inline(files) => {
                let mut hits = files.iter().filter(|file| file.path == path);
                Some((hits.next()?, hits.next().is_some()))
            }
            Self::ByPath(paths) => paths.get(path).copied(),
        }
    }
}

fn resolve_stack<'a>(
    artifact_id: &str,
    template_path: Option<&str>,
    files: &TemplateIndex<'_, 'a>,
) -> Result<ArtifactFile<'a>, ArtifactError> {
    let identity = (!artifact_id.is_empty()).then_some(artifact_id);
    let safe = template_path.is_some_and(valid_artifact_path);
    let found = template_path
        .filter(|_| safe && identity.is_some())
        .and_then(|path| files.lookup(path));
    let (file, duplicate) = match found {
        Some((file, duplicate)) => (Some(file), duplicate),
        None => (None, false),
    };
    match decision::resolve(identity, template_path, safe, file, duplicate) {
        Ok((_, _, matched_file)) => Ok(*matched_file),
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
    if path.len() > MAX_PATH_BYTES {
        return false;
    }
    enum Component {
        Empty,
        Dot,
        Parent,
        Name,
    }
    let mut component = Component::Empty;
    for ch in path.chars() {
        component = match (ch, component) {
            ('\\', _) => return false,
            ('/', Component::Name) => Component::Empty,
            ('/', _) => return false,
            ('.', Component::Empty) => Component::Dot,
            ('.', Component::Dot) => Component::Parent,
            _ if ch.is_control() => return false,
            _ => Component::Name,
        };
    }
    matches!(component, Component::Name)
}

#[cfg(kani)]
mod verification {
    use super::{ArtifactError, ArtifactFile, AssemblyError, own_artifact, resolve_references};

    #[kani::proof]
    #[kani::unwind(4)]
    fn empty_and_non_stack_manifest_entries() {
        let empty = resolve_references(std::iter::empty(), &[], |id, file| {
            Ok(own_artifact(id, file))
        });
        assert!(matches!(&empty, Ok(items) if items.is_empty()));
        kani::cover!(empty.is_ok());
        let kind = kani::any::<bool>().then_some("asset");
        let refs = std::iter::once(("A", kind, Some("a")));
        let parsed = resolve_references(refs, &[], |id, file| Ok(own_artifact(id, file)));
        if kind.is_some() {
            assert!(matches!(&parsed, Ok(items) if items.is_empty()));
            kani::cover!(parsed.is_ok());
        } else {
            assert!(matches!(parsed, Err(AssemblyError::MalformedManifest)));
            kani::cover!(parsed.is_err());
        }
    }

    #[kani::proof]
    #[kani::unwind(26)]
    fn missing_manifest_stack_preserves_template_path() {
        let id = if kani::any::<bool>() { "A" } else { "B" };
        let path = if kani::any::<bool>() { "a" } else { "b" };
        let refs = std::iter::once((id, Some("aws:cloudformation:stack"), Some(path)));
        let parsed = resolve_references(refs, &[], |origin, file| {
            assert!(origin == id);
            Ok(own_artifact(origin, file))
        });
        assert!(
            matches!(parsed.as_deref(), Ok([Err(ArtifactError::MissingTemplate(actual))]) if actual == path)
        );
        kani::cover!(parsed.is_ok() && id == "A" && path == "b");
        kani::cover!(parsed.is_ok() && id == "B" && path == "a");
    }

    #[kani::proof]
    #[kani::unwind(26)]
    fn supplied_manifest_stack_preserves_file_and_identity() {
        let files = [ArtifactFile {
            path: "a",
            bytes: b"x",
        }];
        let refs = std::iter::once(("A", Some("aws:cloudformation:stack"), Some("a")));
        let parsed = resolve_references(refs, &files, |id, file| Ok(own_artifact(id, file)));
        assert!(
            matches!(parsed.as_deref(), Ok([Ok(stack)]) if stack.artifact_id.as_str() == "A"
            && stack.template_path.as_str() == "a" && stack.template_bytes == b"x")
        );
        kani::cover!(parsed.is_ok());
    }
}

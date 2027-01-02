use super::CompileError;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SourcePin {
    pub commit: String,
    pub sha256: [u8; 32],
}

pub(super) fn capture(source: &Path) -> Result<SourcePin, CompileError> {
    let commit = commit(source)?;
    let sha256 = models_sha256(source)?;
    if self::commit(source)? != commit {
        return Err(CompileError::Commit(
            "model source changed during capture".into(),
        ));
    }
    Ok(SourcePin { commit, sha256 })
}

pub(super) fn verify(source: &Path, expected: &SourcePin) -> Result<(), CompileError> {
    if capture(source)? != *expected {
        return Err(CompileError::Commit(
            "model source changed during compilation".into(),
        ));
    }
    Ok(())
}

fn models_sha256(source: &Path) -> Result<[u8; 32], CompileError> {
    let models = source.join("models");
    let files = crate::model_source::discover_models(&models).map_err(commit_error)?;
    let mut hash = Sha256::new();
    hash.update(b"aws-model-source-v1\0");
    for path in files {
        let relative = portable_relative_path(&path, &models)?;
        hash.update(
            u64::try_from(relative.len())
                .map_err(commit_error)?
                .to_le_bytes(),
        );
        hash.update(relative.as_bytes());
        hash_file(&path, &mut hash)?;
    }
    Ok(hash.finalize().into())
}

fn hash_file(path: &Path, hash: &mut Sha256) -> Result<(), CompileError> {
    const MAX_FILE_BYTES: u64 = 67_108_864;
    let mut file = fs::File::open(path).map_err(commit_error)?;
    let length = file.metadata().map_err(commit_error)?.len();
    if length > MAX_FILE_BYTES {
        return Err(CompileError::Commit(format!(
            "model exceeds {MAX_FILE_BYTES} bytes: {}",
            path.display()
        )));
    }
    hash.update(length.to_le_bytes());
    let mut total = 0_u64;
    let mut buffer = [0_u8; 8192];
    let mut bounded = file.by_ref().take(length);
    while let Some(read) = next_chunk(&mut bounded, &mut buffer)? {
        total = total
            .checked_add(u64::try_from(read).map_err(commit_error)?)
            .filter(|item_total| *item_total <= length)
            .ok_or_else(|| CompileError::Commit("model source changed during capture".into()))?;
        hash.update(
            buffer
                .get(..read)
                .ok_or_else(|| CompileError::Commit("invalid model read length".into()))?,
        );
    }
    if total != length {
        return Err(CompileError::Commit(
            "model source changed during capture".into(),
        ));
    }
    if bounded
        .into_inner()
        .read(&mut buffer)
        .map_err(commit_error)?
        != 0
    {
        return Err(CompileError::Commit(
            "model source changed during capture".into(),
        ));
    }
    Ok(())
}

fn next_chunk(reader: &mut impl Read, buffer: &mut [u8]) -> Result<Option<usize>, CompileError> {
    match reader.read(buffer).map_err(commit_error)? {
        0 => Ok(None),
        read => Ok(Some(read)),
    }
}

pub(super) fn commit(source: &Path) -> Result<String, CompileError> {
    repository_root(source)?;
    clean_models(source)?;
    clean_untracked_models(source)?;
    let text = git(source, &["rev-parse", "HEAD"])?;
    let commit = text.trim();
    if commit.len() != 40 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CompileError::Commit(
            "expected a 40-character Git commit".into(),
        ));
    }
    committed_models(source, commit)?;
    Ok(commit.to_owned())
}

fn repository_root(source: &Path) -> Result<(), CompileError> {
    let path = source.canonicalize().map_err(commit_error)?;
    let root = git(source, &["rev-parse", "--show-toplevel"])?;
    let repository = Path::new(root.trim_end_matches(['\r', '\n']))
        .canonicalize()
        .map_err(commit_error)?;
    if path != repository {
        return Err(CompileError::SourceNotRepositoryRoot { path, repository });
    }
    Ok(())
}

fn clean_models(source: &Path) -> Result<(), CompileError> {
    let status = git(
        source,
        &[
            "status",
            "--porcelain",
            "-z",
            "--untracked-files=all",
            "--",
            "models",
        ],
    )?;
    let Some(entry) = status.split('\0').find(|entry| !entry.is_empty()) else {
        return Ok(());
    };
    let path = entry
        .get(3..)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| CompileError::Commit("invalid Git status entry".into()))?;
    Err(CompileError::SourceModified(PathBuf::from(path)))
}

fn clean_untracked_models(source: &Path) -> Result<(), CompileError> {
    let files = git(source, &["ls-files", "--others", "-z", "--", "models"])?;
    match files.split('\0').find(|path| !path.is_empty()) {
        Some(path) => Err(CompileError::SourceModified(PathBuf::from(path))),
        None => Ok(()),
    }
}

fn committed_models(source: &Path, commit: &str) -> Result<(), CompileError> {
    let tree = git(
        source,
        &["ls-tree", "-r", "-z", "--full-tree", commit, "--", "models"],
    )?;
    let mut expected = committed_model_objects(&tree)?;
    let files =
        crate::model_source::discover_models(&source.join("models")).map_err(commit_error)?;
    for batch in files.chunks(32) {
        check_model_batch(source, batch, &mut expected)?;
    }
    if let Some((path, _)) = expected.first_key_value() {
        return Err(CompileError::SourceModified(PathBuf::from(path)));
    }
    Ok(())
}

fn check_model_batch<'a>(
    source: &Path,
    batch: &[PathBuf],
    expected: &mut BTreeMap<&'a str, &'a str>,
) -> Result<(), CompileError> {
    let paths = batch
        .iter()
        .map(|path| portable_relative_path(path, source))
        .collect::<Result<Vec<_>, _>>()?;
    let digests = hash_object_digests(source, &paths)?;
    let mut objects = digests.lines();
    for path in paths {
        verify_model_object(&mut objects, expected, &path)?;
    }
    if objects.next().is_some() {
        return Err(CompileError::Commit(
            "unexpected model object digest".into(),
        ));
    }
    Ok(())
}

fn hash_object_digests(source: &Path, paths: &[String]) -> Result<String, CompileError> {
    let output = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .arg("-C")
        .arg(source)
        .args(["hash-object", "--no-filters", "--"])
        .args(paths)
        .output()
        .map_err(commit_error)?;
    if !output.status.success() {
        return Err(CompileError::Commit(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(commit_error)
}

fn verify_model_object<'a, 'b>(
    objects: &mut impl Iterator<Item = &'a str>,
    expected: &mut BTreeMap<&'b str, &'b str>,
    path: &str,
) -> Result<(), CompileError> {
    let object = objects
        .next()
        .ok_or_else(|| CompileError::Commit("missing model object digest".into()))?;
    match expected.remove(path) {
        None => Err(CompileError::SourceModified(PathBuf::from(path))),
        Some(committed) if committed != object => {
            Err(CompileError::ModelBytesChanged(PathBuf::from(path)))
        }
        Some(_) => Ok(()),
    }
}

fn portable_relative_path(path: &Path, root: &Path) -> Result<String, CompileError> {
    let relative = path.strip_prefix(root).map_err(commit_error)?;
    let mut normalized = String::new();
    for component in relative.components() {
        let Component::Normal(normal_component) = component else {
            return Err(CompileError::Commit("invalid model path".into()));
        };
        let inner_component = normal_component
            .to_str()
            .ok_or_else(|| CompileError::Commit("non-UTF-8 model path".into()))?;
        if !normalized.is_empty() {
            normalized.push('/');
        }
        normalized.push_str(inner_component);
    }
    if normalized.is_empty() {
        return Err(CompileError::Commit("empty model path".into()));
    }
    Ok(normalized)
}

fn committed_model_objects(tree: &str) -> Result<BTreeMap<&str, &str>, CompileError> {
    let mut objects = BTreeMap::new();
    for entry in tree.split('\0').filter(|entry| !entry.is_empty()) {
        let (header, path) = entry
            .split_once('\t')
            .ok_or_else(|| CompileError::Commit("invalid committed model tree entry".into()))?;
        if !Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            continue;
        }
        let mut inner_header = header.split_whitespace();
        let mode = inner_header.next();
        let kind = inner_header.next();
        let object = inner_header
            .next()
            .ok_or_else(|| CompileError::Commit("missing committed model object".into()))?;
        if !matches!(mode, Some("100644" | "100755")) || kind != Some("blob") {
            return Err(CompileError::SourceModified(PathBuf::from(path)));
        }
        if inner_header.next().is_some()
            || objects.insert(path, object).is_some()
            || objects.len() > 65_536
        {
            return Err(CompileError::Commit(
                "invalid committed model object list".into(),
            ));
        }
    }
    Ok(objects)
}

fn git(source: &Path, args: &[&str]) -> Result<String, CompileError> {
    let output = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .arg("-C")
        .arg(source)
        .args(args)
        .output()
        .map_err(commit_error)?;
    if !output.status.success() {
        return Err(CompileError::Commit(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(commit_error)
}

fn commit_error(error: impl std::fmt::Display) -> CompileError {
    CompileError::Commit(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{CompileError, committed_models, portable_relative_path};
    use std::path::Path;
    use std::process::Command;

    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .expect("git is available");
        assert!(status.success(), "git {args:?} failed");
    }

    #[test]
    fn given_crlf_checkout_of_pinned_model_when_checked_then_bytes_changed_is_reported() {
        let directory = tempfile::tempdir().expect("temporary repository");
        let source = directory.path();
        let model = source.join("models/ec2/2016-11-15/service-2.json");
        std::fs::create_dir_all(model.parent().expect("model directory")).expect("model directory");
        std::fs::write(&model, "{\n}\n").expect("pinned model");
        run_git(source, &["init", "-q"]);
        run_git(source, &["config", "core.autocrlf", "false"]);
        run_git(source, &["add", "models"]);
        run_git(
            source,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-q",
                "-m",
                "pin",
            ],
        );
        std::fs::write(&model, "{\r\n}\r\n").expect("CRLF checkout");

        assert!(matches!(
            committed_models(source, "HEAD"),
            Err(CompileError::ModelBytesChanged(path)) if path.ends_with("service-2.json")
        ));
    }

    #[test]
    fn model_paths_use_git_slashes() {
        assert_eq!(
            portable_relative_path(Path::new("models/ec2/service.json"), Path::new("models"))
                .unwrap(),
            "ec2/service.json"
        );
    }
}

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::limits::{Limits, exceeded};

const EXCLUDED_DIRECTORIES: [&str; 6] = [
    "target",
    ".git",
    "__pycache__",
    ".pytest_cache",
    "mutants.out.old",
    ".local",
];

const EXCLUDED_ARTIFACT_TREES: [&str; 4] = [
    "emulator-seed-preflight",
    "emulator-v04-first",
    "emulator-v04-second",
    "emulator-v04-expanded",
];

const CREDENTIAL_NAMES: [&str; 6] = [
    ".env",
    "credentials",
    "emulator_credentials",
    "ca.pem",
    "server.key",
    "leaf.key",
];

pub(super) const MANIFEST_NAME: &str = "MANIFEST.sha256";

const GENERATED_PACKAGE_FILES: [&str; 16] = [
    "catalog/aws-api.catalog",
    "catalog/aws-classes.report",
    "catalog/aws-endpoints.report",
    "catalog/aws-kinds-generated.report",
    "catalog/aws-models.report",
    "catalog/aws-names.report",
    "catalog/aws-overlay.report",
    "catalog/aws-plans.report",
    "catalog/aws-relations.report",
    "catalog/cloudcontrol-parent-candidates.json",
    "catalog/cloudcontrol-universal.json",
    "catalog/coverage-denominator.report",
    "catalog/iam-read-only-policy.json",
    "catalog/kinds.generated.tsv",
    "catalog/read-only-policy-gaps.txt",
    "catalog/read-only-role.yaml",
];

pub(super) fn walk(root: &Path, limits: Limits) -> io::Result<Vec<PathBuf>> {
    if let Some(paths) = tracked_sources(root, limits)? {
        return Ok(paths);
    }
    if let Some(paths) = manifest_sources(root, &limits)? {
        return Ok(paths);
    }
    let mut scanner = Scanner {
        root,
        limits,
        paths: Vec::new(),
        entries: 0,
    };
    let mut directories = vec![root.to_path_buf()];
    (0..=limits.depth).try_for_each(|depth| {
        directories = scanner.read_level(&directories, depth)?;
        Ok::<_, io::Error>(())
    })?;
    Ok(scanner.paths)
}

fn checkout_root(root: &Path) -> io::Result<Option<PathBuf>> {
    let top = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--show-toplevel"])
        .output();
    let inner_top = match top {
        Ok(resolved_top) => resolved_top,
        Err(error) if error.kind() == io::ErrorKind::NotFound && has_git_metadata(root) => {
            return Err(io::Error::other("Git is required to package this checkout"));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !inner_top.status.success() {
        if has_git_metadata(root) {
            return Err(io::Error::other(format!(
                "could not resolve Git checkout for package root: {}",
                String::from_utf8_lossy(&inner_top.stderr).trim()
            )));
        }
        return Ok(None);
    }
    let stdout = inner_top
        .stdout
        .strip_suffix(b"\n")
        .unwrap_or(&inner_top.stdout);
    let resolved_top = git_path(stdout)?;
    fs::canonicalize(resolved_top).map(Some)
}

fn tracked_sources(root: &Path, limits: Limits) -> io::Result<Option<Vec<PathBuf>>> {
    let Some(top) = checkout_root(root)? else {
        return Ok(None);
    };
    let root_prefix = root
        .strip_prefix(&top)
        .map_err(|_| io::Error::other("package root is outside its Git checkout"))?;
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "--cached", "--full-name", "-z"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            "could not enumerate tracked package sources",
        ));
    }
    let mut paths = Vec::new();
    let mut entries = 0usize;
    let canonical_root = fs::canonicalize(root)?;
    for source in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let resolved_source = git_path(source)?;
        let Ok(relative) = resolved_source.strip_prefix(root_prefix) else {
            continue;
        };
        add_checkout_file(
            root,
            &canonical_root,
            relative,
            &mut paths,
            &mut entries,
            limits,
            true,
        )?;
    }
    if paths.is_empty() && !root_prefix.as_os_str().is_empty() {
        return Ok(None);
    }
    for generated in GENERATED_PACKAGE_FILES
        .into_iter()
        .chain(crate::manifest::REVIEWED_INPUTS.lines())
    {
        add_checkout_file(
            root,
            &canonical_root,
            Path::new(generated),
            &mut paths,
            &mut entries,
            limits,
            false,
        )?;
    }
    paths.sort();
    paths.dedup();
    Ok(Some(paths))
}

#[cfg(unix)]
fn git_path(bytes: &[u8]) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

#[cfg(not(unix))]
fn git_path(bytes: &[u8]) -> io::Result<PathBuf> {
    std::str::from_utf8(bytes)
        .map(PathBuf::from)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn has_git_metadata(root: &Path) -> bool {
    root.ancestors().any(|ancestor| {
        let metadata = ancestor.join(".git");
        if metadata.is_dir() {
            return metadata.join("HEAD").is_file();
        }
        let Ok(pointer) = fs::read_to_string(&metadata) else {
            return false;
        };
        let Some(git_dir) = pointer.trim().strip_prefix("gitdir:").map(str::trim) else {
            return false;
        };
        let inner_git_dir = Path::new(git_dir);
        let inner_git_dir_2 = if inner_git_dir.is_absolute() {
            inner_git_dir.to_path_buf()
        } else {
            ancestor.join(inner_git_dir)
        };
        inner_git_dir_2.join("HEAD").is_file()
    })
}

fn read_manifest(root: &Path, limits: &Limits) -> io::Result<Option<String>> {
    let manifest_path = root.join(MANIFEST_NAME);
    let manifest = match File::open(&manifest_path) {
        Ok(file) => {
            let metadata = file.metadata()?;
            if metadata.len() > limits.file_bytes {
                return Err(exceeded(
                    &manifest_path,
                    "per-file bytes",
                    limits.file_bytes,
                ));
            }
            let canonical_root = fs::canonicalize(root)?;
            let canonical_manifest = fs::canonicalize(&manifest_path)?;
            if !canonical_manifest.starts_with(&canonical_root) {
                return Err(io::Error::other(
                    "package manifest resolves outside its source root",
                ));
            }
            let mut manifest = String::new();
            file.take(limits.file_bytes.saturating_add(1))
                .read_to_string(&mut manifest)?;
            if u64::try_from(manifest.len()).unwrap_or(u64::MAX) > limits.file_bytes {
                return Err(exceeded(
                    &manifest_path,
                    "per-file bytes",
                    limits.file_bytes,
                ));
            }
            manifest
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if manifest.lines().any(|line| line.starts_with('#')) {
        return Ok(None);
    }
    Ok(Some(manifest))
}

fn manifest_sources(root: &Path, limits: &Limits) -> io::Result<Option<Vec<PathBuf>>> {
    let Some(manifest) = read_manifest(root, limits)? else {
        return Ok(None);
    };
    let canonical_root = fs::canonicalize(root)?;
    let mut paths = Vec::new();
    let mut entries = 0usize;
    for (index, line) in manifest.lines().filter(|line| !line.is_empty()).enumerate() {
        let Some((digest, name)) = line.split_once("  ") else {
            if index == 0 {
                return Ok(None);
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid package manifest line",
            ));
        };
        if !valid_manifest_digest(digest) {
            if index == 0 {
                return Ok(None);
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid package manifest digest",
            ));
        }
        let relative = Path::new(name);
        if !valid_manifest_path(relative) {
            return Err(invalid_manifest_path());
        }
        if relative.components().count() > limits.depth.saturating_add(1) {
            return Err(exceeded(
                &root.join(relative),
                "directory depth",
                limits.depth,
            ));
        }
        add_checkout_file(
            root,
            &canonical_root,
            relative,
            &mut paths,
            &mut entries,
            *limits,
            true,
        )?;
    }
    paths.sort();
    paths.dedup();
    Ok(Some(paths))
}

fn valid_manifest_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_manifest_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
}

fn invalid_manifest_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid package manifest path")
}

fn add_checkout_file(
    root: &Path,
    canonical_root: &Path,
    relative: &Path,
    paths: &mut Vec<PathBuf>,
    entries: &mut usize,
    limits: Limits,
    required: bool,
) -> io::Result<()> {
    if relative.components().count() > limits.depth.saturating_add(1) {
        return Err(exceeded(
            &root.join(relative),
            "directory depth",
            limits.depth,
        ));
    }
    *entries = entries
        .checked_add(1)
        .ok_or_else(|| exceeded(&root.join(relative), "visited entries", limits.entries))?;
    if *entries > limits.entries {
        return Err(exceeded(
            &root.join(relative),
            "visited entries",
            limits.entries,
        ));
    }
    let absolute = root.join(relative);
    let metadata = match fs::symlink_metadata(&absolute) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound && !required => return Ok(()),
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_file() && included(relative) {
        let canonical_file = fs::canonicalize(&absolute)?;
        if canonical_file != canonical_root.join(relative) {
            return Err(io::Error::other(format!(
                "selected package file is reached through a symlinked path: {}",
                absolute.display()
            )));
        }
        store_path(paths, relative.to_path_buf())?;
    }
    Ok(())
}

struct Scanner<'a> {
    root: &'a Path,
    limits: Limits,
    paths: Vec<PathBuf>,
    entries: usize,
}

impl Scanner<'_> {
    fn read_level(&mut self, directories: &[PathBuf], depth: usize) -> io::Result<Vec<PathBuf>> {
        directories
            .iter()
            .try_fold(Vec::new(), |mut next, directory| {
                fs::read_dir(directory)?
                    .try_for_each(|entry| self.visit(entry?, depth, &mut next))?;
                Ok(next)
            })
    }

    fn visit(
        &mut self,
        entry: fs::DirEntry,
        depth: usize,
        next: &mut Vec<PathBuf>,
    ) -> io::Result<()> {
        let path = entry.path();
        self.count_entry(&path)?;
        let relative = path
            .strip_prefix(self.root)
            .map_err(|_| io::Error::other("discovered path is outside the payload root"))?;
        let kind = entry.file_type()?;
        if kind.is_dir() && !excluded_directory(relative) {
            return self.queue_directory(path, depth, next);
        }
        if kind.is_file() && included(relative) {
            store_path(&mut self.paths, relative.to_path_buf())?;
        }
        Ok(())
    }

    fn count_entry(&mut self, path: &Path) -> io::Result<()> {
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or_else(|| exceeded(path, "visited entries", self.limits.entries))?;
        if self.entries > self.limits.entries {
            return Err(exceeded(path, "visited entries", self.limits.entries));
        }
        Ok(())
    }

    fn queue_directory(
        &self,
        path: PathBuf,
        depth: usize,
        next: &mut Vec<PathBuf>,
    ) -> io::Result<()> {
        if depth >= self.limits.depth {
            return Err(exceeded(&path, "directory depth", self.limits.depth));
        }
        store_path(next, path)
    }
}

fn store_path(paths: &mut Vec<PathBuf>, path: PathBuf) -> io::Result<()> {
    paths.try_reserve(1).map_err(io::Error::other)?;
    paths.push(path);
    Ok(())
}

fn included(relative: &Path) -> bool {
    if excluded_directory(relative)
        || ["edit", "libdecision.rlib", "mini"]
            .iter()
            .any(|name| relative == Path::new(name))
    {
        return false;
    }
    let Some(name) = relative.file_name() else {
        return false;
    };
    !excluded_name(name)
}

fn excluded_directory(relative: &Path) -> bool {
    relative.starts_with(".preserved-untracked")
        || relative.iter().any(|part| {
            EXCLUDED_DIRECTORIES
                .iter()
                .any(|name| part == OsStr::new(name))
        })
        || excluded_artifact_tree(&relative.iter().collect::<Vec<_>>())
}

fn excluded_name(name: &OsStr) -> bool {
    if name == OsStr::new(MANIFEST_NAME)
        || name.as_encoded_bytes().starts_with(b".env.")
        || name.as_encoded_bytes().ends_with(b".publish.lock")
        || CREDENTIAL_NAMES
            .iter()
            .any(|credential| name == OsStr::new(credential))
    {
        return true;
    }
    Path::new(name).extension().is_some_and(|extension| {
        matches!(
            extension.to_str(),
            Some("pyc" | "deb" | "so" | "db" | "db-wal" | "db-shm")
        )
    })
}

fn excluded_artifact_tree(parts: &[&OsStr]) -> bool {
    if !parts
        .first()
        .is_some_and(|part| *part == OsStr::new("artifacts"))
    {
        return false;
    }
    let Some(second) = parts.get(1) else {
        return false;
    };
    EXCLUDED_ARTIFACT_TREES
        .iter()
        .any(|tree| second == &OsStr::new(tree))
        || second.to_string_lossy().starts_with("emulator-oracle-")
}

pub(super) fn slash_path(path: &Path) -> io::Result<String> {
    let mut out = String::new();
    for component in path.components() {
        if let std::path::Component::Normal(part) = component {
            let text = part.to_str().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "package path component is not valid UTF-8: {}",
                        part.display()
                    ),
                )
            })?;
            if !out.is_empty() {
                out.push('/');
            }
            out.push_str(text);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{Path, excluded_directory, included};

    #[test]
    fn preservation_snapshot_and_root_scratch_artifacts_are_not_packaged() {
        assert!(excluded_directory(Path::new(".preserved-untracked")));
        assert!(!included(Path::new(
            ".preserved-untracked/crates/example.rs"
        )));
        for name in ["edit", "libdecision.rlib", "mini"] {
            assert!(!included(Path::new(name)));
        }
        assert!(included(Path::new("crates/example.rs")));
        assert!(included(Path::new("docs/mini")));
        assert!(included(Path::new("examples/edit")));
        assert!(included(Path::new(".preserved-untracked-example/file.rs")));
    }
}

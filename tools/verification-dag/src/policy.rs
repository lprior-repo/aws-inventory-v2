use crate::{Slice, digest, trust};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path};

pub const FILE: &str = "tools/verification-dag/policy.toml";
const ASSERTIONS: &str = "specs/verus/loaded_tsv_byte_budget/proof.assertions";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub scope: String,
    pub assertions_sha256: String,
    pub frozen: BTreeMap<String, String>,
    pub tool_pins: BTreeMap<String, String>,
    pub boundaries: BTreeMap<String, String>,
    #[serde(default)]
    pub trusted: Vec<trust::TrustedMarker>,
}

fn selected(file: &str, only: Option<Slice>) -> bool {
    let tsv = [
        "crates/cmdb-ui/",
        "specs/tla/ui_loaded_tsv/",
        "specs/verus/loaded_tsv_byte_budget/",
        "generated/tsv/",
    ];
    let writer = [
        "crates/inventory-writer/",
        "crates/fleet/",
        "specs/tla/writer_account_barrier/",
        "generated/writer/",
    ];
    let excluded: &[_] = match only {
        Some(Slice::Tsv) => &writer,
        Some(Slice::Writer) => &tsv,
        None => &[],
    };
    !excluded.iter().any(|prefix| file.starts_with(prefix))
}

type Scan<'a> = (
    BTreeSet<trust::Marker>,
    BTreeSet<trust::Marker>,
    Vec<&'a trust::TrustedMarker>,
);

impl Policy {
    pub fn load(root: &Path, pin: &str) -> Result<Self> {
        let data = fs::read(regular(root, FILE)?)?;
        ensure!(
            digest(&data) == pin,
            "policy SHA-256 differs from independently supplied pin"
        );
        let policy: Self = toml::from_str(std::str::from_utf8(&data)?)?;
        ensure!(
            !policy.scope.is_empty()
                && !policy.assertions_sha256.is_empty()
                && !policy.frozen.is_empty()
                && !policy.boundaries.is_empty(),
            "empty assurance scope"
        );
        ensure!(
            !policy.frozen.contains_key(ASSERTIONS),
            "assertions must be separate from frozen inputs"
        );
        Ok(policy)
    }

    pub fn snapshot(
        &self,
        root: &Path,
        out: &Path,
        only: Option<Slice>,
    ) -> Result<BTreeMap<String, String>> {
        let read = |file: &str| -> Result<Vec<u8>> {
            let path = regular(root, file)?;
            ensure!(
                fs::metadata(&path)?.len() <= 16 * 1024 * 1024,
                "input too large: {file}"
            );
            Ok(fs::read(path)?)
        };
        let mut fingerprints = BTreeMap::new();
        for (file, expected) in self.frozen.iter().filter(|(file, _)| selected(file, only)) {
            let bytes = read(file)?;
            let actual = digest(&bytes);
            ensure!(
                &actual == expected,
                "frozen input drift: {file}; expected {expected}, got {actual}"
            );
            copy(out, file, &bytes)?;
            fingerprints.insert(file.clone(), actual);
        }
        if selected(ASSERTIONS, only) {
            let assertions = read(ASSERTIONS)?;
            let actual = digest(&assertions);
            ensure!(
                actual == self.assertions_sha256,
                "assertions drift: {ASSERTIONS}; expected {}, got {actual}",
                self.assertions_sha256
            );
            copy(out, ASSERTIONS, &assertions)?;
            fingerprints.insert(ASSERTIONS.into(), actual);
        }
        Ok(fingerprints)
    }

    pub fn scan(
        &self,
        snapshot: &Path,
        generated: &Path,
        inputs: &BTreeMap<String, String>,
        only: Option<Slice>,
    ) -> Result<Scan<'_>> {
        let mut closure = BTreeSet::new();
        for file in inputs.keys().filter(|f| {
            !f.starts_with("tools/verification-dag/")
                && (f.ends_with(".rs") || f.ends_with(".rs.in"))
        }) {
            closure.extend(trust::scan(file, &snapshot.join(file))?);
        }
        let mut changed = BTreeSet::new();
        scan_generated(generated, generated, &mut changed)?;
        // Proof edits are reflected in generated Verus sources; a byte-frozen file
        // cannot be changed relative to the policy. Always scan both full sets.
        closure.extend(changed.iter().cloned());
        let ledger: Vec<_> = self
            .trusted
            .iter()
            .filter(|entry| selected(&entry.marker.file, only))
            .collect();
        trust::reconcile(&closure, ledger.iter().copied())?;
        Ok((closure, changed, ledger))
    }
}

fn scan_generated(root: &Path, dir: &Path, hits: &mut BTreeSet<trust::Marker>) -> Result<()> {
    for file in fs::read_dir(dir)? {
        let file = file?;
        let path = file.path();
        let kind = file.file_type()?;
        ensure!(!kind.is_symlink(), "generated symlink: {}", path.display());
        if kind.is_dir() {
            scan_generated(root, &path, hits)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            let rel = path
                .strip_prefix(root)?
                .to_str()
                .context("non-UTF8 generated path")?;
            hits.extend(trust::scan(&format!("generated/{rel}"), &path)?);
        }
    }
    Ok(())
}

pub fn regular(root: &Path, file: &str) -> Result<std::path::PathBuf> {
    let mut result = root.to_path_buf();
    ensure!(!file.is_empty(), "empty policy path");
    for component in Path::new(file).components() {
        let Component::Normal(part) = component else {
            anyhow::bail!("invalid policy path: {file}")
        };
        result.push(part);
        ensure!(
            !fs::symlink_metadata(&result)
                .with_context(|| format!("reading {file}"))?
                .is_symlink(),
            "symlink in policy path: {file}"
        );
    }
    ensure!(result.is_file(), "not a regular input: {file}");
    Ok(result)
}

fn copy(root: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let out = root.join(name);
    fs::create_dir_all(out.parent().context("missing snapshot parent")?)?;
    fs::write(out, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_body_change_is_rejected_before_copy() -> Result<()> {
        let root = tempfile::tempdir()?;
        let out = tempfile::tempdir()?;
        fs::write(root.path().join("body.rs"), b"fn changed() {}")?;
        let policy = Policy {
            scope: "test".into(),
            boundaries: BTreeMap::new(),
            assertions_sha256: String::new(),
            tool_pins: BTreeMap::new(),
            frozen: BTreeMap::from([("body.rs".into(), digest(b"fn frozen() {}"))]),
            trusted: Vec::new(),
        };
        assert!(
            policy
                .snapshot(root.path(), out.path(), None)
                .is_err_and(|e| e.to_string().contains("frozen input drift"))
        );
        assert!(!out.path().join("body.rs").exists());
        Ok(())
    }

    #[test]
    fn assertions_digest_mismatch_is_rejected_before_copy() -> Result<()> {
        let root = tempfile::tempdir()?;
        let out = tempfile::tempdir()?;
        let file = root.path().join(ASSERTIONS);
        fs::create_dir_all(file.parent().context("assertions directory")?)?;
        fs::write(&file, b"forged assertions")?;
        let policy = Policy {
            scope: "test".into(),
            boundaries: BTreeMap::new(),
            assertions_sha256: digest(b"reviewed assertions"),
            tool_pins: BTreeMap::new(),
            frozen: BTreeMap::new(),
            trusted: Vec::new(),
        };
        assert!(
            policy
                .snapshot(root.path(), out.path(), None)
                .is_err_and(|e| e.to_string().contains("assertions drift"))
        );
        assert!(!out.path().join(ASSERTIONS).exists());
        Ok(())
    }
}

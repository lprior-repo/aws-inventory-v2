use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use zip::{DateTime, ZipArchive};

use super::{package, sha256_hex};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const PUBLIC_CERT: &str = "crates/harness/tests/integration/proxy/amazon-root-ca-1.crt";
const INCLUDED: [&str; 4] = [
    "README.md",
    "artifacts/keep/note.txt",
    PUBLIC_CERT,
    "src/main.rs",
];
const PREFIX: &str = "aws-inventory-rs/";
const TREE: [(&str, &str); 24] = [
    ("README.md", "readme\n"),
    ("src/main.rs", "fn main() {}\n"),
    ("artifacts/keep/note.txt", "note\n"),
    (PUBLIC_CERT, "synthetic public certificate fixture\n"),
    ("target/debug/out", "binary\n"),
    (".git/config", "git\n"),
    ("__pycache__/mod.pyc", "cache\n"),
    (".pytest_cache/state", "cache\n"),
    ("mutants.out.old/log.txt", "mutation\n"),
    ("notes.pyc", "cache\n"),
    ("pkg.deb", "package\n"),
    ("lib.so", "shared\n"),
    ("MANIFEST.sha256", "stale\n"),
    ("artifacts/emulator-seed-preflight/x.txt", "seed\n"),
    ("artifacts/emulator-v04-first/x.txt", "first\n"),
    ("artifacts/emulator-oracle-123/x.txt", "oracle\n"),
    ("credentials", "secret\n"),
    ("emulator_credentials", "secret\n"),
    ("ca.pem", "secret\n"),
    ("server.key", "secret\n"),
    ("leaf.key", "secret\n"),
    ("inventory.db", "database\n"),
    ("inventory.db-wal", "database journal\n"),
    ("artifacts/emulator-v04/inventory.db", "database\n"),
];

fn synthetic_tree(root: &Path) -> TestResult {
    for (name, content) in TREE {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("README.md", root.join("link.md"))?;
    Ok(())
}

fn expected_manifest(root: &Path) -> TestResult<String> {
    let mut text = String::new();
    for name in INCLUDED {
        text.push_str(&sha256_hex(&fs::read(root.join(name))?));
        text.push_str("  ");
        text.push_str(name);
        text.push('\n');
    }
    Ok(text)
}

fn entry_names(path: &Path) -> TestResult<Vec<String>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        names.push(archive.by_index(index)?.name()?.into_owned());
    }
    Ok(names)
}

fn entry_bytes(path: &Path, name: &str) -> TestResult<Vec<u8>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let mut bytes = Vec::new();
    archive.by_name(name)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn expected_entry_names() -> Vec<String> {
    let mut names: Vec<String> = INCLUDED
        .iter()
        .map(|name| format!("{PREFIX}{name}"))
        .collect();
    names.push(format!("{PREFIX}MANIFEST.sha256"));
    names
}

#[test]
fn given_tree_with_exclusions_when_packaged_then_payload_and_manifest_are_exact() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let destination = output.path().join("nested/bundle.zip");
    let receipt = package(tree.path(), &destination)?;

    let manifest = fs::read_to_string(tree.path().join("MANIFEST.sha256"))?;
    assert_eq!(manifest, expected_manifest(tree.path())?);
    assert_eq!(receipt.files, 5);
    assert_eq!(receipt.bytes, fs::metadata(&destination)?.len());
    assert_eq!(receipt.sha256, sha256_hex(&fs::read(&destination)?));
    assert_eq!(entry_names(&destination)?, expected_entry_names());
    for name in INCLUDED {
        assert_eq!(
            entry_bytes(&destination, &format!("{PREFIX}{name}"))?,
            fs::read(tree.path().join(name))?
        );
    }
    assert_eq!(
        entry_bytes(&destination, &format!("{PREFIX}MANIFEST.sha256"))?,
        manifest.as_bytes()
    );
    Ok(())
}

#[test]
fn given_packaged_archive_when_manifest_is_rehashed_then_every_entry_matches() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let destination = output.path().join("bundle.zip");
    package(tree.path(), &destination)?;
    let manifest = fs::read_to_string(tree.path().join("MANIFEST.sha256"))?;
    let parsed = parse_manifest(&manifest)?;
    let expected: Vec<String> = INCLUDED.iter().map(|name| name.to_string()).collect();
    assert_eq!(parsed.keys().cloned().collect::<Vec<String>>(), expected);
    verify_manifest_entries(&destination, &parsed)?;
    Ok(())
}

#[test]
fn checkout_package_uses_tracked_sources_and_documented_generated_outputs() -> TestResult {
    use std::process::Command;

    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    fs::create_dir_all(tree.path().join("src"))?;
    fs::create_dir_all(tree.path().join("notes"))?;
    fs::create_dir_all(tree.path().join("catalog"))?;
    fs::write(tree.path().join("README.md"), "tracked readme\n")?;
    fs::write(tree.path().join("src/tracked.txt"), "tracked source\n")?;
    fs::write(tree.path().join("notes/operator.txt"), "local note\n")?;
    fs::write(
        tree.path().join("catalog/.gitignore"),
        "aws-api.catalog\n/overlay/generated/\n",
    )?;
    fs::write(
        tree.path().join("catalog/aws-api.catalog"),
        "generated catalog\n",
    )?;
    let git = |args: &[&str]| -> TestResult {
        let result = Command::new("git")
            .args(args)
            .current_dir(tree.path())
            .output()?;
        if !result.status.success() {
            return Err(std::io::Error::other(String::from_utf8_lossy(&result.stderr)).into());
        }
        Ok(())
    };
    git(&["init", "-q"])?;
    git(&["add", "README.md", "src/tracked.txt", "catalog/.gitignore"])?;

    let destination = output.path().join("bundle.zip");
    let receipt = package(tree.path(), &destination)?;
    let expected = [
        "README.md",
        "catalog/.gitignore",
        "catalog/aws-api.catalog",
        "src/tracked.txt",
    ];
    let mut expected_names: Vec<_> = expected
        .iter()
        .map(|name| format!("{PREFIX}{name}"))
        .collect();
    expected_names.push(format!("{PREFIX}MANIFEST.sha256"));
    assert_eq!(entry_names(&destination)?, expected_names);
    assert_eq!(
        receipt.files,
        u64::try_from(expected.len() + 1)?,
        "operator-created untracked text must not enter the release archive",
    );
    Ok(())
}

#[test]
fn exported_tree_manifest_selects_only_listed_sources() -> TestResult {
    use std::process::Command;

    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    let root = tree.path().join("export");
    fs::create_dir_all(root.join("catalog"))?;
    fs::create_dir_all(root.join("local"))?;
    fs::write(root.join("README.md"), "exported source\n")?;
    fs::write(
        root.join("catalog/aws-api.catalog"),
        "exported generated output\n",
    )?;
    fs::write(root.join("local/operator.txt"), "private note\n")?;
    fs::write(tree.path().join("outer.txt"), "not part of export\n")?;
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(tree.path())
        .output()?;
    assert!(git.status.success());
    let next_git = Command::new("git")
        .args(["add", "outer.txt"])
        .current_dir(tree.path())
        .output()?;
    assert!(next_git.status.success());
    let manifest = format!(
        "{}  README.md\n{}  catalog/aws-api.catalog\n",
        sha256_hex(&fs::read(root.join("README.md"))?),
        sha256_hex(&fs::read(root.join("catalog/aws-api.catalog"))?),
    );
    fs::write(root.join("MANIFEST.sha256"), manifest)?;

    let destination = output.path().join("bundle.zip");
    package(&root, &destination)?;
    assert_eq!(
        entry_names(&destination)?,
        [
            format!("{PREFIX}README.md"),
            format!("{PREFIX}catalog/aws-api.catalog"),
            format!("{PREFIX}MANIFEST.sha256"),
        ]
    );
    Ok(())
}

#[test]
fn exported_tree_catalog_receipt_does_not_truncate_source_archive() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    fs::create_dir_all(tree.path().join("src"))?;
    fs::create_dir_all(tree.path().join("catalog"))?;
    fs::write(tree.path().join("README.md"), "source docs\n")?;
    fs::write(tree.path().join("src/main.rs"), "fn main() {}\n")?;
    fs::write(tree.path().join("catalog/aws-api.catalog"), "catalog\n")?;
    fs::write(
        tree.path().join("MANIFEST.sha256"),
        format!(
            "# SHA256 hashes of tracked catalog files\n{}  catalog/aws-api.catalog\n",
            sha256_hex(&fs::read(tree.path().join("catalog/aws-api.catalog"))?),
        ),
    )?;

    let destination = output.path().join("bundle.zip");
    package(tree.path(), &destination)?;
    assert_eq!(
        entry_names(&destination)?,
        [
            format!("{PREFIX}README.md"),
            format!("{PREFIX}catalog/aws-api.catalog"),
            format!("{PREFIX}src/main.rs"),
            format!("{PREFIX}MANIFEST.sha256"),
        ]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn checkout_package_rejects_a_tracked_file_through_an_external_symlinked_parent() -> TestResult {
    use std::process::Command;

    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir_all(root.join("docs"))?;
    fs::write(root.join("docs/payload.txt"), "tracked content\n")?;
    let git = |args: &[&str]| -> TestResult {
        let result = Command::new("git").args(args).current_dir(&root).output()?;
        if !result.status.success() {
            return Err(std::io::Error::other(String::from_utf8_lossy(&result.stderr)).into());
        }
        Ok(())
    };
    git(&["init", "-q"])?;
    git(&["add", "docs/payload.txt"])?;
    let outside = fixture.path().join("outside");
    fs::create_dir(&outside)?;
    fs::write(outside.join("payload.txt"), "outside content\n")?;
    fs::remove_dir_all(root.join("docs"))?;
    std::os::unix::fs::symlink(&outside, root.join("docs"))?;

    let error = package(&root, &fixture.path().join("bundle.zip"))
        .err()
        .ok_or("external symlink target was packaged")?;
    assert!(error.to_string().contains("symlinked path"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn checkout_package_rejects_a_tracked_file_through_an_in_root_symlinked_parent() -> TestResult {
    use std::process::Command;

    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir_all(root.join("docs"))?;
    fs::create_dir_all(root.join("local"))?;
    fs::write(root.join("docs/payload.txt"), "tracked content\n")?;
    fs::write(root.join("local/payload.txt"), "untracked local content\n")?;
    let git = |args: &[&str]| -> TestResult {
        let result = Command::new("git").args(args).current_dir(&root).output()?;
        if !result.status.success() {
            return Err(std::io::Error::other(String::from_utf8_lossy(&result.stderr)).into());
        }
        Ok(())
    };
    git(&["init", "-q"])?;
    git(&["add", "docs/payload.txt"])?;
    fs::remove_dir_all(root.join("docs"))?;
    std::os::unix::fs::symlink("local", root.join("docs"))?;

    let error = package(&root, &fixture.path().join("bundle.zip"))
        .err()
        .ok_or("in-root untracked sibling was packaged as a tracked file")?;
    assert!(error.to_string().contains("symlinked path"));
    Ok(())
}

fn parse_manifest(manifest: &str) -> TestResult<BTreeMap<String, String>> {
    let mut parsed = BTreeMap::new();
    for line in manifest.lines() {
        let (digest, name) = line
            .split_once("  ")
            .ok_or("manifest line lacks the two-space separator")?;
        assert_eq!(digest.len(), 64);
        assert!(
            parsed
                .insert(name.to_string(), digest.to_string())
                .is_none()
        );
    }
    Ok(parsed)
}

fn verify_manifest_entries(destination: &Path, parsed: &BTreeMap<String, String>) -> TestResult {
    for (name, digest) in parsed {
        let bytes = entry_bytes(destination, &format!("{PREFIX}{name}"))?;
        assert_eq!(sha256_hex(&bytes), *digest);
    }
    Ok(())
}

#[test]
fn given_same_tree_when_packaged_twice_then_bytes_order_and_timestamps_are_identical() -> TestResult
{
    let tree = tempfile::tempdir()?;
    let first = tempfile::tempdir()?;
    let second = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let one = first.path().join("bundle.zip");
    let two = second.path().join("bundle.zip");
    package(tree.path(), &one)?;
    package(tree.path(), &two)?;
    assert_eq!(fs::read(&one)?, fs::read(&two)?);
    assert_eq!(entry_names(&one)?, expected_entry_names());
    Ok(())
}

#[test]
fn given_packaged_archive_when_inspected_then_every_entry_has_the_fixed_timestamp() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let destination = output.path().join("bundle.zip");
    package(tree.path(), &destination)?;
    let expected = DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0)?;
    let mut archive = ZipArchive::new(File::open(&destination)?)?;
    for index in 0..archive.len() {
        assert_eq!(archive.by_index(index)?.last_modified(), Some(expected));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn executable_modes_survive_packaging_and_manifest_guided_repack() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("source");
    fs::create_dir_all(source.join("scripts"))?;
    fs::write(source.join("README.md"), "documentation\n")?;
    fs::write(source.join("scripts/test-all.sh"), "#!/bin/sh\n")?;
    fs::set_permissions(
        source.join("scripts/test-all.sh"),
        fs::Permissions::from_mode(0o755),
    )?;
    let destination = fixture.path().join("source.zip");
    package(&source, &destination)?;

    let mut archive = ZipArchive::new(File::open(&destination)?)?;
    assert_eq!(
        archive
            .by_name(&format!("{PREFIX}README.md"))?
            .unix_mode()
            .ok_or("README zip mode missing")?
            & 0o777,
        0o644,
    );
    assert_eq!(
        archive
            .by_name(&format!("{PREFIX}scripts/test-all.sh"))?
            .unix_mode()
            .ok_or("script zip mode missing")?
            & 0o777,
        0o755,
    );
    drop(archive);

    let extracted = fixture.path().join("extracted");
    fs::create_dir(&extracted)?;
    let mut resolved_archive = ZipArchive::new(File::open(&destination)?)?;
    for index in 0..resolved_archive.len() {
        let mut entry = resolved_archive.by_index(index)?;
        let full_name = entry.name()?.into_owned();
        let name = full_name
            .strip_prefix(PREFIX)
            .ok_or("unexpected package prefix")?;
        let path = extracted.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(&path)?;
        std::io::copy(&mut entry, &mut file)?;
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(entry.unix_mode().map_or(0o644, |mode| mode) & 0o777),
        )?;
    }
    let repacked = fixture.path().join("repacked.zip");
    package(&extracted, &repacked)?;
    assert_eq!(fs::read(destination)?, fs::read(repacked)?);
    Ok(())
}

#[test]
fn given_destination_child_when_packaged_then_parent_directories_are_created() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let destination = output.path().join("a/b/c/bundle.zip");
    let receipt = package(tree.path(), &destination)?;
    assert!(destination.is_file());
    assert_eq!(
        receipt.path,
        fs::canonicalize(&destination)?.to_string_lossy()
    );
    Ok(())
}

#[test]
fn given_tree_with_local_directory_when_packaged_then_local_files_are_excluded() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    fs::write(tree.path().join(".localrc"), "keep")?;
    fs::create_dir_all(tree.path().join(".local"))?;
    fs::write(tree.path().join(".local/config.json"), "config")?;
    fs::create_dir_all(tree.path().join("src/.local"))?;
    fs::write(tree.path().join("src/.local/cache"), "nested")?;
    let receipt = package(tree.path(), &output.path().join("bundle.zip"))?;
    let mut expected = vec![format!("{PREFIX}.localrc")];
    expected.extend(INCLUDED.iter().map(|n| format!("{PREFIX}{n}")));
    expected.push(format!("{PREFIX}MANIFEST.sha256"));
    assert_eq!(entry_names(&output.path().join("bundle.zip"))?, expected);
    assert_eq!(receipt.files, u64::try_from(expected.len())?);
    Ok(())
}

#[test]
fn given_payload_root_when_packaged_then_only_one_manifest_entry_exists() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    synthetic_tree(tree.path())?;
    let destination = output.path().join("bundle.zip");
    package(tree.path(), &destination)?;
    let names = entry_names(&destination)?;
    assert_eq!(
        names
            .iter()
            .filter(|name| name.ends_with("MANIFEST.sha256"))
            .count(),
        1
    );
    Ok(())
}

#[test]
fn local_environment_files_are_excluded_from_zip_and_manifest() -> TestResult {
    let tree = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    fs::create_dir(tree.path().join("nested"))?;
    for name in [
        ".env",
        ".env.local",
        "nested/.env",
        "nested/.env.production",
        "README.md",
    ] {
        fs::write(tree.path().join(name), "synthetic fixture")?;
    }
    let destination = output.path().join("bundle.zip");
    let receipt = package(tree.path(), &destination)?;
    assert_eq!(receipt.files, 2);
    assert_eq!(
        entry_names(&destination)?,
        [
            format!("{PREFIX}README.md"),
            format!("{PREFIX}MANIFEST.sha256"),
        ]
    );
    let manifest = fs::read_to_string(tree.path().join("MANIFEST.sha256"))?;
    assert_eq!(
        parse_manifest(&manifest)?.into_keys().collect::<Vec<_>>(),
        ["README.md"]
    );
    Ok(())
}

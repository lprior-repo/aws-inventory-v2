use serde::Deserialize;
use std::{
    collections::BTreeMap,
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
};

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug, Deserialize)]
struct Catalog {
    operations: Vec<Operation>,
}

#[derive(Debug, Deserialize)]
struct Operation {
    id: String,
    sdk_crate: String,
    sdk_version: String,
}

#[derive(Debug, Deserialize)]
struct LockFile {
    package: Vec<LockPackage>,
}

#[derive(Debug, Deserialize)]
struct LockPackage {
    name: String,
    version: String,
}

/// Crate name → every version present in the lockfile.
type Lock = BTreeMap<String, Vec<String>>;

#[derive(Debug, PartialEq, Eq)]
enum Mismatch {
    Drift {
        id: String,
        sdk_crate: String,
        catalog: String,
        lock: Vec<String>,
    },
    Absent {
        id: String,
        sdk_crate: String,
    },
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Drift {
                id,
                sdk_crate,
                catalog,
                lock,
            } => write!(
                f,
                "{sdk_crate} ({id}): catalog sdk_version {catalog} != Cargo.lock {}",
                lock.join(", ")
            ),
            Self::Absent { id, sdk_crate } => {
                write!(f, "{sdk_crate} ({id}): not present in Cargo.lock")
            }
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(root: &Path) -> Result<(Vec<Operation>, Lock), Box<dyn Error>> {
    let catalog: Catalog = toml::from_str(&fs::read_to_string(
        root.join("catalog/aws-operations.toml"),
    )?)?;
    let lock: LockFile = toml::from_str(&fs::read_to_string(root.join("Cargo.lock"))?)?;
    let mut versions = Lock::new();
    for package in lock.package {
        versions
            .entry(package.name)
            .or_default()
            .push(package.version);
    }
    Ok((catalog.operations, versions))
}

/// Pure comparison: every operation's `sdk_version` must be the single version
/// its `sdk_crate` resolves to in the lockfile.
fn mismatches(ops: &[Operation], lock: &Lock) -> Vec<Mismatch> {
    ops.iter()
        .filter_map(|op| match lock.get(&op.sdk_crate) {
            None => Some(Mismatch::Absent {
                id: op.id.clone(),
                sdk_crate: op.sdk_crate.clone(),
            }),
            Some(versions)
                if versions.len() == 1 && versions.iter().all(|v| v == &op.sdk_version) =>
            {
                None
            }
            Some(versions) => Some(Mismatch::Drift {
                id: op.id.clone(),
                sdk_crate: op.sdk_crate.clone(),
                catalog: op.sdk_version.clone(),
                lock: versions.clone(),
            }),
        })
        .collect()
}

fn render(found: &[&Mismatch]) -> String {
    found
        .iter()
        .map(|m| m.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn catalog_sdk_versions_match_cargo_lock() -> TestResult {
    let (ops, lock) = load(&root())?;
    assert!(!ops.is_empty(), "no operations parsed from catalog");
    let drift: Vec<_> = mismatches(&ops, &lock)
        .into_iter()
        .filter(|m| matches!(m, Mismatch::Drift { .. }))
        .collect();
    let refs: Vec<&Mismatch> = drift.iter().collect();
    assert!(
        drift.is_empty(),
        "catalog/aws-operations.toml drifted from Cargo.lock:\n{}",
        render(&refs)
    );
    Ok(())
}

#[test]
fn every_catalog_sdk_crate_is_in_cargo_lock() -> TestResult {
    let (ops, lock) = load(&root())?;
    let absent: Vec<_> = mismatches(&ops, &lock)
        .into_iter()
        .filter(|m| matches!(m, Mismatch::Absent { .. }))
        .collect();
    let refs: Vec<&Mismatch> = absent.iter().collect();
    assert!(
        absent.is_empty(),
        "catalog sdk_crate missing from Cargo.lock:\n{}",
        render(&refs)
    );
    Ok(())
}

fn op(id: &str, sdk_crate: &str, sdk_version: &str) -> Operation {
    Operation {
        id: id.to_owned(),
        sdk_crate: sdk_crate.to_owned(),
        sdk_version: sdk_version.to_owned(),
    }
}

fn lock_of(pairs: &[(&str, &str)]) -> Lock {
    let mut lock = Lock::new();
    for (name, version) in pairs {
        lock.entry((*name).to_owned())
            .or_default()
            .push((*version).to_owned());
    }
    lock
}

#[test]
fn stale_catalog_version_yields_exact_drift() {
    let ops = [op("ec2.describe_vpcs", "aws-sdk-ec2", "1.1.0")];
    let lock = lock_of(&[("aws-sdk-ec2", "1.2.0")]);
    assert_eq!(
        mismatches(&ops, &lock),
        vec![Mismatch::Drift {
            id: "ec2.describe_vpcs".to_owned(),
            sdk_crate: "aws-sdk-ec2".to_owned(),
            catalog: "1.1.0".to_owned(),
            lock: vec!["1.2.0".to_owned()],
        }]
    );
}

#[test]
fn drift_message_names_crate_and_both_versions() {
    let m = Mismatch::Drift {
        id: "ec2.describe_vpcs".to_owned(),
        sdk_crate: "aws-sdk-ec2".to_owned(),
        catalog: "1.1.0".to_owned(),
        lock: vec!["1.2.0".to_owned()],
    };
    let text = m.to_string();
    assert!(text.contains("aws-sdk-ec2"), "{text}");
    assert!(text.contains("1.1.0"), "{text}");
    assert!(text.contains("1.2.0"), "{text}");
}

#[test]
fn matching_version_yields_no_mismatch() {
    let ops = [op("ec2.describe_vpcs", "aws-sdk-ec2", "1.2.0")];
    let lock = lock_of(&[("aws-sdk-ec2", "1.2.0")]);
    assert!(mismatches(&ops, &lock).is_empty());
}

#[test]
fn crate_absent_from_lock_is_reported() {
    let ops = [op("foo.bar", "aws-sdk-foo", "1.0.0")];
    let lock = lock_of(&[("aws-sdk-ec2", "1.2.0")]);
    assert_eq!(
        mismatches(&ops, &lock),
        vec![Mismatch::Absent {
            id: "foo.bar".to_owned(),
            sdk_crate: "aws-sdk-foo".to_owned(),
        }]
    );
}

#[test]
fn multiple_lock_versions_are_ambiguous_drift() {
    let ops = [op("ec2.describe_vpcs", "aws-sdk-ec2", "1.2.0")];
    let lock = lock_of(&[("aws-sdk-ec2", "1.2.0"), ("aws-sdk-ec2", "1.3.0")]);
    assert_eq!(
        mismatches(&ops, &lock),
        vec![Mismatch::Drift {
            id: "ec2.describe_vpcs".to_owned(),
            sdk_crate: "aws-sdk-ec2".to_owned(),
            catalog: "1.2.0".to_owned(),
            lock: vec!["1.2.0".to_owned(), "1.3.0".to_owned()],
        }]
    );
}

mod documents;
mod gaps;
mod reference;
mod scope;
pub use reference::refresh;
pub use scope::{AccountId, Partition};

use crate::{ReportError, ReportMode};
use inventory_core::catalog::runtime::RuntimeCatalog;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    path::Path,
};
use thiserror::Error;

pub const REFERENCE_PATH: &str = "catalog/iam-actions.tsv";
pub const MAPPINGS_PATH: &str = "catalog/overlay/iam-actions.toml";
pub const EXCEPTIONS_PATH: &str = "catalog/overlay/iam-reference-exceptions.tsv";
const GAPS_PATH: &str = "catalog/read-only-policy-gaps.txt";
const POLICY_PATH: &str = "catalog/iam-read-only-policy.json";
const SENSITIVE_POLICY_PATH: &str = "catalog/iam-sensitive-read-policy.json";
const ROLE_PATH: &str = "catalog/read-only-role.yaml";
const SENSITIVE_ACTIONS: [&str; 6] = [
    "ec2:DescribeVpnConnections",
    "eks:DescribeCluster",
    "elasticloadbalancing:DescribeListeners",
    "elasticloadbalancing:DescribeRules",
    "iam:ListVirtualMFADevices",
    "lambda:ListVersionsByFunction",
];

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    Report(#[from] ReportError),
    #[error(transparent)]
    Scope(#[from] scope::ScopeError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error(transparent)]
    Runtime(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Formatting(#[from] std::fmt::Error),
    #[error(
        "{operation}: {action} is absent from {REFERENCE_PATH}; add a verified overlay mapping or pinned unconfirmed exception"
    )]
    Unmapped { operation: String, action: String },
    #[error("{operation}: {action} is not read-only")]
    NotReadOnly { operation: String, action: String },
    #[error("{operation}: empty IAM mapping")]
    EmptyMapping { operation: String },
    #[error("invalid reference exception row {row:?}: {reason}")]
    BadException { row: String, reason: ExceptionFault },
    #[error("{path}: output is not a file", path = path.display())]
    OutputNotFile { path: std::path::PathBuf },
    #[error("{operation}: missing signing name")]
    MissingSigningName { operation: String },
    #[error("no callable actions")]
    NoCallableActions,
    #[error("{path}: first difference at byte {byte}", path = path.display())]
    ArtifactDrift {
        path: std::path::PathBuf,
        byte: usize,
    },
    #[error("{path}: output parent missing", path = path.display())]
    OutputParent { path: std::path::PathBuf },
    #[error("{path}: publish failed: {source}; rollback failures: {rollback:?}", path = path.display())]
    Publication {
        path: std::path::PathBuf,
        source: std::io::Error,
        rollback: Vec<RollbackFailure>,
    },
    #[error("reference pin date missing")]
    MissingReferenceDate,
    #[error("invalid IAM reference row: {row}")]
    BadReferenceRow { row: String },
    #[error("duplicate IAM reference row: {row}")]
    DuplicateReferenceRow { row: String },
    #[error("invalid date {date}; expected calendar YYYY-MM-DD")]
    InvalidReferenceDate { date: String },
    #[error("reference fetch {url}: {stderr}")]
    ReferenceFetch { url: String, stderr: String },
    #[error("foreign reference URL: {url}")]
    ForeignReferenceUrl { url: String },
    #[error("reference service mismatch: expected {expected}, received {actual}")]
    ReferenceServiceMismatch { expected: String, actual: String },
    #[error("{action}: no reviewed IAM resource scope")]
    EmptyResourceScope { action: String },
    #[error("action exceeds managed-policy size {limit}: {action}")]
    ActionTooLarge { action: String, limit: usize },
    #[error("{count} managed policies exceed role maximum {limit}")]
    TooManyPolicies { count: usize, limit: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ExceptionFault {
    #[error("expected service, operation, signing name and pinned reason")]
    Malformed,
    #[error("operation is no longer callable")]
    NoLongerCallable,
    #[error("signing name or reference pin date differs")]
    PinMismatch,
    #[error("stale exception; action is published or mapped")]
    Stale,
    #[error("duplicate exception")]
    Duplicate,
}

#[derive(Debug, Error)]
#[error("{path}: {source}", path = path.display())]
pub struct RollbackFailure {
    pub path: std::path::PathBuf,
    pub source: std::io::Error,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct Operation<'a> {
    pub service: &'a str,
    pub name: &'a str,
    pub prefix: &'a str,
}

impl<'a> Operation<'a> {
    #[must_use]
    pub fn new(service: &'a str, name: &'a str, prefix: &'a str) -> Self {
        Self {
            service,
            name,
            prefix,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rendered {
    pub text: String,
    pub sensitive_text: String,
    pub template: String,
    pub actions: BTreeSet<String>,
    pub policies: Vec<String>,
    pub unconfirmed: BTreeSet<String>,
    pub gap_report: String,
    pub operation_actions: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mappings {
    #[serde(default)]
    operation: BTreeMap<String, String>,
}

pub fn operations<'a>(catalog: &'a RuntimeCatalog<'_>) -> Result<Vec<Operation<'a>>, Error> {
    catalog
        .plans()
        .iter()
        .map(|plan| {
            Ok(Operation {
                service: plan.service_name(),
                name: plan.operation_name(),
                prefix: plan.service().signing_name()?.ok_or_else(|| {
                    Error::MissingSigningName {
                        operation: format!("{}/{}", plan.service_name(), plan.operation_name()),
                    }
                })?,
            })
        })
        .collect()
}

pub fn render_scoped(
    operations: &[Operation<'_>],
    mappings: &str,
    reference: &str,
    exceptions: &str,
    partition: Partition,
    account: &AccountId,
) -> Result<Rendered, Error> {
    let (output, _) = render_with_mappings(
        operations, mappings, reference, exceptions, partition, account,
    )?;
    Ok(output)
}

fn render_with_mappings(
    operations: &[Operation<'_>],
    mappings: &str,
    reference: &str,
    exceptions: &str,
    partition: Partition,
    account: &AccountId,
) -> Result<(Rendered, Mappings), Error> {
    let resolved_mappings: Mappings = toml::from_str(mappings)?;
    let known = reference::parse(reference)?;
    let unconfirmed = gaps::parse(
        exceptions,
        reference,
        &known,
        operations,
        &resolved_mappings,
    )?;
    let operation_actions: BTreeMap<_, _> = operations
        .iter()
        .map(|op| resolve_action(op, &resolved_mappings, &known, &unconfirmed))
        .collect::<Result<_, _>>()?;
    let (sensitive_actions, actions) = operation_actions
        .values()
        .cloned()
        .partition(|action| SENSITIVE_ACTIONS.contains(&action.as_str()));
    validate_sensitive_actions(&sensitive_actions, &known)?;
    if actions.is_empty() && sensitive_actions.is_empty() {
        return Err(Error::NoCallableActions);
    }
    let policies = documents::split(&actions, !sensitive_actions.is_empty())?;
    let sensitive_text =
        documents::sensitive_policy(&sensitive_actions, partition.as_str(), account.as_str())?;
    let sensitive_template = if sensitive_actions.is_empty() {
        None
    } else {
        Some(documents::sensitive_template_policy(&sensitive_actions)?)
    };
    let policy_text = if policies.is_empty() {
        "[]\n".to_owned()
    } else {
        format!("[\n{}\n]\n", policies.join(",\n"))
    };
    let template = documents::template(&policies, sensitive_template.as_deref());
    let output = Rendered {
        text: policy_text,
        sensitive_text,
        template,
        actions,
        policies,
        gap_report: gaps::report(&unconfirmed),
        unconfirmed,
        operation_actions,
    };
    Ok((output, resolved_mappings))
}

fn validate_sensitive_actions(
    actions: &BTreeSet<String>,
    known: &BTreeMap<String, &str>,
) -> Result<(), Error> {
    actions
        .iter()
        .try_for_each(|action| match known.get(action) {
            Some(&"read") => Ok(()),
            Some(_) => Err(Error::NotReadOnly {
                operation: "sensitive collector opt-in".into(),
                action: action.clone(),
            }),
            None => Err(Error::Unmapped {
                operation: "sensitive collector opt-in".into(),
                action: action.clone(),
            }),
        })
}

fn resolve_action(
    op: &Operation<'_>,
    mappings: &Mappings,
    known: &BTreeMap<String, &str>,
    unconfirmed: &BTreeSet<String>,
) -> Result<(String, String), Error> {
    let id = format!("{}/{}", op.service, op.name);
    let action = match mappings.operation.get(&id) {
        Some(action) if action.is_empty() => {
            return Err(Error::EmptyMapping { operation: id });
        }
        Some(action) => action.clone(),
        None => format!("{}:{}", op.prefix, op.name),
    };
    match known.get(&action) {
        Some(&"read") => {}
        Some(_) => {
            return Err(Error::NotReadOnly {
                operation: id,
                action,
            });
        }
        None if unconfirmed.contains(&id) => {
            if !crate::smithy::READ_PREFIXES
                .iter()
                .any(|verb| op.name.starts_with(verb))
            {
                return Err(Error::NotReadOnly {
                    operation: id,
                    action,
                });
            }
        }
        None => {
            return Err(Error::Unmapped {
                operation: id,
                action,
            });
        }
    }
    Ok((id, action))
}

pub fn run_scoped(
    root: &Path,
    mode: ReportMode,
    partition: Partition,
    account: &AccountId,
) -> Result<(), Error> {
    let bytes = std::fs::read(root.join("catalog/aws-api.catalog"))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let mappings = crate::report::read_text(&root.join(MAPPINGS_PATH))?;
    let (mut output, inner_mappings) = render_with_mappings(
        &operations(&catalog)?,
        &mappings,
        &crate::report::read_text(&root.join(REFERENCE_PATH))?,
        &crate::report::read_text(&root.join(EXCEPTIONS_PATH))?,
        partition,
        account,
    )?;
    if mode == ReportMode::Print {
        return Ok(crate::report::write_stdout(&output.text)?);
    }
    output.gap_report.push_str(&gaps::shared(
        &catalog,
        &inner_mappings,
        &output.operation_actions,
    )?);
    let artifacts = [
        (POLICY_PATH, output.text),
        (SENSITIVE_POLICY_PATH, output.sensitive_text),
        (ROLE_PATH, output.template),
        (GAPS_PATH, output.gap_report),
    ];
    if mode == ReportMode::Write {
        let staged = artifacts
            .iter()
            .map(|(path, text)| stage(&root.join(path), text))
            .collect::<Result<Vec<_>, _>>()?;
        return install(&staged);
    }
    artifacts
        .iter()
        .try_for_each(|(path, text)| check_artifact(&root.join(path), text))
}

fn check_artifact(path: &Path, expected: &str) -> Result<(), Error> {
    let actual = crate::report::read_text(path)?;
    if actual == expected {
        return Ok(());
    }
    let byte = actual
        .bytes()
        .zip(expected.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    Err(Error::ArtifactDrift {
        path: path.to_owned(),
        byte,
    })
}

struct Staged {
    path: std::path::PathBuf,
    fresh: tempfile::TempPath,
    original: Option<tempfile::TempPath>,
}

fn stage(path: &Path, text: &str) -> Result<Staged, Error> {
    let parent = path.parent().ok_or_else(|| Error::OutputParent {
        path: path.to_owned(),
    })?;
    std::fs::create_dir_all(parent)?;
    let fresh = tempfile::NamedTempFile::new_in(parent)?.into_temp_path();
    crate::package::atomic_write(&fresh, |file| -> Result<(), Error> {
        file.write_all(text.as_bytes())?;
        Ok(file.sync_all()?)
    })?;
    let original = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let mut backup = tempfile::NamedTempFile::new_in(parent)?;
            let mut source = std::fs::File::open(path)?;
            io::copy(&mut source, backup.as_file_mut())?;
            backup.as_file_mut().sync_all()?;
            std::fs::set_permissions(backup.path(), metadata.permissions())?;
            backup.as_file_mut().sync_all()?;
            Some(backup.into_temp_path())
        }
        Ok(_) => {
            return Err(Error::OutputNotFile {
                path: path.to_owned(),
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    Ok(Staged {
        path: path.to_owned(),
        fresh,
        original,
    })
}

fn install(staged: &[Staged]) -> Result<(), Error> {
    staged.iter().enumerate().try_for_each(|(index, file)| {
        if let Err(error) = std::fs::rename(&*file.fresh, &file.path) {
            let rollback = staged
                .iter()
                .take(index)
                .rev()
                .filter_map(|old| {
                    let result = match &old.original {
                        Some(backup) => std::fs::rename(backup, &old.path),
                        None => std::fs::remove_file(&old.path),
                    };
                    result.err().map(|source| RollbackFailure {
                        path: old.path.clone(),
                        source,
                    })
                })
                .collect();
            return Err(Error::Publication {
                path: file.path.clone(),
                source: error,
                rollback,
            });
        }
        Ok(())
    })
}

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn given_later_install_failure_when_publishing_then_previous_files_are_restored()
    -> Result<(), Error> {
        let directory = tempfile::tempdir()?;
        let first = directory.path().join("first");
        let second = directory.path().join("second");
        std::fs::write(&first, "old first")?;
        std::fs::write(&second, "old second")?;
        let staged = [stage(&first, "new first")?, stage(&second, "new second")?];
        std::fs::remove_file(&second)?;
        std::fs::create_dir(&second)?;
        let result = install(&staged);
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(first)?, "old first");
        assert!(second.is_dir());
        Ok(())
    }

    #[test]
    fn given_new_output_when_later_publication_fails_then_rollback_removes_it() -> Result<(), Error>
    {
        let directory = tempfile::tempdir()?;
        let first = directory.path().join("new");
        let second = directory.path().join("blocked");
        let staged = [stage(&first, "new")?, stage(&second, "later")?];
        std::fs::create_dir(&second)?;
        assert!(install(&staged).is_err());
        assert!(!first.try_exists()?);
        assert!(second.is_dir());
        Ok(())
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn given_generator_refusals_when_returned_then_errors_are_not_bare_strings()
    -> Result<(), Box<dyn std::error::Error>> {
        let operations = [Operation::new("s3", "ListBuckets", "s3")];
        let reference = "# Retrieved: 2026-11-24\nec2\tDeleteVpc\twrite\n";
        let account: AccountId = "123456789012".parse()?;
        let cases = [
            ("", ""),
            ("[operation]\n\"s3/ListBuckets\" = \"ec2:DeleteVpc\"", ""),
            ("[operation]\n\"s3/ListBuckets\" = \"\"", ""),
            ("", "bad row"),
        ];
        for (index, (mapping, exceptions)) in cases.into_iter().enumerate() {
            let error = render_scoped(
                &operations,
                mapping,
                reference,
                exceptions,
                Partition::Aws,
                &account,
            )
            .err()
            .ok_or("invalid input was accepted")?;
            let kind = match error {
                Error::Unmapped { operation, action }
                    if operation == "s3/ListBuckets" && action == "s3:ListBuckets" =>
                {
                    0
                }
                Error::NotReadOnly { operation, action }
                    if operation == "s3/ListBuckets" && action == "ec2:DeleteVpc" =>
                {
                    1
                }
                Error::EmptyMapping { operation } if operation == "s3/ListBuckets" => 2,
                Error::BadException {
                    row,
                    reason: ExceptionFault::Malformed,
                } if row == "bad row" => 3,
                other => return Err(format!("unexpected refusal: {other}").into()),
            };
            assert_eq!(kind, index);
        }
        let directory = tempfile::tempdir()?;
        let error = stage(directory.path(), "new")
            .err()
            .ok_or("directory accepted")?;
        assert!(matches!(error, Error::OutputNotFile { path } if path == directory.path()));
        Ok(())
    }
    #[test]
    fn given_catalog_sensitive_action_intersection_when_rendered_then_only_callable_actions_are_granted()
    -> Result<(), Box<dyn std::error::Error>> {
        let account: AccountId = "123456789012".parse()?;
        let ordinary = [Operation::new("s3", "ListBuckets", "s3")];
        let ordinary_output = render_scoped(
            &ordinary,
            "",
            "# Retrieved: 2026-11-24\ns3\tListBuckets\tread\n",
            "",
            Partition::Aws,
            &account,
        )?;
        assert_eq!(
            ordinary_output.actions,
            BTreeSet::from(["s3:ListBuckets".to_owned()])
        );
        assert!(
            !ordinary_output
                .template
                .contains("InventorySensitiveReadPolicy")
        );
        assert!(
            !ordinary_output
                .template
                .contains("AttachSensitiveReadPolicy")
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&ordinary_output.sensitive_text)?,
            serde_json::json!({"Version":"2012-10-17", "Statement":[]})
        );

        let sensitive = [Operation::new("iam", "ListVirtualMFADevices", "iam")];
        let sensitive_output = render_scoped(
            &sensitive,
            "",
            "# Retrieved: 2026-11-24\niam\tListVirtualMFADevices\tread\n",
            "",
            Partition::Aws,
            &account,
        )?;
        assert!(sensitive_output.actions.is_empty());
        assert!(sensitive_output.policies.is_empty());
        assert_eq!(sensitive_output.text, "[]\n");
        assert!(
            sensitive_output
                .template
                .contains("InventorySensitiveReadPolicy")
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn given_staged_output_when_installed_then_mode_matches_atomic_write() -> Result<(), Error> {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir()?;
        let reference = directory.path().join("reference");
        crate::package::atomic_write(&reference, |file| -> std::io::Result<()> {
            file.write_all(b"reference")
        })?;
        let path = directory.path().join("published");
        install(&[stage(&path, "published")?])?;
        let expected = std::fs::metadata(reference)?.permissions().mode() & 0o777;
        assert_eq!(
            std::fs::metadata(path)?.permissions().mode() & 0o777,
            expected
        );
        Ok(())
    }

    #[test]
    fn given_two_rollback_failures_when_publication_fails_then_both_paths_are_reported()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let paths = ["first", "second", "third"].map(|name| directory.path().join(name));
        let staged = paths
            .iter()
            .map(|path| -> Result<_, Error> {
                std::fs::write(path, "old")?;
                stage(path, "new")
            })
            .collect::<Result<Vec<_>, _>>()?;
        for file in staged.iter().take(2) {
            std::fs::remove_file(file.original.as_ref().ok_or("backup missing")?)?;
        }
        let third = paths.last().ok_or("third path missing")?;
        std::fs::remove_file(third)?;
        std::fs::create_dir(third)?;
        let error = install(&staged)
            .err()
            .ok_or("publish unexpectedly succeeded")?;
        let message = error.to_string();
        let Error::Publication { rollback, .. } = error else {
            return Err("publication error lost its typed rollback failures".into());
        };
        assert_eq!(rollback.len(), 2);
        for path in paths.iter().take(2) {
            assert!(rollback.iter().any(|failure| &failure.path == path));
            let name = path.file_name().ok_or("staged name missing")?;
            assert!(message.contains(&*name.to_string_lossy()), "{message}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    use inventory_core::catalog::runtime::ReviewDisposition;
    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn compile_real_catalog() -> TestResult<Vec<u8>> {
        let root = root();
        let source = root.join(".local/aws-models");
        let fields = crate::smithy::Registry::parse(&std::fs::read_to_string(
            root.join("catalog/field-ids.txt"),
        )?)?;
        let base = crate::smithy::build_catalog(&source, &fields, "iam-policy-pinned-models")?;
        let cfn: toml::Value = toml::from_str(&std::fs::read_to_string(
            root.join("catalog/cloudcontrol-capabilities.toml"),
        )?)?;
        let resolved_cfn = serde_json::to_vec(&cfn)?;
        let checked = crate::overlay::check(&root, &source)?;
        let hand = crate::kind_map::embedded(&resolved_cfn)?;
        let values = crate::overlay::read_model_values(&source)?;
        let generated =
            crate::kind_map::generate::generate(&values, &checked, &hand, &resolved_cfn)?;
        let kinds = crate::kind_map::load_with_cfn(&resolved_cfn, generated.text.as_bytes())?;
        let endpoints = crate::endpoints::verified_endpoints(&source)?;
        Ok(crate::runtime_catalog::augment(
            &base, &checked, &kinds, &endpoints,
        )?)
    }

    #[test]
    fn given_real_catalog_when_generated_then_policy_is_exactly_callable_action_union() -> TestResult
    {
        let bytes = compile_real_catalog()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let mappings = std::fs::read_to_string(root().join(MAPPINGS_PATH))?;
        let account: AccountId = "123456789012".parse()?;
        let (output, inner_mappings) = render_with_mappings(
            &operations(&catalog)?,
            &mappings,
            &std::fs::read_to_string(root().join(REFERENCE_PATH))?,
            &std::fs::read_to_string(root().join(EXCEPTIONS_PATH))?,
            Partition::Aws,
            &account,
        )?;
        assert_review_decisions(&catalog, &output, &inner_mappings)?;
        println!(
            "{}",
            gaps::shared(&catalog, &inner_mappings, &output.operation_actions)?
        );
        assert!(
            output.policies.iter().all(|policy| policy
                .chars()
                .filter(|c| !c.is_whitespace())
                .count()
                <= 6144)
        );
        assert!(output.policies.len() <= 20);
        assert!(output.template.len() <= 1_000_000);
        for (operation, denied) in [("DescribeClusters", true), ("DescribeLoggingStatus", false)] {
            let decision = catalog
                .decisions()
                .iter()
                .find(|decision| decision.service == "redshift" && decision.operation == operation)
                .ok_or("read-named redshift decision missing")?;
            assert!(if denied {
                matches!(decision.disposition, ReviewDisposition::Denied { .. })
            } else {
                matches!(decision.disposition, ReviewDisposition::Deferred { .. })
            });
        }
        Ok(())
    }

    fn assert_review_decisions(
        catalog: &RuntimeCatalog<'_>,
        output: &Rendered,
        mappings: &Mappings,
    ) -> TestResult {
        let policy = parsed_actions(&output.text)?;
        let (mut required, mut excluded) = (BTreeSet::new(), BTreeSet::new());
        let mut prefixes = BTreeMap::new();
        for service in catalog.catalog().services()? {
            let resolved_service = service?;
            prefixes.insert(resolved_service.name()?, resolved_service.signing_name()?);
        }
        let mut callable = 0_usize;
        for decision in catalog.decisions() {
            let id = format!("{}/{}", decision.service, decision.operation);
            let plan = catalog.lookup(&decision.service, &decision.operation);
            let action = match mappings.operation.get(&id) {
                Some(action) => Some(action.clone()),
                None => prefixes
                    .get(decision.service.as_str())
                    .copied()
                    .flatten()
                    .map(|prefix| format!("{prefix}:{}", decision.operation)),
            };
            if !matches!(&decision.disposition, ReviewDisposition::Callable) {
                assert!(plan.is_none(), "{id}: excluded decision has a plan");
                assert!(
                    !output.operation_actions.contains_key(&id),
                    "{id}: excluded decision grants"
                );
                if let Some(present_action) = action {
                    excluded.insert(present_action);
                }
                continue;
            }
            let resolved_action = action.ok_or("callable signing name missing")?;
            assert!(plan.is_some(), "{id}: callable decision has no plan");
            assert_eq!(
                output.operation_actions.get(&id),
                Some(&resolved_action),
                "{id}"
            );
            required.insert(resolved_action);
            callable = callable.saturating_add(1);
        }
        assert_policy_actions(&policy, output, &required, &excluded);
        assert_eq!(callable, catalog.plans().len());
        assert_eq!(callable, output.operation_actions.len());
        Ok(())
    }

    fn assert_policy_actions(
        policy: &BTreeSet<String>,
        output: &Rendered,
        required: &BTreeSet<String>,
        excluded: &BTreeSet<String>,
    ) {
        let sensitive: BTreeSet<String> = SENSITIVE_ACTIONS
            .iter()
            .map(|action| (*action).to_owned())
            .collect();
        let default_required: BTreeSet<_> = required.difference(&sensitive).cloned().collect();
        assert_eq!(policy, &default_required);
        assert_eq!(policy, &output.actions);
        for action in excluded.difference(required) {
            assert!(
                !policy.contains(action),
                "non-callable-only action {action}"
            );
        }
    }

    fn parsed_actions(text: &str) -> TestResult<BTreeSet<String>> {
        let documents: Vec<serde_json::Value> = serde_json::from_str(text)?;
        documents
            .iter()
            .try_fold(BTreeSet::new(), |mut actions, document| {
                assert_eq!(
                    document
                        .get("Statement")
                        .and_then(serde_json::Value::as_array)
                        .map(Vec::len),
                    Some(1)
                );
                assert_eq!(
                    document
                        .pointer("/Statement/0/Effect")
                        .and_then(serde_json::Value::as_str),
                    Some("Allow")
                );
                let names = document
                    .pointer("/Statement/0/Action")
                    .and_then(serde_json::Value::as_array)
                    .ok_or("policy actions absent")?;
                for name in names {
                    actions.insert(name.as_str().ok_or("non-string policy action")?.to_owned());
                }
                Ok(actions)
            })
    }
}

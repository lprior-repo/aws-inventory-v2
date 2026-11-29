use std::path::Path;
use std::process::Command;

use catalog_tool::iam_policy::{AccountId, Partition};
use catalog_tool::{
    ReportMode, classes, coverage, endpoints, iam_policy, kind_map, manifest, overlay, parent,
    plans, smithy,
};

use crate::HarnessError;

const MODELS_PATH: &str = ".local/aws-models";

pub fn run(root: &Path) -> Result<(), HarnessError> {
    let source = root.join(MODELS_PATH);
    stage("verify-models", || verify_models(root, &source))?;
    generate_catalog(root, &source)?;
    stage("manifest", || manifest::run(root, ReportMode::Write))?;
    println!("catalog bootstrap complete");
    Ok(())
}

fn generate_catalog(root: &Path, source: &Path) -> Result<(), HarnessError> {
    let write = ReportMode::Write;
    stage("universal-catalog", || super::universal::run(root, false))?;
    stage("parent-candidates", || parent::run(root, true, false))?;
    stage("models-report", || smithy::run(root, source, write))?;
    stage("models-fields-check", || {
        smithy::fields(root, source, ReportMode::Check)
    })?;
    stage("models-endpoints", || endpoints::run(root, source, write))?;
    stage("classes", || classes::run(root, source, write))?;
    stage("plans", || {
        plans::run(root, source, write).map_err(Box::new)
    })?;
    stage("overlay", || {
        overlay::run(root, source, write).map_err(Box::new)
    })?;
    stage("kinds-generate", || {
        kind_map::generate::run(root, source, write)
    })?;
    stage("coverage", || coverage::run(root, write))?;
    stage("models-compile", || {
        smithy::compile(root, source, write, None)
    })?;
    stage("iam-policy", || {
        let account = "123456789012"
            .parse::<AccountId>()
            .map_err(|error| HarnessError::invalid(error.to_string()))?;
        iam_policy::run_scoped(root, write, Partition::Aws, &account)
            .map_err(|error| HarnessError::invalid(error.to_string()))
    })
}

fn verify_models(root: &Path, source: &Path) -> Result<(), HarnessError> {
    let gitlink = git(root, &["ls-tree", "HEAD", "--", MODELS_PATH])?;
    let mut fields = gitlink.split_whitespace();
    let expected = match (fields.next(), fields.next(), fields.next()) {
        (Some("160000"), Some("commit"), Some(sha)) => sha,
        _ => return Err(HarnessError::invalid("missing AWS models gitlink in HEAD")),
    };
    let actual = git(source, &["rev-parse", "HEAD"])?;
    if actual.trim() != expected {
        return Err(HarnessError::invalid(format!(
            "{MODELS_PATH} is not at {expected}; run git submodule update --init --depth 1 -- {MODELS_PATH}"
        )));
    }
    let changes = git(source, &["status", "--porcelain", "--untracked-files=all"])?;
    if !changes.is_empty() {
        return Err(HarnessError::invalid(format!(
            "model files differ from the pinned commit:\n{changes}"
        )));
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<String, HarnessError> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        return Err(HarnessError::invalid(format!(
            "git {} in {}: {}",
            args.join(" "),
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim_end()
        )));
    }
    String::from_utf8(output.stdout).map_err(|error| HarnessError::invalid(error.to_string()))
}

fn stage<T, E: std::fmt::Display>(
    name: &str,
    work: impl FnOnce() -> Result<T, E>,
) -> Result<(), HarnessError> {
    println!("catalog bootstrap stage: {name}");
    work()
        .map(|_| ())
        .map_err(|error| HarnessError::invalid(format!("catalog bootstrap {name}: {error}")))
}

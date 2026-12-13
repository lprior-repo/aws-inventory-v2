use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeSet, process::Command};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

fn cargo_output(arguments: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("timeout")
        .args(["120", env!("CARGO")])
        .args(arguments)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    ensure!(
        output.status.success(),
        "cargo failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        output.stdout.len() <= 33_554_432,
        "cargo output exceeds 32 MiB"
    );
    Ok(output.stdout)
}

fn metadata(feature: &str) -> Result<Metadata> {
    let bytes = cargo_output(&[
        "metadata",
        "--locked",
        "--offline",
        "--format-version",
        "1",
        "--no-default-features",
        "--features",
        feature,
    ])?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn normal_tree(package: &str, feature: Option<&str>) -> Result<String> {
    let mut arguments = vec![
        "tree",
        "--locked",
        "--offline",
        "-p",
        package,
        "-e",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ];
    if let Some(feature) = feature {
        arguments.extend(["--no-default-features", "--features", feature]);
    }
    let bytes = cargo_output(&arguments)?;
    String::from_utf8(bytes).context("cargo tree is not UTF-8")
}

fn normal_sdk_dependencies(package: &str, feature: Option<&str>) -> Result<BTreeSet<String>> {
    let metadata = metadata("sweep")?;
    let tree = normal_tree(package, feature)?;
    let names: BTreeSet<String> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("aws-sdk-"))
        .map(str::to_owned)
        .collect();
    ensure!(
        names.iter().all(|name| metadata
            .packages
            .iter()
            .any(|package| &package.name == name)),
        "normal dependency missing from cargo metadata"
    );
    Ok(names)
}

#[test]
fn given_only_sweep_when_resolved_then_only_profile_loader_sdks_are_present() -> Result<()> {
    let metadata = metadata("sweep")?;
    let sweep = metadata
        .packages
        .iter()
        .find(|package| package.name == "inventory-sweep")
        .context("inventory-sweep missing from cargo metadata")?;
    ensure!(
        sweep
            .dependencies
            .iter()
            .all(|dependency| !dependency.name.starts_with("aws-sdk-")),
        "inventory-sweep must consume service SDKs through generated service groups or sdk-runtime, never directly"
    );

    let names = normal_sdk_dependencies("inventory-sdk-runtime", None)?;
    ensure!(
        names ==
        // aws-sdk-signin: aws-config's `credentials-login` provider (enabled in
        // crates/aws/Cargo.toml by f9b961da) reads `login_session` profiles
        // written by `aws login`, which the operator uses.
        BTreeSet::from([
            "aws-sdk-signin".to_owned(),
            "aws-sdk-sso".to_owned(),
            "aws-sdk-ssooidc".to_owned(),
            "aws-sdk-sts".to_owned(),
        ]),
        "unexpected normal SDK dependency set: {names:?}"
    );
    Ok(())
}

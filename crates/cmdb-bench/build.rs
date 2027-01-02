use sha2::{Digest, Sha256};
use std::{fmt::Write, fs, path::Path};

const REQUIRED: &[&str] = &["../../catalog/aws-api.catalog"];

type BuildResult = Result<(), Box<dyn std::error::Error>>;

fn main() -> BuildResult {
    report_build_environment();
    report_profile_overrides();
    report_compiler();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    report_lockfile(root)?;
    require_catalog(root)
}

fn report_build_environment() {
    for name in [
        "PROFILE",
        "OPT_LEVEL",
        "DEBUG",
        "TARGET",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_CFG_TARGET_FEATURE",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
        let value = std::env::var(name)
            .unwrap_or_default()
            .replace(['\r', '\n'], "; ");
        println!("cargo:rustc-env=CMDB_BENCH_{name}={value}");
    }
}

fn report_profile_overrides() {
    let mut overrides: Vec<_> = std::env::vars_os()
        .filter_map(|(name, value)| {
            let resolved_name = name.to_str()?;
            (resolved_name.starts_with("CARGO_PROFILE_")
                && !resolved_name.contains(char::is_control))
            .then(|| {
                (
                    resolved_name.to_owned(),
                    value.to_string_lossy().replace(['\r', '\n'], "; "),
                )
            })
        })
        .collect();
    for profile in ["DEV", "TEST", "BENCH", "RELEASE", "FAST"] {
        for key in [
            "OPT_LEVEL",
            "DEBUG",
            "SPLIT_DEBUGINFO",
            "STRIP",
            "DEBUG_ASSERTIONS",
            "OVERFLOW_CHECKS",
            "LTO",
            "PANIC",
            "INCREMENTAL",
            "CODEGEN_UNITS",
            "RPATH",
        ] {
            println!("cargo:rerun-if-env-changed=CARGO_PROFILE_{profile}_{key}");
        }
    }
    overrides.sort();
    for (name, _) in &overrides {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let inner_overrides = overrides
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    println!("cargo:rustc-env=CMDB_BENCH_PROFILE_OVERRIDES={inner_overrides}");
}

fn report_compiler() {
    println!("cargo:rerun-if-env-changed=RUSTC");
    let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let version = std::process::Command::new(compiler)
        .arg("-Vv")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map_or_else(
            || "unavailable".into(),
            |text| text.replace(['\r', '\n'], "; "),
        );
    println!("cargo:rustc-env=CMDB_BENCH_RUSTC={version}");
}

fn report_lockfile(root: &Path) -> BuildResult {
    let lockfile = root.join("../../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lockfile.display());
    let bytes = fs::read(&lockfile)
        .map_err(|error| format!("failed to read {}: {error}", lockfile.display()))?;
    let digest = Sha256::digest(bytes);
    let mut inner_digest = String::with_capacity(64);
    for byte in &digest {
        write!(inner_digest, "{byte:02x}")?;
    }
    println!("cargo:rustc-env=CMDB_BENCH_LOCKFILE_SHA256={inner_digest}");
    Ok(())
}

fn require_catalog(root: &Path) -> BuildResult {
    for relative in REQUIRED {
        let path = root.join(relative);
        println!("cargo:rerun-if-changed={}", path.display());
        if !path.is_file() {
            return Err(format!(
                "missing generated catalog file {}; run `cargo run --locked -p inventory-harness -- catalog bootstrap --root .` from the repository root",
                path.display()
            )
            .into());
        }
    }
    Ok(())
}

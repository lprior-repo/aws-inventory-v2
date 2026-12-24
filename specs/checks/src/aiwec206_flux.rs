use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("formal-checks manifest directory unavailable"))?,
    )
    .join("../..");
    let sysroot = PathBuf::from(
        env::var_os("FLUX_SYSROOT").ok_or_else(|| io::Error::other("FLUX_SYSROOT required"))?,
    )
    .canonicalize()?;
    let rustup_home = PathBuf::from(
        env::var_os("FLUX_RUSTUP_HOME")
            .or_else(|| env::var_os("RUSTUP_HOME"))
            .ok_or_else(|| io::Error::other("FLUX_RUSTUP_HOME or RUSTUP_HOME required"))?,
    )
    .canonicalize()?;
    let source = root.join("specs/flux/proofAiwec206.rs");
    let output = env::temp_dir().join(format!("aiwec206-flux-{}.rmeta", std::process::id()));
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let result = Command::new("flux")
        .args([
            "--cfg",
            "flux",
            "--edition=2024",
            "--crate-type=lib",
            "--emit=metadata",
        ])
        .arg("-o")
        .arg(&output)
        .arg(source)
        .env("FLUX_SYSROOT", &sysroot)
        .env("RUSTUP_HOME", &rustup_home)
        .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .current_dir(&root)
        .output()?;
    let _ = fs::remove_file(output);
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Flux rejected aiwec206 proof"))
    }
}

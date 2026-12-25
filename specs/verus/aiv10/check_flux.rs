use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("specs/verus/aiv10/financial_flux.rs");
    let sysroot = PathBuf::from(
        env::var_os("FLUX_SYSROOT").ok_or_else(|| io::Error::other("FLUX_SYSROOT required"))?,
    );
    let rustup_home = PathBuf::from(
        env::var_os("FLUX_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("FLUX_RUSTUP_HOME required"))?,
    );
    let output = env::temp_dir().join(format!("assessment-aiv10-flux-{}.rlib", std::process::id()));
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let result = Command::new(sysroot.join("bin/flux"))
        .env("FLUX_SYSROOT", &sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=assessment_aiv10_financial_flux",
            "-Adead_code",
        ])
        .arg(source)
        .args(["-o"])
        .arg(&output)
        .current_dir(&root)
        .output()?;
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    let _ = fs::remove_file(output);
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            "Flux rejected production financial decisions",
        ))
    }
}

use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

const FLUX_HASHES: [(&str, &str); 5] = [
    (
        "sysroot.toml",
        "637d05aaaebece74bd20e684ed17d51f6e6aefef689af3c9e037f88489b623b4",
    ),
    (
        "bin/flux",
        "35e45e83b4e640a3999798e13adc3955fe7fc8b699b2af7653d530442406808e",
    ),
    (
        "bin/flux-driver",
        "1de7e4dbab600ed733d94e754d4149b616e8d8e8602d9e80cedbdda6cdec31c6",
    ),
    (
        "bin/fixpoint",
        "80ed83c138d93fbefa46e0faab3dfa026cae04869b4113d1327771fb0359ade4",
    ),
    (
        "bin/z3",
        "80ee070b8ffc2fa964b0b879250b2110c47f84c1256a1f9ab76fc7cf95e46292",
    ),
];

fn verify_flux(sysroot: &std::path::Path) -> io::Result<()> {
    for (relative, expected) in FLUX_HASHES {
        let result = Command::new("sha256sum")
            .arg(sysroot.join(relative))
            .output()?;
        if !result.status.success()
            || String::from_utf8_lossy(&result.stdout)
                .split_whitespace()
                .next()
                != Some(expected)
        {
            return Err(io::Error::other(
                "Flux sysroot does not match the checked pin",
            ));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("specs/verus/aiv22/mermaid_flux.rs");
    let sysroot = PathBuf::from(env::var_os("FLUX_SYSROOT").ok_or_else(|| {
        io::Error::other("FLUX_SYSROOT must point to the installed Flux sysroot")
    })?);
    let rustup_home = PathBuf::from(env::var_os("FLUX_RUSTUP_HOME").ok_or_else(|| {
        io::Error::other("FLUX_RUSTUP_HOME must point to the pinned Rust toolchain home")
    })?);
    verify_flux(&sysroot)?;
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let output = env::temp_dir().join(format!("assessment-aiv22-flux-{}.rlib", std::process::id()));
    let mut command = Command::new(sysroot.join("bin/flux"));
    command
        .env("FLUX_SYSROOT", &sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=assessment_aiv22_mermaid_flux",
            "-Adead_code",
        ])
        .arg(source)
        .args(["-o"])
        .arg(&output)
        .current_dir(&root);
    let result = command.output()?;
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    let _ = fs::remove_file(output);
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            "Flux rejected production-linked Mermaid decisions",
        ))
    }
}

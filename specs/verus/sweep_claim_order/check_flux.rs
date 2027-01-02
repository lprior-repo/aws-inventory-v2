use std::{
    env, fs, io,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SOURCE: &str = "crates/sweep/src/execution/scheduler/claim_capacity.rs";
const NIGHTLY: &str = "nightly-2026-11-23-x86_64-unknown-linux-gnu";
const POSITIVE_SUMMARY: &str = "3 functions processed: 3 checked; 0 trusted; 0 ignored";

fn require(condition: bool, detail: impl AsRef<str>) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::other(detail.as_ref()))
    }
}

fn bounded(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "90s"])
        .arg(program.as_ref());
    command
}

fn output(result: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    )
}

struct Temp(PathBuf);

impl Temp {
    fn create() -> io::Result<Self> {
        let mut template = env::temp_dir();
        template.push("inventory-claim-cap-flux.XXXXXXXX");
        let result = bounded("mktemp").arg("-d").arg(template).output()?;
        require(result.status.success(), output(&result))?;
        let path = String::from_utf8(result.stdout).map_err(io::Error::other)?;
        Ok(Self(PathBuf::from(path.trim_end())))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pin(path: &Path, expected: &str) -> io::Result<()> {
    let result = bounded("sha256sum").arg("--").arg(path).output()?;
    let actual = output(&result);
    require(
        result.status.success() && actual.split_whitespace().next() == Some(expected),
        format!("Flux tool digest mismatch at {}: {actual}", path.display()),
    )
}

fn check_tools(sysroot: &Path, rustup_home: &Path) -> io::Result<()> {
    const PINS: &[(&str, &str)] = &[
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
        (
            "lib/libflux_alloc.fluxmeta",
            "c596a849d6e805051e91dad05d0f09d467c0a640619e2e4c2d77b218bfc5fbd8",
        ),
        (
            "lib/libflux_alloc.rlib",
            "ad8363c4b5783760ad9bdcdeaf230e7620275bef1162fd1ec62f75e22ee1e8b1",
        ),
        (
            "lib/libflux_alloc.rmeta",
            "2304933c8bf6308a35c42119f59bbadad1030ad6d4f575c2f42941ed0fe05dc9",
        ),
        (
            "lib/libflux_attrs.so",
            "511156e8b435d06fd24bcee95c39f087d470378512d70b021ac3ce3cce8e5bc8",
        ),
        (
            "lib/libflux_core.fluxmeta",
            "c59ef6f4e7a52eab7fba0514eade2f2a2a2447d1089a6962e71c3ec4cc0f573c",
        ),
        (
            "lib/libflux_core.rlib",
            "01ca8b978a452e0daecbed16719c9fec58b6d0feb3f71caee893fa344f29974b",
        ),
        (
            "lib/libflux_core.rmeta",
            "25d983bae679c0152aaf15891e9e9b0bdae1c57d41816c7234eeb68a02eb7013",
        ),
        (
            "lib/libflux_rs.fluxmeta",
            "2b7477cb9c45341c9415a2b44b2a9c53a8caf50833a5abf86e801f5bab747d54",
        ),
        (
            "lib/libflux_rs.rlib",
            "6e48fea82ab9da6421e6ff0e668adac54575298953abae74be91871d7089c51b",
        ),
        (
            "lib/libflux_rs.rmeta",
            "a64179e531b2ee67606dd0cc72309e3fe9f294ffee247599a4cb7bd95e12b68d",
        ),
    ];
    for (path, digest) in PINS {
        pin(&sysroot.join(path), digest)?;
    }
    let result = bounded("rustup")
        .env("RUSTUP_HOME", rustup_home)
        .args(["run", NIGHTLY, "rustc", "--version", "--verbose"])
        .output()?;
    let version = output(&result);
    require(
        result.status.success()
            && version
                .lines()
                .any(|l| l == "host: x86_64-unknown-linux-gnu")
            && version.lines().any(|l| l == "commit-date: 2026-11-22")
            && version
                .lines()
                .any(|l| l == "commit-hash: 137d1d49458b73b7b85d2c1599d8730886d65e47"),
        format!("Wrong driver nightly: {version}"),
    )
}

fn run_flux(
    rustup_home: &Path,
    sysroot: &Path,
    work: &Path,
    source: &Path,
    case: &str,
    guard: &str,
) -> io::Result<Output> {
    let wrapper = work.join(case).with_extension("rs");
    fs::write(
        &wrapper,
        format!(
            "pub mod execution {{\n\
             #[path = {source:?}]\nmod claim_capacity;\n\
             pub fn guarded(concurrency: usize, before: usize) -> Option<u16> {{\n\
                 if {guard} {{ Some(claim_capacity::claim_limit(concurrency, before)) }} else {{ None }}\n\
             }}\n}}\n"
        ),
    )?;
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    bounded(sysroot.join("bin/flux"))
        .env("FLUX_SYSROOT", sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .env_remove("RUSTUP_TOOLCHAIN")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=sweep_claim_capacity",
        ])
        .arg(wrapper)
        .current_dir(work)
        .output()
}

fn rejected(result: Output, markers: &[&str], case: &str) -> io::Result<()> {
    let actual = output(&result);
    require(
        result.status.code() == Some(1)
            && actual.contains("error[E0999]: refinement type error")
            && markers.iter().all(|marker| actual.contains(marker)),
        format!("Flux control {case} did not fail at the intended assertion: {actual}"),
    )
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    require(
        args.next().is_none(),
        "usage: sweep_claim_capacity_flux [repo-root]",
    )?;
    let sysroot = fs::canonicalize(env::var_os("FLUX_SYSROOT").ok_or_else(|| {
        io::Error::other("FLUX_SYSROOT must point to the installed pinned Flux sysroot")
    })?)?;
    let rustup_home = fs::canonicalize(env::var_os("FLUX_RUSTUP_HOME").ok_or_else(|| {
        io::Error::other("FLUX_RUSTUP_HOME must point to the isolated pinned Rust toolchain home")
    })?)?;
    check_tools(&sysroot, &rustup_home)?;
    let work = Temp::create()?;
    let source = root.join(SOURCE);
    let guard = "claim_capacity::has_claim_capacity(concurrency, before)";
    let normal = run_flux(&rustup_home, &sysroot, &work.0, &source, "guarded", guard)?;
    let positive = output(&normal);
    require(
        normal.status.success() && positive.contains(POSITIVE_SUMMARY),
        format!("Flux did not check both production functions and fixture caller: {positive}"),
    )?;

    let bytes = fs::read_to_string(&source)?;
    let original = "\n    } else {\n        256\n";
    require(
        bytes.matches(original).count() == 1,
        "review Flux high-cap mutant anchor",
    )?;
    let mutant = work.0.join("incorrect_high_cap.rs");
    fs::write(&mutant, bytes.replacen(original, "\n    } else {\n        255\n", 1))?;
    rejected(
        run_flux(
            &rustup_home,
            &sysroot,
            &work.0,
            &mutant,
            "guarded_bad_cap",
            guard,
        )?,
        &[
            "incorrect_high_cap.rs",
            "a postcondition cannot be proved",
            "concurrency - before <= 256",
        ],
        "255 high cap",
    )?;
    rejected(
        run_flux(
            &rustup_home,
            &sysroot,
            &work.0,
            &source,
            "missing_guard",
            "true",
        )?,
        &[
            "missing_guard.rs",
            "a precondition cannot be proved",
            "before < concurrency",
        ],
        "missing admission guard",
    )?;
    if let Err(error) = writeln!(
        io::stdout().lock(),
        "Flux: {POSITIVE_SUMMARY}; cap=255 denied at exact postcondition; missing guard denied at positive-capacity precondition"
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}

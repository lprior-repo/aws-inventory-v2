#![forbid(unsafe_code)]
use std::io::Write as _;
#[path = "../../../crates/engine/src/inventory/work/continuation_deadline.rs"]
mod decision;

use std::env;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{SystemTime, UNIX_EPOCH};

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

const VERUS_SHA: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const RUST_VERIFY_SHA: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const FLUX_MANIFEST_SHA: &str = "637d05aaaebece74bd20e684ed17d51f6e6aefef689af3c9e037f88489b623b4";
const FLUX_BIN_SHA: [(&str, &str); 4] = [
    (
        "flux",
        "35e45e83b4e640a3999798e13adc3955fe7fc8b699b2af7653d530442406808e",
    ),
    (
        "flux-driver",
        "1de7e4dbab600ed733d94e754d4149b616e8d8e8602d9e80cedbdda6cdec31c6",
    ),
    (
        "fixpoint",
        "80ed83c138d93fbefa46e0faab3dfa026cae04869b4113d1327771fb0359ade4",
    ),
    (
        "z3",
        "80ee070b8ffc2fa964b0b879250b2110c47f84c1256a1f9ab76fc7cf95e46292",
    ),
];
const MUTANTS: [(&str, &str, &str); 2] = [
    ("wrong-max", "if fresh > past_old", "if fresh < past_old"),
    (
        "missing-increment",
        "current.checked_add(1)",
        "current.checked_add(0)",
    ),
];
const SOURCE: &str = "crates/engine/src/inventory/work/continuation_deadline.rs";
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn ensure(ok: bool, error: &str) -> Fallible<()> {
    if ok {
        Ok(())
    } else {
        Err(error.to_owned().into())
    }
}

struct WorkDir(PathBuf);
impl WorkDir {
    fn new() -> Fallible<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = env::temp_dir().join(format!("pg-live-deadline-{}-{nonce}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&dir)?;
        Ok(Self(dir))
    }
}
impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "proof temporary directory cleanup failed: {error}"
            );
        }
    }
}

struct Receipt {
    code: ExitStatus,
    output: String,
}
impl Receipt {
    fn contains(&self, marker: &str) -> bool {
        self.output.contains(marker)
    }
}

fn run(command: &mut Command) -> Fallible<Receipt> {
    let result = command.output()?;
    let mut output = String::from_utf8(result.stdout)?;
    output.push_str(&String::from_utf8(result.stderr)?);
    if let Err(error) = write!(std::io::stdout().lock(), "{output}") {
        panic!("failed printing to stdout: {error}");
    }
    Ok(Receipt {
        code: result.status,
        output,
    })
}

fn sha(path: &Path) -> Fallible<String> {
    let result = Command::new("timeout")
        .args(["20", "sha256sum", "--"])
        .arg(path)
        .output()?;
    ensure(result.status.success(), "sha256sum failed")?;
    let output = String::from_utf8(result.stdout)?;
    Ok(output
        .split_whitespace()
        .next()
        .ok_or("missing SHA-256")?
        .to_owned())
}

fn pinned(path: &Path, expected: &str) -> Fallible<()> {
    ensure(
        sha(path)? == expected,
        &format!("unexpected pin: {}", path.display()),
    )
}

fn check_boundary(observed: i64, keep: i64, current: i64, checked: &mut u32) -> Fallible<()> {
    let fresh = i128::from(observed) + i128::from(keep);
    let old_edge = i128::from(current) + 1;
    let expected = i64::try_from(fresh)
        .ok()
        .zip(i64::try_from(old_edge).ok())
        .map(|(a, b)| a.max(b));
    ensure(
        decision::continuation_deadline(observed, keep, current) == expected,
        &format!("native boundary mismatch at ({observed}, {keep}, {current})"),
    )?;
    *checked += 1;
    Ok(())
}

fn check_keep_grid(grid: [i64; 11], observed: i64, checked: &mut u32) -> Fallible<()> {
    for keep in grid {
        for current in grid {
            check_boundary(observed, keep, current, checked)?;
        }
    }
    Ok(())
}

fn oracle() -> Fallible<()> {
    let grid = [
        i64::MIN,
        i64::MIN + 1,
        -100,
        -2,
        -1,
        0,
        1,
        2,
        100,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut checked = 0_u32;
    for observed in grid {
        check_keep_grid(grid, observed, &mut checked)?;
    }
    ensure(checked == 1331, "native boundary grid changed")?;
    emit(format_args!("native_boundary_tuples={checked}"));
    Ok(())
}

fn fixture(path: &Path, source: &Path) -> Fallible<()> {
    let source = source
        .to_str()
        .ok_or("production source path is not UTF-8")?;
    fs::write(
        path,
        format!("#[cfg(flux)]\nextern crate flux_core;\n#[path = {source:?}]\nmod decision;\n"),
    )?;
    Ok(())
}

struct Verifier {
    exe: PathBuf,
    rustup_home: PathBuf,
    toolchain: &'static str,
    flux_root: Option<PathBuf>,
}
impl Verifier {
    fn cmd(&self, work: &Path) -> Command {
        let mut call = Command::new("timeout");
        call.arg("90")
            .arg(&self.exe)
            .current_dir(work)
            .env("RUSTUP_HOME", &self.rustup_home)
            .env("RUSTUP_TOOLCHAIN", self.toolchain);
        if let Some(root) = &self.flux_root {
            call.env("FLUX_SYSROOT", root);
        }
        call
    }

    fn prove(&self, work: &Path, file: &Path, output: &str) -> Fallible<Receipt> {
        let mut call = self.cmd(work);
        call.args(["--edition=2024", "--crate-type=lib"]);
        if self.flux_root.is_some() {
            call.arg("-Adead_code");
        } else {
            call.args(["--cfg", "inventory_verus"]);
        }
        run(call.arg(file).arg("-o").arg(work.join(output)))
    }
}

fn main() -> Fallible<()> {
    let src = env::current_dir()?.join(SOURCE).canonicalize()?;
    let verus = Verifier {
        exe: PathBuf::from(env::var_os("VERUS_BIN").ok_or("set VERUS_BIN")?).canonicalize()?,
        rustup_home: PathBuf::from(
            env::var_os("VERUS_RUSTUP_HOME").ok_or("set VERUS_RUSTUP_HOME")?,
        ),
        toolchain: "1.100.1",
        flux_root: None,
    };
    let flux_root =
        PathBuf::from(env::var_os("FLUX_SYSROOT").ok_or("set FLUX_SYSROOT")?).canonicalize()?;
    let flux = Verifier {
        exe: flux_root.join("bin/flux"),
        rustup_home: PathBuf::from(env::var_os("FLUX_RUSTUP_HOME").ok_or("set FLUX_RUSTUP_HOME")?),
        toolchain: "nightly-2026-11-23",
        flux_root: Some(flux_root.clone()),
    };
    pinned(&verus.exe, VERUS_SHA)?;
    pinned(&verus.exe.with_file_name("rust_verify"), RUST_VERIFY_SHA)?;
    pinned(&flux_root.join("sysroot.toml"), FLUX_MANIFEST_SHA)?;
    for (name, digest) in FLUX_BIN_SHA {
        pinned(&flux_root.join("bin").join(name), digest)?;
    }
    let work = WorkDir::new()?;
    let where_ = &work.0;
    let version = run(Command::new("timeout").args(["20", "rustc", "--version"]))?;
    ensure(
        version.code.success() && version.output.starts_with("rustc 1.100.0 "),
        "unexpected native Rust version",
    )?;
    let version = run(verus.cmd(where_).arg("--version"))?;
    ensure(
        version.code.success()
            && version.contains("0.2026.12.06.d8ac11a")
            && version.contains("1.100.1-x86_64-unknown-linux-gnu"),
        "unexpected Verus version",
    )?;
    let version = run(flux.cmd(where_).arg("--version"))?;
    ensure(
        version.code.success() && version.contains("flux 6f28665 (2026-12-05)"),
        "unexpected Flux version",
    )?;

    let code = fs::read_to_string(&src)?;
    ensure(
        code.len() < 16_384,
        "unexpected retained deadline source size",
    )?;
    emit(format_args!("actual_source={SOURCE} sha256={}", sha(&src)?));
    oracle()?;
    let module = where_.join("actual.rs");
    fixture(&module, &src)?;
    let vr = verus.prove(where_, &module, "verus.rlib")?;
    ensure(
        vr.code.success() && vr.contains("1 verified, 0 errors"),
        "Verus did not prove the live deadline arithmetic",
    )?;
    let fr = flux.prove(where_, &module, "flux.rlib")?;
    ensure(
        fr.code.success() && fr.contains("1 checked; 0 trusted; 0 ignored"),
        "Flux did not prove the live deadline arithmetic",
    )?;
    for (name, needle, replacement) in MUTANTS {
        ensure(
            code.matches(needle).count() == 1,
            &format!("mutation source drift: {name}"),
        )?;
        let mutation = where_.join(format!("{name}.rs"));
        fs::write(&mutation, code.replacen(needle, replacement, 1))?;
        fixture(&module, &mutation)?;
        emit(format_args!("expected negative control: {name}"));
        let vr = verus.prove(where_, &module, "verus-negative.rlib")?;
        ensure(
            vr.code.code() == Some(1)
                && vr.contains("postcondition not satisfied")
                && vr.contains("0 verified,"),
            &format!("Verus did not reject {name}"),
        )?;
        let fr = flux.prove(where_, &module, "flux-negative.rlib")?;
        ensure(
            fr.code.code() == Some(1)
                && fr.contains("refinement type error")
                && fr.contains("a postcondition cannot be proved"),
            &format!("Flux did not reject {name}"),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn live_deadline_grid_agrees_with_wide_arithmetic() -> super::Fallible<()> {
        super::oracle()
    }
}

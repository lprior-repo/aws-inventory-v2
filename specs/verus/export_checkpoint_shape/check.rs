use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::{
    error::Error,
    ffi::OsStr,
    fs::{self, DirBuilder},
    io,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

type Checked<T> = Result<T, Box<dyn Error>>;
const SOURCE: &str = "crates/inventory-read/src/export/checkpoint_shape.rs";
const CALL: &str = "!shape::cursor_shape_valid(self.complete, self.rows, self.next.is_some())";
const VERUS: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const FLUX: [(&str, &str); 5] = [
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

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Checked<Self> {
        let id = std::process::id();
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        for attempt in 0..16 {
            let path =
                std::env::temp_dir().join(format!("live-checkpoint-shape-{id}-{nanos}-{attempt}"));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err("could not reserve a private checkpoint shape proof directory".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _ = writeln!(
                io::stderr().lock(),
                "failed to remove owned proof directory: {error}"
            );
        }
    }
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn run(work: &Path, expected: i32, subject: &str, command: &mut Command) -> Checked<String> {
    let Output {
        status,
        stdout,
        stderr,
    } = command.current_dir(work).output()?;
    if stdout.len() > 1_048_576 || stderr.len() > 1_048_576 {
        return Err(format!("{subject} emitted oversized diagnostic output").into());
    }
    let mut result = String::from_utf8(stdout)?;
    result.push_str(&String::from_utf8(stderr)?);
    if status.code() != Some(expected) {
        return Err(format!("{subject}: got {status}, expected exit {expected}\n{result}").into());
    }
    Ok(result)
}

fn bound(executable: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "--", "90s"])
        .arg(executable);
    command
}

fn pin(work: &Path, path: &Path, digest: &str) -> Checked<()> {
    let file = fs::File::open(path)?;
    let result = run(work, 0, "sha256sum", bound("sha256sum").stdin(file))?;
    if result.split_ascii_whitespace().next() != Some(digest) {
        return Err(format!("unexpected pinned file: {}", path.display()).into());
    }
    Ok(())
}

fn defined_path(name: &str) -> Checked<PathBuf> {
    let value = std::env::var_os(name).ok_or_else(|| format!("missing {name}"))?;
    Ok(fs::canonicalize(value)?)
}

fn source_text(path: &Path) -> Checked<String> {
    if fs::metadata(path)?.len() > 262_144 {
        return Err(format!("oversized proof source: {}", path.display()).into());
    }
    Ok(fs::read_to_string(path)?)
}

fn native(source: &Path, work: &Path) -> Checked<()> {
    let source = source.to_str().ok_or("proof source path is not UTF-8")?;
    let wrapper = format!("#[path = {source:?}]\nmod shape;\n");
    let native_body = r#"
fn main() {
    let mut count = 0;
    for (complete, has_next, outcomes) in [
        (false, false, [true, false, false]),
        (false, true, [false, true, true]),
        (true, false, [true, true, true]),
        (true, true, [false, false, false]),
    ] {
        for (rows, expected) in [0, 1, u64::MAX].into_iter().zip(outcomes) {
            assert_eq!(shape::cursor_shape_valid(complete, rows, has_next), expected);
            count += 1;
        }
    }
    assert_eq!(count, 12);
}
"#;
    fs::write(work.join("native.rs"), wrapper + native_body)?;
    run(
        work,
        0,
        "native rustc",
        bound("rustc").args([
            "--edition=2024",
            "--check-cfg=cfg(inventory_verus)",
            "--check-cfg=cfg(flux)",
            "-Dwarnings",
            "native.rs",
            "-o",
            "native",
        ]),
    )?;
    run(work, 0, "native grid", &mut bound(work.join("native")))?;
    Ok(())
}

struct Toolchain {
    verus: PathBuf,
    verus_rustup: PathBuf,
    flux: PathBuf,
    flux_sysroot: PathBuf,
    flux_rustup: PathBuf,
}
impl Toolchain {
    fn identify(work: &Path) -> Checked<Self> {
        let verus = defined_path("VERUS_BIN")?;
        pin(work, &verus, VERUS)?;
        pin(work, &verus.with_file_name("rust_verify"), VERIFY)?;
        let flux_sysroot = defined_path("FLUX_SYSROOT")?;
        for (relative, hash) in FLUX {
            pin(work, &flux_sysroot.join(relative), hash)?;
        }
        Ok(Self {
            verus,
            verus_rustup: defined_path("VERUS_RUSTUP_HOME")?,
            flux: flux_sysroot.join("bin/flux"),
            flux_sysroot,
            flux_rustup: defined_path("FLUX_RUSTUP_HOME")?,
        })
    }

    fn verify(&self, work: &Path, source: &Path, outcome: i32) -> Checked<(String, String)> {
        let v = run(
            work,
            outcome,
            "Verus",
            bound(&self.verus)
                .args([
                    "--edition=2024",
                    "--crate-type=lib",
                    "--cfg",
                    "inventory_verus",
                ])
                .arg(source)
                .env("RUSTUP_HOME", &self.verus_rustup)
                .env("RUSTUP_TOOLCHAIN", "1.100.1"),
        )?;
        let f = run(
            work,
            outcome,
            "Flux",
            bound(&self.flux)
                .args(["--edition=2024", "--crate-type=lib", "-Adead_code"])
                .arg(source)
                .args(["-o", "flux.rlib"])
                .env("FLUX_SYSROOT", &self.flux_sysroot)
                .env("RUSTUP_HOME", &self.flux_rustup)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23"),
        )?;
        Ok((v, f))
    }
}

fn check(repo: &Path) -> Checked<()> {
    let source = fs::canonicalize(repo.join(SOURCE))?;
    let caller = source_text(&source.with_file_name("checkpoint.rs"))?;
    if caller.matches(CALL).count() != 1 {
        return Err("actual Checkpoint::validate cursor shape call moved".into());
    }
    let original = source_text(&source)?;
    let scratch = Scratch::create()?;
    let work = &scratch.0;
    let tools = Toolchain::identify(work)?;
    native(&source, work)?;
    let (v, f) = tools.verify(work, &source, 0)?;
    if !v.contains("1 verified, 0 errors") || !f.contains("1 checked; 0 trusted; 0 ignored") {
        return Err(format!("actual checkpoint shape guard was not verified\n{v}\n{f}").into());
    }
    emit(format_args!(
        "12 native shape cases; Verus and Flux verified the actual source"
    ));
    const BODY: &str = "    has_next == (!complete && rows > 0)\n}";
    for (name, replacement) in [
        (
            "missing_next",
            "    !has_next || (!complete && rows > 0)\n}",
        ),
        (
            "complete_with_next",
            "    complete || has_next == (rows > 0)\n}",
        ),
        (
            "header_with_next",
            "    has_next == (!complete && rows > 0) || (!complete && rows == 0)\n}",
        ),
    ] {
        if original.matches(BODY).count() != 1 {
            return Err(format!("exact mutation site changed: {name}").into());
        }
        let mutant = work.join(format!("{name}.rs"));
        fs::write(&mutant, original.replacen(BODY, replacement, 1))?;
        let (v, f) = tools.verify(work, &mutant, 1)?;
        if !v.contains("postcondition not satisfied")
            || !f.contains("a postcondition cannot be proved")
        {
            return Err(format!("{name}: wrong verifier rejection\n{v}\n{f}").into());
        }
        emit(format_args!("{name}: both verifiers rejected the mutation"));
    }
    Ok(())
}

fn main() -> Checked<()> {
    check(Path::new("."))
}

//! Compare the actual copied-row admission guard against reached TLC decisions.
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Row = (usize, usize, usize);
type Table = BTreeMap<Row, bool>;
const MODEL: &str = "specs/tla/ui_loaded_tsv";
const WORKFLOWS: &str = "crates/cmdb-ui/src/workflows.rs";
const GUARD: &str = "crates/cmdb-ui/src/workflows/loaded_tsv_byte_budget.rs";
const CONFIGS: [&str; 2] = ["ByteGuardTrace.cfg", "ByteGuardExactFillTrace.cfg"];
const PINS: [&str; 3] = [
    "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
    "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
    "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
];

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("temporary directory cleanup failed: {error}");
        }
    }
}

fn invariant(valid: bool, message: &str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(message.to_owned().into())
    }
}

fn command(work: &Path, program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "90s"])
        .arg(program)
        .current_dir(work);
    command
}

fn output(cmd: &mut Command, code: i32) -> Result<Output> {
    let out = cmd.output()?;
    invariant(
        out.status.code() == Some(code),
        &format!(
            "wrong status: {cmd:?}: {} expected {code}\n{}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )?;
    Ok(out)
}

fn digest(work: &Path, file: &Path) -> Result<String> {
    let out = output(command(work, "sha256sum").arg("--").arg(file), 0)?;
    String::from_utf8(out.stdout)?
        .split_ascii_whitespace()
        .next()
        .map(ToOwned::to_owned)
        .ok_or_else(|| "missing SHA-256 digest".into())
}

fn read(file: &Path) -> Result<String> {
    let bytes = fs::read(file)?;
    invariant(
        bytes.len() <= 262_144,
        &format!("oversized proof input: {}", file.display()),
    )?;
    Ok(String::from_utf8(bytes)?)
}

fn row(content: &str) -> Result<(Row, bool)> {
    let mut f = content.split(',').map(str::trim);
    let before = f.next().ok_or("missing before")?.parse()?;
    let line = f.next().ok_or("missing line")?.parse()?;
    let cap = f.next().ok_or("missing cap")?.parse()?;
    let stop = match f.next() {
        Some("TRUE" | "true") => true,
        Some("FALSE" | "false") => false,
        _ => return Err("invalid rejection bit".into()),
    };
    invariant(f.next().is_none(), "unexpected receipt fields")?;
    Ok(((before, line, cap), stop))
}

fn trace(output: &str) -> Result<Table> {
    const PREFIX: &str = "<<\"TSV_BYTE_GUARD\",";
    let mut table = Table::new();
    for line in output.lines().map(str::trim) {
        if let Some(fields) = line.strip_prefix(PREFIX) {
            let (key, stop) = row(fields.strip_suffix(">>").ok_or("malformed trace tuple")?)?;
            invariant(
                table.insert(key, stop).is_none_or(|old| old == stop),
                &format!("inconsistent TLC result {key:?}"),
            )?;
        }
    }
    invariant(table.len() == 4, "expected four exact profile guard inputs")?;
    Ok(table)
}

fn tlc(work: &Path, root: &Path, jar: &Path, config: &str) -> Result<Table> {
    let case = work.join(config.trim_end_matches(".cfg"));
    fs::create_dir(&case)?;
    for file in ["LoadedClipboard.tla", config] {
        fs::copy(root.join(MODEL).join(file), case.join(file))?;
    }
    let out = output(
        command(&case, "java")
            .args(["-Xmx192m", "-cp"])
            .arg(jar)
            .args([
                "tlc2.TLC",
                "-workers",
                "1",
                "-config",
                config,
                "LoadedClipboard",
            ]),
        0,
    )?;
    let log = String::from_utf8(out.stdout)?;
    invariant(
        log.contains("No error has been found") && log.contains("864 distinct states found"),
        &format!("TLC state census failed: {config}\n{log}"),
    )?;
    let table = trace(&log)?;
    println!("TLC {config}: 864 distinct; 4 exact guard inputs");
    Ok(table)
}

fn native(work: &Path, helper: &Path, cases: &Table, name: &str) -> Result<Table> {
    let entry = work.join(format!("{name}.rs"));
    let binary = work.join(name);
    let path = helper.to_str().ok_or("production path must be UTF-8")?;
    let inputs = cases.keys().copied().collect::<Vec<_>>();
    fs::write(
        &entry,
        format!(
            r#"
#[path = {path:?}]
mod loaded_tsv_byte_budget;
fn main() {{
    for (current, line, cap) in {inputs:?} {{
        let reject = !loaded_tsv_byte_budget::allows_complete_row(current, line, cap);
        println!("{{current}},{{line}},{{cap}},{{reject}}");
    }}
}}
"#
        ),
    )?;
    output(
        command(work, "rustc")
            .args([
                "--edition=2024",
                "--check-cfg=cfg(inventory_verus)",
                "--check-cfg=cfg(flux)",
                "-Dwarnings",
            ])
            .arg(entry)
            .arg("-o")
            .arg(&binary),
        0,
    )?;
    let out = output(&mut command(work, binary), 0)?;
    let mut table = Table::new();
    for line in String::from_utf8(out.stdout)?.lines() {
        let (key, stop) = row(line)?;
        invariant(
            table.insert(key, stop).is_none(),
            "duplicate native receipt",
        )?;
    }
    invariant(
        table.keys().eq(cases.keys()),
        "missing or extra native guard input",
    )?;
    Ok(table)
}

fn proof(work: &Path, verifier: &Path, home: &Path, source: &Path, mutant: bool) -> Result<()> {
    let out = output(
        command(work, verifier)
            .env("RUSTUP_HOME", home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1")
            .args([
                "--edition",
                "2024",
                "--cfg",
                "inventory_verus",
                "--crate-type",
                "lib",
            ])
            .arg(source),
        i32::from(mutant),
    )?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let has = |marker| stdout.contains(marker) || stderr.contains(marker);
    if mutant {
        invariant(
            has("postcondition not satisfied") && has("0 verified, 1 errors"),
            &format!("wrong Verus rejection\n{stdout}{stderr}"),
        )
    } else {
        invariant(
            has("1 verified, 0 errors"),
            &format!("wrong Verus positive receipt\n{stdout}{stderr}"),
        )
    }
}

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

fn flux(work: &Path, sysroot: &Path, home: &Path, source: &Path, mutant: bool) -> Result<()> {
    let out = output(
        command(work, sysroot.join("bin/flux"))
            .env("FLUX_SYSROOT", sysroot)
            .env("RUSTUP_HOME", home)
            .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
            .args([
                "--edition=2024",
                "--crate-type=lib",
                "--cfg",
                "flux",
                "-Adead_code",
            ])
            .arg(source)
            .args(["-o", "checked-flux.rlib"]),
        i32::from(mutant),
    )?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let has = |marker| stdout.contains(marker) || stderr.contains(marker);
    let proved = if mutant {
        has("refinement type error") && has("postcondition cannot be proved")
    } else {
        has("1 checked; 0 trusted; 0 ignored")
    };
    invariant(proved, &format!("wrong Flux receipt\n{stdout}{stderr}"))
}
fn location(name: &str) -> Result<PathBuf> {
    Ok(fs::canonicalize(
        env::var_os(name).ok_or_else(|| format!("set {name}"))?,
    )?)
}

fn gate(work: &Path, root: &Path) -> Result<()> {
    let jar = location("TLA2TOOLS_JAR")?;
    let verus = location("VERUS_BIN")?;
    let home = location("VERUS_RUSTUP_HOME")?;
    let flux_sysroot = location("FLUX_SYSROOT")?;
    let flux_home = location("FLUX_RUSTUP_HOME")?;
    for (relative, expected) in FLUX {
        invariant(
            digest(work, &flux_sysroot.join(relative))? == expected,
            "unexpected Flux tool checksum",
        )?;
    }
    for (file, pin) in [
        jar.clone(),
        verus.clone(),
        verus.with_file_name("rust_verify"),
    ]
    .iter()
    .zip(PINS)
    {
        invariant(
            digest(work, file)? == pin,
            &format!("pinned verifier artifact changed: {}", file.display()),
        )?;
    }
    invariant(
        String::from_utf8(output(command(work, "rustc").arg("--version"), 0)?.stdout)?
            .starts_with("rustc 1.100.0 "),
        "unexpected native Rust version",
    )?;

    let guard = root.join(GUARD);
    let caller = read(&root.join(WORKFLOWS))?;
    let caller = caller
        .split_once("pub fn export_loaded_tsv_bounded(")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .ok_or("production TSV export boundary changed")?
        .0;
    let compact: String = caller.chars().filter(|c| !c.is_whitespace()).collect();
    invariant(
        compact
            .matches("if!loaded_tsv_byte_budget::allows_complete_row(s.len(),line.len(),max_bytes){break;}")
            .count()
            == 1,
        "production TSV export does not call the checked guard",
    )?;
    for file in [
        PathBuf::from(WORKFLOWS),
        PathBuf::from(GUARD),
        Path::new(MODEL).join("LoadedClipboard.tla"),
        Path::new(MODEL).join(CONFIGS[0]),
        Path::new(MODEL).join(CONFIGS[1]),
    ] {
        println!("{} {}", digest(work, &root.join(&file))?, file.display());
    }
    let mut cases = Table::new();
    for config in CONFIGS {
        for (key, value) in tlc(work, root, &jar, config)? {
            invariant(
                cases.insert(key, value).is_none(),
                "trace profiles overlap unexpectedly",
            )?;
        }
    }
    let exact: BTreeSet<_> = cases
        .iter()
        .filter_map(|(&(before, len, cap), &stop)| {
            (before.checked_add(len) == Some(cap) && !stop).then_some((before, len, cap))
        })
        .collect();
    invariant(
        exact == [(3, 2, 5)].into_iter().collect(),
        "wrong reached exact-fill boundary",
    )?;
    invariant(
        native(work, &guard, &cases, "production")? == cases,
        "TLC/native truth tables differ",
    )?;
    let source = read(&guard)?;
    let comparison = "\n    used.saturating_add(incoming) <= limit";
    invariant(
        source.matches(comparison).count() == 1,
        "review exact-fill mutation site",
    )?;
    let mutant = work.join("mutant.rs");
    fs::write(
        &mutant,
        source.replacen(comparison, "\n    used.saturating_add(incoming) < limit", 1),
    )?;
    let other = native(work, &mutant, &cases, "inclusive_reject")?;
    let differences: BTreeSet<_> = cases
        .iter()
        .filter_map(|(key, value)| (other.get(key) != Some(value)).then_some(*key))
        .collect();
    invariant(differences == exact, "wrong exact-fill mutant footprint")?;
    proof(work, &verus, &home, &guard, false)?;
    proof(work, &verus, &home, &mutant, true)?;
    flux(work, &flux_sysroot, &flux_home, &guard, false)?;
    flux(work, &flux_sysroot, &flux_home, &mutant, true)?;
    println!(
        "Bijection over {} reached guard inputs; exact-fill control {exact:?}; Verus and Flux rejected the same mutation",
        cases.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(args.next().unwrap_or_else(|| ".".into()))?;
    invariant(
        args.next().is_none(),
        "usage: loaded-tsv-byte-budget [repo-root]",
    )?;
    let work = output(
        command(&root, "mktemp")
            .arg("-d")
            .arg(env::temp_dir().join("tsv-byte-budget.XXXXXXXX")),
        0,
    )?;
    let scratch = Scratch(fs::canonicalize(
        String::from_utf8(work.stdout)?.trim_end(),
    )?);
    gate(&scratch.0, &root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_requires_boolean_and_exact_columns() {
        assert_eq!(row("3, 2, 5, FALSE").ok(), Some(((3, 2, 5), false)));
        for row_str in ["3,2,5", "3,2,5,UNKNOWN", "3,2,5,true,extra"] {
            assert!(row(row_str).is_err());
        }
    }
}

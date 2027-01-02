#![forbid(unsafe_code)]
use std::io::Write as _;

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::UNIX_EPOCH,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Result<Self> {
        let base = env::temp_dir().canonicalize()?;
        let name = format!(
            "catalog-closure-{}-{}",
            std::process::id(),
            UNIX_EPOCH.elapsed()?.as_nanos()
        );
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(base.join(&name))?;
        Ok(Self(base.join(name)))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            if let Err(output_error) = writeln!(
                std::io::stderr().lock(),
                "temporary proof cleanup failed: {error}"
            ) {
                panic!("failed printing to stderr: {output_error}");
            }
        }
    }
}

fn run(directory: &Path, command: &Command, expected: i32) -> Result<String> {
    let result = Command::new("timeout")
        .args(["--kill-after=3s", "120s"])
        .arg(command.get_program())
        .args(command.get_args())
        .envs(
            command
                .get_envs()
                .filter_map(|(key, value)| value.map(|value| (key, value))),
        )
        .current_dir(directory)
        .output()?;
    if result.stdout.len().saturating_add(result.stderr.len()) > 1_048_576 {
        return Err("proof subprocess output exceeds 1 MiB".into());
    }
    let stdout = String::from_utf8(result.stdout)?;
    let stderr = String::from_utf8(result.stderr)?;
    if result.status.code() != Some(expected) {
        return Err(format!(
            "proof tool {:?} exited {}; expected {expected}\n{stdout}\n{stderr}",
            command.get_program(),
            result.status
        )
        .into());
    }
    if command.get_program() == directory.join("native").as_os_str()
        || command.get_program() == directory.join("closure").as_os_str()
    {
        require(stderr.is_empty(), &stderr)?;
        Ok(stdout)
    } else {
        Ok(format!("{stdout}\n{stderr}"))
    }
}

fn require(valid: bool, message: &str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(io::Error::other(message).into())
    }
}

fn pin(directory: &Path, path: &Path, expected: &str) -> Result<()> {
    let hash = run(directory, Command::new("sha256sum").arg("--").arg(path), 0)?;
    require(
        hash.split_ascii_whitespace().next() == Some(expected),
        &format!("pin mismatch: {}", path.display()),
    )
}

fn env_path(name: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os(name).ok_or_else(|| format!("set {name}"))?).canonicalize()?)
}

fn replace_once(text: &str, old: &str, new: &str) -> Result<String> {
    require(
        text.matches(old).count() == 1,
        &format!("mutation marker drift: {old:?}"),
    )?;
    Ok(text.replacen(old, new, 1))
}

const HERE: &str = "specs/verus/catalog_selection_closure";
const FILES: [(&str, &str); 2] = [
    (
        "crates/core/src/catalog/runtime/service_selection.rs",
        "cb6eb8bc2b539839a37e094bb2377cf8cce592161bd96f56a125f1c31bb0bfa1",
    ),
    (
        "crates/core/src/catalog/runtime/decode/plans/context.rs",
        "30001f80a2c2c47615f1710dd8ff0196ec09ec0e3e089f536095eefb0944d93e",
    ),
];
const CONTROLS: [(&str, &str, &str); 4] = [
    (
        "reverse",
        "for next in links.row(index).ok_or(RuntimeCatalogError::Capability)? {",
        "for next in (0..selected.len()).filter(|child| links.row(*child).is_some_and(|row| row.contains(&index))) { let next = &next;",
    ),
    (
        "branch",
        ".flat_map(|branch| branch.bindings.iter()),",
        ".flat_map(|branch| branch.bindings.iter()).filter(|_| false),",
    ),
    (
        "tag",
        ".chain(tag_parents(plan))",
        ".chain(tag_parents(plan).filter(|_| false))",
    ),
    (
        "bootstrap",
        "let roots = roots(&names, selectors)?;",
        "let mut roots = roots(&names, selectors)?; for (root, plan) in roots.iter_mut().zip(plans) { *root |= bootstrap(plan); }",
    ),
];
const PROOF_CONTROLS: [(&str, &str, &str, &str, &str); 3] = [
    (
        "omit branch",
        "let branch = plain | (if plain & 2 != 0 { 4 } else { 0 });",
        "let branch = plain;",
        "branch == plain | (if plain & 2u8 != 0 { 4u8 } else { 0u8 }),",
        "branch == plain,",
    ),
    (
        "omit tag",
        "let tag = branch | (if branch & 4 != 0 { 8 } else { 0 });",
        "let tag = branch;",
        "tag == branch | (if branch & 4u8 != 0 { 8u8 } else { 0u8 }),",
        "tag == branch,",
    ),
    (
        "bootstrap in roots",
        "let roots = (mask & 7) | (if mask & 8 != 0 { 64 } else { 0 });",
        "let roots = (mask & 7) | 64;",
        "roots == (mask & 7u8) | (if mask & 8u8 != 0 { 64u8 } else { 0u8 }),",
        "roots == (mask & 7u8) | 64u8,",
    ),
];

fn receipt_text<'a>(line: &'a str, tlc: bool) -> Result<Option<&'a str>> {
    if tlc {
        let Some(text) = line.trim_start().strip_prefix("<<\"CATALOG\",") else {
            return Ok(None);
        };
        return text
            .split_once(">>")
            .map(|(text, _)| Some(text))
            .ok_or_else(|| "missing TLC receipt terminator".into());
    }
    if !line.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return Ok(None);
    }
    Ok(Some(line))
}

fn rows(output: &str, tlc: bool) -> Result<Vec<(u8, u8)>> {
    let mut out = Vec::new();
    for line in output.lines() {
        let text = receipt_text(line, tlc)?;
        let Some(text) = text else {
            continue;
        };
        let (key, value) = text.split_once(',').ok_or("missing receipt comma")?;
        out.push((key.trim().parse()?, value.trim().parse()?));
    }
    Ok(out)
}

fn complete(rows: Vec<(u8, u8)>) -> Result<[u8; 16]> {
    let mut out = [None; 16];
    for (key, value) in rows {
        let slot = out
            .get_mut(usize::from(key))
            .ok_or("receipt key outside 0..16")?;
        require(
            slot.is_none_or(|old| old == value),
            "conflicting receipt values",
        )?;
        *slot = Some(value);
    }
    let mut complete = [0; 16];
    for (slot, value) in complete.iter_mut().zip(out) {
        *slot = value.ok_or("incomplete receipts")?;
    }
    Ok(complete)
}

fn native(work: &Path, source: &str) -> Result<String> {
    fs::write(work.join("service_selection.rs"), source)?;
    run(
        work,
        Command::new("rustc").args([
            "+1.100.0",
            "--edition=2024",
            "-Dwarnings",
            "native.rs",
            "-o",
            "native",
        ]),
        0,
    )?;
    run(work, &Command::new(work.join("native")), 0)
}

fn check(root: &Path) -> Result<()> {
    let here = root.join(HERE);
    let source_root = match env::var_os("CATALOG_SOURCE_ROOT") {
        Some(path) if !path.is_empty() => PathBuf::from(path).canonicalize()?,
        _ => root.to_owned(),
    };
    let work = Scratch::create()?;
    let work = &work.0;
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let verus_home = env_path("VERUS_RUSTUP_HOME")?;
    for (path, digest) in [
        (
            &jar,
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
        ),
        (
            &verus,
            "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
        ),
        (
            &verus.with_file_name("rust_verify"),
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
        ),
    ] {
        pin(work, path, digest)?;
    }
    let read_pinned = |(relative, digest): (&str, &str), copy: &str| -> Result<String> {
        let bytes = fs::read(source_root.join(relative))?;
        let input = work.join(copy);
        fs::write(&input, &bytes)?;
        pin(work, &input, digest)?;
        Ok(String::from_utf8(bytes)?)
    };
    let source = read_pinned(FILES[0], "full_selection.rs")?;
    let context = read_pinned(FILES[1], "full_context.rs")?;
    let start = "pub(crate) fn producers(";
    let (_, after) = context
        .split_once(start)
        .ok_or("missing producers boundary")?;
    let (body, _) = after
        .split_once("\nfn parent_index(")
        .ok_or("missing parent_index boundary")?;
    fs::write(work.join("producers.rs"), format!("{start}{body}"))?;
    for name in ["native.rs", "closure.rs", "CatalogClosure.tla"] {
        fs::copy(here.join(name), work.join(name))?;
    }

    let raw = native(work, &source)?;
    let expected = complete(rows(&raw, false)?)?;
    run(work, Command::new(work.join("native")).arg("--guards"), 0)?;
    let verify = |args: &[&str], status| {
        run(
            work,
            Command::new(&verus)
                .args(args)
                .env("RUSTUP_HOME", &verus_home)
                .env("RUSTUP_TOOLCHAIN", "1.100.1"),
            status,
        )
    };
    let verified = verify(&["--compile", "closure.rs"], 0)?;
    require(verified.contains("2 verified, 0 errors"), &verified)?;
    require(
        raw == run(work, &Command::new(work.join("closure")), 0)?,
        "native/Verus receipt bytes differ",
    )?;

    let tlc = |variant: &str, status| -> Result<String> {
        fs::write(
            work.join("check.cfg"),
            format!("SPECIFICATION Spec\nINVARIANT Parity\nCONSTANT Fault = \"{variant}\"\n"),
        )?;
        run(
            work,
            Command::new("java")
                .args(["-Xmx192m", "-cp"])
                .arg(&jar)
                .args([
                    "tlc2.TLC",
                    "-workers",
                    "1",
                    "-metadir",
                    &format!("states-{variant}"),
                    "-config",
                    "check.cfg",
                    "CatalogClosure",
                ]),
            status,
        )
    };
    let good = tlc("good", 0)?;
    require(
        good.contains("241 states generated, 151 distinct states found"),
        &good,
    )?;
    require(
        complete(rows(&good, true)?)? == expected,
        "native/TLC receipt set differs",
    )?;
    for (variant, old, new) in CONTROLS {
        let bad = tlc(variant, 12)?;
        require(bad.contains("Invariant Parity is violated"), &bad)?;
        let output = native(work, &replace_once(&source, old, new)?)?;
        let mutant = complete(rows(&output, false)?)?;
        let witnesses: BTreeSet<_> = mutant
            .iter()
            .copied()
            .zip(expected)
            .enumerate()
            .filter(|(_, (after, before))| after != before)
            .map(|(key, (after, _))| (key, after))
            .collect();
        let mut common = false;
        for (key, value) in rows(&bad, true)? {
            common |= witnesses.contains(&(usize::from(key), value));
        }
        require(common, &format!("{variant}: no exact common witness"))?;
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{variant}: {} mismatches and shared TLC witness",
            witnesses.len()
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
    let proof = fs::read_to_string(work.join("closure.rs"))?;
    for (label, before, after, antecedent, new_antecedent) in PROOF_CONTROLS {
        let altered = replace_once(
            &replace_once(&proof, before, after)?,
            antecedent,
            new_antecedent,
        )?;
        fs::write(work.join("fault.rs"), altered)?;
        let fault = verify(&["fault.rs"], 1)?;
        require(
            fault.contains("`bit_vector` assertion not satisfied"),
            &fault,
        )?;
        emit(format_args!("Verus rejects {label}"));
    }

    let raw_path = work.join("receipts.txt");
    fs::write(&raw_path, raw)?;
    let hash = run(work, Command::new("sha256sum").arg("--").arg(&raw_path), 0)?;
    let digest = hash
        .split_ascii_whitespace()
        .next()
        .ok_or("missing receipts SHA")?;
    emit(format_args!(
        "16 exact native/TLC/Verus pairs; 151 distinct TLC states"
    ));
    emit(format_args!("native/Verus receipt SHA256 {digest}"));
    Ok(())
}
fn entry() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = match args.next() {
        Some(root) => PathBuf::from(root),
        None => PathBuf::from("."),
    };
    require(args.next().is_none(), "usage: check [repo root]")?;
    check(&root.canonicalize()?)
}
fn main() -> ExitCode {
    if let Err(error) = entry() {
        if let Err(output_error) = writeln!(std::io::stderr().lock(), "{error}") {
            panic!("failed printing to stderr: {output_error}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

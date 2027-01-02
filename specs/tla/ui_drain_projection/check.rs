use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Rows = BTreeMap<u32, u32>;
const DIR: &str = "specs/tla/ui_drain_projection";
const SOURCE: &str = "crates/cmdb-ui/src/worker/protocol.rs";
const SOURCE_SHA: &str = "67350d7320b6dfc91ec3287c79072424f2ce58c97d352de061f1ffbe3a4b3eea";
const TLC_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const SIZE: usize = 6175;
const SUMMARY: &str = "6175 exhaustive short sequences and 2 exact 64/65 boundary controls matched";
const CONFIGS: [(&str, Option<&str>); 6] = [
    ("good", None),
    ("stale", Some("Exact")),
    ("retain", Some("Exact")),
    ("wrong-order", Some("Exact")),
    ("reset-reach", Some("NeverResetAppend")),
    ("append-reach", Some("NeverAppendAfter")),
];
const MUTANTS: [(&str, &str, &str); 4] = [
    (
        "stale",
        ".filter(|output| revisions.accepts(output))",
        ".filter(|output| revisions.accepts(output) || output.revision == Some(0))",
    ),
    (
        "retain",
        "(status, graph, Some(event), None, estate)",
        "(status, graph, Some(event), appended, estate)",
    ),
    (
        "wrong-order",
        "        .chain(graph)\n        .chain(page)",
        "        .chain(page)\n        .chain(graph)",
    ),
    (
        "budget-after-filter",
        "        .take(EVENT_CAPACITY)\n        .filter(|output| revisions.accepts(output))",
        "        .filter(|output| revisions.accepts(output))\n        .take(EVENT_CAPACITY)",
    ),
];

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "temporary proof cleanup failed: {error}"
            );
        }
    }
}

fn check(condition: bool, detail: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(detail.to_owned().into())
    }
}

fn command(work: &Path, executable: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.args(["--kill-after=5s", "75s"])
        .arg(executable)
        .current_dir(work);
    cmd
}

fn output(cmd: &mut Command, code: i32) -> Result<Output> {
    let result = cmd.output()?;
    check(
        result.status.code() == Some(code),
        &format!(
            "{cmd:?} returned {}; expected {code}\n{}\n{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(result)
}

fn digest(work: &Path, file: &Path) -> Result<String> {
    let out = output(command(work, "sha256sum").arg("--").arg(file), 0)?;
    Ok(std::str::from_utf8(&out.stdout)?
        .split_ascii_whitespace()
        .next()
        .ok_or("missing digest")?
        .to_owned())
}

fn pair(line: &str) -> Result<(u32, u32)> {
    let (k, v) = line.split_once(',').ok_or("incomplete receipt pair")?;
    Ok((k.trim().parse()?, v.trim().parse()?))
}

fn insert(rows: &mut Rows, (key, value): (u32, u32)) -> Result<()> {
    check(
        rows.insert(key, value).is_none_or(|old| old == value),
        &format!("ambiguous receipt {key}"),
    )
}

fn tlc_rows(log: &str) -> Result<Rows> {
    let mut rows = Rows::new();
    for line in log.lines() {
        if let Some(payload) = line.strip_prefix("<<\"UIReceipt\",") {
            insert(
                &mut rows,
                pair(payload.strip_suffix(">>").ok_or("unclosed TLC receipt")?)?,
            )?;
        }
    }
    check(
        rows.len() == SIZE,
        &format!("incomplete or extra TLC receipt domain: {}", rows.len()),
    )?;
    Ok(rows)
}

fn native_rows(log: &str) -> Result<Rows> {
    let mut rows = Rows::new();
    for line in log.lines().filter(|l| *l != SUMMARY) {
        insert(&mut rows, pair(line)?)?;
    }
    check(
        rows.len() == SIZE,
        &format!("incomplete or extra native receipt domain: {}", rows.len()),
    )?;
    Ok(rows)
}

fn replace_once(source: &str, marker: &str, replacement: &str) -> Result<String> {
    check(
        source.matches(marker).count() == 1,
        &format!("ambiguous mutation anchor {marker:?}"),
    )?;
    Ok(source.replacen(marker, replacement, 1))
}

fn tlc(work: &Path, dir: &Path, jar: &Path) -> Result<Rows> {
    fs::copy(dir.join("UiDrain.tla"), work.join("UiDrain.tla"))?;
    let mut good = None;
    for (label, failure) in CONFIGS {
        let config = format!("{label}.cfg");
        fs::copy(dir.join(&config), work.join(&config))?;
        let out = output(
            command(work, "java")
                .args(["-Xmx192m", "-cp"])
                .arg(jar)
                .args([
                    "tlc2.TLC", "-workers", "1", "-metadir", label, "-config", &config, "UiDrain",
                ]),
            if failure.is_some() { 12 } else { 0 },
        )?;
        let log = String::from_utf8(out.stdout)?;
        if let Some(failure) = failure {
            check(
                log.contains(&format!("Error: Invariant {failure} is violated.")),
                &log,
            )?;
            writeln!(io::stdout().lock(), "TLC {label}: {failure}")?;
        } else {
            check(
                log.contains(
                    "18525 states generated, 12350 distinct states found, 0 states left on queue.",
                ) && log.contains("Model checking completed. No error has been found."),
                &log,
            )?;
            good = Some(tlc_rows(&log)?);
            writeln!(
                io::stdout().lock(),
                "TLC: 18,525 generated, 12,350 distinct"
            )?;
        }
    }
    good.ok_or_else(|| "missing good TLC control".into())
}

fn native(work: &Path, source: &str, code: i32) -> Result<(String, String)> {
    fs::write(work.join("exact_protocol.rs"), source)?;
    output(
        command(work, "rustc").args([
            "--edition",
            "2024",
            "-Dwarnings",
            "native.rs",
            "-o",
            "native",
        ]),
        0,
    )?;
    let out = output(&mut command(work, work.join("native")), code)?;
    Ok((
        String::from_utf8(out.stdout)?,
        String::from_utf8(out.stderr)?,
    ))
}

fn gate(work: &Path, root: &Path) -> Result<()> {
    let source = root.join(SOURCE);
    check(
        digest(work, &source)? == SOURCE_SHA,
        "production protocol has changed; re-review mapping",
    )?;
    let source = fs::read_to_string(source)?;
    let jar = fs::canonicalize(env::var_os("TLA2TOOLS_JAR").ok_or("set TLA2TOOLS_JAR")?)?;
    check(digest(work, &jar)? == TLC_SHA, "unexpected TLC release")?;
    let compiler = output(command(work, "rustc").arg("--version"), 0)?;
    check(
        String::from_utf8(compiler.stdout)?.starts_with("rustc 1.100.0 "),
        "unexpected rustc",
    )?;
    let dir = root.join(DIR);
    let model = tlc(work, &dir, &jar)?;
    fs::copy(dir.join("native.rs"), work.join("native.rs"))?;
    let (stdout, _) = native(work, &source, 0)?;
    let actual = native_rows(&stdout)?;
    check(model == actual, "TLC and exact native source disagree")?;
    check(
        stdout.lines().any(|line| line == SUMMARY),
        "missing production 64/65 boundary receipt",
    )?;
    let mut serialized = String::new();
    for (k, v) in &actual {
        use std::fmt::Write;
        writeln!(serialized, "{k},{v}")?;
    }
    let file = work.join("receipt.csv");
    fs::write(&file, serialized)?;
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "6,175 exact native/TLC receipts: {}",
        digest(work, &file)?
    )?;
    writeln!(
        output,
        "Native verified two exact production 64/65 boundary cases"
    )?;
    for (label, before, after) in MUTANTS {
        let (stdout, stderr) = native(work, &replace_once(&source, before, after)?, 101)?;
        check(
            stderr.contains("assertion `left == right` failed:"),
            &stderr,
        )?;
        if label == "budget-after-filter" {
            check(
                native_rows(&stdout)? == actual,
                "budget mutant did not reach the 64/65 boundary",
            )?;
        }
        writeln!(output, "Native {label}: expected receipt mismatch")?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(args.next().unwrap_or_else(|| ".".into()))?;
    check(
        args.next().is_none(),
        "usage: ui-drain-projection [repo-root]",
    )?;
    let created = output(
        command(&root, "mktemp")
            .arg("-d")
            .arg(env::temp_dir().join("ui-drain-proof.XXXXXXXX")),
        0,
    )?;
    let work = Scratch(fs::canonicalize(
        std::str::from_utf8(&created.stdout)?.trim_end(),
    )?);
    gate(&work.0, &root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflicting_receipts_and_ambiguous_source_reject() -> Result<()> {
        let mut rows = Rows::new();
        insert(&mut rows, pair("37, 4")?)?;
        insert(&mut rows, pair("37, 4")?)?;
        assert!(insert(&mut rows, pair("37, 5")?).is_err());
        assert!(pair("37, 4,7").is_err());
        assert!(replace_once("old old", "old", "new").is_err());
        Ok(())
    }
}

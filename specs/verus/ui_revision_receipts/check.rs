use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Receipt = (String, [i128; 7]);

const SPEC: &str = "specs/verus/ui_revision_receipts";
const PROTOCOL: &str = "crates/cmdb-ui/src/worker/protocol.rs";
const PROTOCOL_HASH: &str = "67350d7320b6dfc91ec3287c79072424f2ce58c97d352de061f1ffbe3a4b3eea";
const TLC_HASH: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS_HASH: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const RUST_VERIFY_HASH: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _cleanup = fs::remove_dir_all(&self.0);
    }
}

fn require(ok: bool, reason: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(reason.to_owned().into())
    }
}

fn run(work: &Path, command: &Command, expected: i32) -> Result<String> {
    let program = command.get_program();
    let output = Command::new("timeout")
        .args(["-k", "1s", "40s"])
        .arg(program)
        .args(command.get_args())
        .envs(
            command
                .get_envs()
                .filter_map(|(key, value)| value.map(|val| (key, val))),
        )
        .current_dir(work)
        .output()?;
    let mut message = String::from_utf8(output.stdout)?;
    message.push_str(&String::from_utf8(output.stderr)?);
    if output.status.code() != Some(expected) {
        return Err(format!(
            "{} exit {}; expected {expected}\n{message}",
            program.to_string_lossy(),
            output.status
        )
        .into());
    }
    Ok(message)
}

fn checked_file(work: &Path, path: &Path, hash: &str) -> Result<()> {
    let output = run(work, Command::new("sha256sum").arg("--").arg(path), 0)?;
    require(
        output.split_ascii_whitespace().next() == Some(hash),
        &format!("{} SHA-256 mismatch", path.display()),
    )
}

fn required_path(name: &str) -> Result<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("set {name}"))?;
    Ok(fs::canonicalize(value)?)
}

fn replace_unique(text: &str, from: &str, to: &str) -> Result<String> {
    require(
        text.matches(from).count() == 1,
        &format!("expected one source anchor: {from}"),
    )?;
    Ok(text.replacen(from, to, 1))
}

fn prepare(root: &Path, work: &Path) -> Result<()> {
    let spec = root.join(SPEC);
    let protocol = root.join(PROTOCOL);
    checked_file(work, &protocol, PROTOCOL_HASH)?;
    let body = fs::read_to_string(protocol)?;
    let (source, _) = body
        .split_once("#[cfg(test)]")
        .ok_or("production test boundary missing")?;
    let native = fs::read_to_string(spec.join("native.rs.template"))?;
    let exact = replace_unique(&native, "PRODUCTION_PROTOCOL_SOURCE", source)?;
    fs::write(work.join("exact.rs"), exact)?;
    let mutant = replace_unique(source, ".checked_add(1)", ".saturating_add(1).into()")?;
    fs::write(
        work.join("mutant.rs"),
        replace_unique(&native, "PRODUCTION_PROTOCOL_SOURCE", &mutant)?,
    )?;
    const CHECKED: &str = "value.checked_add(1)";
    const PUBLISHED: &str = "previous.saturating_add(1)";
    require(
        source
            .matches("|value| {\n                value.checked_add(1)\n            }")
            .count()
            == 1
            && source
                .matches(".map(|previous| previous.saturating_add(1))")
                .count()
                == 1,
        "unrecognized production operations; re-review extraction",
    )?;
    let proof = fs::read_to_string(spec.join("receipt.verus.template"))?;
    let proof = replace_unique(&proof, "SOURCE_CHECKED_CALLBACK", CHECKED)?;
    let proof = replace_unique(&proof, "SOURCE_PREVIOUS_TO_REVISION", PUBLISHED)?;
    fs::write(work.join("receipt.rs"), &proof)?;
    fs::write(
        work.join("receipt_mutant.rs"),
        replace_unique(&proof, CHECKED, "Some(value.saturating_add(1))")?,
    )?;
    for name in [
        "UiRevisionAdmission.tla",
        "normal.cfg",
        "saturation.cfg",
        "both.cfg",
        "reach.cfg",
    ] {
        fs::copy(spec.join(name), work.join(name))?;
    }
    Ok(())
}

fn receipt(kind: &str, fields: impl Iterator<Item = impl AsRef<str>>) -> Result<Receipt> {
    require(
        matches!(kind, "refresh" | "expand" | "invalidate"),
        "invalid receipt kind",
    )?;
    let values = fields
        .map(|s| s.as_ref().trim().parse::<i128>())
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok((
        kind.to_owned(),
        values
            .try_into()
            .map_err(|_| "receipt must have seven numbers")?,
    ))
}

fn read_tlc(output: &str) -> Result<BTreeSet<Receipt>> {
    output
        .lines()
        .filter(|line| line.starts_with("<<\""))
        .map(|line| {
            let tuple = line
                .strip_prefix("<<\"")
                .and_then(|s| s.strip_suffix(">>"))
                .ok_or("malformed TLC receipt")?;
            let (kind, fields) = tuple
                .split_once("\",")
                .ok_or("malformed TLC receipt kind")?;
            receipt(kind, fields.split(','))
        })
        .collect()
}

fn read_native(output: &str) -> Result<Vec<Receipt>> {
    output
        .lines()
        .map(|line| {
            let (kind, fields) = line.split_once('|').ok_or("malformed executable receipt")?;
            receipt(kind, fields.split('|'))
        })
        .collect()
}

fn tlc(work: &Path, jar: &Path, mode: &str, expected: i32) -> Result<String> {
    run(
        work,
        Command::new("java")
            .args(["-Xmx192m", "-jar"])
            .arg(jar)
            .args([
                "-workers",
                "1",
                "-config",
                &format!("{mode}.cfg"),
                "-metadir",
                &format!("states-{mode}"),
                "UiRevisionAdmission.tla",
            ]),
        expected,
    )
}

fn gate(root: &Path, work: &Path) -> Result<()> {
    let jar = required_path("TLA2TOOLS_JAR")?;
    let verifier = required_path("VERUS_BIN")?;
    let verus_home = required_path("VERUS_RUSTUP_HOME")?;
    checked_file(work, &jar, TLC_HASH)?;
    checked_file(work, &verifier, VERUS_HASH)?;
    checked_file(
        work,
        &verifier.with_file_name("rust_verify"),
        RUST_VERIFY_HASH,
    )?;
    prepare(root, work)?;
    require(
        run(work, Command::new("rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "wrong native compiler",
    )?;
    for arm in ["exact", "mutant"] {
        run(
            work,
            Command::new("rustc").args(["--edition", "2024", &format!("{arm}.rs"), "-o", arm]),
            0,
        )?;
    }
    let normal = tlc(work, &jar, "normal", 0)?;
    require(
        normal.contains("31 states generated, 10 distinct states found")
            && normal.contains("No error has been found"),
        "TLC state census or no-error receipt changed",
    )?;
    let expected = read_tlc(&normal)?;
    let native = read_native(&run(work, &Command::new("./exact"), 0)?)?;
    let unique: BTreeSet<_> = native.iter().cloned().collect();
    require(
        native.len() == 30 && expected.len() == 30 && unique == expected,
        &format!(
            "native/TLC receipt mismatch {:?}",
            unique.symmetric_difference(&expected).collect::<Vec<_>>()
        ),
    )?;
    let boundary: BTreeSet<_> = expected.iter().filter(|(_, nums)| nums[0] == 3).collect();
    require(
        boundary.len() == 12,
        "not all exhaustion transitions reachable",
    )?;
    let mutant: BTreeSet<_> = read_native(&run(work, &Command::new("./mutant"), 0)?)?
        .into_iter()
        .collect();
    require(
        mutant.len() == 30
            && mutant.symmetric_difference(&expected).count() == 24
            && expected.difference(&mutant).collect::<BTreeSet<_>>() == boundary,
        "mutant did not diverge on exactly the 12 exhaustion transitions",
    )?;
    for (mode, failure) in [
        ("saturation", "Parity"),
        ("both", "Parity"),
        ("reach", "ReachExhaustedWithDifferentPage"),
    ] {
        let diagnostic = tlc(work, &jar, mode, 12)?;
        require(
            diagnostic.contains(&format!("Invariant {failure} is violated")),
            "wrong TLC violation",
        )?;
    }

    let verus = |args: &[&str], expected| {
        run(
            work,
            Command::new(&verifier)
                .env("RUSTUP_HOME", &verus_home)
                .env("RUSTUP_TOOLCHAIN", "1.100.1")
                .args(args),
            expected,
        )
    };
    require(
        verus(&["--compile", "receipt.rs"], 0)?.contains("1 verified, 0 errors"),
        "positive proof count changed",
    )?;
    let projection = read_native(&run(work, &Command::new("./receipt"), 0)?)?;
    require(projection == native, "native/TLC/Verus receipt mismatch")?;
    let denied = verus(&["receipt_mutant.rs"], 1)?;
    require(
        denied.contains("postcondition not satisfied")
            && denied.contains("0 verified, 1 errors")
            && denied.contains("serial == u64::MAX ==> (!r.ok"),
        "wrong Verus mutation failure",
    )?;
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "30 native/TLC/Verus receipts identical; 12 exhaustion regressions caught; 3 TLC controls; 1 Verus proof"
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = match args.next() {
        Some(root) => PathBuf::from(root),
        None => PathBuf::from(OsString::from(".")),
    };
    require(args.next().is_none(), "usage: check [repo_root]")?;
    let root = fs::canonicalize(root)?;
    let cwd = env::current_dir()?;
    let work = run(
        &cwd,
        Command::new("mktemp")
            .arg("-d")
            .arg(env::temp_dir().join("ui-revision-proof.XXXXXXXX")),
        0,
    )?;
    let scratch = Scratch(fs::canonicalize(cwd.join(work.trim()))?);
    gate(&root, &scratch.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_typed_receipts_compare_across_formats() -> Result<()> {
        let set = read_tlc("ignored\n<<\"refresh\", 1, 0, 1, 1, 2, 2, 2>>\n")?;
        let native = read_native("refresh|1|0|1|1|2|2|2\n")?;
        assert_eq!(set, native.into_iter().collect());
        Ok(())
    }

    #[test]
    fn malformed_or_unexpected_receipt_fails_closed() {
        for record in [
            "<<\"refresh\", 0, 0, 0, 1, 1, 1, 1, 1>>",
            "<<\"unmodeled\", 0, 0, 0, 1, 1, 1, 1>>",
            "<<\"refresh\", 0, 0, bad, 1, 1, 1, 1>>",
            "<<\"refresh\", 0, 0, 0, 1, 1, 1, 1",
        ] {
            assert!(read_tlc(record).is_err());
        }
        assert!(read_native("refresh|0|0|0|1|1|1").is_err());
    }
}

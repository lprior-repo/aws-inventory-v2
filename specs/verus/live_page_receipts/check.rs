#![forbid(unsafe_code)]

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const TLC_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS_SHA: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const EARLY: &str = "let finish = cancel_read(cancel, snapshot.finish()).await;";
const RELEASE: &str = "    finish?;";
const DELIVERY_SOURCE: &str = "crates/inventory-read/src/reader/finish_delivery.rs";
const DELIVERY_SHA: &str = "f24903cfa7ee3a7f63a0d9862e7f7c92e8acf1453985ed6d4f7f89f3b0808bff";
const CONTROLS: [(&str, &str); 5] = [
    ("early", "ReceiptRequiresSuccessfulFinish"),
    ("reach", "NoSuccessfulReceipt"),
    ("timeout", "NoFinishTimeout"),
    ("pending", "NoInFlightCancel"),
    ("biased", "NoBiasedCancel"),
];

fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if !ok {
        return Err(message.into().into());
    }
    Ok(())
}

fn bounded(bin: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.args(["--kill-after=5s", "150s"]).arg(bin);
    cmd
}

fn run(cmd: &mut Command, status: i32, stdout_only: bool) -> Result<String> {
    let out = cmd.output()?;
    let stdout = String::from_utf8(out.stdout)?;
    let stderr = String::from_utf8(out.stderr)?;
    require(
        out.status.code() == Some(status),
        format!(
            "{cmd:?}: got {}, expected {status}\n{stdout}{stderr}",
            out.status
        ),
    )?;
    Ok(if stdout_only {
        stdout
    } else {
        stdout + &stderr
    })
}

fn digest_matches(output: &str, digest: &str) -> bool {
    output.split_whitespace().next() == Some(digest)
}

fn pin(var: &str, digest: &str) -> Result<PathBuf> {
    let path = fs::canonicalize(env::var_os(var).ok_or_else(|| format!("{var} not set"))?)?;
    check_file(&path, digest)?;
    Ok(path)
}

fn check_file(path: &Path, digest: &str) -> Result<()> {
    let output = run(bounded("sha256sum").arg("--").arg(path), 0, true)?;
    require(
        digest_matches(&output, digest),
        format!("digest mismatch: {}", path.display()),
    )
}

fn check_body(bytes: &[u8], digest: &str) -> Result<()> {
    let mut child = bounded("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("hash stdin missing")?
        .write_all(bytes)?;
    let output = child.wait_with_output()?;
    require(
        output.status.success() && digest_matches(&String::from_utf8(output.stdout)?, digest),
        "production body digest mismatch",
    )
}

type LockKey = [String; 4];

fn lock(text: &str) -> Result<BTreeSet<LockKey>> {
    let mut result = BTreeSet::new();
    for package in text.split("[[package]]").skip(1) {
        let mut key = <[String; 4]>::default();
        for line in package.lines() {
            let Some((name, value)) = line.split_once(" = ") else {
                continue;
            };
            let Some(index) = ["name", "version", "source", "checksum"]
                .iter()
                .position(|k| *k == name)
            else {
                continue;
            };
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .ok_or("malformed Cargo.lock package field")?;
            require(
                key[index].is_empty() && !value.is_empty() && !value.contains(['"', '\\']),
                "unsupported Cargo.lock package value",
            )?;
            key[index] = value.to_owned();
        }
        if !key[3].is_empty() {
            require(
                key.iter().all(|v| !v.is_empty()),
                "incomplete Cargo.lock identity",
            )?;
            require(result.insert(key), "duplicate Cargo.lock identity")?;
        }
    }
    Ok(result)
}

const SOURCES: [(&str, &str, usize, &str); 4] = [
    (
        "reader.rs",
        "    pub async fn live_page(",
        12,
        "515ba8d1b376cfd106fd36aa25adcf510336d6197584e97d2cdb9bf7e3463f47",
    ),
    (
        "reader.rs",
        "pub(crate) async fn native_page(",
        30,
        "1bd4be67f25e68daeea148c59a70d6078ac83bea9453bb2e7b87072d5728f34d",
    ),
    (
        "native.rs",
        "    pub async fn finish(mut self)",
        7,
        "da641f71db12ee523f08b2081a685d507b79957e84d1e41b465cdf33b40d1de8",
    ),
    (
        "error.rs",
        "pub(crate) async fn cancel_read<T>(",
        10,
        "4d19700c38e2222dbcdeea54c5daca79cd30c8cccb65d5c2e5164fb85c3d380b",
    ),
];

fn exact(source: &str, marker: &str, count: usize, digest: &str) -> Result<(usize, String)> {
    let mut matches = source
        .split_inclusive('\n')
        .enumerate()
        .filter(|(_, line)| line.starts_with(marker));
    let (line, _) = matches.next().ok_or_else(|| format!("missing {marker}"))?;
    require(matches.next().is_none(), format!("nonunique {marker}"))?;
    let body: String = source
        .split_inclusive('\n')
        .skip(line)
        .take(count)
        .collect();
    check_body(body.as_bytes(), digest).map_err(|err| format!("{marker}: {err}"))?;
    Ok((line + 1, body))
}

fn extract(root: &Path, output: &Path, delivery: &Path, early: bool) -> Result<()> {
    let base = root.join("crates/inventory-read/src");
    let mut bodies = Vec::new();
    for (file, marker, count, digest) in SOURCES {
        let (line, body) = exact(&fs::read_to_string(base.join(file))?, marker, count, digest)?;
        if !early {
            println!("{file}:{}–{} sha256:{digest}", line, line + count - 1);
        }
        bodies.push(body);
    }
    let [mut live, page, finish, cancel]: [String; 4] =
        bodies.try_into().map_err(|_| "expected four bodies")?;
    if early {
        require(
            live.matches(EARLY).count() == 1,
            "early-finish mutation anchor changed",
        )?;
        live = live.replace(EARLY, "drop(snapshot); let finish = Ok(());");
    }
    fs::write(
        output,
        format!(
            "{}impl Reader {{\n{live}}}\n{page}\nimpl NativeSnapshot {{\n{finish}}}\n{cancel}",
            source_module(delivery)?
        ),
    )?;
    Ok(())
}

fn source_module(path: &Path) -> Result<String> {
    let path = path.to_str().ok_or("non-UTF-8 delivery source path")?;
    Ok(format!("#[path = {path:?}]\nmod finish_delivery;\n"))
}

type Receipts = BTreeMap<String, String>;

fn receipt(map: &mut Receipts, key: &str, label: &str, ports: &str) -> Result<()> {
    require(
        key.len() == 6
            && key
                .bytes()
                .zip(b"311314")
                .all(|(v, max)| (b'0'..=*max).contains(&v))
            && matches!(
                label,
                "page"
                    | "openerr"
                    | "cancel"
                    | "budget"
                    | "input"
                    | "readerr"
                    | "output"
                    | "finisherr"
                    | "timeout"
            )
            && matches!(ports, "" | "O" | "OR" | "ORF"),
        format!("invalid receipt {key}|{label}|{ports}"),
    )?;
    require(
        map.insert(key.to_owned(), format!("{label}|{ports}"))
            .is_none(),
        format!("duplicate receipt {key}"),
    )
}

fn receipts(output: &str, tlc: bool) -> Result<Receipts> {
    let mut result = BTreeMap::new();
    for line in output.lines() {
        let (key, label, ports) = if tlc {
            let Some(rest) = line.strip_prefix("<<\"RECEIPT\", <<") else {
                require(!line.contains("\"RECEIPT\""), "malformed TLC receipt")?;
                continue;
            };
            let (key, rest) = rest
                .split_once(">>, \"")
                .ok_or("missing TLC input delimiter")?;
            let (label, ports) = rest
                .strip_suffix("\">>")
                .and_then(|s| s.split_once("\", \""))
                .ok_or("missing TLC label delimiter")?;
            (key.replace(", ", ""), label, ports)
        } else {
            let (key, rest) = line.split_once('|').ok_or("missing native key delimiter")?;
            let (label, ports) = rest
                .split_once('|')
                .ok_or("missing native label delimiter")?;
            (key.to_owned(), label, ports)
        };
        receipt(&mut result, &key, label, ports)?;
    }
    Ok(result)
}

fn model(work: &Path, jar: &Path, suffix: &str, failure: Option<&str>) -> Result<Receipts> {
    let output = run(
        bounded("java")
            .current_dir(work)
            .args(["-Xmx192m", "-cp"])
            .arg(jar)
            .args([
                "tlc2.TLC",
                "-workers",
                "1",
                "-config",
                &format!("LivePageReceipt{suffix}.cfg"),
                "LivePageReceipt.tla",
            ]),
        if failure.is_some() { 12 } else { 0 },
        false,
    )?;
    if let Some(inv) = failure {
        require(
            output.contains(&format!("Error: Invariant {inv} is violated.")),
            format!("wrong TLC rejection:\n{output}"),
        )?;
        println!("{suffix}: expected {inv} violation");
        return Ok(BTreeMap::new());
    }
    require(
        output
            .contains("1495 states generated, 1495 distinct states found, 0 states left on queue."),
        "unexpected TLC coverage",
    )?;
    let rtl = receipts(&output, true)?;
    require(rtl.len() == 640, "TLC output is not complete")?;
    println!("TLC: 1495 generated and distinct states");
    Ok(rtl)
}

struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {}: {err}", self.0.display());
        }
    }
}

fn native(work: &Path) -> Result<Receipts> {
    let output = run(
        bounded("cargo")
            .current_dir(work)
            .env("RUSTUP_TOOLCHAIN", "1.100.0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", work.join("target"))
            .args(["run", "--locked", "--offline", "--quiet"]),
        0,
        true,
    )?;
    receipts(&output, false)
}

fn gate(root: &Path) -> Result<()> {
    let here = root.join("specs/verus/live_page_receipts");
    let jar = pin("TLC_JAR", TLC_SHA)?;
    let verus = pin("VERUS_BIN", VERUS_SHA)?;
    check_file(&verus.with_file_name("rust_verify"), VERIFY_SHA)?;
    let vhome =
        fs::canonicalize(env::var_os("VERUS_RUSTUP_HOME").ok_or("VERUS_RUSTUP_HOME not set")?)?;
    let work = Work(PathBuf::from(
        run(
            bounded("mktemp")
                .args(["-d", "--"])
                .arg(env::temp_dir().join("inventory-live-page-XXXXXXXX")),
            0,
            true,
        )?
        .trim_end(),
    ));
    let work = &work.0;
    fs::create_dir(work.join("src"))?;
    for file in [
        "Cargo.toml",
        "Cargo.lock",
        "LivePageReceipt.tla",
        "LivePageReceipt.cfg",
        "receipt_verus.rs",
    ] {
        fs::copy(here.join(file), work.join(file))?;
    }
    for (name, _) in CONTROLS {
        let file = format!("LivePageReceipt_{name}.cfg");
        fs::copy(here.join(&file), work.join(&file))?;
    }
    fs::copy(here.join("adapter.rs"), work.join("src/main.rs"))?;
    let used = lock(&fs::read_to_string(work.join("Cargo.lock"))?)?;
    require(
        used.len() == 15 && used.is_subset(&lock(&fs::read_to_string(root.join("Cargo.lock"))?)?),
        "reduced dependencies differ from repo lock",
    )?;
    let generated = work.join("src/exact.rs");
    let delivery = root.join(DELIVERY_SOURCE);
    check_file(&delivery, DELIVERY_SHA)?;
    extract(root, &generated, &delivery, false)?;
    let tla = model(work, &jar, "", None)?;
    require(
        native(work)? == tla,
        "exact-source native output differs from TLC",
    )?;
    let verify = || {
        let mut cmd = bounded(&verus);
        cmd.current_dir(work)
            .env("RUSTUP_HOME", &vhome)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    let report = run(
        verify().args(["--compile", "-o", "proof", "receipt_verus.rs"]),
        0,
        false,
    )?;
    require(
        report.contains("1 verified, 0 errors"),
        format!("unexpected Verus result: {report}"),
    )?;
    let proof = run(bounded(work.join("proof")).current_dir(work), 0, true)?;
    require(
        receipts(&proof, false)? == tla,
        "verified executable adapter differs from native/TLC receipts",
    )?;
    println!("Matched all 640 native, TLC and Verus receipts; 15 exact locked registry packages.");
    for (name, inv) in CONTROLS {
        model(work, &jar, &format!("_{name}"), Some(inv))?;
    }
    extract(root, &generated, &delivery, true)?;
    let early = native(work)?;
    require(
        early.keys().eq(tla.keys()),
        "early-finish mutant changed receipt inputs",
    )?;
    let changes: Vec<_> = tla
        .iter()
        .filter(|(key, old)| early.get(*key) != Some(*old))
        .collect();
    let expected = ["000000", "000001", "000002", "000003", "000004"];
    require(
        changes.iter().map(|(key, _)| key.as_str()).eq(expected)
            && expected
                .into_iter()
                .all(|key| early.get(key).is_some_and(|entry| entry == "page|OR")),
        "early-receipt native mutant did not fail the exact five finish cases",
    )?;
    let source_verus = |path: &Path| -> Result<Command> {
        fs::write(work.join("verify_delivery.rs"), source_module(path)?)?;
        let mut command = verify();
        command.args([
            "--crate-type",
            "lib",
            "--cfg",
            "inventory_verus",
            "verify_delivery.rs",
        ]);
        Ok(command)
    };
    let report = run(&mut source_verus(&delivery)?, 0, false)?;
    require(
        report.contains("1 verified, 0 errors"),
        format!("unexpected source proof: {report}"),
    )?;
    let body = fs::read_to_string(&delivery)?;
    require(
        body.matches(RELEASE).count() == 1,
        "delivery mutation anchor changed",
    )?;
    let mutant = work.join("wrong_delivery.rs");
    fs::write(&mutant, body.replace(RELEASE, "    let _ = finish;"))?;
    let report = run(&mut source_verus(&mutant)?, 1, false)?;
    require(
        report.contains("postcondition not satisfied") && report.contains("1 errors"),
        format!("unexpected delivery proof rejection: {report}"),
    )?;
    extract(root, &generated, &mutant, false)?;
    let wrong = native(work)?;
    require(
        wrong.keys().eq(tla.keys()),
        "delivery mutant changed receipt inputs",
    )?;
    let changes: Vec<_> = tla
        .iter()
        .filter(|(key, old)| wrong.get(*key) != Some(*old))
        .map(|(key, _)| key.as_str())
        .collect();
    let expected = ["000001", "000002", "000003", "000004"];
    require(
        changes == expected
            && expected.into_iter().all(|key| {
                let ports = if key == "000003" {
                    "page|OR"
                } else {
                    "page|ORF"
                };
                wrong.get(key).is_some_and(|entry| entry == ports)
            }),
        "native delivery mutant did not fail the four error outcomes",
    )?;
    println!(
        "Production finish delivery verified in source; Verus and native rejected its ignored-finish mutant (four error outcomes)."
    );
    let proof = fs::read_to_string(work.join("receipt_verus.rs"))?;
    require(
        proof.matches("0=>(0,3)").count() == 1,
        "Verus mutation anchor changed",
    )?;
    fs::write(
        work.join("mutant.rs"),
        proof.replace("0=>(0,3)", "0=>(0,2)"),
    )?;
    let err = run(verify().arg("mutant.rs"), 1, false)?;
    require(
        err.contains("postcondition not satisfied") && err.contains("1 errors"),
        format!("unexpected Verus negative result:\n{err}"),
    )?;
    println!("Rejected early-receipt controls in native, TLC and Verus.");
    Ok(())
}

fn main() -> ExitCode {
    let result = (|| -> Result<()> {
        let mut args = env::args_os().skip(1);
        let root = match args.next() {
            Some(path) => PathBuf::from(path),
            None => env::current_dir()?,
        };
        require(
            args.next().is_none(),
            "usage: live-page-receipt-gate [REPOSITORY]",
        )?;
        gate(&root.canonicalize()?)
    })();
    if let Err(err) = result {
        eprintln!("{err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_shape_and_duplicates() -> Result<()> {
        let p = "000004|timeout|ORF\n";
        assert_eq!(
            receipts(p, false)?,
            receipts(
                "<<\"RECEIPT\", <<0, 0, 0, 0, 0, 4>>, \"timeout\", \"ORF\">>",
                true
            )?
        );
        assert!(receipts(&p.repeat(2), false).is_err());
        assert!(receipts("000005|timeout|ORF", false).is_err());
        assert!(receipts("<<\"RECEIPT\", BROKEN", true).is_err());
        Ok(())
    }

    #[test]
    fn source_pin_and_anchor_fail_closed() -> Result<()> {
        assert!(exact("x\nx\n", "x", 1, "").is_err());
        assert!(exact("x\n", "x", 1, "").is_err());
        assert_eq!(
            exact(
                "x\n",
                "x",
                1,
                "73cb3858a687a8494ca3323053016282f3dad39d42cf62ca4e79dda2aac7d9ac"
            )?
            .0,
            1
        );
        Ok(())
    }
}

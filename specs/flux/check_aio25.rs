use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

const NIGHTLY: &str = "nightly-2026-11-23-x86_64-unknown-linux-gnu";
const PROOF_SOURCE: &str = "specs/flux/proofAio25.rs";
const DECISION_SOURCE: &str = "crates/assessment/src/ops/deadlines/decision.rs";
const PROOF_SOURCE_SHA256: &str =
    "8705885175f1b7108bd4d0bbf75faa8384ce3c5984446a35a530389ee4655291";
const DECISION_SOURCE_SHA256: &str =
    "c717250999ad7fdc805b4244c05c7359afed827672d7d2f1b3fdb301339304ce";
const FUNCTION_COUNT: usize = 22;
const CONSTRAINT_COUNT: usize = 15;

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

fn pin(path: &Path, expected: &str) -> io::Result<()> {
    let result = bounded("sha256sum").arg("--").arg(path).output()?;
    let actual = output(&result);
    require(
        result.status.success() && actual.split_whitespace().next() == Some(expected),
        format!("Digest mismatch at {}: {actual}", path.display()),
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
                .any(|line| line == "host: x86_64-unknown-linux-gnu")
            && version
                .lines()
                .any(|line| line == "commit-date: 2026-11-22")
            && version
                .lines()
                .any(|line| line == "commit-hash: 137d1d49458b73b7b85d2c1599d8730886d65e47"),
        format!("Wrong driver nightly: {version}"),
    )
}

fn valid_milliseconds(value: &str) -> bool {
    let mut parts = value.split('.');
    let Some(whole) = parts.next() else {
        return false;
    };
    let fractional = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && parts.next().is_none()
        && fractional.is_none_or(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn parse_summary(receipt: &str) -> bool {
    let Some((counters, timing)) = receipt.split_once(" Finished in ") else {
        return false;
    };
    let Some(milliseconds) = timing.strip_suffix("ms") else {
        return false;
    };
    if !valid_milliseconds(milliseconds) {
        return false;
    }
    let Some((count, remainder)) = counters
        .split_once(" functions processed: ")
        .or_else(|| counters.split_once(" function processed: "))
    else {
        return false;
    };
    let Ok(functions) = count.parse::<usize>() else {
        return false;
    };
    let Some((checked_and_trusted, constraints_text)) = remainder.split_once(". ") else {
        return false;
    };
    let mut fields = checked_and_trusted.split("; ");
    let (Some(checked), Some(trusted), Some(ignored)) =
        (fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    if fields.next().is_some() {
        return false;
    }
    let (Some(checked), Some(trusted), Some(ignored)) = (
        checked
            .strip_suffix(" checked")
            .and_then(|value| value.parse::<usize>().ok()),
        trusted
            .strip_suffix(" trusted")
            .and_then(|value| value.parse::<usize>().ok()),
        ignored
            .strip_suffix(" ignored")
            .and_then(|value| value.parse::<usize>().ok()),
    ) else {
        return false;
    };
    let Some(constraints) = constraints_text.strip_suffix(" constraints solved.") else {
        return false;
    };
    let Ok(constraints) = constraints.parse::<usize>() else {
        return false;
    };
    functions == FUNCTION_COUNT
        && checked == FUNCTION_COUNT
        && trusted == 0
        && ignored == 0
        && constraints == CONSTRAINT_COUNT
}

enum ReceiptLine<'a> {
    Summary(&'a str),
    Invalid,
    Ignored,
}

fn receipt_line(line: &str) -> ReceiptLine<'_> {
    if let Some(rest) = line.strip_prefix("\u{1b}[1msummary.\u{1b}[0m ") {
        return match rest.strip_suffix("\u{1b}[0m") {
            Some(rest) => ReceiptLine::Summary(rest),
            None => ReceiptLine::Invalid,
        };
    }
    if let Some(rest) = line.strip_prefix("summary. ") {
        return ReceiptLine::Summary(rest);
    }
    if line.contains("summary.")
        || line.contains(" functions processed:")
        || line.contains(" function processed:")
        || line.contains("\u{1b}[1msummary")
    {
        return ReceiptLine::Invalid;
    }
    ReceiptLine::Ignored
}

fn exact_positive_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut found = false;
    for line in stdout.lines().chain(stderr.lines()).map(str::trim) {
        let receipt = match receipt_line(line) {
            ReceiptLine::Summary(receipt) => receipt,
            ReceiptLine::Invalid => return false,
            ReceiptLine::Ignored => continue,
        };
        if found || receipt.contains('\u{1b}') || !parse_summary(receipt) {
            return false;
        }
        found = true;
    }
    found
}

fn require_flux_summary(stdout: &[u8], stderr: &[u8]) -> io::Result<()> {
    if exact_positive_receipt(stdout, stderr) {
        Ok(())
    } else {
        Err(io::Error::other(
            "Flux did not produce exactly one positive fully checked receipt",
        ))
    }
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("formal-checks manifest directory is unavailable"))?,
    )
    .join("../..");
    let source = root.join(PROOF_SOURCE);
    let sysroot = PathBuf::from(
        env::var_os("FLUX_SYSROOT").ok_or_else(|| io::Error::other("FLUX_SYSROOT required"))?,
    )
    .canonicalize()?;
    let rustup_home = PathBuf::from(
        env::var_os("FLUX_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("FLUX_RUSTUP_HOME required"))?,
    )
    .canonicalize()?;
    pin(&source, PROOF_SOURCE_SHA256)?;
    pin(&root.join(DECISION_SOURCE), DECISION_SOURCE_SHA256)?;
    check_tools(&sysroot, &rustup_home)?;
    let output = env::temp_dir().join(format!("assessment-aio25-flux-{}.rlib", std::process::id()));
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let result = bounded(sysroot.join("bin/flux"))
        .env("FLUX_SYSROOT", &sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=assessment_aio25_deadline_subtraction",
            "-Adead_code",
        ])
        .arg(source)
        .args(["-o"])
        .arg(&output)
        .current_dir(root)
        .output()?;
    let _ = fs::remove_file(output);
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    if !result.status.success() {
        return Err(io::Error::other(
            "Flux rejected production deadline subtraction",
        ));
    }
    require_flux_summary(&result.stdout, &result.stderr)
}

#[cfg(test)]
mod tests {
    use super::exact_positive_receipt;

    const RECEIPT: &str = "summary. 22 functions processed: 22 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in 12.50ms";
    const COLORED_RECEIPT: &str = "\u{1b}[1msummary.\u{1b}[0m 22 functions processed: 22 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in 12.50ms\u{1b}[0m";

    #[test]
    fn accepts_one_positive_receipt_on_either_stream() {
        assert!(exact_positive_receipt(RECEIPT.as_bytes(), b""));
        assert!(exact_positive_receipt(
            b"diagnostic\n",
            COLORED_RECEIPT.as_bytes()
        ));
        assert!(exact_positive_receipt(b"diagnostic\n", RECEIPT.as_bytes()));
        assert!(exact_positive_receipt(
            COLORED_RECEIPT.as_bytes(),
            b"diagnostic\n"
        ));
        let singular = "summary. 1 function processed: 1 checked; 0 trusted; 0 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(singular.as_bytes(), b""));
    }

    #[test]
    fn rejects_missing_malformed_and_unchecked_receipts() {
        assert!(!exact_positive_receipt(b"", b""));
        assert!(!exact_positive_receipt(b"summary. malformed", b""));
        let no_prefix = RECEIPT.strip_prefix("summary. ").unwrap_or(RECEIPT);
        assert!(!exact_positive_receipt(no_prefix.as_bytes(), b""));
        let no_timing = "summary. 22 functions processed: 22 checked; 0 trusted; 0 ignored. 15 constraints solved.";
        assert!(!exact_positive_receipt(no_timing.as_bytes(), b""));
        let bad_timing = "summary. 22 functions processed: 22 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in soon";
        assert!(!exact_positive_receipt(bad_timing.as_bytes(), b""));
        let zero = "summary. 0 functions processed: 0 checked; 0 trusted; 0 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(zero.as_bytes(), b""));
        let partial = "summary. 22 functions processed: 21 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(partial.as_bytes(), b""));
        let zero_constraints = "summary. 22 functions processed: 22 checked; 0 trusted; 0 ignored. 0 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(zero_constraints.as_bytes(), b""));
        let wrong_functions = "summary. 2 functions processed: 2 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(wrong_functions.as_bytes(), b""));
        let wrong_constraints = "summary. 22 functions processed: 22 checked; 0 trusted; 0 ignored. 14 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(wrong_constraints.as_bytes(), b""));
    }

    #[test]
    fn rejects_duplicate_conflicting_and_spliced_receipts() {
        let duplicate = format!("{RECEIPT}\n{RECEIPT}");
        assert!(!exact_positive_receipt(duplicate.as_bytes(), b""));
        assert!(!exact_positive_receipt(
            RECEIPT.as_bytes(),
            RECEIPT.as_bytes()
        ));
        let trusted = "summary. 22 functions processed: 22 checked; 1 trusted; 0 ignored. 15 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(trusted.as_bytes(), b""));
        let ignored = "summary. 22 functions processed: 22 checked; 0 trusted; 1 ignored. 15 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(ignored.as_bytes(), b""));
        let conflicting = format!("{RECEIPT}\n{trusted}");
        assert!(!exact_positive_receipt(conflicting.as_bytes(), b""));
        let quoted = format!("note: expected {RECEIPT}");
        assert!(!exact_positive_receipt(quoted.as_bytes(), b""));
        let bare = "22 functions processed: 22 checked; 0 trusted; 0 ignored";
        assert!(!exact_positive_receipt(bare.as_bytes(), b""));
        assert!(!exact_positive_receipt(
            b"summary. 22 functions processed: ",
            b"22 checked; 0 trusted; 0 ignored. 15 constraints solved. Finished in 1ms",
        ));
        let escaped = RECEIPT.replace("22 checked", "22 check\u{1b}[0med");
        assert!(!exact_positive_receipt(escaped.as_bytes(), b""));
        let malformed_color = COLORED_RECEIPT
            .strip_suffix("\u{1b}[0m")
            .unwrap_or(COLORED_RECEIPT);
        assert!(!exact_positive_receipt(malformed_color.as_bytes(), b""));
        let trailing = format!("{RECEIPT} trailing");
        assert!(!exact_positive_receipt(trailing.as_bytes(), b""));
    }
}

use std::io::Write as _;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SOURCE: &str = "crates/engine/src/inventory/projection/runner/tag_page_debit.rs";
const NIGHTLY: &str = "nightly-2026-11-23-x86_64-unknown-linux-gnu";
const POSITIVE_SUMMARY: &str = "2 functions processed: 2 checked; 0 trusted; 0 ignored";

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

enum ReceiptLine {
    Skip,
    Reject,
    Receipt(String),
}

fn styled_receipt(line: &str) -> Option<Result<&str, ()>> {
    let rest = line.strip_prefix("\x1b[1msummary.\x1b[0m ")?;
    Some(rest.strip_suffix("\x1b[0m").ok_or(()))
}

fn receipt_line(line: &str) -> ReceiptLine {
    match styled_receipt(line) {
        Some(Ok(rest)) => ReceiptLine::Receipt(rest.to_owned()),
        Some(Err(())) => ReceiptLine::Reject,
        None => plain_receipt(line),
    }
}

fn plain_receipt(line: &str) -> ReceiptLine {
    if let Some(rest) = line.strip_prefix("summary. ") {
        return ReceiptLine::Receipt(rest.to_owned());
    }
    if line.contains("summary.")
        || line.contains(" functions processed:")
        || line.contains(" function processed:")
        || line.contains("\x1b[1msummary")
    {
        ReceiptLine::Reject
    } else {
        ReceiptLine::Skip
    }
}

fn exact_positive_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut found = false;
    for line in stdout.lines().chain(stderr.lines()).map(str::trim) {
        let receipt = match receipt_line(line) {
            ReceiptLine::Skip => continue,
            ReceiptLine::Reject => return false,
            ReceiptLine::Receipt(receipt) => receipt,
        };
        if found || receipt.contains('\x1b') || !valid_positive_receipt(&receipt) {
            return false;
        }
        found = true;
    }
    found
}

fn valid_positive_receipt(receipt: &str) -> bool {
    let Some(rest) = receipt
        .strip_prefix(POSITIVE_SUMMARY)
        .and_then(|rest| rest.strip_prefix(". "))
    else {
        return false;
    };
    let Some((constraints, timing)) = rest.split_once(" constraints solved. Finished in ") else {
        return false;
    };
    let Some(millis) = timing.strip_suffix("ms") else {
        return false;
    };
    let integer = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    let valid_time = match millis.split_once('.') {
        Some((whole, fraction)) => integer(whole) && integer(fraction),
        None => integer(millis),
    };
    constraints == "3" && valid_time
}

struct Temp(PathBuf);

impl Temp {
    fn create() -> io::Result<Self> {
        let mut template = env::temp_dir();
        template.push("inventory-tag-debit-flux.XXXXXXXX");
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

fn run_flux(sysroot: &Path, rustup_home: &Path, work: &Path, source: &Path) -> io::Result<Output> {
    let wrapper = work.join("wrapper.rs");
    fs::write(
        &wrapper,
        format!(
            "#[path = {source:?}]\nmod tag_page_debit;\n\
             pub fn guarded(remaining: usize) -> Option<usize> {{\n\
                 if remaining == 0 {{ None }} else {{ Some(tag_page_debit::debit_available_page(remaining)) }}\n\
             }}\n"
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
            "--crate-name=inventory_tag_page_debit",
        ])
        .arg(wrapper)
        .current_dir(work)
        .output()
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    require(
        args.next().is_none(),
        "usage: graph_tag_page_budget_flux [repo-root]",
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
    let result = run_flux(&sysroot, &rustup_home, &work.0, &source)?;
    let positive = output(&result);
    require(
        result.status.success() && exact_positive_receipt(&result.stdout, &result.stderr),
        format!("Flux did not check both intended functions: {positive}"),
    )?;

    let bytes = fs::read_to_string(&source)?;
    let original = "\n    remaining - 1\n";
    require(
        bytes.matches(original).count() == 1,
        "review Flux mutant anchor",
    )?;
    let mutant = work.0.join("incorrect_tag_page_debit.rs");
    fs::write(&mutant, bytes.replacen(original, "\n    remaining\n", 1))?;
    let result = run_flux(&sysroot, &rustup_home, &work.0, &mutant)?;
    let negative = output(&result);
    require(
        result.status.code() == Some(1)
            && negative.contains("error[E0999]: refinement type error")
            && negative.contains("incorrect_tag_page_debit.rs")
            && negative.contains("a postcondition cannot be proved")
            && negative.contains("usize[remaining - 1]"),
        format!("Identity mutation did not violate the exact debit postcondition: {negative}"),
    )?;
    if let Err(error) = writeln!(
        io::stdout().lock(),
        "Flux: {POSITIVE_SUMMARY}; identity debit rejected at remaining - 1 postcondition"
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::exact_positive_receipt;

    fn plain() -> String {
        "summary. 2 functions processed: 2 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms".to_owned()
    }

    #[test]
    fn accepts_plain_or_colored_receipt_on_either_stream() {
        let plain = plain();
        let color = format!(
            "\x1b[1msummary.\x1b[0m {}\x1b[0m",
            &plain["summary. ".len()..]
        );
        for receipt in [plain, color] {
            assert!(exact_positive_receipt(
                receipt.as_bytes(),
                b"warning: details"
            ));
            assert!(exact_positive_receipt(b"note: details", receipt.as_bytes()));
            let framed = format!(" \t{receipt}\r\n");
            assert!(exact_positive_receipt(
                framed.as_bytes(),
                b"warning: details"
            ));
            assert!(exact_positive_receipt(b"note: details", framed.as_bytes()));
        }
    }

    #[test]
    fn recovers_after_diagnostics_when_one_receipt_is_present() {
        let output = format!("warning: cached summary was incomplete\n{}\n", plain());
        assert!(exact_positive_receipt(output.as_bytes(), b"solver note"));
    }

    #[test]
    fn rejects_duplicates_and_conflicting_receipts_across_streams() {
        let receipt = plain();
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            receipt.as_bytes()
        ));
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            b"summary. malformed"
        ));
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            b"1 function processed: 0 checked"
        ));
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            receipt.replace("0 trusted", "1 trusted").as_bytes(),
        ));
    }

    #[test]
    fn rejects_wrong_counts_and_bare_plural_conflicts() {
        let receipt = plain();
        for wrong in [
            "summary. 3 functions processed: 3 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms",
            "summary. 2 functions processed: 3 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms",
        ] {
            assert!(!exact_positive_receipt(wrong.as_bytes(), b""));
            assert!(!exact_positive_receipt(
                receipt.as_bytes(),
                wrong.as_bytes()
            ));
        }
        let bare_conflict = "3 functions processed: 2 checked; 1 trusted; 0 ignored";
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            bare_conflict.as_bytes()
        ));
    }

    #[test]
    fn rejects_bare_quoted_spliced_and_malformed_receipts() {
        let receipt = plain();
        assert!(!exact_positive_receipt(
            b"2 functions processed: 2 checked; 0 trusted; 0 ignored",
            b""
        ));
        assert!(!exact_positive_receipt(
            format!("note: {receipt}").as_bytes(),
            b""
        ));
        let quoted =
            "note: expected summary. 1 functions processed: 1 checked; 0 trusted; 0 ignored";
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            quoted.as_bytes()
        ));
        let spliced = format!("note: {receipt}");
        assert!(!exact_positive_receipt(
            receipt.as_bytes(),
            spliced.as_bytes()
        ));
        assert!(!exact_positive_receipt(
            b"summary. 2 functions processed: ",
            b"2 checked"
        ));
        for malformed in [
            receipt.replace("2 checked", "1 checked"),
            receipt.replace("2 checked", "2 check\x1b[0med"),
            receipt.replace("0 ignored", "1 ignored"),
            receipt.replace("3 constraints", "0 constraints"),
            receipt.replace("3 constraints", "1 constraints"),
            receipt.replace("92.3ms", "92.ms"),
            receipt.replace("92.3ms", "92.3ms trailing"),
        ] {
            assert!(!exact_positive_receipt(malformed.as_bytes(), b""));
        }
    }
}

//! Check the RDS managed-DB proration decision with Flux, independently of TLC and Verus.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SOURCE: &str = "crates/assessment/src/prices/p07/decision.rs";
const NIGHTLY: &str = "nightly-2026-11-23-x86_64-unknown-linux-gnu";
const FUNCTION_COUNT: usize = 6;
const CONSTRAINT_COUNT: usize = 11;
const POSITIVE_SUMMARY: &str =
    "6 functions processed: 6 checked; 0 trusted; 0 ignored. 11 constraints solved.";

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

/// Strip only the driver's two exact SGR tags: bold-on `\x1b[1m` and reset
/// `\x1b[0m`. Any other escape sequence is left in place, so a malformed or
/// spliced escape cannot smuggle text past the anchored parser.
fn strip_ansi_sgr(text: &str) -> String {
    if !text.contains('\u{1b}') {
        return text.to_string();
    }
    text.replace("\u{1b}[1m", "").replace("\u{1b}[0m", "")
}

/// One anchored summary candidate: `summary. N functions processed: N checked;
/// 0 trusted; 0 ignored. M constraints solved. Finished in Tms`, where the
/// colored driver wraps `summary.` in bold SGR and the trailing time in a
/// final reset.
fn parse_summary(line: &str) -> bool {
    let line = strip_ansi_sgr(line);
    let line = line.trim();
    let Some(rest) = line.strip_prefix("summary. ") else {
        return false;
    };
    let Some((counters, timing)) = rest.split_once(" Finished in ") else {
        return false;
    };
    let Some(millis) = timing.strip_suffix("ms") else {
        return false;
    };
    if !valid_milliseconds(millis) {
        return false;
    }
    let Some((count, remainder)) = counters.split_once(" functions processed: ") else {
        return false;
    };
    let Ok(functions) = count.parse::<usize>() else {
        return false;
    };
    let Some((checked_and_trusted, constraints_text)) = remainder.split_once(". ") else {
        return false;
    };
    let checked_ok =
        checked_and_trusted == format!("{FUNCTION_COUNT} checked; 0 trusted; 0 ignored");
    let Some(constraints) = constraints_text.strip_suffix(" constraints solved.") else {
        return false;
    };
    functions == FUNCTION_COUNT
        && checked_ok
        && constraints.parse::<usize>() == Ok(CONSTRAINT_COUNT)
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

fn exact_positive_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
    // Exactly one recognized summary prefix, with its entire pinned receipt
    // and numeric duration validated below.
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut summaries = stdout
        .lines()
        .chain(stderr.lines())
        .map(|line| strip_ansi_sgr(line).trim().to_string())
        .filter(|line| line.starts_with("summary."));
    let first = summaries.next();
    let duplicate = summaries.next();
    duplicate.is_none() && first.is_some_and(|line| parse_summary(&line))
}

struct Temp(PathBuf);

impl Temp {
    fn create() -> io::Result<Self> {
        let mut template = env::temp_dir();
        template.push("inventory-managed-db-proration-flux.XXXXXXXX");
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
) -> io::Result<Output> {
    let wrapper = work.join(case).with_extension("rs");
    fs::write(
        &wrapper,
        format!(
            "#[path = {source:?}]\n\
             mod decision;\n\
             pub fn guarded(basis_marker: u8, engine: u8, deployment: u8, cores: i128, seconds: i128) -> Option<i128> {{\n\
                 decision::usage_hours_scaled(basis_marker, engine, deployment, cores, seconds)\n\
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
            "--crate-name=inventory_rds_managed_db_proration",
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
        "usage: managed_db_proration_flux [repo-root]",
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
    let normal = run_flux(&rustup_home, &sysroot, &work.0, &source, "guarded")?;
    let positive = output(&normal);
    require(
        normal.status.success() && exact_positive_receipt(&normal.stdout, &normal.stderr),
        format!("Flux did not check all proration functions exactly once: {positive}"),
    )?;

    let bytes = fs::read_to_string(&source)?;
    // Discriminating mutant: the instance quotient must actually be divided by
    // 3_600 on the production arithmetic. A division-only mutant is NOT
    // discriminating: the removed division also changes the recomposition
    // guards, so the mutant returns `None` for every nonzero input and
    // `Some(0)` only at `seconds == 0` — every value it can return still
    // satisfies the refined `Option` postcondition, which constrains only the
    // `Some` payload. Flux correctly accepted it. Instead, the mutant removes
    // the division AND the recomposition guards, so the undivided
    // `scaled_seconds` escapes through `Some` and only the production
    // postcondition `v * 3600 == seconds * 10000000000` can reject it.
    let original = concat!(
        "\n    let quotient = scaled_seconds / 3_600;\n",
        "    let recomposed = checked_product(quotient, 3_600)?;\n",
        "    let contract_numerator = checked_product(seconds, 10_000_000_000)?;\n",
        "    if quotient < 0 {\n",
        "        return None;\n",
        "    }\n",
        "    if recomposed != scaled_seconds {\n",
        "        return None;\n",
        "    }\n",
        "    if recomposed != contract_numerator {\n",
        "        return None;\n",
        "    }\n",
        "    Some(quotient)\n",
    );
    let undivided = "\n    let quotient = scaled_seconds;\n    Some(quotient)\n";
    require(
        bytes.matches(original).count() == 1,
        "review Flux instance proration mutant anchor",
    )?;
    let mutant = work.0.join("incorrect_instance_proration.rs");
    fs::write(&mutant, bytes.replacen(original, undivided, 1))?;
    rejected(
        run_flux(
            &rustup_home,
            &sysroot,
            &work.0,
            &mutant,
            "guarded_bad_proration",
        )?,
        &[
            "incorrect_instance_proration.rs",
            "a postcondition cannot be proved",
        ],
        "instance scaling without hour division",
    )?;
    let tier_source = "\n        (1 | 2, 3 | 4) | (3 | 4, 1 | 2 | 4) | (5..=7, 1 | 2)\n";
    require(
        bytes.matches(tier_source).count() == 1,
        "review Flux tier matrix mutant anchor",
    )?;
    let tier_mutant = work.0.join("incorrect_tier_matrix.rs");
    fs::write(
        &tier_mutant,
        bytes.replacen(
            tier_source,
            "\n        (1 | 2, 3 | 4) | (3 | 4, 1 | 2 | 4) | (5..=7, 1 | 2 | 4)\n",
            1,
        ),
    )?;
    rejected(
        run_flux(
            &rustup_home,
            &sysroot,
            &work.0,
            &tier_mutant,
            "guarded_bad_tier",
        )?,
        &[
            "incorrect_tier_matrix.rs",
            "a postcondition cannot be proved",
        ],
        "widened tier matrix",
    )?;
    println!(
        "Flux: {POSITIVE_SUMMARY}; undivided instance scaling rejected; tier matrix widened to unsupported deployments rejected"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{CONSTRAINT_COUNT, FUNCTION_COUNT, POSITIVE_SUMMARY, exact_positive_receipt};

    fn colored_summary() -> String {
        // Match the pinned driver's colored `summary.` prefix and trailing stats.
        format!("\u{1b}[1msummary.\u{1b}[0m {POSITIVE_SUMMARY} Finished in 229.46ms\u{1b}[0m")
    }

    fn plain_summary() -> String {
        format!("summary. {POSITIVE_SUMMARY} Finished in 231.2ms")
    }

    #[test]
    fn accepts_one_summary_on_either_stream_and_keeps_diagnostics() {
        let receipt = format!("warning: ordinary diagnostic\n  {}\r\n", colored_summary());
        assert!(exact_positive_receipt(receipt.as_bytes(), b"note: details"));
        assert!(exact_positive_receipt(b"note: details", receipt.as_bytes()));
        assert!(exact_positive_receipt(colored_summary().as_bytes(), b""));
        assert!(exact_positive_receipt(plain_summary().as_bytes(), b""));
    }

    #[test]
    fn rejects_missing_prefix_timing_or_counts() {
        let no_prefix = format!("{POSITIVE_SUMMARY} Finished in 229.46ms");
        assert!(!exact_positive_receipt(no_prefix.as_bytes(), b""));
        let no_timing = format!("summary. {POSITIVE_SUMMARY}");
        assert!(!exact_positive_receipt(no_timing.as_bytes(), b""));
        let bad_timing = format!("summary. {POSITIVE_SUMMARY} Finished in soon");
        assert!(!exact_positive_receipt(bad_timing.as_bytes(), b""));
    }

    #[test]
    fn pins_function_and_constraint_counts() {
        assert_eq!(FUNCTION_COUNT, 6);
        assert_eq!(CONSTRAINT_COUNT, 11);
    }

    #[test]
    fn does_not_accept_quoted_or_spliced_summary() {
        let quote = format!("note: expected {POSITIVE_SUMMARY}");
        assert!(!exact_positive_receipt(quote.as_bytes(), b""));
        assert!(!exact_positive_receipt(
            b"2 functions processed: ",
            b"2 checked; 0 trusted; 0 ignored"
        ));
        let wrong_constraints = format!(
            "summary. 6 functions processed: 6 checked; 0 trusted; 0 ignored. \
             12 constraints solved. Finished in 229.46ms"
        );
        assert!(!exact_positive_receipt(wrong_constraints.as_bytes(), b""));
        let wrong_functions = format!(
            "summary. 7 functions processed: 7 checked; 0 trusted; 0 ignored. \
             11 constraints solved. Finished in 229.46ms"
        );
        assert!(!exact_positive_receipt(wrong_functions.as_bytes(), b""));
        let partial_splice =
            format!("summary. {POSITIVE_SUMMARY} spliced text Finished in 229.46ms");
        assert!(!exact_positive_receipt(partial_splice.as_bytes(), b""));
    }

    #[test]
    fn rejects_duplicate_and_conflicting_summaries() {
        let valid = colored_summary();
        assert!(!exact_positive_receipt(valid.as_bytes(), valid.as_bytes()));
        let conflict = "summary. 6 functions processed: 4 checked; 1 trusted; 1 ignored. 11 constraints solved. Finished in 229.46ms";
        assert!(!exact_positive_receipt(conflict.as_bytes(), b""));
        let second_conflict = "summary. 5 functions processed: 5 checked; 0 trusted; 0 ignored. 11 constraints solved. Finished in 229.46ms";
        assert!(!exact_positive_receipt(
            valid.as_bytes(),
            second_conflict.as_bytes()
        ));
        assert!(!exact_positive_receipt(b"", b""));
    }
}

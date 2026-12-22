use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};


fn strip_ansi_sgr(text: &str) -> String {
    if !text.contains('\u{1b}') {
        return text.to_string();
    }
    text.replace("\u{1b}[1m", "").replace("\u{1b}[0m", "")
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

fn parse_summary(line: &str) -> bool {
    let line = strip_ansi_sgr(line);
    let line = line.trim();
    let Some(rest) = line.strip_prefix("summary. ") else {
        return false;
    };
    let Some((counters, timing)) = rest.split_once(" Finished in ") else {
        return false;
    };
    let Some(milliseconds) = timing.strip_suffix("ms") else {
        return false;
    };
    if !valid_milliseconds(milliseconds) {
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
        checked.strip_suffix(" checked").and_then(|value| value.parse::<usize>().ok()),
        trusted.strip_suffix(" trusted").and_then(|value| value.parse::<usize>().ok()),
        ignored.strip_suffix(" ignored").and_then(|value| value.parse::<usize>().ok()),
    ) else {
        return false;
    };
    let Some(constraints) = constraints_text.strip_suffix(" constraints solved.") else {
        return false;
    };
    let Ok(constraints) = constraints.parse::<usize>() else {
        return false;
    };
    functions > 0
        && checked == functions
        && trusted == 0
        && ignored == 0
        && constraints > 0
}

fn exact_positive_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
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
    let source = root.join("specs/flux/proofAio25.rs");
    let sysroot = PathBuf::from(
        env::var_os("FLUX_SYSROOT").ok_or_else(|| io::Error::other("FLUX_SYSROOT required"))?,
    )
    .canonicalize()?;
    let rustup_home = PathBuf::from(
        env::var_os("FLUX_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("FLUX_RUSTUP_HOME required"))?,
    )
    .canonicalize()?;
    let output = env::temp_dir().join(format!("assessment-aio25-flux-{}.rlib", std::process::id()));
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let result = Command::new(sysroot.join("bin/flux"))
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

    const RECEIPT: &str = "summary. 7 functions processed: 7 checked; 0 trusted; 0 ignored. 7 constraints solved. Finished in 12.50ms";
    const COLORED_RECEIPT: &str = "\u{1b}[1msummary.\u{1b}[0m 7 functions processed: 7 checked; 0 trusted; 0 ignored. 7 constraints solved. Finished in 12.50ms\u{1b}[0m";

    #[test]
    fn accepts_one_positive_receipt_on_either_stream() {
        assert!(exact_positive_receipt(RECEIPT.as_bytes(), b""));
        assert!(exact_positive_receipt(b"diagnostic\n", COLORED_RECEIPT.as_bytes()));
    }

    #[test]
    fn rejects_missing_malformed_and_unchecked_receipts() {
        assert!(!exact_positive_receipt(b"", b""));
        assert!(!exact_positive_receipt(b"summary. malformed", b""));
        let zero = "summary. 0 functions processed: 0 checked; 0 trusted; 0 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(zero.as_bytes(), b""));
        let partial = "summary. 2 functions processed: 1 checked; 0 trusted; 0 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(partial.as_bytes(), b""));
    }

    #[test]
    fn rejects_duplicate_and_conflicting_receipts() {
        let duplicate = format!("{RECEIPT}\n{RECEIPT}");
        assert!(!exact_positive_receipt(duplicate.as_bytes(), b""));
        let trusted = "summary. 2 functions processed: 2 checked; 1 trusted; 0 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(trusted.as_bytes(), b""));
        let ignored = "summary. 2 functions processed: 2 checked; 0 trusted; 1 ignored. 1 constraints solved. Finished in 1ms";
        assert!(!exact_positive_receipt(ignored.as_bytes(), b""));
        let conflicting = format!("{RECEIPT}\n{trusted}");
        assert!(!exact_positive_receipt(conflicting.as_bytes(), b""));
    }
}

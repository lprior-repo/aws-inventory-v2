use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

const FLUX_HASHES: [(&str, &str); 5] = [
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

const FUNCTION_COUNT: usize = 8;
const CONSTRAINT_COUNT: usize = 5;
const POSITIVE_SUMMARY: &str =
    "8 functions processed: 8 checked; 0 trusted; 0 ignored. 5 constraints solved.";

fn strip_ansi_sgr(text: &str) -> String {
    if !text.contains('\u{1b}') {
        return text.to_string();
    }
    text.replace("\u{1b}[1m", "").replace("\u{1b}[0m", "")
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

fn verify_flux(sysroot: &std::path::Path) -> io::Result<()> {
    for (relative, expected) in FLUX_HASHES {
        let result = Command::new("sha256sum")
            .arg(sysroot.join(relative))
            .output()?;
        if !result.status.success()
            || String::from_utf8_lossy(&result.stdout)
                .split_whitespace()
                .next()
                != Some(expected)
        {
            return Err(io::Error::other("Flux sysroot does not match checked pin"));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("specs/flux/proofair15.rs");
    let sysroot = PathBuf::from(
        env::var_os("FLUX_SYSROOT").ok_or_else(|| io::Error::other("FLUX_SYSROOT required"))?,
    );
    let rustup_home = PathBuf::from(
        env::var_os("FLUX_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("FLUX_RUSTUP_HOME required"))?,
    );
    verify_flux(&sysroot)?;
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    let output = env::temp_dir().join(format!("assessment-air15-flux-{}.rlib", std::process::id()));
    let result = Command::new(sysroot.join("bin/flux"))
        .env("FLUX_SYSROOT", &sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .env("RUSTUP_TOOLCHAIN", "nightly-2026-11-23")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=assessment_air15_flux",
            "-Adead_code",
        ])
        .arg(source)
        .args(["-o"])
        .arg(&output)
        .current_dir(&root)
        .output()?;
    let verified =
        result.status.success() && exact_positive_receipt(&result.stdout, &result.stderr);
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    let _ = fs::remove_file(output);
    if verified {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Flux did not check production HTML decisions exactly: {POSITIVE_SUMMARY}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::exact_positive_receipt;

    #[test]
    fn rejects_zero_count_receipt() {
        let valid = "summary. 8 functions processed: 8 checked; 0 trusted; 0 ignored. 5 constraints solved. Finished in 58.79ms";
        assert!(exact_positive_receipt(valid.as_bytes(), b""));
        let colored = "\u{1b}[1msummary.\u{1b}[0m 8 functions processed: 8 checked; 0 trusted; 0 ignored. 5 constraints solved. Finished in 58.79ms\u{1b}[0m";
        assert!(exact_positive_receipt(colored.as_bytes(), b""));
        let zero = "summary. 0 functions processed: 0 checked; 0 trusted; 0 ignored. 0 constraints solved. Finished in 58.79ms";
        assert!(!exact_positive_receipt(zero.as_bytes(), b""));
        let trusted = "summary. 8 functions processed: 7 checked; 1 trusted; 0 ignored. 5 constraints solved. Finished in 58.79ms";
        assert!(!exact_positive_receipt(trusted.as_bytes(), b""));
        assert!(!exact_positive_receipt(valid.as_bytes(), valid.as_bytes()));
        assert!(!exact_positive_receipt(b"", b""));
    }
}

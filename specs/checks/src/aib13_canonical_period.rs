use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

const DECISION: &str = "crates/assessment/src/finance/cur_line/decision.rs";
const VERUS_ROOT: &str = "specs/verus/proofAssessmentAib13CanonicalPeriod.rs";
const FLUX_ROOT: &str = "specs/flux/proofAssessmentAib13CanonicalPeriod.rs";
const SOURCES: [&str; 6] = [
    DECISION,
    "crates/assessment/src/prices/p01/decision.rs",
    "crates/assessment/src/prices/p01/decimal.rs",
    "crates/assessment/src/prices/p01/hourly.rs",
    VERUS_ROOT,
    FLUX_ROOT,
];
const MONTH_RETURN: &str = "    Some((year, month))\n}";
const MONTH_MUTANT: &str = "    Some((year, 13))\n}";
const PARTS_FN: &str = "pub(super) fn period_parts(bytes: &[u8]) -> Option<(u16, u8)> {";
const LENGTH_MUTANT: &str = "pub(super) fn period_parts(bytes: &[u8]) -> Option<(u16, u8)> {\n    if bytes.len() == 6 { return Some((2026, 1)); }";

fn require(condition: bool, detail: &str) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::other(detail))
    }
}

fn env_path(name: &str) -> io::Result<PathBuf> {
    PathBuf::from(env::var_os(name).ok_or_else(|| io::Error::other(format!("{name} required")))?)
        .canonicalize()
}

fn bounded(program: &Path) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.args(["--kill-after=5s", "120s"]).arg(program);
    cmd
}

fn pin_file(path: &Path, expected: &str) -> io::Result<()> {
    let result = bounded(Path::new("sha256sum"))
        .arg("--")
        .arg(path)
        .output()?;
    let actual = String::from_utf8_lossy(&result.stdout);
    if result.status.success() && actual.split_whitespace().next() == Some(expected) {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Verifier digest mismatch: {}",
            path.display()
        )))
    }
}

fn check_tools(verus_bin: &Path, flux_sysroot: &Path, flux_home: &Path) -> io::Result<()> {
    let verus_dir = verus_bin
        .parent()
        .ok_or_else(|| io::Error::other("Verus binary lacks directory"))?;
    pin_file(
        verus_bin,
        "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
    )?;
    for (path, digest) in [
        (
            "rust_verify",
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
        ),
        (
            "z3",
            "e583c4186a45e72411fa2cb2048401eed03f0f8e5f24694676a8f6271a50b765",
        ),
        (
            "libvstd.rlib",
            "bc369e1933b5c237940425889f55cd905e95a3bcdded8c0e636e2f3dc028c6fd",
        ),
        (
            "vstd.vir",
            "d2ae943275c9675de33ba59f2248748de0309ad13c6cb5c53fda51553c5881b9",
        ),
        (
            "libverus_builtin.rlib",
            "9aad910b04c23de56037d23e1f19aeff5d2fbafbe3849335f3a48a4bc6b4f1e3",
        ),
        (
            "libverus_builtin_macros.so",
            "9febc6886a6560fb711138f2db8a2a5e4cf428af8f763e4bec0727846b387e8b",
        ),
        (
            "libverus_state_machines_macros.so",
            "a1855968b0361f37ade0bf47c4eb2802616c30d4222dd20e917063a9be926232",
        ),
    ] {
        pin_file(&verus_dir.join(path), digest)?;
    }
    for (path, digest) in [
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
    ] {
        pin_file(&flux_sysroot.join(path), digest)?;
    }
    let version = bounded(Path::new("rustup"))
        .env("RUSTUP_HOME", flux_home)
        .args([
            "run",
            "nightly-2026-11-23-x86_64-unknown-linux-gnu",
            "rustc",
            "--version",
            "--verbose",
        ])
        .output()?;
    let text = receipt(&version)?;
    require(
        version.status.success()
            && text
                .lines()
                .any(|line| line == "commit-hash: 137d1d49458b73b7b85d2c1599d8730886d65e47"),
        "Flux driver nightly does not match pinned revision",
    )
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> io::Result<Self> {
        let result = Command::new("mktemp")
            .arg("-d")
            .arg(env::temp_dir().join("aib13-period-proof.XXXXXXXX"))
            .output()?;
        require(
            result.status.success(),
            "could not create isolated proof directory",
        )?;
        Ok(Self(PathBuf::from(
            String::from_utf8_lossy(&result.stdout).trim(),
        )))
    }

    fn mutant(&self, root: &Path, name: &str, from: &str, to: &str) -> io::Result<PathBuf> {
        let path = self.0.join(name);
        for source in SOURCES {
            let target = path.join(source);
            let parent = target
                .parent()
                .ok_or_else(|| io::Error::other("source lacks parent"))?;
            fs::create_dir_all(parent)?;
            if source == DECISION {
                let original = fs::read_to_string(root.join(source))?;
                require(
                    original.matches(from).count() == 1,
                    "mutation site is absent or ambiguous",
                )?;
                fs::write(target, original.replacen(from, to, 1))?;
            } else {
                fs::copy(root.join(source), target)?;
            }
        }
        Ok(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn receipt(output: &Output) -> io::Result<String> {
    io::stdout().write_all(&output.stdout)?;
    io::stderr().write_all(&output.stderr)?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .replace("\u{1b}[1m", "")
    .replace("\u{1b}[0m", ""))
}

fn exact_verus(text: &str, expected: &str) -> bool {
    let mut lines = text
        .lines()
        .filter(|line| line.trim_start().starts_with("verification results::"));
    lines.next() == Some(expected) && lines.next().is_none()
}

fn valid_milliseconds(value: &str) -> bool {
    let Some(value) = value.strip_suffix("ms") else {
        return false;
    };
    let (whole, fraction) = value
        .split_once('.')
        .map_or((value, None), |(whole, fraction)| (whole, Some(fraction)));
    !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.is_none_or(|fraction| {
            !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn exact_flux(text: &str) -> bool {
    let mut lines = text
        .lines()
        .filter(|line| line.trim_start().starts_with("summary."));
    lines.next().and_then(|line| line.split_once(" Finished in "))
        .is_some_and(|(summary, timing)| summary == "summary. 42 functions processed: 42 checked; 0 trusted; 0 ignored. 30 constraints solved." && valid_milliseconds(timing))
        && lines.next().is_none()
}

fn verus(root: &Path, binary: &Path, rustup_home: &Path) -> io::Result<Output> {
    bounded(binary)
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--cfg",
            "inventory_verus",
            "--no-cheating",
            "--num-threads",
            "2",
        ])
        .arg(root.join(VERUS_ROOT))
        .env("RUSTUP_HOME", rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(root)
        .output()
}

fn flux(root: &Path, sysroot: &Path, rustup_home: &Path, output_dir: &Path) -> io::Result<Output> {
    fs::create_dir(output_dir)?;
    let mut paths = vec![sysroot.join("bin")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    bounded(&sysroot.join("bin/flux"))
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--crate-name=canonical_period",
        ])
        .arg("--out-dir")
        .arg(output_dir)
        .arg(root.join(FLUX_ROOT))
        .env("FLUX_SYSROOT", sysroot)
        .env("RUSTUP_HOME", rustup_home)
        .env_remove("RUSTUP_TOOLCHAIN")
        .env("PATH", env::join_paths(paths).map_err(io::Error::other)?)
        .current_dir(root)
        .output()
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let verus_bin = env_path("VERUS_BIN")?;
    let verus_home = env_path("VERUS_RUSTUP_HOME")?;
    let flux_sysroot = env_path("FLUX_SYSROOT")?;
    let flux_home = env_path("FLUX_RUSTUP_HOME")?;
    check_tools(&verus_bin, &flux_sysroot, &flux_home)?;
    let temp = Temp::new()?;
    let positive = verus(&root, &verus_bin, &verus_home)?;
    let text = receipt(&positive)?;
    require(
        positive.status.success()
            && exact_verus(&text, "verification results:: 67 verified, 0 errors"),
        "canonical-period Verus positive receipt failed",
    )?;
    let positive = flux(
        &root,
        &flux_sysroot,
        &flux_home,
        &temp.0.join("positive-output"),
    )?;
    let text = receipt(&positive)?;
    require(
        positive.status.success() && exact_flux(&text),
        "canonical-period Flux positive receipt failed",
    )?;
    let month = temp.mutant(&root, "month", MONTH_RETURN, MONTH_MUTANT)?;
    let result = verus(&month, &verus_bin, &verus_home)?;
    let text = receipt(&result)?;
    require(
        result.status.code() == Some(1)
            && exact_verus(&text, "verification results:: 66 verified, 1 errors")
            && text.contains("postcondition not satisfied")
            && text.contains("period_parts_spec(bytes@)")
            && text.contains("Some((year, 13))"),
        "Verus month mutation did not fail at parser contract",
    )?;
    for (case, expected) in [
        (&month, "Some((year, 13))"),
        (
            &temp.mutant(&root, "length", PARTS_FN, LENGTH_MUTANT)?,
            "return Some((2026, 1))",
        ),
    ] {
        let result = flux(case, &flux_sysroot, &flux_home, &case.join("output"))?;
        let text = receipt(&result)?;
        require(
            result.status.code() == Some(1)
                && text.contains("error[E0999]: refinement type error")
                && text.contains("a postcondition cannot be proved")
                && text.contains(expected)
                && text.contains("error: aborting due to 1 previous error"),
            "Flux mutation did not fail at parser refinement",
        )?;
    }
    println!(
        "PASS canonical period: Verus and Flux source roots; 3 deliberate parser controls rejected."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipt_counts_fail_closed() {
        let verus = "verification results:: 67 verified, 0 errors";
        assert!(exact_verus(verus, verus));
        assert!(!exact_verus(&format!("{verus}\n{verus}"), verus));
        assert!(!exact_verus(&format!("{verus}\n {verus}"), verus));
        assert!(!exact_verus(
            "verification results:: 0 verified, 0 errors",
            verus
        ));
        let flux = "summary. 42 functions processed: 42 checked; 0 trusted; 0 ignored. 30 constraints solved. Finished in 1ms";
        assert!(exact_flux(flux));
        assert!(!exact_flux(&flux.replace("0 trusted", "1 trusted")));
        assert!(!exact_flux(
            &flux.replace("30 constraints", "0 constraints")
        ));
        assert!(!exact_flux(&format!("{flux}\n{flux}")));
        assert!(!exact_flux(&format!("{flux}\n {flux}")));
        assert!(!exact_flux(&flux.replace("1ms", "garbage")));
        assert!(!exact_flux(&flux.replace("1ms", "ms")));
        assert!(!exact_flux(&flux.replace("1ms", "1s")));
    }
}

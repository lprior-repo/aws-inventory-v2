#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#![cfg(unix)]

use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const VALID: &str = "summary. 2 functions processed: 2 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms";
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

const RUSTUP_SCRIPT: &str = "#!/bin/sh\nprintf '%s\\n' 'host: x86_64-unknown-linux-gnu' 'commit-date: 2026-11-22' 'commit-hash: 137d1d49458b73b7b85d2c1599d8730886d65e47'\n";
const FLUX_SCRIPT: &str = r#"#!/bin/sh
for last in "$@"; do :; done
if grep -q incorrect_tag_page_debit.rs "$last"; then
    printf '%s\n' 'error[E0999]: refinement type error' 'incorrect_tag_page_debit.rs' 'a postcondition cannot be proved' 'usize[remaining - 1]' >&2
    exit 1
fi
printf '%s' "$FAKE_FLUX_STDOUT"
printf '%s' "$FAKE_FLUX_STDERR" >&2
exit "${FAKE_FLUX_STATUS:-0}"
"#;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    sysroot: PathBuf,
    rustup: PathBuf,
    path: std::ffi::OsString,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let root = env::temp_dir().join(format!(
            "graph-tag-flux-integration-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root)?;
        let sysroot = root.join("sysroot");
        let rustup = root.join("rustup");
        let tools = root.join("tools");
        fs::create_dir_all(sysroot.join("bin"))?;
        fs::create_dir_all(sysroot.join("lib"))?;
        fs::create_dir_all(&rustup)?;
        fs::create_dir_all(&tools)?;
        for (path, _) in PINS {
            let path = sysroot.join(path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, b"")?;
        }
        write_script(&tools.join("sha256sum"), &sha256sum_script())?;
        write_script(&tools.join("rustup"), RUSTUP_SCRIPT)?;
        write_script(&sysroot.join("bin/flux"), FLUX_SCRIPT)?;
        let mut paths = vec![tools];
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        let path = env::join_paths(paths).map_err(io::Error::other)?;
        Ok(Self {
            root,
            sysroot,
            rustup,
            path,
        })
    }

    fn run(&self, root: &Path, stdout: &str, stderr: &str) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_graph_tag_page_budget_flux"))
            .arg(root)
            .env("FLUX_SYSROOT", &self.sysroot)
            .env("FLUX_RUSTUP_HOME", &self.rustup)
            .env("PATH", &self.path)
            .env("FAKE_FLUX_STDOUT", stdout)
            .env("FAKE_FLUX_STDERR", stderr)
            .env("FAKE_FLUX_STATUS", "0")
            .output()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_script(path: &Path, body: &str) -> io::Result<()> {
    fs::write(path, body)?;
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
}

fn sha256sum_script() -> String {
    let mut script = String::from("#!/bin/sh\ncase \"$2\" in\n");
    for (path, digest) in PINS {
        script.push_str(&format!("  *{path}) printf '%s\\n' '{digest}' ;;\n"));
    }
    script.push_str("  *) exit 1 ;;\nesac\n");
    script
}

fn assert_rejected(output: &Output) {
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Flux did not check both intended functions"),
        "{stderr}"
    );
}

#[test]
fn registered_binary_validates_synthetic_flux_streams() -> io::Result<()> {
    let fixture = Fixture::new()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let framed = format!(" \t{VALID}\r\n");
    let output = fixture.run(&root, &framed, "warning: details")?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let colored = format!(
        "\x1b[1msummary.\x1b[0m {}\x1b[0m",
        &VALID["summary. ".len()..]
    );
    let output = fixture.run(&root, "", &colored)?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let invalid = "summary. 2 functions processed: 1 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms";
    assert_rejected(&fixture.run(&root, invalid, "")?);
    let quoted = "note: expected summary. 3 functions processed: 3 checked; 0 trusted; 0 ignored. 3 constraints solved. Finished in 92.3ms";
    assert_rejected(&fixture.run(&root, VALID, quoted)?);
    let bare_conflict = "3 functions processed: 2 checked; 1 trusted; 0 ignored";
    assert_rejected(&fixture.run(&root, VALID, bare_conflict)?);
    Ok(())
}

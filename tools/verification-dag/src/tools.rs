use crate::{command, digest_file};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const FLUX_NIGHTLY: &str = "nightly-2025-11-25-x86_64-unknown-linux-gnu";
const FLUX_TARGET_LIB: &str = "lib/rustlib/x86_64-unknown-linux-gnu/lib";
const FLUX_COMPILER_FILES: &[&str] = &[
    "bin/rustc",
    "lib/librustc_driver-d012d9d43742cddd.so",
    "lib/libLLVM.so.21.1-rust-1.93.0-nightly",
];
pub const FLUX_CORE_META: &str = "libflux_core-21f472774b2fab4f.rmeta";
pub const FLUX_ATTRS: &str = "libflux_attrs.so";
const FLUX_SUPPORT: &[&str] = &[
    "flux-driver",
    FLUX_CORE_META,
    "libflux_core-21f472774b2fab4f.fluxmeta",
    FLUX_ATTRS,
];

pub struct Flux {
    pub driver: PathBuf,
    pub support: PathBuf,
    pub rust_sysroot: PathBuf,
}

pub struct Tools {
    pub jar: PathBuf,
    pub verus: PathBuf,
    pub verus_rustup: PathBuf,
    pub rustup: PathBuf,
    pub rustc: PathBuf,
    pub cargo: PathBuf,
    pub java: PathBuf,
    flux: Option<Flux>,
}

impl Tools {
    pub fn discover(
        work: &Path,
        log: &mut String,
        have_tsv: bool,
        pins: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let rustup = executable("rustup")?;
        ensure!(
            pins.get("rustup") == Some(&digest_file(&rustup)?),
            "tool pin mismatch: rustup"
        );
        let mut native = |toolchain: &str, tool: &str| -> Result<PathBuf> {
            let out = command::run(
                log,
                work,
                &rustup,
                &["which", "--toolchain", toolchain, tool],
                &[],
                10,
            )?;
            ensure!(
                out.code == 0,
                "rustup could not resolve {toolchain} {tool}: {}",
                out.text
            );
            Ok(Path::new(out.text.trim()).canonicalize()?)
        };
        Ok(Self {
            jar: configured("TLA2TOOLS_JAR")?,
            verus: configured("VERUS_BIN")?,
            verus_rustup: configured("VERUS_RUSTUP_HOME")?,
            rustup: rustup.clone(),
            rustc: native("1.100.0", "rustc")?,
            cargo: native("1.100.0", "cargo")?,
            java: executable("java")?,
            flux: have_tsv
                .then(|| discover_flux(&native(FLUX_NIGHTLY, "rustc")?))
                .transpose()?,
        })
    }

    pub fn flux(&self) -> Result<&Flux> {
        self.flux
            .as_ref()
            .context("Flux is not enabled in this slice")
    }

    pub fn attest(&self, pins: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>> {
        let bundle = self
            .verus
            .parent()
            .context("Verus executable has no parent")?;
        let native_sysroot = self
            .rustc
            .parent()
            .and_then(Path::parent)
            .context("resolving native Rust sysroot")?;
        let mut tools = BTreeMap::from([
            ("tlc.jar".to_owned(), digest_file(&self.jar)?),
            ("rustup".into(), digest_file(&self.rustup)?),
            ("rustc".into(), digest_file(&self.rustc)?),
            ("cargo".into(), digest_file(&self.cargo)?),
            ("java".into(), digest_file(&self.java)?),
            (
                "ssh-keygen".into(),
                digest_file(&crate::review::pinned_ssh_keygen(pins)?)?,
            ),
        ]);
        let verifier = self
            .verus_rustup
            .join("toolchains/1.100.1-x86_64-unknown-linux-gnu");
        tools.insert(
            "verus-rust/bin/rustc".into(),
            digest_file(&verifier.join("bin/rustc"))?,
        );
        for pattern in ["librustc_driver-*.so", "libLLVM-*.so", "libLLVM.so.*"] {
            let (name, hash) = sysroot_file_digest(&verifier, pattern)?;
            tools.insert(format!("verus-rust/lib/{name}"), hash);
        }
        tools.insert(
            "verus-rust/target-libs".into(),
            target_libs_digest(&verifier.join(FLUX_TARGET_LIB))?,
        );
        for pattern in ["librustc_driver-*.so", "libLLVM-*.so"] {
            let (name, hash) = sysroot_file_digest(native_sysroot, pattern)?;
            tools.insert(format!("native/lib/{name}"), hash);
        }
        tools.insert(
            "native/target-libs".into(),
            target_libs_digest(&native_sysroot.join(FLUX_TARGET_LIB))?,
        );
        if let Some(flux) = &self.flux {
            tools.extend(flux.attest()?);
            for name in ["fixpoint", "z3"] {
                tools.insert(name.into(), digest_file(&executable(name)?)?);
            }
        }
        for name in [
            "libverus_builtin.rlib",
            "libverus_builtin_macros.so",
            "libverus_state_machines_macros.so",
            "libvstd.rlib",
            "rust_verify",
            "vstd.vir",
            "z3",
        ] {
            tools.insert(format!("verus/{name}"), digest_file(&bundle.join(name))?);
        }
        tools.insert("verus/verus".into(), digest_file(&self.verus)?);
        ensure!(
            tools.keys().all(|key| pins.contains_key(key)),
            "unpinned tool discovered"
        );
        for (tool, expected) in pins {
            if self.flux.is_none()
                && (matches!(tool.as_str(), "fixpoint" | "z3") || tool.starts_with("flux/"))
            {
                continue;
            }
            ensure!(
                tools.get(tool) == Some(expected),
                "tool pin mismatch: {tool}"
            );
        }
        Ok(tools)
    }
}

impl Flux {
    fn attest(&self) -> Result<BTreeMap<String, String>> {
        let mut pins = FLUX_SUPPORT
            .iter()
            .map(|name| {
                Ok((
                    format!("flux/{name}"),
                    digest_file(&self.support.join(name))?,
                ))
            })
            .chain(FLUX_COMPILER_FILES.iter().map(|name| {
                Ok((
                    format!("flux/{FLUX_NIGHTLY}/{name}"),
                    digest_file(&self.rust_sysroot.join(name))?,
                ))
            }))
            .collect::<Result<BTreeMap<_, _>>>()?;
        pins.insert(
            format!("flux/{FLUX_NIGHTLY}/target-libs"),
            target_libs_digest(&self.rust_sysroot.join(FLUX_TARGET_LIB))?,
        );
        Ok(pins)
    }
}

fn sysroot_file_digest(sysroot: &Path, pattern: &str) -> Result<(String, String)> {
    let (prefix, suffix) = pattern
        .split_once('*')
        .with_context(|| format!("sysroot file pattern must contain one '*': {pattern}"))?;
    ensure!(
        !suffix.contains('*'),
        "sysroot file pattern must contain exactly one '*': {pattern}"
    );
    let dir = sysroot.join("lib");
    let mut matches = fs::read_dir(&dir)?
        .map(|entry| -> Result<Option<PathBuf>> {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            Ok(name
                .starts_with(prefix)
                .then(|| entry.path())
                .filter(|_| name.ends_with(suffix)))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten();
    let path = matches
        .next()
        .with_context(|| format!("no {pattern} under {}", dir.display()))?;
    ensure!(
        matches.next().is_none(),
        "more than one {} under {}",
        pattern,
        dir.display()
    );
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("non-UTF8 sysroot file name: {}", path.display()))?;
    Ok((name.to_owned(), digest_file(&path)?))
}

fn target_libs_digest(dir: &Path) -> Result<String> {
    let libs = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .filter(|entry| match entry {
            Ok(path) => matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("rlib" | "rmeta" | "so")
            ),
            Err(_) => true,
        })
        .map(|entry| {
            let path = entry?;
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .context("non-UTF8 Rust sysroot library name")?;
            Ok((name.to_owned(), digest_file(&path)?))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(
        !libs.is_empty(),
        "Flux Rust sysroot has no target libraries"
    );
    let manifest: String = libs
        .iter()
        .map(|(name, hash)| format!("{hash}  {name}\n"))
        .collect();
    Ok(crate::digest(manifest.as_bytes()))
}

fn discover_flux(rustc: &Path) -> Result<Flux> {
    let support = match env::var_os("FLUX_SYSROOT") {
        Some(path) => PathBuf::from(path),
        None => {
            PathBuf::from(env::var_os("HOME").context("set FLUX_SYSROOT or HOME")?).join(".flux")
        }
    }
    .canonicalize()
    .context("resolving Flux support directory")?;
    let rust_sysroot = rustc
        .parent()
        .and_then(Path::parent)
        .context("resolving Flux Rust sysroot")?
        .to_owned();
    Ok(Flux {
        driver: support.join("flux-driver"),
        support,
        rust_sysroot,
    })
}

fn configured(name: &str) -> Result<PathBuf> {
    let value = env::var_os(name).with_context(|| format!("set {name}"))?;
    Path::new(&value)
        .canonicalize()
        .with_context(|| format!("resolving {name}"))
}

fn executable(name: &str) -> Result<PathBuf> {
    let path = env::var_os("PATH").context("missing tool PATH")?;
    env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(name))
        .find(|p| p.is_file())
        .with_context(|| format!("missing {name} in absolute PATH entries"))?
        .canonicalize()
        .context("resolving executable")
}

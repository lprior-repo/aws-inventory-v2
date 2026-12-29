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
    ffi::OsString,
    fs::{self, DirBuilder},
    io,
    os::unix::{
        ffi::OsStringExt,
        fs::{DirBuilderExt, symlink},
    },
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const INPUTS: &str = "crates/catalog-tool/src/catalog_inputs.txt";
const REPORT: &str = "catalog/aws-relations.report";
const REMOVED: &str = "catalog/aws-operations.toml";
const EDITED: &str = "catalog/aws-service-regions.report";
const GENERATED: &[u8] = b"new compiler output\n";
const EDIT: &[u8] = b"local edit\n";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> io::Result<Self> {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "inventory-catalog-history-{}-{id}",
            std::process::id()
        ));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn require(condition: bool, message: impl Into<String>) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::other(message.into()))
    }
}

fn git_dir(root: &Path) -> io::Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()?;
    require(output.status.success(), format!("{output:?}"))?;
    let mut bytes = output.stdout;
    require(bytes.pop() == Some(b'\n'), "Git directory lacks newline")?;
    let path = PathBuf::from(OsString::from_vec(bytes));
    require(path.is_absolute(), "Git directory is not absolute")?;
    Ok(path)
}

fn prepare(work: &Path, git: &Path) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_prepare-catalog-inputs"))
        .current_dir(work)
        .env("GIT_DIR", git)
        .env("GIT_WORK_TREE", work)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
}

fn verify(work: &Path, git: &Path, count: usize) -> io::Result<()> {
    let output = prepare(work, git)?;
    let suffix = format!(", restored {count} files");
    require(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| line.starts_with("Verified catalog tree ") && line.ends_with(&suffix)),
        format!("{output:?}"),
    )
}

fn reject(work: &Path, git: &Path, diagnostic: &str) -> io::Result<()> {
    let output = prepare(work, git)?;
    let expected = format!("prepare-catalog-inputs: {diagnostic}");
    require(
        output.status.code() == Some(1)
            && String::from_utf8_lossy(&output.stderr)
                .lines()
                .any(|line| line == expected),
        format!("Expected {expected:?}; {output:?}"),
    )
}

fn absent(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(io::Error::other(format!("Unexpected {}", path.display()))),
    }
}

#[test]
#[ignore = "requires the archived tree, hydrated catalog and pinned Git LFS inputs"]
fn historical_checkout() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("Missing repository root"))?;
    let git = git_dir(root)?;
    let fixture = Fixture::new()?;
    let work = &fixture.0;
    let manifest = work.join(INPUTS);
    fs::create_dir_all(
        manifest
            .parent()
            .ok_or_else(|| io::Error::other("Missing manifest parent"))?,
    )?;
    fs::copy(root.join(INPUTS), &manifest)?;
    let inputs = fs::read_to_string(manifest)?;
    require(inputs.lines().count() == 24, "Expected 24 reviewed inputs")?;

    let report = work.join(REPORT);
    verify(work, &git, 24)?;
    absent(&report)?;
    for path in inputs.lines() {
        let restored = work.join(path);
        require(
            fs::symlink_metadata(&restored)?.is_file()
                && fs::read(&restored)? == fs::read(root.join(path))?,
            format!("Restored bytes differ for {path}"),
        )?;
    }

    fs::write(&report, GENERATED)?;
    verify(work, &git, 0)?;
    require(fs::read(&report)? == GENERATED, "Generated report changed")?;
    fs::remove_file(&report)?;
    let link_target = work.join("generated");
    fs::write(&link_target, GENERATED)?;
    symlink("../generated", &report)?;
    reject(work, &git, &format!("Refusing symlink at {REPORT}"))?;
    require(
        fs::read_link(&report)? == Path::new("../generated") && fs::read(link_target)? == GENERATED,
        "Rejected symlink or target changed",
    )?;
    fs::remove_file(&report)?;

    fs::remove_file(work.join(REMOVED))?;
    fs::write(work.join(EDITED), EDIT)?;
    reject(
        work,
        &git,
        &format!("{EDITED}: Local source differs from reviewed input at {EDITED}"),
    )?;
    require(fs::read(work.join(EDITED))? == EDIT, "Local edit changed")?;
    absent(&report)?;
    absent(&work.join(REMOVED))
}

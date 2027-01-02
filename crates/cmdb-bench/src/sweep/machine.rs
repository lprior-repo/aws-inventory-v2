use crate::error::{BenchResult, text};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};
pub(crate) fn headers(workspace: &Path) -> Vec<(String, String)> {
    let read = |path| match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => "unavailable".into(),
    };
    let cpu = read("/proc/cpuinfo");
    let memory = read("/proc/meminfo");
    let model = cpu
        .lines()
        .find_map(|line| {
            line.split_once(':')
                .filter(|(key, _)| key.trim() == "model name")
                .map(|(_, value)| value.trim())
        })
        .map_or("unavailable", |value| value);
    let inner_memory = memory
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .map_or("unavailable", str::trim);
    let cores = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let (commit, commit_state) = revision(workspace);
    vec![
        ("machine".into(), model.into()),
        ("cores".into(), cores.to_string()),
        ("memory".into(), inner_memory.into()),
        (
            "os".into(),
            format!(
                "{} {}",
                read("/proc/sys/kernel/ostype").trim(),
                read("/proc/sys/kernel/osrelease").trim()
            ),
        ),
        ("commit".into(), commit),
        ("commit_state".into(), commit_state),
        (
            "shared_machine".into(),
            "collector, emulator, graph and PostgreSQL share this host".into(),
        ),
    ]
}
#[cfg(test)]
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}
pub(crate) fn sha256_file(path: &Path) -> BenchResult<String> {
    let mut file = std::fs::File::open(path).map_err(text)?;
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 8_192];
    while let Some(count) = read_chunk(&mut file, &mut buffer)? {
        let bytes = buffer.get(..count).ok_or("binary read exceeded buffer")?;
        hash.update(bytes);
    }
    Ok(base16ct::lower::encode_string(&hash.finalize()))
}

fn read_chunk(file: &mut std::fs::File, buffer: &mut [u8; 8_192]) -> BenchResult<Option<usize>> {
    let count = file.read(buffer).map_err(text)?;
    Ok((count != 0).then_some(count))
}

fn revision(workspace: &Path) -> (String, String) {
    let git = |arguments: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(workspace)
            .args(arguments)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
    };
    let Some(commit) =
        git(&["rev-parse", "--verify", "HEAD^{commit}"]).filter(|text| !text.trim().is_empty())
    else {
        return ("unavailable".into(), "unavailable".into());
    };
    let state =
        git(&["status", "--porcelain", "--untracked-files=normal"]).map_or("unavailable", |text| {
            if text.is_empty() { "clean" } else { "dirty" }
        });
    (commit.trim().to_owned(), state.into())
}
#[cfg(test)]
mod tests {
    #[test]
    fn digest_is_standard_sha256() {
        assert_eq!(
            super::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn binary_digest_streams_the_exact_file_bytes() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("collector");
        std::fs::write(&path, b"abc")?;
        assert_eq!(
            super::sha256_file(&path)?,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        Ok(())
    }
    #[test]
    fn worktree_without_a_commit_cannot_report_clean() -> Result<(), Box<dyn std::error::Error>> {
        let work = tempfile::tempdir()?;
        assert_eq!(
            super::revision(work.path()),
            ("unavailable".into(), "unavailable".into())
        );
        git(work.path(), &["init"])?;
        assert_eq!(
            super::revision(work.path()),
            ("unavailable".into(), "unavailable".into())
        );
        Ok(())
    }

    #[test]
    fn untracked_changes_are_reported_despite_git_configuration()
    -> Result<(), Box<dyn std::error::Error>> {
        let work = tempfile::tempdir()?;
        git(work.path(), &["init"])?;
        git(
            work.path(),
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.hooksPath=/dev/null",
                "commit",
                "--allow-empty",
                "-m",
                "fixture",
            ],
        )?;
        git(work.path(), &["config", "status.showUntrackedFiles", "no"])?;
        let (commit, state) = super::revision(work.path());
        assert_ne!(commit, "unavailable");
        assert_eq!(state, "clean");
        std::fs::write(work.path().join("source.rs"), "untracked")?;
        assert_eq!(super::revision(work.path()), (commit, "dirty".into()));
        Ok(())
    }

    fn git(path: &std::path::Path, args: &[&str]) -> std::io::Result<()> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()?;
        if output.status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ))
        }
    }
}

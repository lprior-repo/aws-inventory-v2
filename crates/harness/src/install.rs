use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::HarnessError;
use sha2::{Digest, Sha256};

#[cfg(target_os = "linux")]
pub mod graph;
mod graph_jobs;
#[cfg(not(target_os = "linux"))]
pub mod graph {
    pub use super::graph_jobs::{DEFAULT_JOBS, valid_jobs};
    use super::{HarnessError, Path, Platform, Value};

    pub fn install(_destination: &Path, _jobs: usize) -> Result<Value, HarnessError> {
        Err(Platform::current()?.unsupported("FalkorDB module"))
    }

    #[test]
    fn an_unsupported_install_never_creates_the_destination() -> Result<(), HarnessError> {
        let root = tempfile::tempdir()?;
        let destination = root.path().join("graph");
        let result = install(&destination, DEFAULT_JOBS);
        assert!(matches!(result, Err(HarnessError::Invalid(_))));
        assert!(!destination.exists());
        Ok(())
    }
}
mod metadata;
mod platform;
mod signature;

use metadata::Metadata;
use platform::Platform;

pub use signature::signed_by;

fn ensure_destination(destination: &Path) -> Result<PathBuf, HarnessError> {
    std::fs::canonicalize(destination)
        .or_else(|_| {
            std::fs::create_dir_all(destination)?;
            std::fs::canonicalize(destination)
        })
        .map_err(HarnessError::Io)
}

pub fn install(root: &Path, requested_destination: &Path) -> Result<Value, HarnessError> {
    let platform = Platform::current()?;
    let metadata = Metadata::read(&root.join("crates/harness/assets/upstream.toml"), platform)?;
    let destination = ensure_destination(requested_destination)?;
    let source = checkout(&metadata, &destination)?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let stage = builder.tempdir_in(&destination)?;
    let package = download(&metadata, stage.path())?;
    signature::verify_signature(&metadata, stage.path(), &package)?;
    let staged = stage.path().join("unpacked");
    extract(&package, &staged)?;
    let unpacked = destination.join("unpacked");
    std::fs::rename(&staged, &unpacked)?;
    let binary = unpacked.join("opt/aws-emulator/bin/aws-emulator");
    run(&[path_text(&binary)?, "--version".to_owned()])?;
    Ok(json!({
        "source": path_text(&source)?,
        "binary": path_text(&binary)?,
        "verified_sha256": metadata.package_sha256,
    }))
}

fn clone_source(metadata: &Metadata, source: &Path) -> Result<(), HarnessError> {
    run(&[
        "git".to_owned(),
        "clone".to_owned(),
        "--".to_owned(),
        metadata.repository.clone(),
        path_text(source)?,
    ])?;
    run(&[
        "git".to_owned(),
        "-C".to_owned(),
        path_text(source)?,
        "checkout".to_owned(),
        "--detach".to_owned(),
        metadata.commit.clone(),
    ])
}

fn checkout(metadata: &Metadata, destination: &Path) -> Result<PathBuf, HarnessError> {
    let source = destination.join("aws-emulator");
    match source.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(HarnessError::invalid("source must be a directory")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => clone_source(metadata, &source)?,
        Err(e) => return Err(e.into()),
    }
    let actual = output(&["git", "-C", &path_text(&source)?, "rev-parse", "HEAD"])?;
    let shallow = output(&[
        "git",
        "-C",
        &path_text(&source)?,
        "rev-parse",
        "--is-shallow-repository",
    ])?;
    if actual != metadata.commit || shallow != "false" {
        return Err(HarnessError::invalid(
            "Existing source does not match the pinned full clone; choose a new destination.",
        ));
    }
    Ok(source)
}

fn download(metadata: &Metadata, destination: &Path) -> Result<PathBuf, HarnessError> {
    let package = destination.join(metadata.package_file);
    let digest = fetch(&metadata.package_url, &package, 1 << 30)?;
    if digest != metadata.package_sha256 {
        return Err(HarnessError::invalid(
            "AWS Emulator package checksum mismatch",
        ));
    }
    fetch(
        &format!("{}.sig", metadata.package_url),
        &metadata.signature_file(destination),
        1 << 20,
    )?;
    fetch(
        &metadata.signing_key_url,
        &destination.join("aws-publishing.asc"),
        1 << 20,
    )?;
    Ok(package)
}

fn extract_dpkg(package: &Path, destination: &Path) -> Result<(), HarnessError> {
    run(&[
        "dpkg-deb".to_owned(),
        "--extract".to_owned(),
        path_text(package)?,
        path_text(destination)?,
    ])
}

fn tar_payload(package: &Path, payload: &Path) -> Result<(), HarnessError> {
    let output = std::fs::File::create_new(payload)?;
    let status = Command::new("bsdtar")
        .args(["-xOf", &path_text(package)?, "data.tar.xz"])
        .stdout(output)
        .status()?;
    if !status.success() {
        return Err(HarnessError::invalid(
            "bsdtar could not read the package payload",
        ));
    }
    Ok(())
}

fn extract(package: &Path, destination: &Path) -> Result<(), HarnessError> {
    if which("dpkg-deb") {
        return extract_dpkg(package, destination);
    }
    if !which("bsdtar") {
        return Err(HarnessError::invalid(
            "Install dpkg-deb or bsdtar to extract the verified emulator package",
        ));
    }
    std::fs::create_dir_all(destination)?;
    let payload = destination
        .parent()
        .unwrap_or(destination)
        .join("data.tar.xz");
    tar_payload(package, &payload)?;
    let extracted = run(&[
        "bsdtar".to_owned(),
        "--no-same-owner".to_owned(),
        "--no-same-permissions".to_owned(),
        "-xf".to_owned(),
        path_text(&payload)?,
        "-C".to_owned(),
        path_text(destination)?,
    ]);
    if let Err(e) = std::fs::remove_file(&payload)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("warning: cleanup remove_file failed: {e:?}");
    }
    extracted
}

fn curl_command(url: &str, limit: u64) -> Command {
    let mut command = Command::new("curl");
    #[cfg(test)]
    let proto = if url.starts_with("file://") {
        "=file"
    } else {
        "=https"
    };
    #[cfg(not(test))]
    let proto = "=https";
    command
        .args([
            "-q",
            "--globoff",
            "--proto",
            proto,
            "--proto-redir",
            "=https",
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--max-time",
            "300",
            "--max-filesize",
        ])
        .arg(limit.to_string())
        .arg("--url")
        .arg(url);
    command
}

fn fetch(url: &str, path: &Path, limit: u64) -> Result<String, HarnessError> {
    use std::io::{Read, Write};
    let mut file = std::fs::File::create_new(path)?;
    let mut command = curl_command(url, limit);

    for name in [
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "CURL_CA_BUNDLE",
        "AWS_CA_BUNDLE",
    ] {
        command.env_remove(name);
    }
    let mut child = command.stdout(std::process::Stdio::piped()).spawn()?;
    let result = (|| -> Result<String, HarnessError> {
        let mut input = child
            .stdout
            .take()
            .ok_or_else(|| HarnessError::invalid("missing download pipe"))?
            .take(limit.saturating_add(1));
        let mut digest = Sha256::new();
        let mut buffer = [0_u8; 16384];
        for _ in 0..=limit {
            let count = input.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            if input.limit() == 0 {
                return Err(HarnessError::invalid("download exceeds byte limit"));
            }
            let block = buffer
                .get(..count)
                .ok_or_else(|| HarnessError::invalid("download size"))?;
            file.write_all(block)?;
            digest.update(block);
        }
        file.sync_all()?;
        Ok(hex::encode(digest.finalize()))
    })();
    if result.is_err() {
        let _stopped = child.kill();
    }
    let status = child.wait()?;
    let hash = result?;
    if !status.success() {
        return Err(HarnessError::invalid(format!("curl failed with {status}")));
    }
    Ok(hash)
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                use std::os::unix::fs::PermissionsExt;
                dir.join(program)
                    .metadata()
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })
        })
        .unwrap_or(false)
}

fn run(arguments: &[String]) -> Result<(), HarnessError> {
    let (program, rest) = arguments
        .split_first()
        .ok_or_else(|| HarnessError::invalid("empty command"))?;
    let status = Command::new(program).args(rest).status()?;
    if !status.success() {
        return Err(HarnessError::invalid(format!("{program} failed")));
    }
    Ok(())
}

fn run_capture(arguments: &[String]) -> Result<Vec<u8>, HarnessError> {
    let (program, rest) = arguments
        .split_first()
        .ok_or_else(|| HarnessError::invalid("empty command"))?;
    let output = Command::new(program).args(rest).output()?;
    if !output.status.success() {
        return Err(HarnessError::invalid(format!("{program} failed")));
    }
    Ok(output.stdout)
}

fn output(arguments: &[&str]) -> Result<String, HarnessError> {
    output_owned(
        &arguments
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>(),
    )
}

fn output_owned(arguments: &[String]) -> Result<String, HarnessError> {
    Ok(String::from_utf8_lossy(&run_capture(arguments)?)
        .trim()
        .to_owned())
}

fn path_text(path: &Path) -> Result<String, HarnessError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| HarnessError::invalid("path is not valid UTF-8"))
}

#[cfg(test)]
mod fetch_tests {
    use super::*;

    fn local_source(
        dir: &std::path::Path,
        name: &str,
        body: &[u8],
    ) -> Result<String, HarnessError> {
        let source = dir.join(name);
        std::fs::write(&source, body)?;
        Ok(format!("file://{}", source.display()))
    }

    fn sha256_hex(body: &[u8]) -> String {
        let mut digest = Sha256::new();
        digest.update(body);
        hex::encode(digest.finalize())
    }

    #[test]
    fn fetch_body_larger_than_limit_is_refused_by_curl_size_limit() -> Result<(), HarnessError> {
        let root = tempfile::tempdir()?;
        let url = local_source(root.path(), "body", b"0123456789")?;
        let destination = root.path().join("downloaded");
        let result = fetch(&url, &destination, 4);
        assert!(
            matches!(result, Err(HarnessError::Invalid(message)) if message == "curl failed with exit status: 63")
        );
        Ok(())
    }

    #[test]
    fn fetch_body_at_limit_returns_digest_and_contents() -> Result<(), HarnessError> {
        let root = tempfile::tempdir()?;
        let body = b"0123456789";
        let url = local_source(root.path(), "body", body)?;
        let destination = root.path().join("downloaded");
        let digest = fetch(&url, &destination, body.len() as u64)?;
        assert_eq!(digest, sha256_hex(body));
        assert_eq!(std::fs::read(&destination)?, body);
        Ok(())
    }

    #[test]
    fn fetch_body_under_limit_returns_digest_and_contents() -> Result<(), HarnessError> {
        let root = tempfile::tempdir()?;
        let body = b"hello";
        let url = local_source(root.path(), "body", body)?;
        let destination = root.path().join("downloaded");
        let digest = fetch(&url, &destination, 64)?;
        assert_eq!(digest, sha256_hex(body));
        assert_eq!(std::fs::read(&destination)?, body);
        Ok(())
    }
}

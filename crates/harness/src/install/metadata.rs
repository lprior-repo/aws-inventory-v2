use std::path::{Path, PathBuf};

use super::platform::Platform;
use crate::HarnessError;

const LINUX_AARCH64_PACKAGE_URL: &str = "https://downloads.aws.com/aws-emulator/packages/aws-emulator/LTS/aws-emulator_1.0.348-1_arm64.deb";
const LINUX_AARCH64_PACKAGE_SHA256: &str =
    "895490c425be74a6c1d449e7b89f4fccda16aa06833f61d3aa3e142ee1cbff15";

pub(super) struct Metadata {
    pub(super) repository: String,
    pub(super) commit: String,
    pub(super) package_url: String,
    pub(super) package_sha256: String,
    pub(super) package_file: &'static str,
    pub(super) signing_key_url: String,
    pub(super) signing_fingerprint: String,
}

impl Metadata {
    pub(super) fn read(path: &Path, platform: Platform) -> Result<Self, HarnessError> {
        let raw = std::fs::read_to_string(path)?;
        let document: toml::Table = toml::from_str(&raw)
            .map_err(|error| HarnessError::invalid(format!("upstream.toml: {error}")))?;
        let text = |key: &str| -> Result<String, HarnessError> {
            document
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| HarnessError::invalid(format!("upstream.toml lacks {key}")))
        };
        let (package_url, package_sha256, package_file) = match platform {
            Platform::LinuxX86_64 => (
                text("package_url")?,
                text("package_sha256")?,
                "aws-emulator_amd64.deb",
            ),
            Platform::LinuxAarch64 => (
                LINUX_AARCH64_PACKAGE_URL.to_owned(),
                LINUX_AARCH64_PACKAGE_SHA256.to_owned(),
                "aws-emulator_arm64.deb",
            ),
            Platform::MacosAarch64 => return Err(platform.unsupported("AWS Emulator")),
        };
        Ok(Self {
            repository: text("repository")?,
            commit: text("commit")?,
            package_url,
            package_sha256,
            package_file,
            signing_key_url: text("package_signing_key_url")?,
            signing_fingerprint: text("package_signing_key_fingerprint")?,
        })
    }

    pub(super) fn signature_file(&self, destination: &Path) -> PathBuf {
        destination.join(format!("{}.sig", self.package_file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_pins_are_rejected_before_any_installation()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("upstream.toml");
        std::fs::write(&path, "repository = 'local'\ncommit = 'test'\n")?;
        for (platform, reason) in [
            (Platform::LinuxX86_64, "upstream.toml lacks package_url"),
            (
                Platform::LinuxAarch64,
                "upstream.toml lacks package_signing_key_url",
            ),
            (
                Platform::MacosAarch64,
                "AWS Emulator has no pinned artifact for macos/aarch64",
            ),
        ] {
            let error = Metadata::read(&path, platform)
                .err()
                .ok_or("unexpected valid metadata")?;
            assert!(error.to_string().contains(reason), "{error}");
        }
        Ok(())
    }
}

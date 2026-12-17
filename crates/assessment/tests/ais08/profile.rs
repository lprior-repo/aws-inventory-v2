use inventory_assessment::snapshot::s01::{SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s07::{FrameValidationError, read_section};
use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn typed_sections_cannot_be_declared_optional_to_enable_a_later_downgrade() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("inventory.snapshot");
    let (mut baseline, length) = super::restart::typed_fixture(200, [0x43; 32])?;
    let mut header = minicbor::Decoder::new(&baseline);
    header.array()?;
    header.u8()?;
    assert_eq!(header.u8()?, 0x3f);
    let end = header.position();
    let bitmap = baseline
        .get_mut(..end)
        .and_then(|bytes| bytes.last_mut())
        .ok_or("missing bitmap")?;
    *bitmap = 1;
    let decoded = SectionDirectory::decode(&baseline[..length], u64::try_from(baseline.len())?)?;
    assert_eq!(decoded.required_bitmap(), 1);
    assert_eq!(decoded.frames().len(), 6);
    assert!(matches!(
        publish_snapshot(&path, &baseline, length),
        Err(PublishError::Invalid(FrameValidationError::MissingRequired))
    ));
    assert!(!path.try_exists()?);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn contending_publisher_fails_before_staging_then_rechecks_the_upgraded_baseline() -> TestResult {
    use std::process::Command;
    const CHILD: &str = "AIS08_CONTENDING_DIRECTORY";
    if let Some(path) = std::env::var_os(CHILD) {
        let destination = std::path::Path::new(&path).join("inventory.snapshot");
        let (weak, length) = super::snapshot(b"weak", b"records")?;
        assert!(matches!(
            publish_snapshot(&destination, &weak, length),
            Err(PublishError::BeforeRename(error)) if error.kind() == std::io::ErrorKind::WouldBlock
        ));
        return Ok(());
    }
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let (weak, length) = super::snapshot(b"weak", b"records")?;
    let (strong, strong_length) = super::restart::typed_fixture(200, [0x43; 32])?;
    let lock = fs::File::open(directory.path())?;
    lock.try_lock()?;
    let result = Command::new("timeout")
        .arg("10s")
        .arg(std::env::current_exe()?)
        .args(["--exact", "profile::contending_publisher_fails_before_staging_then_rechecks_the_upgraded_baseline"])
        .env(CHILD, directory.path())
        .output()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
    assert_eq!(fs::read_dir(directory.path())?.count(), 0);
    drop(lock);
    publish_snapshot(&destination, &strong, strong_length)?;
    assert!(matches!(
        publish_snapshot(&destination, &weak, length),
        Err(PublishError::Invalid(FrameValidationError::MissingRequired))
    ));
    assert_eq!(fs::read(&destination)?, strong);
    Ok(())
}

#[test]
fn writable_baselines_are_rejected_unchanged_and_retry_after_restriction() -> TestResult {
    let (baseline, baseline_length) = super::restart::typed_fixture(200, [0x43; 32])?;
    let baseline_profile = SectionDirectory::decode(
        &baseline[..baseline_length],
        u64::try_from(baseline.len())?,
    )?
    .required_bitmap();
    let (replacement, replacement_length) =
        super::restart::typed_fixture(300, [0x56; 32])?;

    for (unsafe_mode, retry_mode) in [(0o666, 0o644), (0o620, 0o600)] {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("inventory.snapshot");
        publish_snapshot(&destination, &baseline, baseline_length)?;
        fs::set_permissions(&destination, fs::Permissions::from_mode(unsafe_mode))?;

        assert!(matches!(
            publish_snapshot(&destination, &replacement, replacement_length),
            Err(PublishError::BeforeRename(error))
                if error.kind() == std::io::ErrorKind::PermissionDenied
        ));
        let unchanged = fs::read(&destination)?;
        assert_eq!(unchanged, baseline);
        assert_eq!(
            SectionDirectory::decode(
                &unchanged[..baseline_length],
                u64::try_from(unchanged.len())?,
            )?
            .required_bitmap(),
            baseline_profile
        );
        super::restart::verify_restart(&unchanged, baseline_length, &[0x43; 32], 200)?;

        fs::set_permissions(&destination, fs::Permissions::from_mode(retry_mode))?;
        publish_snapshot(&destination, &replacement, replacement_length)?;
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, replacement);
        super::restart::verify_restart(&reopened, replacement_length, &[0x56; 32], 300)?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    }
    Ok(())
}

#[test]
fn group_readable_and_private_baselines_accept_replacement() -> TestResult {
    let (baseline, baseline_length) = super::restart::typed_fixture(200, [0x43; 32])?;
    let (replacement, replacement_length) =
        super::restart::typed_fixture(300, [0x56; 32])?;

    for mode in [0o644, 0o600] {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("inventory.snapshot");
        publish_snapshot(&destination, &baseline, baseline_length)?;
        fs::set_permissions(&destination, fs::Permissions::from_mode(mode))?;

        publish_snapshot(&destination, &replacement, replacement_length)?;
        let reopened = fs::read(&destination)?;
        assert_eq!(reopened, replacement);
        super::restart::verify_restart(&reopened, replacement_length, &[0x56; 32], 300)?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    }
    Ok(())
}

#[test]
fn records_only_replacement_cannot_downgrade_typed_baseline() -> TestResult {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join("inventory.snapshot");
    let digest = [0x43; 32];
    let (baseline, baseline_directory_length) = super::restart::typed_fixture(200, digest)?;

    publish_snapshot(&destination, &baseline, baseline_directory_length)?;
    let baseline_reopened = fs::read(&destination)?;
    assert_eq!(baseline_reopened, baseline);
    super::restart::verify_restart(&baseline_reopened, baseline_directory_length, &digest, 200)?;

    let (replacement, replacement_directory_length) =
        super::snapshot(b"replacement identity", b"replacement records")?;
    read_section(
        &replacement,
        replacement_directory_length,
        SectionKind::Identity,
    )?;
    read_section(
        &replacement,
        replacement_directory_length,
        SectionKind::Records,
    )?;

    assert!(matches!(
        publish_snapshot(&destination, &replacement, replacement_directory_length),
        Err(PublishError::Invalid(FrameValidationError::MissingRequired))
    ));

    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, baseline);
    super::restart::verify_restart(&reopened, baseline_directory_length, &digest, 200)
}

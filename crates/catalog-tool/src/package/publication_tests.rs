use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;

#[cfg(not(target_os = "macos"))]
use std::os::unix::ffi::OsStringExt;

use super::package;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn expected_manifest() -> String {
    format!("{}  a.txt\n", super::sha256_hex(b"precious\n"))
}

fn entries(path: &std::path::Path) -> std::io::Result<usize> {
    Ok(fs::read_dir(path)?
        .collect::<std::io::Result<Vec<_>>>()?
        .len())
}

#[test]
fn given_manifest_symlink_when_packaged_then_source_bytes_are_preserved() -> TestResult {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir(&root)?;
    let source = root.join("a.txt");
    let manifest = root.join("MANIFEST.sha256");
    fs::write(&source, b"precious\n")?;
    std::os::unix::fs::symlink(&source, &manifest)?;

    let receipt = package(&root, &fixture.path().join("out.zip"))?;

    assert_eq!(fs::read(&source)?, b"precious\n");
    assert!(fs::symlink_metadata(&manifest)?.file_type().is_file());
    assert_eq!(fs::read_to_string(manifest)?, expected_manifest());
    assert_eq!(receipt.files, 2);
    Ok(())
}

#[test]
fn given_manifest_hard_link_when_packaged_then_source_bytes_are_preserved() -> TestResult {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir(&root)?;
    let source = root.join("a.txt");
    let manifest = root.join("MANIFEST.sha256");
    fs::write(&source, b"precious\n")?;
    fs::hard_link(&source, &manifest)?;

    let receipt = package(&root, &fixture.path().join("out.zip"))?;

    assert_eq!(fs::read(&source)?, b"precious\n");
    assert_eq!(fs::read_to_string(manifest)?, expected_manifest());
    assert_eq!(receipt.files, 2);
    Ok(())
}

#[test]
fn given_current_umask_when_packaged_then_outputs_match_file_create_mode() -> TestResult {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir(&root)?;
    let reference = File::create(fixture.path().join("reference"))?;
    let expected = reference.metadata()?.permissions().mode();
    let destination = fixture.path().join("out.zip");

    package(&root, &destination)?;

    assert_eq!(fs::metadata(destination)?.permissions().mode(), expected);
    assert_eq!(
        fs::metadata(root.join("MANIFEST.sha256"))?
            .permissions()
            .mode(),
        expected
    );
    Ok(())
}

#[test]
#[cfg(not(target_os = "macos"))]
fn given_non_utf8_destination_when_receipt_fails_then_sentinel_is_preserved() -> TestResult {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir(&root)?;
    let destination = fixture
        .path()
        .join(std::ffi::OsString::from_vec(vec![0xff]));
    fs::write(&destination, b"sentinel\n")?;
    let before = entries(fixture.path())?;

    let error = package(&root, &destination)
        .err()
        .ok_or("invalid receipt accepted")?;

    assert_eq!(error.to_string(), "packaged path is not valid UTF-8");
    assert_eq!(fs::read(destination)?, b"sentinel\n");
    assert_eq!(entries(fixture.path())?, before);
    Ok(())
}

#[test]
#[cfg(not(target_os = "macos"))]
fn given_non_utf8_file_name_when_packaged_then_path_error_names_the_component() -> TestResult {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("source");
    fs::create_dir(&root)?;
    fs::write(root.join("a.txt"), b"precious\n")?;
    let bad_name =
        std::ffi::OsString::from_vec(vec![b'b', b'a', b'd', 0xff, b'.', b't', b'x', b't']);
    fs::write(root.join(&bad_name), b"payload\n")?;
    let destination = fixture.path().join("out.zip");

    let error = package(&root, &destination)
        .err()
        .ok_or("non-UTF-8 file name accepted")?;

    let io_error = error
        .downcast_ref::<std::io::Error>()
        .ok_or("package failure was not an io error")?;
    assert_eq!(io_error.kind(), std::io::ErrorKind::InvalidData);
    assert!(io_error.to_string().contains("not valid UTF-8"));
    assert!(!root.join("MANIFEST.sha256").exists());
    assert!(!destination.exists());
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn given_non_utf8_destination_when_receipt_fails_then_sentinel_is_preserved() -> TestResult {
    use std::os::unix::ffi::OsStringExt;

    let fixture = tempfile::tempdir()?;
    let destination = fixture.path().join("out.zip");
    fs::write(&destination, b"sentinel\n")?;
    let invalid_path = std::path::PathBuf::from(std::ffi::OsString::from_vec(vec![0xff]));
    let result: Result<String, Box<dyn std::error::Error>> =
        super::atomic_write(&destination, |_file| super::receipt_path(&invalid_path));

    let error = result.err().ok_or("invalid receipt accepted")?;
    assert_eq!(error.to_string(), "packaged path is not valid UTF-8");
    assert_eq!(fs::read(destination)?, b"sentinel\n");
    assert_eq!(entries(fixture.path())?, 1);
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn given_non_utf8_path_component_when_converted_then_path_error_names_the_component() -> TestResult
{
    use std::os::unix::ffi::OsStrExt;

    let path = std::path::Path::new(std::ffi::OsStr::from_bytes(b"bad\xff.txt"));
    let error = super::selection::slash_path(path)
        .err()
        .ok_or("invalid path accepted")?;

    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(
        error
            .to_string()
            .contains("package path component is not valid UTF-8")
    );
    let component = path
        .file_name()
        .ok_or("invalid path component missing")?
        .to_string_lossy();
    assert!(error.to_string().contains(component.as_ref()));
    Ok(())
}

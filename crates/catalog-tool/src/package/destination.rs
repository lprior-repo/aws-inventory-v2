use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

const HASH_BUFFER_BYTES: usize = 8192;
const LOCK_RETRIES: usize = 50;
const LOCK_RETRY_DELAY: Duration = Duration::from_millis(20);

pub struct Publication {
    sampled: Option<[u8; 32]>,
    #[expect(dead_code, reason = "held for Drop to release the destination lock")]
    lock: LockFile,
    temporary: tempfile::NamedTempFile,
}

pub fn atomic_write<T, E: From<io::Error>>(
    destination: &Path,
    write: impl FnOnce(&mut File) -> Result<T, E>,
) -> Result<T, E> {
    let mut publication = begin_publish(destination).map_err(E::from)?;
    let value = publication.stage(write)?;
    publication.commit(destination).map_err(E::from)?;
    Ok(value)
}

pub fn begin_publish(destination: &Path) -> io::Result<Publication> {
    let absolute = std::path::absolute(destination)?;
    let parent = absolute
        .parent()
        .ok_or_else(|| io::Error::other("missing output parent"))?;
    fs::create_dir_all(parent)?;
    let sampled = sample(&absolute)?;
    let lock = acquire_lock(&absolute)?;
    let temporary = temporary_file(parent)?;
    Ok(Publication {
        sampled,
        lock,
        temporary,
    })
}

impl Publication {
    pub fn stage<T, E: From<io::Error>>(
        &mut self,
        write: impl FnOnce(&mut File) -> Result<T, E>,
    ) -> Result<T, E> {
        let value = write(self.temporary.as_file_mut())?;
        self.temporary.as_file_mut().flush()?;
        Ok(value)
    }

    pub fn commit(self, destination: &Path) -> io::Result<()> {
        let absolute = std::path::absolute(destination)?;
        if sample(&absolute)? != self.sampled {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "destination changed since publication sampling",
            ));
        }
        self.temporary
            .persist(&absolute)
            .map_err(|error| error.error)?;
        Ok(())
    }
}

struct LockFile(PathBuf);

impl Drop for LockFile {
    fn drop(&mut self) {
        match fs::remove_file(&self.0) {
            Ok(()) | Err(_) => {}
        }
    }
}

fn acquire_lock(absolute: &Path) -> io::Result<LockFile> {
    let path = publication_lock(absolute);
    for _ in 0..LOCK_RETRIES {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(LockFile(path)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                std::thread::sleep(LOCK_RETRY_DELAY);
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("publication lock {} remained held", path.display()),
    ))
}

fn publication_lock(absolute: &Path) -> PathBuf {
    let mut lock = absolute.as_os_str().to_os_string();
    lock.push(".publish.lock");
    PathBuf::from(lock)
}

fn sample(path: &Path) -> io::Result<Option<[u8; 32]>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut digest = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    while let Some(result) = sample_next(&mut file, &mut buffer, &mut digest) {
        result?;
    }
    Ok(Some(digest.finalize().into()))
}

fn sample_next(file: &mut File, buffer: &mut [u8], digest: &mut Sha256) -> Option<io::Result<()>> {
    match file.read(buffer) {
        Ok(0) => None,
        Ok(count) => Some(
            buffer
                .get(..count)
                .ok_or_else(|| io::Error::other("sample read exceeded hash buffer"))
                .map(|bytes| digest.update(bytes)),
        ),
        Err(error) => Some(Err(error)),
    }
}

#[cfg(unix)]
fn temporary_file(parent: &Path) -> io::Result<tempfile::NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(parent)
}

#[cfg(not(unix))]
fn temporary_file(parent: &Path) -> io::Result<tempfile::NamedTempFile> {
    tempfile::Builder::new().tempfile_in(parent)
}

pub(super) fn validate(root: &Path, destination: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let canonical_root = fs::canonicalize(root)?;
    let absolute = std::path::absolute(destination)?;
    let parent = absolute
        .parent()
        .ok_or_else(|| io::Error::other("missing output parent"))?;
    let mut canonical_parent = PathBuf::new();
    for component in parent.components() {
        resolve_component(&mut canonical_parent, component)?;
    }
    if canonical_parent.starts_with(&canonical_root) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "destination {} is inside packaged root {}; choose a destination outside the root",
                destination.display(),
                root.display()
            ),
        ));
    }
    let name = absolute
        .file_name()
        .ok_or_else(|| io::Error::other("missing output name"))?;
    Ok((canonical_root, canonical_parent.join(name)))
}

fn resolve_component(path: &mut PathBuf, component: Component<'_>) -> io::Result<()> {
    match component {
        Component::ParentDir => {
            path.pop();
            return Ok(());
        }
        Component::CurDir => {}
        Component::RootDir | Component::Prefix(_) | Component::Normal(_) => {
            path.push(component.as_os_str());
        }
    }
    match fs::canonicalize(&*path) {
        Ok(resolved) => {
            *path = resolved;
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn given_destination_changed_after_sampling_when_committed_then_stale_rename_rejected()
    -> TestResult {
        let fixture = tempfile::tempdir()?;
        let destination = fixture.path().join("out.bin");
        fs::write(&destination, b"initial")?;
        let mut publication = begin_publish(&destination)?;
        fs::write(&destination, b"writer-b")?;
        publication.stage(|file| file.write_all(b"writer-a"))?;
        let error = publication
            .commit(&destination)
            .err()
            .ok_or("stale destination accepted")?;
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&destination)?, b"writer-b");
        Ok(())
    }

    #[test]
    fn given_destination_unchanged_when_committed_then_staged_bytes_replace_it() -> TestResult {
        let fixture = tempfile::tempdir()?;
        let destination = fixture.path().join("out.bin");
        fs::write(&destination, b"initial")?;
        let mut publication = begin_publish(&destination)?;
        publication.stage(|file| file.write_all(b"final"))?;
        publication.commit(&destination)?;
        assert_eq!(fs::read(&destination)?, b"final");
        Ok(())
    }

    #[test]
    fn given_missing_destination_when_committed_then_file_created_and_lock_removed() -> TestResult {
        let fixture = tempfile::tempdir()?;
        let destination = fixture.path().join("out.bin");
        let mut publication = begin_publish(&destination)?;
        publication.stage(|file| file.write_all(b"fresh"))?;
        publication.commit(&destination)?;
        assert_eq!(fs::read(&destination)?, b"fresh");
        assert!(!publication_lock(&std::path::absolute(&destination)?).exists());
        Ok(())
    }

    #[test]
    fn given_lock_held_when_publishing_then_bounded_wait_rejects() -> TestResult {
        let fixture = tempfile::tempdir()?;
        let destination = fixture.path().join("out.bin");
        fs::write(&destination, b"initial")?;
        fs::write(
            publication_lock(&std::path::absolute(&destination)?),
            b"held",
        )?;
        let error = begin_publish(&destination)
            .err()
            .ok_or_else(|| io::Error::other("held lock accepted"))?;
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&destination)?, b"initial");
        Ok(())
    }

    #[test]
    fn given_sampling_when_destination_hashed_then_snapshot_matches_content() -> TestResult {
        let fixture = tempfile::tempdir()?;
        let destination = fixture.path().join("out.bin");
        assert_eq!(sample(&destination)?, None);
        fs::write(&destination, b"payload")?;
        let sampled = sample(&destination)?
            .ok_or_else(|| io::Error::other("present destination unsampled"))?;
        let mut digest = Sha256::new();
        digest.update(b"payload");
        let expected: [u8; 32] = digest.finalize().into();
        assert_eq!(sampled, expected);
        Ok(())
    }
}

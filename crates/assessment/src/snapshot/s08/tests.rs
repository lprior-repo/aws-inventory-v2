use super::{PublishError, publish_snapshot, publish_with};
use crate::snapshot::s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind};
use crate::snapshot::s07::read_section;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

#[test]
fn duplicate_index_and_maximum_baseline_share_a_bounded_workspace() {
    let bytes = 64 * 1024 * 1024;
    let limit = bytes / size_of::<[&str; 4]>();
    assert_eq!(
        super::record_index_capacity(1_000_000, bytes),
        Ok(1_000_000)
    );
    assert_eq!(super::record_index_capacity(limit, bytes), Ok(limit));
    assert_eq!(
        super::record_index_capacity(limit + 1, bytes),
        Err(super::FrameValidationError::SizeLimit)
    );
    assert_eq!(
        super::record_index_capacity(1_000_000, 5),
        Err(super::FrameValidationError::SizeLimit)
    );
}

fn identity_payload(payload: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let digest: [u8; 32] = Sha256::digest(payload).into();
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(3)?.u8(1)?.u8(1)?.bytes(&digest)?;
    Ok(encoder.into_writer())
}

fn sealed(payload: &[u8]) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let resolved_payload = identity_payload(payload)?;
    sealed_sections(&[(SectionKind::Identity, 1, &resolved_payload)])
}

fn sealed_sections(
    sections: &[(SectionKind, u32, &[u8])],
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let mut offset = 128;
    for _ in 0..4 {
        let mut end = offset;
        let mut required = 0;
        let mut frames = Vec::with_capacity(sections.len());
        for &(kind, count, payload) in sections {
            let length = u64::try_from(payload.len())?;
            frames.push(SectionFrame {
                kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count,
                offset: end,
                length,
                digest: Sha256::digest(payload).into(),
            });
            end = end
                .checked_add(length)
                .ok_or_else(|| io::Error::other("fixture length overflow"))?;
            required |= kind.bit();
        }
        let directory = SectionDirectory::build(required, frames, end)?;
        let mut bytes = directory.encode()?;
        let length = bytes.len();
        if let Some(sealed) = seal_fixture_payload(bytes, length, offset, sections)? {
            return Ok(sealed);
        }
        offset = u64::try_from(length)?;
    }
    Err(io::Error::other("unstable fixture offset").into())
}

fn seal_fixture_payload(
    mut bytes: Vec<u8>,
    length: usize,
    offset: u64,
    sections: &[(SectionKind, u32, &[u8])],
) -> Result<Option<(Vec<u8>, usize)>, Box<dyn Error>> {
    if u64::try_from(length)? != offset {
        return Ok(None);
    }
    for &(_, _, payload) in sections {
        bytes.extend_from_slice(payload);
    }
    Ok(Some((bytes, length)))
}

fn check_only_snapshot(path: &Path, length: usize, payload: &[u8]) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    assert_eq!(
        read_section(&bytes, length, SectionKind::Identity)?.bytes,
        identity_payload(payload)?.as_slice()
    );
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("missing fixture directory"))?;
    assert_eq!(fs::read_dir(directory)?.count(), 1);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn stage_names_are_disjoint_from_the_destination_before_rename() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let (next, length) = sealed(b"new")?;
    for (name, prefix) in [
        (".tmpABCDEF", ".stage1"),
        (".TMP0ABCDEF", ".stage1"),
        (".STAGE1ABCDEF", ".tmp0"),
    ] {
        let path = directory.path().join(name);
        publish_with(
            &path,
            &next,
            length,
            (
                |file, bytes| {
                    let mut entries = fs::read_dir(directory.path())?;
                    let staged = entries.next().ok_or(io::ErrorKind::NotFound)??;
                    assert!(
                        staged
                            .file_name()
                            .as_encoded_bytes()
                            .starts_with(prefix.as_bytes())
                    );
                    assert!(!path.try_exists()?);
                    file.write_all(bytes)
                },
                File::sync_all,
                File::sync_all,
            ),
        )?;
        check_only_snapshot(&path, length, b"new")?;
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn replacement_cannot_silently_drop_a_required_section() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, length) = sealed(b"baseline")?;
    let (mut replacement, replacement_length) = sealed(b"replacement")?;
    let mut header = minicbor::Decoder::new(&replacement);
    header.array()?;
    header.u8()?;
    let required_at = header.position();
    let required = replacement
        .get_mut(required_at)
        .ok_or_else(|| io::Error::other("missing profile"))?;
    *required = 0;
    publish_snapshot(&path, &baseline, length)?;
    assert!(matches!(
        publish_snapshot(&path, &replacement, replacement_length),
        Err(PublishError::Invalid(
            super::FrameValidationError::MissingRequired
        ))
    ));
    check_only_snapshot(&path, length, b"baseline")?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn watch_creates(path: &Path) -> io::Result<std::os::fd::OwnedFd> {
    use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing fixture directory"))?;
    let watch = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
    inotify::add_watch(&watch, parent, WatchFlags::CREATE)?;
    Ok(watch)
}

#[cfg(target_os = "linux")]
fn assert_no_staging(watch: &std::os::fd::OwnedFd) {
    let mut buffer = [0_u8; 512];
    assert_eq!(
        rustix::io::read(watch, buffer.as_mut_slice()),
        Err(rustix::io::Errno::AGAIN),
        "downgrade created a directory entry"
    );
}

#[cfg(target_os = "linux")]
fn assert_contending_downgrade<'scope>(
    scope: &'scope std::thread::Scope<'scope, '_>,
    path: &'scope Path,
    downgrade: &'scope [u8],
    length: usize,
) -> io::Result<()> {
    let watch = watch_creates(path)?;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let _contender = scope.spawn(move || sender.send(publish_snapshot(path, downgrade, length)));
    let result = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(io::Error::other)?;
    assert!(
        matches!(&result, Err(PublishError::BeforeRename(error)) if error.kind() == io::ErrorKind::WouldBlock),
        "expected lock contention, got {result:?}"
    );
    assert_no_staging(&watch);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn downgrade_cannot_stage_during_upgrade_write_or_directory_sync() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, baseline_length) = sealed(b"baseline")?;
    let (downgrade, downgrade_length) = sealed(b"downgrade")?;
    let identity = identity_payload(b"upgrade")?;
    let history = [0x80];
    let (upgrade, upgrade_length) = sealed_sections(&[
        (SectionKind::Identity, 1, &identity),
        (SectionKind::History, 0, &history),
    ])?;
    publish_snapshot(&path, &baseline, baseline_length)?;

    let mut write_checked = false;
    let mut directory_sync_checked = false;
    std::thread::scope(|scope| {
        let contend = || assert_contending_downgrade(scope, &path, &downgrade, downgrade_length);
        publish_with(
            &path,
            &upgrade,
            upgrade_length,
            (
                |file, bytes| {
                    file.write_all(bytes)?;
                    contend()?;
                    assert_eq!(fs::read(&path)?, baseline);
                    write_checked = true;
                    Ok(())
                },
                File::sync_all,
                |parent| {
                    contend()?;
                    assert_eq!(fs::read(&path)?, upgrade);
                    directory_sync_checked = true;
                    parent.sync_all()
                },
            ),
        )
    })?;
    assert!(write_checked && directory_sync_checked);

    let watch = watch_creates(&path)?;
    assert!(matches!(
        publish_snapshot(&path, &downgrade, downgrade_length),
        Err(PublishError::Invalid(
            super::FrameValidationError::MissingRequired
        ))
    ));
    assert_no_staging(&watch);
    let reopened = fs::read(&path)?;
    assert_eq!(reopened, upgrade);
    assert_eq!(
        read_section(&reopened, upgrade_length, SectionKind::History)?.bytes,
        history.as_slice()
    );
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn partial_write_and_file_sync_failures_preserve_sealed_baseline() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, length) = sealed(b"baseline")?;
    let (next, next_length) = sealed(b"replacement")?;
    publish_snapshot(&path, &baseline, length)?;
    let result = publish_with(
        &path,
        &next,
        next_length,
        (
            |file, bytes| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    assert_eq!(file.metadata()?.permissions().mode() & 0o077, 0);
                }
                file.write_all(bytes.split_at(bytes.len() / 2).0)?;
                Err(io::Error::from_raw_os_error(28))
            },
            File::sync_all,
            File::sync_all,
        ),
    );
    assert!(matches!(result, Err(PublishError::BeforeRename(e)) if e.raw_os_error() == Some(28)));
    assert_eq!(fs::read(&path)?, baseline);
    check_only_snapshot(&path, length, b"baseline")?;
    let next_result = publish_with(
        &path,
        &next,
        next_length,
        (
            File::write_all,
            |_| Err(io::Error::from_raw_os_error(5)),
            File::sync_all,
        ),
    );
    assert!(
        matches!(next_result, Err(PublishError::BeforeRename(e)) if e.raw_os_error() == Some(5))
    );
    assert_eq!(fs::read(&path)?, baseline);
    check_only_snapshot(&path, length, b"baseline")?;
    publish_snapshot(&path, &next, next_length)?;
    check_only_snapshot(&path, next_length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn retargeted_parent_cannot_split_staging_replacement_and_sync() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::{MetadataExt, symlink};
    let root = tempfile::tempdir()?;
    let original = root.path().join("original");
    let other = root.path().join("other");
    let link = root.path().join("link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &link.join("snapshot"),
        &next,
        length,
        (
            File::write_all,
            |staged| {
                staged.sync_all()?;
                fs::remove_file(&link)?;
                symlink(&other, &link)
            },
            |parent| {
                assert_eq!(parent.metadata()?.ino(), fs::metadata(&original)?.ino());
                parent.sync_all()
            },
        ),
    );
    assert!(
        matches!(result, Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other)
    );
    assert_eq!(fs::read_dir(&other)?.count(), 0);
    check_only_snapshot(&original.join("snapshot"), length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn anchored_publication_cannot_bypass_caller_path_limit() -> Result<(), Box<dyn Error>> {
    use std::os::unix::ffi::OsStringExt;
    let root = tempfile::tempdir()?;
    let (next, length) = sealed(b"replacement")?;
    let mut name = root.path().as_os_str().as_encoded_bytes().to_vec();
    name.resize(usize::try_from(libc::PATH_MAX)? - 1, b'/');
    name.push(b's');
    let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(name));
    assert!(matches!(publish_snapshot(&path, &next, length),
        Err(PublishError::BeforeRename(error)) if error.raw_os_error() == Some(libc::ENAMETOOLONG)));
    assert_eq!(fs::read_dir(root.path())?.count(), 0);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn retargeted_parent_with_same_file_inode_is_not_confirmed() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir()?;
    let original = root.path().join("original");
    let other = root.path().join("other");
    let link = root.path().join("link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &link.join("snapshot"),
        &next,
        length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            fs::hard_link(original.join("snapshot"), other.join("snapshot"))?;
            fs::remove_file(&link)?;
            symlink(&other, &link)
        }),
    );
    assert!(
        matches!(result, Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other)
    );
    check_only_snapshot(&original.join("snapshot"), length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn retargeted_parent_after_move_reports_unknown_without_partial_success()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::{MetadataExt, symlink};
    let root = tempfile::tempdir()?;
    let original = root.path().join("original");
    let other = root.path().join("other");
    let link = root.path().join("link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    let path = link.join("snapshot");
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &path,
        &next,
        length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            let original_leaf = original.join("snapshot");
            let moved_leaf = other.join("snapshot");
            let published = fs::symlink_metadata(&original_leaf)?;
            assert_eq!(published.nlink(), 1);
            assert!(!moved_leaf.try_exists()?);
            fs::rename(&original_leaf, &moved_leaf)?;
            assert!(!original_leaf.try_exists()?);
            let moved = fs::symlink_metadata(&moved_leaf)?;
            assert_eq!(
                (moved.dev(), moved.ino()),
                (published.dev(), published.ino())
            );
            assert_eq!(moved.nlink(), 1);
            fs::remove_file(&link)?;
            symlink(&other, &link)?;
            let resolved = super::open_directory(&path)?;
            let resolved_identity = resolved.metadata()?;
            let synced_identity = parent.metadata()?;
            let moved_parent_identity = fs::metadata(&other)?;
            assert_eq!(
                (resolved_identity.dev(), resolved_identity.ino()),
                (moved_parent_identity.dev(), moved_parent_identity.ino())
            );
            assert_ne!(
                (resolved_identity.dev(), resolved_identity.ino()),
                (synced_identity.dev(), synced_identity.ino())
            );
            Ok(())
        }),
    );
    assert!(matches!(
        result,
        Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other
    ));
    assert!(!original.join("snapshot").try_exists()?);
    assert_eq!(fs::read(&path)?, next);
    assert_eq!(fs::read(&other.join("snapshot"))?, next);
    assert_eq!(fs::metadata(&other.join("snapshot"))?.nlink(), 1);
    assert_eq!(fs::read_dir(&original)?.count(), 0);
    check_only_snapshot(&other.join("snapshot"), length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn retarget_after_parent_lookup_cannot_hide_a_replaced_leaf() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir()?;
    let original = root.path().join("original");
    let other = root.path().join("other");
    let link = root.path().join("link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    let path = link.join("snapshot");
    let (directory, anchor) = super::open_parent(&path)?;
    let target = anchor.join("snapshot");
    fs::write(&target, b"published")?;
    let expected = fs::metadata(&target)?;
    directory.sync_all()?;
    let (resolved, _) = super::open_parent(&path)?;
    fs::hard_link(&target, other.join("snapshot"))?;
    fs::write(original.join("replacement"), b"substitute")?;
    fs::rename(original.join("replacement"), &target)?;
    fs::remove_file(&link)?;
    symlink(&other, &link)?;
    assert_eq!(fs::read(&path)?, b"published");
    assert_eq!(fs::read(&target)?, b"substitute");
    assert!(matches!(
        super::confirm_destination(&directory, &resolved, &path, &expected),
        Err(error) if error.kind() == io::ErrorKind::Other
    ));
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn retarget_after_lookup_must_check_the_caller_path_even_if_anchor_is_intact()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir()?;
    let original = root.path().join("original");
    let other = root.path().join("other");
    let link = root.path().join("link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    let path = link.join("snapshot");
    let (directory, anchor) = super::open_parent(&path)?;
    let target = anchor.join("snapshot");
    fs::write(&target, b"published")?;
    fs::write(other.join("snapshot"), b"substitute")?;
    let expected = fs::metadata(&target)?;
    let (resolved, _) = super::open_parent(&path)?;
    super::confirm_destination(&directory, &resolved, &path, &expected)?;
    fs::remove_file(&link)?;
    symlink(&other, &link)?;
    assert_eq!(fs::read(&path)?, b"substitute");
    assert_eq!(fs::read(&target)?, b"published");
    assert!(matches!(
        super::confirm_destination(&directory, &resolved, &path, &expected),
        Err(error) if error.kind() == io::ErrorKind::Other
    ));
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn same_parent_leaf_substitution_after_directory_sync_is_unknown() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::MetadataExt;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let substitute = directory.path().join("substitute");
    fs::write(&substitute, b"substituted")?;
    let substitute_identity = fs::metadata(&substitute)?;
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &path,
        &next,
        length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            let published_identity = fs::symlink_metadata(&path)?;
            fs::rename(&substitute, &path)?;
            let current_identity = fs::symlink_metadata(&path)?;
            assert_ne!(
                (published_identity.dev(), published_identity.ino()),
                (current_identity.dev(), current_identity.ino())
            );
            assert_eq!(
                (substitute_identity.dev(), substitute_identity.ino()),
                (current_identity.dev(), current_identity.ino())
            );
            Ok(())
        }),
    );
    assert!(matches!(
        result,
        Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other
    ));
    assert_eq!(fs::read(&path)?, b"substituted");
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn same_inode_truncate_after_directory_sync_reports_unknown_and_recovers()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::MetadataExt;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, baseline_length) = sealed(b"baseline")?;
    let (next, next_length) = sealed(b"replacement")?;
    publish_snapshot(&path, &baseline, baseline_length)?;
    let result = publish_with(
        &path,
        &next,
        next_length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            let before = fs::symlink_metadata(&path)?;
            let published = fs::OpenOptions::new().write(true).open(&path)?;
            published.set_len(0)?;
            let after = fs::symlink_metadata(&path)?;
            assert_eq!((before.dev(), before.ino()), (after.dev(), after.ino()));
            assert_eq!(after.len(), 0);
            Ok(())
        }),
    );
    assert!(matches!(result, Err(PublishError::DurabilityUnknown(_))));
    assert!(fs::read(&path)?.is_empty());
    fs::write(&path, &baseline)?;
    publish_snapshot(&path, &next, next_length)?;
    check_only_snapshot(&path, next_length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn same_inode_equal_length_rewrite_after_directory_sync_reports_unknown_and_recovers()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::{FileExt, MetadataExt};
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, baseline_length) = sealed(b"baseline")?;
    let (next, next_length) = sealed(b"replacement")?;
    publish_snapshot(&path, &baseline, baseline_length)?;
    let changed_at = next_length
        .checked_add(5)
        .ok_or_else(|| io::Error::other("identity payload offset overflow"))?;
    let offset = u64::try_from(changed_at)?;
    let changed = next
        .get(changed_at)
        .copied()
        .ok_or_else(|| io::Error::other("missing identity digest byte"))?
        ^ 1;
    let result = publish_with(
        &path,
        &next,
        next_length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            let before = fs::symlink_metadata(&path)?;
            let published = fs::OpenOptions::new().write(true).open(&path)?;
            assert_eq!(published.write_at(&[changed], offset)?, 1);
            let after = fs::symlink_metadata(&path)?;
            assert_eq!((before.dev(), before.ino()), (after.dev(), after.ino()));
            assert_eq!(before.len(), after.len());
            Ok(())
        }),
    );
    assert!(matches!(result, Err(PublishError::DurabilityUnknown(_))));
    let observed = fs::read(&path)?;
    assert_eq!(observed.len(), next.len());
    assert_eq!(observed.get(changed_at), Some(&changed));
    fs::write(&path, &baseline)?;
    publish_snapshot(&path, &next, next_length)?;
    check_only_snapshot(&path, next_length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn same_inode_symlink_after_directory_sync_is_unknown() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::{MetadataExt, symlink};
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let retained = directory.path().join("published");
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &path,
        &next,
        length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            let published = fs::metadata(&path)?;
            fs::rename(&path, &retained)?;
            symlink(&retained, &path)?;
            let current = fs::metadata(&path)?;
            assert_eq!(
                (published.dev(), published.ino()),
                (current.dev(), current.ino())
            );
            Ok(())
        }),
    );
    assert!(matches!(
        result,
        Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other
    ));
    assert!(fs::symlink_metadata(&path)?.file_type().is_symlink());
    assert_eq!(fs::read_link(&path)?, retained);
    assert_eq!(fs::read(&path)?, next);
    assert_eq!(fs::read(&retained)?, next);
    assert_eq!(fs::read_dir(directory.path())?.count(), 2);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn extra_hardlink_after_directory_sync_is_unknown() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::MetadataExt;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let alias = directory.path().join("published-alias");
    let (next, length) = sealed(b"replacement")?;
    let result = publish_with(
        &path,
        &next,
        length,
        (File::write_all, File::sync_all, |parent| {
            parent.sync_all()?;
            fs::hard_link(&path, &alias)?;
            Ok(())
        }),
    );
    assert!(matches!(
        result,
        Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other
    ));
    let published = fs::metadata(&path)?;
    let linked = fs::metadata(&alias)?;
    assert_eq!(
        (published.dev(), published.ino()),
        (linked.dev(), linked.ino())
    );
    assert_eq!(published.nlink(), 2);
    assert_eq!(fs::read(&path)?, next);
    assert_eq!(fs::read(&alias)?, next);
    assert_eq!(fs::read_dir(directory.path())?.count(), 2);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn still_staged_requires_the_original_identity_after_ambiguous_rename() -> Result<(), Box<dyn Error>>
{
    use std::os::unix::fs::MetadataExt;
    let directory = tempfile::tempdir()?;

    let present_stage = directory.path().join("present-stage");
    let present_target = directory.path().join("present-target");
    fs::write(&present_stage, b"staged")?;
    fs::write(&present_target, b"baseline")?;
    let present_identity = fs::metadata(&present_stage)?;
    assert!(super::still_staged(
        &present_stage,
        &present_target,
        &present_identity
    ));

    let moved_stage = directory.path().join("moved-stage");
    let moved_target = directory.path().join("moved-target");
    fs::write(&moved_stage, b"staged")?;
    fs::write(&moved_target, b"baseline")?;
    let moved_identity = fs::metadata(&moved_stage)?;
    fs::rename(&moved_stage, &moved_target)?;
    assert!(!super::still_staged(
        &moved_stage,
        &moved_target,
        &moved_identity
    ));

    let replaced_stage = directory.path().join("replaced-stage");
    let retained_stage = directory.path().join("retained-stage");
    let replaced_target = directory.path().join("replaced-target");
    fs::write(&replaced_stage, b"original staged inode")?;
    fs::write(&replaced_target, b"baseline")?;
    let replaced_identity = fs::metadata(&replaced_stage)?;
    fs::rename(&replaced_stage, &retained_stage)?;
    fs::write(&replaced_stage, b"replacement staged inode")?;
    let current_stage_identity = fs::metadata(&replaced_stage)?;
    assert_ne!(
        (replaced_identity.dev(), replaced_identity.ino()),
        (current_stage_identity.dev(), current_stage_identity.ino())
    );
    assert!(!super::still_staged(
        &replaced_stage,
        &replaced_target,
        &replaced_identity
    ));
    Ok(())
}

#[test]
fn identity_accepts_the_widest_definite_cbor_heads() {
    let mut payload = [0_u8; 68];
    for (chunk, (tag, value)) in
        payload
            .chunks_exact_mut(9)
            .zip([(0x9b, 3), (0x1b, 1), (0x1b, 2), (0x5b, 32)])
    {
        chunk[0] = tag;
        chunk[8] = value;
    }
    assert!(matches!(super::validate_identity(&payload), Ok(id)
        if id.partition == inventory_fleet_core::Partition::AwsUsGov && id.catalog_digest == &[0; 32]));
    payload[10] = 1;
    assert!(super::validate_identity(&payload).is_err());
}

#[cfg(windows)]
#[test]
fn publication_replaces_the_baseline_and_leaves_no_staging_or_lock_file()
-> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, length) = sealed(b"baseline")?;
    let (next, next_length) = sealed(b"replacement")?;
    publish_snapshot(&path, &baseline, length)?;
    publish_snapshot(&path, &next, next_length)?;
    assert_eq!(fs::read(&path)?, next);
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
#[test]
fn unsupported_directory_anchoring_rejects_before_staging() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (stream, length) = sealed(b"replacement")?;

    assert!(matches!(
        publish_snapshot(&path, &stream, length),
        Err(PublishError::BeforeRename(error)) if error.kind() == io::ErrorKind::Unsupported
    ));
    assert!(!path.exists());
    assert_eq!(fs::read_dir(directory.path())?.count(), 0);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn directory_sync_failure_reports_unknown_after_complete_replacement() -> Result<(), Box<dyn Error>>
{
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot");
    let (baseline, length) = sealed(b"baseline")?;
    let (next, next_length) = sealed(b"replacement")?;
    publish_snapshot(&path, &baseline, length)?;
    let result = publish_with(
        &path,
        &next,
        next_length,
        (File::write_all, File::sync_all, |parent| {
            assert!(parent.metadata()?.is_dir());
            assert_eq!(fs::read(&path)?, next);
            Err(io::Error::from_raw_os_error(5))
        }),
    );
    assert!(
        matches!(result, Err(PublishError::DurabilityUnknown(e)) if e.raw_os_error() == Some(5))
    );
    check_only_snapshot(&path, next_length, b"replacement")?;
    publish_snapshot(&path, &next, next_length)?;
    check_only_snapshot(&path, next_length, b"replacement")
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn publish_new_admits_under_the_lock_and_never_replaces() -> Result<(), Box<dyn Error>> {
    use super::{Admission, SnapshotIdentity};
    use inventory_fleet_core::Partition;

    let directory = tempfile::tempdir()?;
    let digest: [u8; 32] = Sha256::digest(b"new").into();
    let identity = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &digest,
    };
    let (bytes, length) = sealed(b"new")?;
    let destination = directory.path().join("a.snap");
    let publish =
        |admit: Admission<u8>| identity.publish_new(&destination, &bytes, length, |_| admit);
    assert!(matches!(
        publish(Admission::Refuse(7)),
        Ok(Admission::Refuse(7))
    ));
    assert!(matches!(
        publish(Admission::Unchanged),
        Ok(Admission::Unchanged)
    ));
    assert_eq!(fs::read_dir(directory.path())?.count(), 0);

    let nested = identity.publish_new(&destination, &bytes, length, |_| {
        Admission::Refuse(
            identity.publish_new(&destination, &bytes, length, |_| Admission::<u8>::Publish),
        )
    })?;
    assert!(matches!(
        nested,
        Admission::Refuse(Err(PublishError::BeforeRename(ref error)))
            if error.kind() == io::ErrorKind::WouldBlock
    ));
    assert_eq!(fs::read_dir(directory.path())?.count(), 0);

    assert!(matches!(
        publish(Admission::Publish),
        Ok(Admission::Publish)
    ));
    check_only_snapshot(&destination, length, b"new")?;
    assert!(matches!(
        publish(Admission::Publish),
        Err(PublishError::BeforeRename(ref error)) if error.kind() == io::ErrorKind::AlreadyExists
    ));
    check_only_snapshot(&destination, length, b"new")?;

    let other: [u8; 32] = [9; 32];
    let wrong = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &other,
    };
    let mut admitted = false;
    let result = wrong.publish_new(&directory.path().join("b.snap"), &bytes, length, |_| {
        admitted = true;
        Admission::<u8>::Publish
    });
    assert!(matches!(result, Err(PublishError::Invalid(_))));
    assert!(!admitted);
    check_only_snapshot(&destination, length, b"new")?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn publish_new_admission_lists_the_locked_directory_not_its_name() -> Result<(), Box<dyn Error>> {
    use super::{Admission, SnapshotIdentity};
    use inventory_fleet_core::Partition;
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir()?;
    let locked = root.path().join("history");
    let moved = root.path().join("moved");
    fs::create_dir(&locked)?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700))?;
    fs::write(locked.join("marker"), b"locked")?;
    let digest: [u8; 32] = Sha256::digest(b"new").into();
    let identity = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &digest,
    };
    let (bytes, length) = sealed(b"new")?;
    let seen = identity.publish_new(&locked.join("a.snap"), &bytes, length, |listed| {
        let swapped = fs::rename(&locked, &moved).and_then(|()| fs::create_dir(&locked));
        let names = fs::read_dir(listed).and_then(|entries| {
            entries
                .map(|entry| entry.map(|item_entry| item_entry.file_name()))
                .collect::<io::Result<Vec<_>>>()
        });
        Admission::Refuse((swapped.is_ok(), names.ok()))
    })?;
    assert!(matches!(
        seen,
        Admission::Refuse((true, Some(ref names))) if names == &[std::ffi::OsString::from("marker")]
    ));
    assert_eq!(fs::read_dir(&locked)?.count(), 0);
    Ok(())
}

#[cfg(target_vendor = "apple")]
#[test]
fn publish_new_refuses_a_parent_retargeted_during_admission() -> Result<(), Box<dyn Error>> {
    use super::{Admission, SnapshotIdentity};
    use inventory_fleet_core::Partition;

    let root = tempfile::tempdir()?;
    let parent = root.path().join("history");
    let moved = root.path().join("moved");
    fs::create_dir(&parent)?;
    let digest: [u8; 32] = Sha256::digest(b"new").into();
    let identity = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &digest,
    };
    let (bytes, length) = sealed(b"new")?;
    let destination = parent.join("a.snap");
    let refused = identity.publish_new(&destination, &bytes, length, |_| {
        let moved_ok = fs::rename(&parent, &moved).is_ok();
        let recreated_ok = fs::create_dir(&parent).is_ok();
        Admission::Refuse((moved_ok, recreated_ok))
    });
    assert!(matches!(
        refused,
        Err(PublishError::BeforeRename(ref error)) if error.kind() == io::ErrorKind::Other
    ));
    assert_eq!(fs::read_dir(&parent)?.count(), 0);
    assert_eq!(fs::read_dir(&moved)?.count(), 0);
    Ok(())
}

#[cfg(target_vendor = "apple")]
#[test]
fn substituted_stage_is_neither_published_nor_removed() -> Result<(), Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let parent = File::open(root.path())?;
    let target = root.path().join("snapshot");
    fs::write(&target, b"baseline")?;
    let mut stage = super::create_staged_at(".stage1", &parent)?;
    let name = root.path().join(&stage.name);
    let identity = stage.as_file().metadata()?;
    fs::rename(&name, root.path().join("moved"))?;
    fs::write(&name, b"other file")?;
    let result =
        super::publish_staged_at(&mut stage, &parent, "snapshot".as_ref(), true, &identity);
    assert!(matches!(result, Err(PublishError::BeforeRename(_))));
    drop(stage);
    assert_eq!(fs::read(name)?, b"other file");
    assert_eq!(fs::read(target)?, b"baseline");
    Ok(())
}

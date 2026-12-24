use std::ffi::{CStr, CString, OsString};
use std::ops::ControlFlow;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStringExt;

use super::OwnedDirectory;
use crate::HarnessError;

enum CleanupName {
    Root,
    Child(CString),
}

struct CleanupFrame {
    entries: rustix::fs::Dir,
    name: CleanupName,
}

pub(super) fn clear_owned(directory: &OwnedFd) -> Result<(), HarnessError> {
    use ControlFlow::{Break, Continue};
    let mut stack = cleanup_stack(directory)?;
    match (0..100_000).try_for_each(|_| match cleanup_step(&mut stack) {
        Ok(Continue(())) => Continue(()),
        Ok(Break(())) => Break(Ok(())),
        Err(error) => Break(Err(error)),
    }) {
        Break(result) => result,
        Continue(()) => Err(HarnessError::invalid("source cleanup exceeds entry limit")),
    }
}

fn cleanup_stack(directory: &OwnedFd) -> Result<Vec<CleanupFrame>, HarnessError> {
    let mut stack = Vec::new();
    stack
        .try_reserve_exact(64)
        .map_err(|error| HarnessError::invalid(error.to_string()))?;
    stack.push(CleanupFrame {
        entries: rustix::fs::Dir::read_from(directory).map_err(std::io::Error::from)?,
        name: CleanupName::Root,
    });
    Ok(stack)
}

fn cleanup_step(stack: &mut Vec<CleanupFrame>) -> Result<ControlFlow<()>, HarnessError> {
    let Some(frame) = stack.last_mut() else {
        return Ok(ControlFlow::Break(()));
    };
    match frame.entries.next() {
        Some(entry) => cleanup_entry(stack, entry.map_err(std::io::Error::from)?)?,
        None => cleanup_ascend(stack)?,
    }
    Ok(ControlFlow::Continue(()))
}

fn cleanup_entry(
    stack: &mut Vec<CleanupFrame>,
    entry: rustix::fs::DirEntry,
) -> Result<(), HarnessError> {
    let name = entry.file_name();
    if matches!(name.to_bytes(), b"." | b"..") {
        return Ok(());
    }
    let parent = stack
        .last()
        .ok_or_else(|| HarnessError::invalid("cleanup parent missing"))?;
    let fd = parent.entries.fd().map_err(std::io::Error::from)?;
    if let Some(child) = cleanup_open(fd, name)? {
        cleanup_descend(stack, child, name.to_owned())?;
    }
    Ok(())
}

fn cleanup_open(fd: BorrowedFd<'_>, name: &CStr) -> Result<Option<OwnedFd>, HarnessError> {
    match rustix::fs::openat(fd, name, super::DIRECTORY_FLAGS, rustix::fs::Mode::empty()) {
        Ok(child) => Ok(Some(child)),
        Err(error) if error == rustix::io::Errno::NOTDIR || error == rustix::io::Errno::LOOP => {
            if let Some(observed) = cleanup_observe(fd, name)? {
                cleanup_quarantine(fd, name, observed)?;
            }
            Ok(None)
        }
        Err(error) => Err(std::io::Error::from(error).into()),
    }
}

/// Observes the entry whose open failure marks it as removable; a vanished
/// entry needs no work.
fn cleanup_observe(
    fd: BorrowedFd<'_>,
    name: &CStr,
) -> Result<Option<rustix::fs::Stat>, HarnessError> {
    match rustix::fs::statat(fd, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error == rustix::io::Errno::NOENT => Ok(None),
        Err(error) => Err(std::io::Error::from(error).into()),
    }
}

/// Moves the entry to a private quarantine name with no-replace semantics, then
/// removes it only when its identity still matches the observation. A
/// replacement swapped in after the observation is restored to `name` instead
/// of being deleted.
fn cleanup_quarantine(
    fd: BorrowedFd<'_>,
    name: &CStr,
    observed: rustix::fs::Stat,
) -> Result<(), HarnessError> {
    for attempt in 0..4_usize {
        let quarantine = cleanup_quarantine_name(attempt)?;
        match rustix::fs::renameat_with(
            fd,
            name,
            fd,
            &quarantine,
            rustix::fs::RenameFlags::NOREPLACE,
        ) {
            Ok(()) => return cleanup_quarantined(fd, name, &quarantine, observed),
            Err(error) if error == rustix::io::Errno::NOENT => return Ok(()),
            Err(error) if error == rustix::io::Errno::EXIST => continue,
            Err(error) => return Err(std::io::Error::from(error).into()),
        }
    }
    Err(HarnessError::invalid("cleanup quarantine name collision"))
}

fn cleanup_quarantine_name(attempt: usize) -> Result<CString, HarnessError> {
    let mut nonce = [0_u8; 16];
    let count = rustix::rand::getrandom(
        nonce.as_mut_slice(),
        rustix::rand::GetRandomFlags::empty(),
    )
    .map_err(std::io::Error::from)?;
    if count != nonce.len() {
        return Err(HarnessError::invalid("incomplete cleanup nonce entropy"));
    }
    CString::new(format!(
        ".graph-cleanup-{:x}-{attempt}",
        base16ct::HexDisplay(&nonce)
    ))
    .map_err(|_| HarnessError::invalid("cleanup quarantine name rejected"))
}

fn cleanup_quarantined(
    fd: BorrowedFd<'_>,
    name: &CStr,
    quarantine: &CStr,
    observed: rustix::fs::Stat,
) -> Result<(), HarnessError> {
    let quarantined = rustix::fs::statat(fd, quarantine, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)
        .map_err(std::io::Error::from)?;
    if quarantined.st_dev == observed.st_dev && quarantined.st_ino == observed.st_ino {
        return rustix::fs::unlinkat(fd, quarantine, rustix::fs::AtFlags::empty())
            .map_err(std::io::Error::from)
            .map_err(HarnessError::from);
    }
    cleanup_restore_replacement(fd, name, quarantine)
}

/// The quarantined entry is not the observed one: exchange it back with
/// whatever occupies `name` now, so the replacement survives and any later
/// arrival is dropped.
fn cleanup_restore_replacement(
    fd: BorrowedFd<'_>,
    name: &CStr,
    quarantine: &CStr,
) -> Result<(), HarnessError> {
    match rustix::fs::statat(fd, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => {
            rustix::fs::renameat_with(
                fd,
                quarantine,
                fd,
                name,
                rustix::fs::RenameFlags::EXCHANGE,
            )
            .map_err(std::io::Error::from)?;
            rustix::fs::unlinkat(fd, quarantine, rustix::fs::AtFlags::empty())
                .map_err(std::io::Error::from)?;
        }
        Err(error) if error == rustix::io::Errno::NOENT => {
            rustix::fs::renameat(fd, quarantine, fd, name).map_err(std::io::Error::from)?;
        }
        Err(error) => return Err(std::io::Error::from(error).into()),
    }
    Ok(())
}

fn cleanup_descend(
    stack: &mut Vec<CleanupFrame>,
    child: OwnedFd,
    name: CString,
) -> Result<(), HarnessError> {
    if stack.len() >= 64 {
        return Err(HarnessError::invalid(
            "source cleanup exceeds directory depth limit",
        ));
    }
    stack.push(CleanupFrame {
        entries: rustix::fs::Dir::new(child).map_err(std::io::Error::from)?,
        name: CleanupName::Child(name),
    });
    Ok(())
}

fn cleanup_ascend(stack: &mut Vec<CleanupFrame>) -> Result<(), HarnessError> {
    let frame = stack
        .pop()
        .ok_or_else(|| HarnessError::invalid("cleanup frame missing"))?;
    if let CleanupName::Child(name) = frame.name {
        let parent = stack
            .last()
            .ok_or_else(|| HarnessError::invalid("cleanup parent missing"))?;
        let parent_fd = parent
            .entries
            .fd()
            .map_err(std::io::Error::from)?
            .try_clone_to_owned()?;
        let child_fd = frame
            .entries
            .fd()
            .map_err(std::io::Error::from)?
            .try_clone_to_owned()?;
        OwnedDirectory::retained(parent_fd, OsString::from_vec(name.into_bytes()), child_fd)
            .remove_empty()?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "build_cleanup_tests.rs"]
mod tests;

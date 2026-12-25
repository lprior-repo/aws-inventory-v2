//! Safe wrappers over the Win32 calls the control plane needs:
//! caller identity, owner-only named pipes and files, and peer checks.
//! Empty on non-Windows targets.
#![cfg(windows)]
#![allow(unsafe_code)]

use std::{
    ffi::{OsStr, c_void},
    fs::File,
    io,
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr,
};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
/// `ACCESS_ALLOWED_ACE_TYPE` from winnt.h; windows-sys does not export it.
const ACCESS_ALLOWED_ACE_TYPE: u32 = 0;

use windows_sys::Win32::{
    Foundation::{ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE, LocalFree},
    Security::{
        ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, GetAce,
        GetTokenInformation, OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    },
    Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        GetSecurityInfo, SE_FILE_OBJECT,
    },
    Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
        MOVEFILE_WRITE_THROUGH, MoveFileExW,
    },
    System::{
        Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId},
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_INFORMATION,
        },
    },
};

const GENERIC_WRITE: u32 = 0x4000_0000;
const SDDL_REVISION_1: u32 = 1;

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn own(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just returned by a Win32 call that transfers ownership.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// Frees a `LocalAlloc`-owned pointer on drop.
struct LocalMemory(*mut c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a Win32 call documented to require LocalFree.
        unsafe { LocalFree(self.0) };
    }
}

/// Converts a SID to its SDDL string form, e.g. `S-1-5-21-...`.
fn sid_string(sid: *mut c_void) -> io::Result<String> {
    let mut wide: *mut u16 = ptr::null_mut();
    check(unsafe { ConvertSidToStringSidW(sid, &mut wide) })?;
    let _memory = LocalMemory(wide.cast());
    let mut len = 0;
    // SAFETY: ConvertSidToStringSidW returns a NUL-terminated buffer.
    while unsafe { *wide.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` code units precede the terminator.
    let units = unsafe { std::slice::from_raw_parts(wide, len) };
    Ok(String::from_utf16_lossy(units))
}

fn token_user_sid(token: &OwnedHandle) -> io::Result<String> {
    let mut needed = 0u32;
    // SAFETY: a null buffer with length 0 only queries the required size.
    unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, ptr::null_mut(), 0, &mut needed) };
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    // u64 storage keeps the TOKEN_USER header pointer-aligned.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    })?;
    // SAFETY: the buffer now holds a TOKEN_USER whose Sid points into the same buffer.
    sid_string(unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}

/// SID of the user running this process.
pub fn current_user_sid() -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    token_user_sid(&own(token)?)
}

/// SID of the user owning process `pid`.
pub fn process_user_sid(pid: u32) -> io::Result<String> {
    let process = own(unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid) })?;
    let mut token: HANDLE = ptr::null_mut();
    check(unsafe { OpenProcessToken(process.as_raw_handle(), TOKEN_QUERY, &mut token) })?;
    token_user_sid(&own(token)?)
}

/// SID of the user owning the process at the far end of a named pipe server handle.
pub fn pipe_client_user_sid(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut pid = 0u32;
    check(unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) })?;
    process_user_sid(pid)
}

/// SID of the user owning the server process of a connected named pipe client handle.
pub fn pipe_server_user_sid(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut pid = 0u32;
    check(unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) })?;
    process_user_sid(pid)
}

/// A protected security descriptor that grants full access to one user only.
pub struct OwnerOnly {
    descriptor: *mut c_void,
}

impl OwnerOnly {
    pub fn new(sid: &str) -> io::Result<Self> {
        let sddl = format!("O:{sid}G:{sid}D:P(A;;GA;;;{sid})");
        let wide: Vec<u16> = OsStr::new(&sddl).encode_wide().chain(Some(0)).collect();
        let mut descriptor: *mut c_void = ptr::null_mut();
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                ptr::null_mut(),
            )
        })?;
        Ok(Self { descriptor })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor,
            bInheritHandle: 0,
        }
    }
}

// SAFETY: the descriptor is written once in `new` and only read afterwards, so
// sharing it between threads is sound.
unsafe impl Send for OwnerOnly {}
unsafe impl Sync for OwnerOnly {}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
        unsafe { LocalFree(self.descriptor) };
    }
}

/// Creates a named pipe server instance whose DACL and owner are `owner` only.
/// `first` fails with `PermissionDenied` when the name is already in use.
pub fn owner_only_pipe_server(
    options: &ServerOptions,
    name: &OsStr,
    owner: &OwnerOnly,
) -> io::Result<NamedPipeServer> {
    let mut attributes = owner.attributes();
    // SAFETY: `attributes` and the descriptor it names outlive the call, and
    // CreateNamedPipe copies the descriptor before returning.
    unsafe {
        options.create_with_security_attributes_raw(name, (&mut attributes as *mut SECURITY_ATTRIBUTES).cast())
    }
}

/// Creates a new file (failing if it exists) whose DACL and owner are `owner` only.
pub fn create_owner_only_file(path: &Path, owner: &OwnerOnly) -> io::Result<File> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let attributes = owner.attributes();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_WRITE,
            // The DACL restricts access; sharing lets the owner rename it while open.
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };
    Ok(File::from(own(handle)?))
}

/// True when `file`'s owner is `sid`, it has a non-null DACL, and every ACE grants access to `sid` only.
pub fn is_owner_only(file: &File, sid: &str) -> io::Result<bool> {
    let mut owner: *mut c_void = ptr::null_mut();
    let mut dacl: *mut ACL = ptr::null_mut();
    let mut descriptor: *mut c_void = ptr::null_mut();
    let status = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            &mut dacl,
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let _memory = LocalMemory(descriptor);
    if dacl.is_null() || sid_string(owner)? != sid {
        return Ok(false);
    }
    // SAFETY: a non-null DACL from GetSecurityInfo points to a valid ACL header.
    let count = unsafe { (*dacl).AceCount };
    for index in 0..count {
        let mut ace: *mut c_void = ptr::null_mut();
        check(unsafe { GetAce(dacl, u32::from(index), &mut ace) })?;
        let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
        // SAFETY: GetAce returned a valid ACE; the header is common to all ACE types.
        if u32::from(unsafe { (*allowed).Header.AceType }) != ACCESS_ALLOWED_ACE_TYPE {
            return Ok(false);
        }
        // SAFETY: the SID starts at SidStart inside the ACE.
        let trustee = unsafe { ptr::addr_of_mut!((*allowed).SidStart) }.cast::<c_void>();
        if sid_string(trustee)? != sid {
            return Ok(false);
        }
    }
    Ok(count > 0)
}

/// Which file a handle refers to, and its hard link count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileId {
    pub volume: u64,
    pub index: u64,
    pub links: u32,
}

impl FileId {
    /// Same file, whatever its link count was at each query.
    pub fn same_file(&self, other: &Self) -> bool {
        (self.volume, self.index) == (other.volume, other.index)
    }
}

pub fn file_id(file: &File) -> io::Result<FileId> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    check(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) })?;
    Ok(FileId {
        volume: u64::from(info.dwVolumeSerialNumber),
        index: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        links: info.nNumberOfLinks,
    })
}

/// Opens `path` itself (never a reparse target) without delete sharing, so
/// neither it nor any ancestor can be renamed or removed while it is open.
pub fn open_pinned(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// Opens the entry `path` itself for reading. Others may still replace or remove
/// it, as they could an open file on Unix.
pub fn open_entry(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// An exclusive lock held by keeping `path` open; the file disappears with the
/// handle, also when the process dies. A second holder gets `WouldBlock`.
pub fn lock_file(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(path)
        .map_err(|error| {
            // ERROR_SHARING_VIOLATION, or access denied while the holder's
            // delete is pending.
            if matches!(error.raw_os_error(), Some(32 | 5)) {
                io::ErrorKind::WouldBlock.into()
            } else {
                error
            }
        })
}

/// Renames a file or directory, failing with `AlreadyExists` if `to` exists.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain(Some(0)).collect() };
    let (from, to) = (wide(from), wide(to));
    check(unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) })
}

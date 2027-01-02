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
const ACCESS_ALLOWED_ACE_TYPE: u32 = 0;

use windows_sys::Win32::{
    Foundation::{ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE, LocalFree},
    Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        GetSecurityInfo, SE_FILE_OBJECT,
    },
    Security::{
        ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, GetAce, GetTokenInformation,
        OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateFileW, DELETE, FILE_ATTRIBUTE_NORMAL,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        FileDispositionInfo, GetFileInformationByHandle, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        SetFileInformationByHandle,
    },
    System::{
        Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId},
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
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
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

struct LocalMemory(*mut c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

fn sid_string(sid: *mut c_void) -> io::Result<String> {
    let mut wide: *mut u16 = ptr::null_mut();
    check(unsafe { ConvertSidToStringSidW(sid, &mut wide) })?;
    if wide.is_null() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let _memory = LocalMemory(wide.cast());
    for len in 0..=usize::MAX {
        if unsafe { *wide.add(len) } == 0 {
            let units = unsafe { std::slice::from_raw_parts(wide, len) };
            return Ok(String::from_utf16_lossy(units));
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

fn token_user_sid(token: &OwnedHandle) -> io::Result<String> {
    let mut needed = 0u32;
    let probe = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            ptr::null_mut(),
            0,
            &mut needed,
        )
    };
    let error = io::Error::last_os_error();
    if probe != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if error.raw_os_error() != Some(122) {
        return Err(error);
    }
    let minimum = u32::try_from(size_of::<TOKEN_USER>()).map_err(|_| io::ErrorKind::InvalidData)?;
    if needed < minimum {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let capacity = needed;
    let mut buffer = vec![
        0u64;
        usize::try_from(needed)
            .map_err(|_| io::ErrorKind::InvalidData)?
            .div_ceil(8)
    ];
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    })?;
    if needed < minimum || needed > capacity {
        return Err(io::ErrorKind::InvalidData.into());
    }
    sid_string(unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}

pub fn current_user_sid() -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    token_user_sid(&own(token)?)
}

pub fn process_user_sid(pid: u32) -> io::Result<String> {
    let process = own(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })?;
    let mut token: HANDLE = ptr::null_mut();
    check(unsafe { OpenProcessToken(process.as_raw_handle(), TOKEN_QUERY, &mut token) })?;
    token_user_sid(&own(token)?)
}

pub fn pipe_client_user_sid(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut pid = 0u32;
    check(unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) })?;
    process_user_sid(pid)
}

pub fn pipe_server_user_sid(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut pid = 0u32;
    check(unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) })?;
    process_user_sid(pid)
}

pub struct OwnerOnly {
    descriptor: *mut c_void,
}

impl OwnerOnly {
    pub fn new(sid: &str) -> io::Result<Self> {
        let mut parts = sid
            .strip_prefix("S-1-")
            .ok_or(io::ErrorKind::InvalidInput)?
            .split('-');
        let numeric = |s: &str| {
            !s.is_empty()
                && (s == "0" || !s.starts_with('0'))
                && s.bytes().all(|b| b.is_ascii_digit())
        };
        let authority = parts.next().ok_or(io::ErrorKind::InvalidInput)?;
        if !numeric(authority)
            || !authority.parse::<u64>().is_ok_and(|n| n < (1 << 48))
            || !(1..=15).contains(&parts.clone().count())
            || !parts.all(|part| numeric(part) && part.parse::<u32>().is_ok())
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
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

    fn attributes(&self) -> io::Result<SECURITY_ATTRIBUTES> {
        Ok(SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>())
                .map_err(|_| io::ErrorKind::InvalidData)?,
            lpSecurityDescriptor: self.descriptor,
            bInheritHandle: 0,
        })
    }
}

unsafe impl Send for OwnerOnly {}
unsafe impl Sync for OwnerOnly {}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        unsafe { LocalFree(self.descriptor) };
    }
}

pub fn owner_only_pipe_server(
    options: &ServerOptions,
    name: &OsStr,
    owner: &OwnerOnly,
) -> io::Result<NamedPipeServer> {
    let mut attributes = owner.attributes()?;
    unsafe {
        options.create_with_security_attributes_raw(name, ptr::from_mut(&mut attributes).cast())
    }
}

pub fn create_owner_only_file(path: &Path, owner: &OwnerOnly) -> io::Result<File> {
    let wide = wide_path(path)?;
    let attributes = owner.attributes()?;
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };
    Ok(File::from(own(handle)?))
}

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
        return Err(io::Error::from_raw_os_error(i32::from_ne_bytes(
            status.to_ne_bytes(),
        )));
    }
    let _memory = LocalMemory(descriptor);
    if owner.is_null() || dacl.is_null() || sid_string(owner)? != sid {
        return Ok(false);
    }
    let count = unsafe { (*dacl).AceCount };
    for index in 0..count {
        let mut ace: *mut c_void = ptr::null_mut();
        check(unsafe { GetAce(dacl, u32::from(index), &mut ace) })?;
        if ace.is_null() {
            return Ok(false);
        }
        let header = unsafe { &*ace.cast::<windows_sys::Win32::Security::ACE_HEADER>() };
        if usize::from(header.AceSize) < size_of::<ACCESS_ALLOWED_ACE>() || header.AceFlags & 8 != 0
        {
            return Ok(false);
        }
        let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
        if u32::from(unsafe { (*allowed).Header.AceType }) != ACCESS_ALLOWED_ACE_TYPE {
            return Ok(false);
        }
        let trustee = unsafe { ptr::addr_of_mut!((*allowed).SidStart) }.cast::<c_void>();
        if sid_string(trustee)? != sid {
            return Ok(false);
        }
    }
    Ok(count > 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileId {
    pub volume: u64,
    pub index: u64,
    pub links: u32,
}

impl FileId {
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

pub fn open_pinned(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

pub fn open_entry(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

pub fn lock_file(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::MetadataExt;
    let file = std::fs::OpenOptions::new()
        .access_mode(GENERIC_WRITE | DELETE)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|error| {
            if matches!(error.raw_os_error(), Some(32)) {
                io::Error::from(io::ErrorKind::WouldBlock)
            } else {
                error
            }
        })?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    let size = u32::try_from(size_of::<FILE_DISPOSITION_INFO>())
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    check(unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            ptr::from_ref(&disposition).cast(),
            size,
        )
    })?;
    Ok(file)
}

fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    let mut units: Vec<_> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    units.push(0);
    Ok(units)
}

pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide_path(from)?, wide_path(to)?);
    check(unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) })
}

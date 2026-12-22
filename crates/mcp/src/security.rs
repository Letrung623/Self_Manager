//! A security descriptor that lets only the signed-in Windows user in, for the pipe and the
//! endpoint file.
//!
//! SDDL `D:P(A;;GA;;;<user SID>)`: a protected DACL (nothing inherited from the folder) with a
//! single entry granting the current user full access. No other account, group, SYSTEM or
//! Administrators entry.

use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::os::windows::io::FromRawHandle;
use std::path::Path;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_FILE_NOT_FOUND, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1,
    SE_FILE_OBJECT, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, DeleteFileW, CREATE_NEW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn wide_path(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string the system allocated, then frees it.
unsafe fn take_local_string(ptr: *mut u16) -> String {
    let mut len = 0;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
    unsafe { LocalFree(ptr as *mut c_void) };
    s
}

fn last_error(what: &str) -> std::io::Error {
    let code = unsafe { GetLastError() };
    std::io::Error::other(format!("{what} failed ({code})"))
}

/// The SID of the account this process runs as, like `S-1-5-21-…`.
pub fn current_user_sid() -> std::io::Result<String> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(last_error("OpenProcessToken"));
        }
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        // u64 elements keep TOKEN_USER aligned.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr() as *mut c_void, len, &mut len);
        CloseHandle(token);
        if ok == 0 {
            return Err(last_error("GetTokenInformation"));
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(last_error("ConvertSidToStringSidW"));
        }
        Ok(take_local_string(text))
    }
}

pub fn owner_only_sddl(sid: &str) -> String {
    format!("D:P(A;;GA;;;{sid})")
}

/// A self-relative security descriptor allocated by the system.
pub struct OwnerOnly {
    descriptor: PSECURITY_DESCRIPTOR,
}

// The descriptor is never changed after it is built.
unsafe impl Send for OwnerOnly {}
unsafe impl Sync for OwnerOnly {}

impl OwnerOnly {
    pub fn new() -> std::io::Result<Self> {
        let sddl = wide(&owner_only_sddl(&current_user_sid()?));
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(last_error("ConvertStringSecurityDescriptorToSecurityDescriptorW"));
        }
        Ok(Self { descriptor })
    }

    /// For `CreateFileW`, `CreateNamedPipeW` and friends. Valid while `self` lives.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor,
            bInheritHandle: 0,
        }
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        unsafe { LocalFree(self.descriptor as *mut c_void) };
    }
}

/// Writes `bytes` to `path` so that only the current user can open it. The file is created
/// fresh under a temporary name with the descriptor, then renamed over `path`; a rename keeps
/// the file's own descriptor, so an older file's permissions never carry over.
pub fn write_owner_only(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let tmp_w = wide_path(&tmp);
    unsafe {
        if DeleteFileW(tmp_w.as_ptr()) == 0 && GetLastError() != ERROR_FILE_NOT_FOUND {
            return Err(last_error("DeleteFileW"));
        }
    }
    let owner = OwnerOnly::new()?;
    let attrs = owner.attributes();
    let handle = unsafe {
        CreateFileW(
            tmp_w.as_ptr(),
            GENERIC_WRITE,
            0,
            &attrs,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(last_error("CreateFileW"));
    }
    let written = {
        let mut file = unsafe { File::from_raw_handle(handle as _) };
        file.write_all(bytes).and_then(|_| file.sync_all())
    };
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

unsafe fn dacl_text(descriptor: PSECURITY_DESCRIPTOR) -> std::io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            std::ptr::null_mut(),
        )
    };
    unsafe { LocalFree(descriptor as *mut c_void) };
    if ok == 0 {
        return Err(last_error("ConvertSecurityDescriptorToStringSecurityDescriptorW"));
    }
    Ok(unsafe { take_local_string(text) })
}

/// The DACL of a file as SDDL, for tests and checks.
pub fn file_dacl(path: &Path) -> std::io::Result<String> {
    let path_w = wide_path(path);
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    let rc = unsafe {
        GetNamedSecurityInfoW(
            path_w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        )
    };
    if rc != 0 {
        return Err(std::io::Error::other(format!("GetNamedSecurityInfoW failed ({rc})")));
    }
    unsafe { dacl_text(descriptor) }
}

/// The DACL of an open kernel object (such as a pipe) as SDDL.
pub fn handle_dacl(handle: HANDLE) -> std::io::Result<String> {
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    let rc = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        )
    };
    if rc != 0 {
        return Err(std::io::Error::other(format!("GetSecurityInfo failed ({rc})")));
    }
    unsafe { dacl_text(descriptor) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sid_is_a_user_sid() {
        let sid = current_user_sid().unwrap();
        assert!(sid.starts_with("S-1-5-"), "{sid}");
    }

    #[test]
    fn written_files_admit_only_the_user() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp-endpoint.json");
        std::fs::write(&path, b"old file with inherited permissions").unwrap();
        write_owner_only(&path, b"{\"secret\":1}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"secret\":1}");
        let sid = current_user_sid().unwrap();
        // Full access (FA) for the user only; P = not inherited from the folder.
        assert_eq!(file_dacl(&path).unwrap(), format!("D:P(A;;FA;;;{sid})"));
        assert!(!path.with_extension("tmp").exists());
    }
}

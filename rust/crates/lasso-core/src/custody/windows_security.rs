//! Handle-bound private owner and DACL validation for Windows custody.
//! The established Go owner creates `D:P(A;;FA;;;SY)(A;;FA;;;OW)`.
use super::{SavedCustodyError, cause, unresolved};
use std::{
    io, mem, ptr,
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LocalFree},
    Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER,
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetTokenInformation, IsValidAcl,
        IsValidSecurityDescriptor, IsValidSid, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
        TOKEN_QUERY, TOKEN_USER, TokenUser, WinCreatorOwnerRightsSid, WinLocalSystemSid,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

// A failed native release is observed once, never retried or treated as closed.
static RETAINED_TOKENS: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();
static RETAINED_DESCRIPTORS: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();

fn note(reason: &'static str) {
    #[cfg(test)]
    eprintln!("TUI_PRIVATE_REFUSAL={reason}");
    #[cfg(not(test))]
    let _ = reason;
}
fn refuse(reason: &'static str) -> SavedCustodyError {
    note(reason);
    unresolved()
}

pub(super) fn private(handle: HANDLE) -> Result<(), SavedCustodyError> {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            note("token-open");
            return Err(cause(io::Error::last_os_error()));
        }
        let mut descriptor = ptr::null_mut();
        let outcome = (|| {
            let mut length = 0;
            GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut length);
            if (length as usize) < mem::size_of::<TOKEN_USER>() || length > 65536 {
                return Err(refuse("token-information"));
            }
            let mut storage = vec![0usize; (length as usize).div_ceil(mem::size_of::<usize>())];
            if GetTokenInformation(
                token,
                TokenUser,
                storage.as_mut_ptr().cast(),
                length,
                &mut length,
            ) == 0
            {
                note("token-query");
                return Err(cause(io::Error::last_os_error()));
            }
            let user = (*(storage.as_ptr().cast::<TOKEN_USER>())).User.Sid;
            if user.is_null() || IsValidSid(user) == 0 {
                return Err(refuse("token-user-invalid"));
            }
            let mut owner = ptr::null_mut();
            let mut dacl = ptr::null_mut();
            let status = GetSecurityInfo(
                handle,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                ptr::null_mut(),
                &mut dacl,
                ptr::null_mut(),
                &mut descriptor,
            );
            if status != 0 {
                note(if status == 5 {
                    "query-access-denied"
                } else {
                    "query-failed"
                });
                return Err(cause(io::Error::from_raw_os_error(status as i32)));
            }
            if descriptor.is_null()
                || IsValidSecurityDescriptor(descriptor) == 0
                || owner.is_null()
                || IsValidSid(owner) == 0
            {
                return Err(refuse("descriptor-invalid"));
            }
            if EqualSid(owner, user) == 0 {
                return Err(refuse("owner-mismatch"));
            }
            if dacl.is_null() {
                return Err(refuse("null-dacl"));
            }
            if IsValidAcl(dacl) == 0 {
                return Err(refuse("acl-invalid"));
            }
            for index in 0..(*dacl).AceCount {
                let mut raw = ptr::null_mut();
                if GetAce(dacl, u32::from(index), &mut raw) == 0 || raw.is_null() {
                    return Err(refuse("ace-query"));
                }
                let header = &*raw.cast::<ACE_HEADER>();
                if !matches!(header.AceType, 0 | 1) || usize::from(header.AceSize) < 16 {
                    return Err(refuse("ace-unsupported"));
                }
                // Allow and deny ACEs have the same header, mask and SID layout.
                let ace = &*raw.cast::<ACCESS_ALLOWED_ACE>();
                let sid = ptr::addr_of!(ace.SidStart).cast_mut().cast::<u8>();
                let sid_len = 8usize + 4usize * usize::from(*sid.add(1));
                if sid_len > usize::from(header.AceSize) - 8 || IsValidSid(sid.cast()) == 0 {
                    return Err(refuse("ace-sid-invalid"));
                }
                // Deny entries cannot broaden access; their structure was still checked.
                if header.AceType == 1 {
                    continue;
                }
                const SENSITIVE: u32 = 0xf000_0000 | 0x000d_01ff;
                if ace.Mask & SENSITIVE != 0
                    && EqualSid(sid.cast(), user) == 0
                    && IsWellKnownSid(sid.cast(), WinLocalSystemSid) == 0
                    && IsWellKnownSid(sid.cast(), WinCreatorOwnerRightsSid) == 0
                {
                    return Err(refuse("foreign-sensitive-grant"));
                }
            }
            Ok(())
        })();
        let mut cleanup_failed = false;
        if !descriptor.is_null() && !LocalFree(descriptor.cast()).is_null() {
            RETAINED_DESCRIPTORS
                .get_or_init(|| Mutex::new(vec![]))
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(descriptor as usize);
            cleanup_failed = true;
        }
        if CloseHandle(token) == 0 {
            RETAINED_TOKENS
                .get_or_init(|| Mutex::new(vec![]))
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(token as usize);
            cleanup_failed = true;
        }
        if cleanup_failed {
            return Err(refuse("query-release-uncertain"));
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        path::Path,
    };
    use windows_sys::Win32::Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SetSecurityInfo},
        CreateWellKnownSid, GetSecurityDescriptorDacl, PROTECTED_DACL_SECURITY_INFORMATION,
        WinBuiltinAdministratorsSid,
    };
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
    const ACCESS: u32 = 0x8000_0000 | 0x4000_0000 | 0x0002_0000 | 0x0004_0000;

    fn dacl(handle: HANDLE, text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let mut descriptor = ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                1,
                &mut descriptor,
                ptr::null_mut(),
            ) == 0
            {
                return false;
            }
            let mut present = 0;
            let mut defaulted = 0;
            let mut acl = ptr::null_mut();
            let parsed =
                GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted) != 0
                    && present != 0;
            let status = if parsed {
                SetSecurityInfo(
                    handle,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    acl,
                    ptr::null_mut(),
                )
            } else {
                1
            };
            assert!(LocalFree(descriptor.cast()).is_null());
            parsed && status == 0
        }
    }
    fn open(path: &Path) -> fs::File {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .access_mode(ACCESS)
            .open(path)
            .unwrap()
    }
    #[test]
    fn native_private_descriptor_controls_preserve_generated_bytes() {
        use std::io::{Read, Seek, SeekFrom, Write};
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-security-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("generated-record");
        let mut file = open(&path);
        file.write_all(b"generated-private-evidence").unwrap();
        file.sync_all().unwrap();
        let handle = file.as_raw_handle();
        let go = "D:P(A;;FA;;;SY)(A;;FA;;;OW)";
        assert!(dacl(handle, go));
        assert!(private(handle).is_ok(), "Go-compatible owner-rights DACL");
        assert!(dacl(handle, "D:P(A;;FA;;;SY)(A;;FA;;;OW)(A;;GR;;;WD)"));
        assert!(private(handle).is_err(), "foreign read must refuse");
        assert!(dacl(handle, "D:P(A;;FA;;;SY)(A;;FA;;;OW)(A;;GW;;;WD)"));
        assert!(private(handle).is_err(), "foreign write must refuse");
        unsafe {
            assert_eq!(
                SetSecurityInfo(
                    handle,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null(),
                    ptr::null()
                ),
                0
            );
        }
        assert!(private(handle).is_err(), "null DACL must refuse");
        assert!(dacl(handle, go));
        assert!(private(handle).is_ok());
        if dacl(handle, "D:P(A;;FA;;;SY)(A;;FA;;;OW)(OA;;GR;;;WD)") {
            assert!(private(handle).is_err(), "object ACE must refuse");
            println!("CONTROL_OBJECT_ACE=passed");
            assert!(dacl(handle, go));
        } else {
            println!("CONTROL_OBJECT_ACE=unavailable");
        }
        // Owner substitution is attempted only inside this generated fixture.
        let mut sid = vec![0u32; 32];
        let mut sid_len = (sid.len() * mem::size_of::<u32>()) as u32;
        let created = unsafe {
            CreateWellKnownSid(
                WinBuiltinAdministratorsSid,
                ptr::null_mut(),
                sid.as_mut_ptr().cast(),
                &mut sid_len,
            )
        } != 0;
        let owner_file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .access_mode(ACCESS | 0x0008_0000)
            .open(&path);
        let mismatch = if created {
            if let Ok(owner_file) = owner_file {
                let status = unsafe {
                    SetSecurityInfo(
                        owner_file.as_raw_handle(),
                        SE_FILE_OBJECT,
                        OWNER_SECURITY_INFORMATION,
                        sid.as_mut_ptr().cast(),
                        ptr::null_mut(),
                        ptr::null(),
                        ptr::null(),
                    )
                };
                if status == 0 {
                    assert!(private(handle).is_err(), "mismatched owner must refuse");
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        println!(
            "CONTROL_OWNER_MISMATCH={}",
            if mismatch { "passed" } else { "unavailable" }
        );
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut raw = Vec::new();
        file.read_to_end(&mut raw).unwrap();
        assert_eq!(raw, b"generated-private-evidence");
        drop(file);
        // If owner substitution prevents cleanup, retain only this generated
        // fixture until the runner's ephemeral storage is torn down.
        if fs::remove_file(&path).is_ok() {
            fs::remove_dir(&root).unwrap();
            println!("CONTROL_FIXTURE=removed");
        } else {
            println!("CONTROL_FIXTURE=ephemeral-not-exported");
        }
    }
    #[test]
    fn native_store_refuses_nonprivate_existing_directory_without_mutation() {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "tui374-security-owner-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&root).unwrap();
        let directory = root.join("service-lasso-tui");
        fs::create_dir(&directory).unwrap();
        let sentinel = directory.join("sentinel");
        fs::write(&sentinel, b"untouched-generated-evidence").unwrap();
        let access = fs::OpenOptions::new()
            .read(true)
            .access_mode(ACCESS)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&directory)
            .unwrap();
        assert!(dacl(
            access.as_raw_handle(),
            "D:P(A;;FA;;;SY)(A;;FA;;;OW)(A;;GR;;;WD)"
        ));
        drop(access);
        assert!(super::super::WindowsCustodyOwner::acquire(&directory).is_err());
        assert!(
            !directory
                .join("operation-reconciliation.json.custody")
                .exists()
        );
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"untouched-generated-evidence"
        );
        let access = fs::OpenOptions::new()
            .read(true)
            .access_mode(ACCESS)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&directory)
            .unwrap();
        assert!(dacl(access.as_raw_handle(), "D:P(A;;FA;;;SY)(A;;FA;;;OW)"));
        drop(access);
        let mut owner = super::super::WindowsCustodyOwner::acquire(&directory).unwrap();
        owner.close().unwrap();
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"untouched-generated-evidence"
        );
        drop(owner);
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        let raw = cases[0]["raw"].as_str().unwrap().as_bytes();
        let record = directory.join("operation-reconciliation.json");
        fs::write(&record, raw).unwrap();
        let access = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .access_mode(ACCESS)
            .open(&record)
            .unwrap();
        assert!(dacl(
            access.as_raw_handle(),
            "D:P(A;;FA;;;SY)(A;;FA;;;OW)(A;;GR;;;WD)"
        ));
        drop(access);
        assert!(super::super::WindowsSavedRecord::open(&directory).is_err());
        assert_eq!(fs::read(&record).unwrap(), raw);
        let access = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .access_mode(ACCESS)
            .open(&record)
            .unwrap();
        assert!(dacl(access.as_raw_handle(), "D:P(A;;FA;;;SY)(A;;FA;;;OW)"));
        drop(access);
        let mut reader = super::super::WindowsSavedRecord::open(&directory).unwrap();
        assert_eq!(reader.record().unwrap().original_record_bytes(), raw);
        reader.close().unwrap();
        drop(reader);
        fs::remove_dir_all(root).unwrap();
    }
}

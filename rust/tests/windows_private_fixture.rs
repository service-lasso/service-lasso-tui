//! Test-only exclusive private creation for generated Windows fixtures.
use std::{
    ffi::OsStr,
    fs::File,
    io::Write,
    mem,
    os::windows::{ffi::OsStrExt, io::FromRawHandle},
    path::Path,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE, LocalFree},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        },
        GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_NORMAL},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

fn generated(path: &Path) {
    let temp = std::env::temp_dir();
    assert!(path.is_absolute() && path.starts_with(temp));
    let approved = [
        (".owned-driver", b"generated-driver-v1".as_slice()),
        (".owned-publication", b"generated-publication-v1".as_slice()),
        (".owned-preparation", b"generated-prepare-v1".as_slice()),
        (
            ".owned-custody-fixture",
            b"generated-native-owner-v1".as_slice(),
        ),
        (".owned-store", b"generated-store-v1".as_slice()),
        (".owned-security", b"generated-security-v1".as_slice()),
    ];
    assert!(
        path.ancestors().skip(1).take(3).any(|parent| approved
            .iter()
            .any(|(name, expected)| std::fs::read(parent.join(name))
                .is_ok_and(|value| value == *expected)))
    );
}
fn wide(path: &OsStr) -> Vec<u16> {
    path.encode_wide().chain(Some(0)).collect()
}
fn descriptor() -> Vec<usize> {
    unsafe {
        let mut token = ptr::null_mut();
        assert_ne!(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token),
            0
        );
        let mut length = 0;
        GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut length);
        assert!(length as usize >= mem::size_of::<TOKEN_USER>() && length <= 65536);
        let mut buffer = vec![0usize; (length as usize).div_ceil(mem::size_of::<usize>())];
        assert_ne!(
            GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                length,
                &mut length
            ),
            0
        );
        let sid = (*(buffer.as_ptr().cast::<TOKEN_USER>())).User.Sid;
        let mut text = ptr::null_mut();
        assert_ne!(ConvertSidToStringSidW(sid, &mut text), 0);
        let mut n = 0usize;
        while n < 184 && *text.add(n) != 0 {
            n += 1;
        }
        assert!(n > 0 && n < 184);
        let user = String::from_utf16(std::slice::from_raw_parts(text, n)).unwrap();
        let sddl: Vec<u16> = format!("O:{user}D:P(A;;FA;;;SY)(A;;FA;;;OW)")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut raw = ptr::null_mut();
        let mut size = 0;
        assert_ne!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut raw,
                &mut size
            ),
            0
        );
        let mut copy = vec![0usize; (size as usize).div_ceil(mem::size_of::<usize>())];
        ptr::copy_nonoverlapping(
            raw.cast::<u8>(),
            copy.as_mut_ptr().cast::<u8>(),
            size as usize,
        );
        assert!(LocalFree(raw.cast()).is_null());
        assert!(LocalFree(text.cast()).is_null());
        assert_ne!(CloseHandle(token), 0);
        copy
    }
}
pub(crate) fn create_dir(path: impl AsRef<Path>) {
    let path = path.as_ref();
    generated(path);
    let mut descriptor = descriptor();
    let attr = SECURITY_ATTRIBUTES {
        nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    assert_ne!(
        unsafe { CreateDirectoryW(wide(path.as_os_str()).as_ptr(), &attr) },
        0
    );
}
pub(crate) fn write(path: impl AsRef<Path>, raw: impl AsRef<[u8]>) {
    let path = path.as_ref();
    generated(path);
    let mut descriptor = descriptor();
    let attr = SECURITY_ATTRIBUTES {
        nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    let handle = unsafe {
        CreateFileW(
            wide(path.as_os_str()).as_ptr(),
            GENERIC_WRITE,
            0,
            &attr,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };
    assert_ne!(handle, INVALID_HANDLE_VALUE);
    let mut file = unsafe { File::from_raw_handle(handle) };
    file.write_all(raw.as_ref()).unwrap();
    file.sync_all().unwrap();
}

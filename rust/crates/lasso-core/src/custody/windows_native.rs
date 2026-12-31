//! Windows original ownership and fail-closed native store admission.
use super::{NativeIdentity, SavedCustody, SavedCustodyError, cause};
use std::{
    error::Error,
    ffi::OsStr,
    fmt,
    fs::File,
    io,
    mem::ManuallyDrop,
    os::windows::{
        ffi::OsStrExt,
        fs::FileExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Component, Path, Prefix},
    sync::{Arc, Mutex, OnceLock},
};
use windows_sys::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::*},
    Win32::{
        Foundation::{
            CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
            UNICODE_STRING,
        },
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
            PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR,
        },
        Storage::FileSystem::*,
        System::IO::IO_STATUS_BLOCK,
    },
};
#[cfg(test)]
#[path = "../../../../tests/windows_private_fixture.rs"]
mod private_fixture;
#[path = "windows_security.rs"]
mod security_check;
const READ_CONTROL: u32 = 0x0002_0000;
const CUSTODY: &str = "operation-reconciliation.json.custody";
const WRITE_THROUGH: u32 = 2;
const SYNCHRONIZE: u32 = 0x0010_0000;
const OBJ_CASE_INSENSITIVE: u32 = 0x40;
const NOT_FOUND: i32 = 0xc000_0034u32 as i32;
const PATH_NOT_FOUND: i32 = 0xc000_003au32 as i32;
#[path = "windows_prepare.rs"]
mod preparation;
pub use preparation::WindowsPreparedRecord;
fn unresolved() -> SavedCustodyError {
    super::SavedCustodyError {
        failure: super::Failure::Unresolved,
        cause: None,
    }
}
// This classifier performs no filesystem or network I/O.
fn local_drive_parts(directory: &Path) -> Result<(u8, Vec<std::ffi::OsString>), SavedCustodyError> {
    if !directory.is_absolute() {
        return Err(unresolved());
    }
    let mut components = directory.components();
    let drive = match components.next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(d) => d,
            _ => return Err(unresolved()),
        },
        _ => return Err(unresolved()),
    };
    if !matches!(components.next(), Some(Component::RootDir)) {
        return Err(unresolved());
    }
    let parts = components
        .map(|c| match c {
            Component::Normal(s) => Ok(s.to_os_string()),
            _ => Err(unresolved()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if parts.is_empty() {
        return Err(unresolved());
    }
    Ok((drive, parts))
}
#[repr(C)]
#[derive(Default)]
struct DeviceInformation {
    device_type: u32,
    characteristics: u32,
}
struct VolumeQuery {
    io: IO_STATUS_BLOCK,
    device: DeviceInformation,
}
// Native arguments remain boxed in the original owner until positive completion.
unsafe impl Send for VolumeQuery {}
fn local_device(info: &DeviceInformation) -> bool {
    // Remote, redirected-terminal, WebDAV and virtual-SMB devices deny local custody.
    const NONLOCAL: u32 = 0x10 | 0x1000 | 0x2000 | 0x0008_0000;
    matches!(info.device_type, 7 | 8) && info.characteristics & NONLOCAL == 0
}
fn local_volume_type(kind: u32) -> bool {
    // DRIVE_REMOVABLE and DRIVE_FIXED only; reject remote, unknown and errors.
    matches!(kind, 2 | 3)
}
#[derive(Clone, Copy)]
struct Info(BY_HANDLE_FILE_INFORMATION);
impl Info {
    fn same(self, other: Self) -> bool {
        let (a, b) = (self.0, other.0);
        a.dwVolumeSerialNumber == b.dwVolumeSerialNumber
            && a.nFileIndexHigh == b.nFileIndexHigh
            && a.nFileIndexLow == b.nFileIndexLow
            && a.dwFileAttributes == b.dwFileAttributes
    }
    fn frozen(self, other: Self) -> bool {
        self.same(other)
            && self.0.nFileSizeHigh == other.0.nFileSizeHigh
            && self.0.nFileSizeLow == other.0.nFileSizeLow
            && self.0.ftLastWriteTime.dwHighDateTime == other.0.ftLastWriteTime.dwHighDateTime
            && self.0.ftLastWriteTime.dwLowDateTime == other.0.ftLastWriteTime.dwLowDateTime
            && self.0.nNumberOfLinks == other.0.nNumberOfLinks
    }
    fn matches(self, saved: &NativeIdentity) -> Result<bool, SavedCustodyError> {
        Ok(saved.identity_known
            && saved.platform == "windows"
            && saved.volume.value()? == u64::from(self.0.dwVolumeSerialNumber)
            && saved.file_index_high.value()? == u64::from(self.0.nFileIndexHigh)
            && saved.file_index_low.value()? == u64::from(self.0.nFileIndexLow)
            && saved.attributes.value()? == u64::from(self.0.dwFileAttributes))
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Closed {
    Open,
    Positive,
    Unknown,
}
struct Held {
    file: ManuallyDrop<File>,
    identity: Option<Info>,
    closed: Closed,
    close_error: Option<SavedCustodyError>,
}
impl Held {
    fn handle(&self) -> Result<HANDLE, SavedCustodyError> {
        if self.closed != Closed::Open {
            return Err(unresolved());
        }
        Ok(self.file.as_raw_handle())
    }
}
// Each Nt call owns separate stable boxed arguments and UTF-16/security buffers.
// After completion these private observations are immutable; pointers are never
// dereferenced through shared observations or used as ownership/close authority.
struct NtCall {
    _name: Box<[u16]>,
    _unicode: Box<UNICODE_STRING>,
    attributes: Box<OBJECT_ATTRIBUTES>,
    _security: Option<Box<[usize]>>,
    result: HANDLE,
    io: IO_STATUS_BLOCK,
    access: u32,
    share: u32,
    disposition: u32,
    options: u32,
    status: Option<i32>,
}
unsafe impl Send for NtCall {}
unsafe impl Sync for NtCall {}
struct InfoQuery {
    _handle: usize,
    _information: BY_HANDLE_FILE_INFORMATION,
    _returned: i32,
    _cause: Option<SavedCustodyError>,
}
#[derive(Clone)]
struct ReadObservation {
    _before: Info,
    _after: Option<Info>,
    _raw: Vec<u8>,
    _prefix: usize,
}
struct TemporaryAttempt {
    _file: usize,
    _parent: usize,
    _name: String,
    _raw: Vec<u8>,
    _written: usize,
    _synced: bool,
    _before: Info,
    _after: Option<Info>,
    _readback: Vec<u8>,
    _read: usize,
}
struct RenameAttempt {
    _source: usize,
    _parent: usize,
    _name: Box<[u16]>,
    _buffer: Box<[usize]>,
    _requested: u32,
    _status: Option<i32>,
    _io: IO_STATUS_BLOCK,
}
// Genuine stable native arguments are retained on uncertainty. Diagnostic
// readers never dereference the raw ABI fields or use them as close authority.
unsafe impl Send for RenameAttempt {}
unsafe impl Sync for RenameAttempt {}
/// Local metadata observation only; independent of settlement or service effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsPublicationEffect {
    Unchanged,
    ReplacementApplied,
    ClearApplied,
    Unresolved,
}
#[derive(Clone)]
struct Report {
    primary: SavedCustodyError,
    publication_effect: WindowsPublicationEffect,
    _cleanup: Option<SavedCustodyError>,
    _calls: Vec<Arc<NtCall>>,
    _infos: Vec<Arc<InfoQuery>>,
    _facts: Vec<Option<Info>>,
    _read: Option<Arc<ReadObservation>>,
    _record_read: Option<Arc<ReadObservation>>,
    _writes: Vec<Arc<preparation::JournalAttempt>>,
    _deletes: Vec<Arc<preparation::DeleteAttempt>>,
    _temporaries: Vec<Arc<TemporaryAttempt>>,
    _renames: Vec<Arc<RenameAttempt>>,
}
#[derive(Clone)]
pub struct WindowsOwnerError(Arc<Report>);
impl WindowsOwnerError {
    pub fn publication_effect(&self) -> WindowsPublicationEffect {
        self.0.publication_effect
    }
}
impl fmt::Debug for WindowsOwnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateWindowsCustodyError")
    }
}
impl fmt::Display for WindowsOwnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Local Windows custody is unconfirmed; preserve recovery evidence")
    }
}
impl Error for WindowsOwnerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0.primary)
    }
}
#[derive(Debug)]
struct NtFailure(i32);
impl fmt::Display for NtFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Private native file call failed")
    }
}
impl Error for NtFailure {}
struct Link {
    parent: usize,
    child: usize,
    name: std::ffi::OsString,
}
#[cfg(test)]
type JournalWriteHook = fn(&File, &[u8], u64) -> io::Result<usize>;
#[cfg(test)]
type BeforeRenameHook = fn(&mut Owner) -> Result<(), SavedCustodyError>;
#[cfg(test)]
type AfterRenameHook = fn() -> Result<(), SavedCustodyError>;
#[allow(clippy::vec_box)]
struct Owner {
    handles: Vec<Box<Held>>,
    links: Vec<Link>,
    parent: Option<usize>,
    custody: Option<usize>,
    calls: Vec<Arc<NtCall>>,
    infos: Vec<Arc<InfoQuery>>,
    volume_queries: Vec<Box<VolumeQuery>>,
    read: Option<Arc<ReadObservation>>,
    record_read: Option<Arc<ReadObservation>>,
    record_index: Option<usize>,
    writes: Vec<Arc<preparation::JournalAttempt>>,
    deletes: Vec<Arc<preparation::DeleteAttempt>>,
    temporaries: Vec<Arc<TemporaryAttempt>>,
    renames: Vec<Arc<RenameAttempt>>,
    cleanup_permit: Option<Box<crate::SavedCleanup>>,
    cleanup_checks: Vec<(bool, Option<bool>, std::time::Instant)>,
    failure: Option<WindowsOwnerError>,
    uncertain_native: bool,
    publication_effect: WindowsPublicationEffect,
    #[cfg(test)]
    close_hook: Option<fn(HANDLE, bool) -> io::Result<()>>,
    #[cfg(test)]
    write_hook: Option<JournalWriteHook>,
    #[cfg(test)]
    rename_before_hook: Option<BeforeRenameHook>,
    #[cfg(test)]
    rename_after_hook: Option<AfterRenameHook>,
}
#[allow(clippy::vec_box)]
static RETAINED: OnceLock<Mutex<Vec<Box<Owner>>>> = OnceLock::new();
fn retain(owner: Box<Owner>) {
    let mut owners = RETAINED
        .get_or_init(|| Mutex::new(vec![]))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    owners.push(owner);
}
// An unsuccessful LocalFree is not retried or treated as release authority.
static RETAINED_ALLOCATIONS: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();
fn security() -> Result<Box<[usize]>, SavedCustodyError> {
    let user = security_check::user_sid_text()?;
    let sddl: Vec<u16> = format!("O:{user}D:P(A;;FA;;;SY)(A;;FA;;;OW)")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut pointer: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    let mut length = 0;
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut pointer,
            &mut length,
        )
    } == 0
    {
        return Err(cause(io::Error::last_os_error()));
    }
    if pointer.is_null() {
        return Err(unresolved());
    }
    let mut bytes =
        vec![0usize; (length as usize).div_ceil(std::mem::size_of::<usize>())].into_boxed_slice();
    unsafe {
        std::ptr::copy_nonoverlapping(
            pointer.cast::<u8>(),
            bytes.as_mut_ptr().cast::<u8>(),
            length as usize,
        )
    };
    if !unsafe { LocalFree(pointer.cast()) }.is_null() {
        RETAINED_ALLOCATIONS
            .get_or_init(|| Mutex::new(vec![]))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(pointer as usize);
        return Err(cause(io::Error::last_os_error()));
    }
    if length == 0 {
        return Err(unresolved());
    }
    Ok(bytes)
}
fn close_native(handle: HANDLE) -> io::Result<()> {
    if unsafe { CloseHandle(handle) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
impl Owner {
    fn new() -> Self {
        Self {
            handles: vec![],
            links: vec![],
            parent: None,
            custody: None,
            calls: vec![],
            infos: vec![],
            volume_queries: vec![],
            read: None,
            record_read: None,
            record_index: None,
            writes: vec![],
            deletes: vec![],
            temporaries: vec![],
            renames: vec![],
            cleanup_permit: None,
            cleanup_checks: vec![],
            failure: None,
            uncertain_native: false,
            publication_effect: WindowsPublicationEffect::Unchanged,
            #[cfg(test)]
            close_hook: None,
            #[cfg(test)]
            write_hook: None,
            #[cfg(test)]
            rename_before_hook: None,
            #[cfg(test)]
            rename_after_hook: None,
        }
    }
    fn report(
        &self,
        primary: SavedCustodyError,
        cleanup: Option<SavedCustodyError>,
    ) -> WindowsOwnerError {
        WindowsOwnerError(Arc::new(Report {
            primary,
            publication_effect: self.publication_effect,
            _cleanup: cleanup,
            _calls: self.calls.clone(),
            _infos: self.infos.clone(),
            _facts: self.handles.iter().map(|h| h.identity).collect(),
            _read: self.read.clone(),
            _record_read: self.record_read.clone(),
            _writes: self.writes.clone(),
            _deletes: self.deletes.clone(),
            _temporaries: self.temporaries.clone(),
            _renames: self.renames.clone(),
        }))
    }
    fn handle(&self, index: usize) -> Result<HANDLE, SavedCustodyError> {
        self.handles[index].handle()
    }
    fn private_object(&self, index: usize, scope: &'static str) -> Result<(), SavedCustodyError> {
        security_check::private(self.handle(index)?).inspect_err(|_| {
            #[cfg(test)]
            eprintln!("TUI_PRIVATE_OBJECT={scope}");
            #[cfg(not(test))]
            let _ = scope;
        })
    }
    fn info(&mut self, index: usize) -> Result<Info, SavedCustodyError> {
        let handle = self.handle(index)?;
        let mut query = Arc::new(InfoQuery {
            _handle: handle as usize,
            _information: BY_HANDLE_FILE_INFORMATION::default(),
            _returned: 0,
            _cause: None,
        });
        let actual = Arc::get_mut(&mut query).ok_or_else(unresolved)?;
        actual._returned = unsafe { GetFileInformationByHandle(handle, &mut actual._information) };
        if actual._returned == 0 {
            actual._cause = Some(cause(io::Error::last_os_error()));
        }
        let error = actual._cause.clone();
        let info = actual._information;
        self.infos.push(query);
        if let Some(error) = error {
            return Err(error);
        }
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(unresolved());
        }
        Ok(Info(info))
    }
    fn add(&mut self, handle: HANDLE) -> Result<usize, SavedCustodyError> {
        let index = self.handles.len();
        self.handles.push(Box::new(Held {
            file: ManuallyDrop::new(unsafe { File::from_raw_handle(handle) }),
            identity: None,
            closed: Closed::Open,
            close_error: None,
        }));
        let info = self.info(index)?;
        self.handles[index].identity = Some(info);
        Ok(index)
    }
    fn child(
        &mut self,
        parent: usize,
        name: &OsStr,
        directory: bool,
        create: bool,
        access: u32,
        share: u32,
    ) -> Result<usize, SavedCustodyError> {
        let units: Vec<u16> = name.encode_wide().collect();
        if units.is_empty()
            || units == [46]
            || units == [46, 46]
            || units.iter().any(|v| [0, 47, 92, 58].contains(v))
        {
            return Err(unresolved());
        }
        let length =
            u16::try_from(units.len().checked_mul(2).ok_or_else(unresolved)?).map_err(cause)?;
        let mut name = units.into_boxed_slice();
        let mut unicode = Box::new(UNICODE_STRING {
            Length: length,
            MaximumLength: length,
            Buffer: name.as_mut_ptr(),
        });
        let descriptor = if create { Some(security()?) } else { None };
        let attributes = Box::new(OBJECT_ATTRIBUTES {
            Length: std::mem::size_of::<OBJECT_ATTRIBUTES>() as u32,
            RootDirectory: self.handle(parent)?,
            ObjectName: &*unicode,
            Attributes: OBJ_CASE_INSENSITIVE,
            SecurityDescriptor: descriptor.as_ref().map_or(std::ptr::null(), |s| {
                s.as_ptr().cast::<SECURITY_DESCRIPTOR>()
            }),
            SecurityQualityOfService: std::ptr::null(),
        });
        // The boxes remain at their genuine call addresses after insertion/retention.
        unicode.Buffer = name.as_mut_ptr();
        let options = FILE_OPEN_REPARSE_POINT
            | FILE_SYNCHRONOUS_IO_NONALERT
            | WRITE_THROUGH
            | if directory {
                FILE_DIRECTORY_FILE
            } else {
                FILE_NON_DIRECTORY_FILE
            };
        let mut call = Arc::new(NtCall {
            _name: name,
            _unicode: unicode,
            attributes,
            _security: descriptor,
            result: std::ptr::null_mut(),
            io: IO_STATUS_BLOCK::default(),
            access: access
                | SYNCHRONIZE
                | if create || self.parent == Some(parent) {
                    READ_CONTROL
                } else {
                    0
                },
            share,
            disposition: if create { FILE_CREATE } else { FILE_OPEN },
            options,
            status: None,
        });
        let actual = Arc::get_mut(&mut call).ok_or_else(unresolved)?;
        let status = unsafe {
            NtCreateFile(
                &mut actual.result,
                actual.access,
                &*actual.attributes,
                &mut actual.io,
                std::ptr::null(),
                FILE_ATTRIBUTE_NORMAL,
                actual.share,
                actual.disposition,
                actual.options,
                std::ptr::null(),
                0,
            )
        };
        actual.status = Some(status);
        let handle = actual.result;
        self.calls.push(call);
        // Failed returned values remain observations; only a successful actual
        // native creation transfers an original File object to this owner.
        if status != 0 {
            // Positive nonzero status cannot establish synchronous completion.
            // Keep all genuine call buffers and original owners process-resident.
            self.uncertain_native |= status > 0;
            return Err(cause(NtFailure(status)));
        }
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(unresolved());
        }
        let index = self.add(handle)?;
        if create || self.parent == Some(parent) {
            self.private_object(
                index,
                if create {
                    "created-in-call"
                } else {
                    "existing-open"
                },
            )?;
        }
        if (self.handles[index]
            .identity
            .ok_or_else(unresolved)?
            .0
            .dwFileAttributes
            & FILE_ATTRIBUTE_DIRECTORY
            != 0)
            != directory
        {
            return Err(unresolved());
        }
        Ok(index)
    }
    fn absent(error: &SavedCustodyError) -> bool {
        error
            .cause
            .as_ref()
            .and_then(|c| c._original.downcast_ref::<NtFailure>())
            .is_some_and(|v| matches!(v.0, NOT_FOUND | PATH_NOT_FOUND))
    }
    fn named(
        &mut self,
        parent: usize,
        name: &OsStr,
        directory: bool,
    ) -> Result<Option<Info>, SavedCustodyError> {
        let index = match self.child(
            parent,
            name,
            directory,
            false,
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        ) {
            Ok(i) => i,
            Err(e) if Self::absent(&e) => return Ok(None),
            Err(e) => return Err(e),
        };
        let info = self.handles[index].identity.ok_or_else(unresolved)?;
        self.close_one(index)?;
        Ok(Some(info))
    }
    fn validate(&mut self) -> Result<(), SavedCustodyError> {
        if let Some(parent) = self.parent {
            self.private_object(parent, "held-directory")?;
        }
        if let Some(custody) = self.custody {
            self.private_object(custody, "held-custody")?;
        }
        if let Some(record) = self.record_index {
            self.private_object(record, "held-record")?;
        }
        for i in 0..self.links.len() {
            let link = &self.links[i];
            let (parent, child, name) = (link.parent, link.child, link.name.clone());
            let expected = self.handles[child].identity.ok_or_else(unresolved)?;
            let named = self.named(parent, &name, true)?.ok_or_else(unresolved)?;
            if !expected.same(named) || !expected.same(self.info(child)?) {
                return Err(unresolved());
            }
        }
        if let (Some(parent), Some(custody)) = (self.parent, self.custody) {
            let expected = self.handles[custody].identity.ok_or_else(unresolved)?;
            if !expected.same(
                self.named(parent, OsStr::new(CUSTODY), false)?
                    .ok_or_else(unresolved)?,
            ) || !expected.same(self.info(custody)?)
            {
                return Err(unresolved());
            }
        }
        Ok(())
    }
    fn acquire(&mut self, directory: &Path) -> Result<(), SavedCustodyError> {
        let (drive, parts) = local_drive_parts(directory)?;
        let root = [u16::from(drive), 58, 92, 0];
        // Query only the ordinary drive root; never open a remote/device path.
        if !local_volume_type(unsafe { GetDriveTypeW(root.as_ptr()) }) {
            return Err(unresolved());
        }
        let handle = unsafe {
            CreateFileW(
                root.as_ptr(),
                FILE_READ_ATTRIBUTES | SYNCHRONIZE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_WRITE_THROUGH,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(cause(io::Error::last_os_error()));
        }
        let mut parent = self.add(handle)?;
        let mut query = Box::new(VolumeQuery {
            io: IO_STATUS_BLOCK::default(),
            device: DeviceInformation::default(),
        });
        let status = unsafe {
            NtQueryVolumeInformationFile(
                self.handle(parent)?,
                &mut query.io,
                (&mut query.device as *mut DeviceInformation).cast(),
                std::mem::size_of::<DeviceInformation>() as u32,
                FileFsDeviceInformation,
            )
        };
        let completed = status == 0
            && unsafe { query.io.Anonymous.Status } == 0
            && query.io.Information >= std::mem::size_of::<DeviceInformation>();
        let local = completed && local_device(&query.device);
        self.volume_queries.push(query);
        if status > 0 {
            self.uncertain_native = true;
        }
        if !local {
            return Err(unresolved());
        }
        if self.info(parent)?.0.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
            return Err(unresolved());
        }
        let mut filesystem = [0u16; 32];
        let mut serial = 0;
        if unsafe {
            GetVolumeInformationByHandleW(
                self.handle(parent)?,
                std::ptr::null_mut(),
                0,
                &mut serial,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                filesystem.as_mut_ptr(),
                32,
            )
        } == 0
        {
            return Err(cause(io::Error::last_os_error()));
        }
        let length = filesystem
            .iter()
            .position(|v| *v == 0)
            .ok_or_else(unresolved)?;
        if filesystem[..length] != "NTFS".encode_utf16().collect::<Vec<_>>()
            || serial != self.info(parent)?.0.dwVolumeSerialNumber
        {
            return Err(unresolved());
        }
        for (i, name) in parts.iter().enumerate() {
            let last = i == parts.len() - 1;
            let access = FILE_READ_ATTRIBUTES
                | if last {
                    FILE_LIST_DIRECTORY | READ_CONTROL
                } else {
                    0
                };
            let share = if last {
                0
            } else {
                FILE_SHARE_READ | FILE_SHARE_WRITE
            };
            let child = match self.child(parent, name, true, false, access, share) {
                Ok(v) => v,
                Err(e) if last && Self::absent(&e) => {
                    self.child(parent, name, true, true, access, share)?
                }
                Err(e) => return Err(e),
            };
            self.links.push(Link {
                parent,
                child,
                name: name.clone(),
            });
            parent = child;
        }
        self.parent = Some(parent);
        self.validate()?;
        let custody = match self.child(
            parent,
            OsStr::new(CUSTODY),
            false,
            false,
            GENERIC_READ | GENERIC_WRITE,
            0,
        ) {
            Ok(i) => i,
            Err(e) if Self::absent(&e) => self.child(
                parent,
                OsStr::new(CUSTODY),
                false,
                true,
                GENERIC_READ | GENERIC_WRITE,
                0,
            )?,
            Err(e) => return Err(e),
        };
        self.custody = Some(custody);
        self.validate()
    }
    fn close_one(&mut self, index: usize) -> Result<(), SavedCustodyError> {
        match self.handles[index].closed {
            Closed::Positive => return Ok(()),
            Closed::Unknown => {
                return Err(self.handles[index]
                    .close_error
                    .clone()
                    .unwrap_or_else(unresolved));
            }
            Closed::Open => {}
        }
        let handle = self.handle(index)?;
        #[cfg(test)]
        let outcome = match self.close_hook {
            Some(hook) => hook(handle, self.custody == Some(index)),
            None => close_native(handle),
        };
        #[cfg(not(test))]
        let outcome = close_native(handle);
        match outcome {
            Err(error) => {
                let error = cause(error);
                self.handles[index].closed = Closed::Unknown;
                self.handles[index].close_error = Some(error.clone());
                Err(error)
            }
            Ok(()) => {
                self.handles[index].closed = Closed::Positive;
                Ok(())
            }
        }
    }

    fn no_markers(&mut self) -> Result<(), SavedCustodyError> {
        self.validate()?;
        let parent = self.parent.ok_or_else(unresolved)?;
        for marker in [
            "operation-reconciliation.json.publication",
            "operation-reconciliation.json.publication-recovery.json",
        ] {
            if self
                .named(parent, OsStr::new(marker), marker.ends_with(".publication"))?
                .is_some()
            {
                return Err(unresolved());
            }
        }
        Ok(())
    }
    fn snapshot(&mut self) -> Result<SavedCustody, SavedCustodyError> {
        self.no_markers()?;
        let custody = self.custody.ok_or_else(unresolved)?;
        let before = self.info(custody)?;
        if before.0.nFileSizeHigh != 0 || !matches!(before.0.nFileSizeLow, 0 | 131072) {
            return Err(unresolved());
        }
        let mut raw = vec![0; before.0.nFileSizeLow as usize];
        let mut prefix = 0;
        while prefix < raw.len() {
            match self.handles[custody]
                .file
                .seek_read(&mut raw[prefix..], prefix as u64)
            {
                Ok(0) => {
                    self.read = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _raw: raw,
                        _prefix: prefix,
                    }));
                    return Err(unresolved());
                }
                Ok(n) => prefix += n,
                Err(e) => {
                    self.read = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _raw: raw,
                        _prefix: prefix,
                    }));
                    return Err(cause(e));
                }
            }
        }
        let after = self.info(custody);
        let snapshot = if after.as_ref().is_ok_and(|a| before.frozen(*a)) {
            SavedCustody::decode(&raw)
        } else {
            Err(unresolved())
        };
        self.read = Some(Arc::new(ReadObservation {
            _before: before,
            _after: after.as_ref().ok().copied(),
            _raw: raw,
            _prefix: prefix,
        }));
        after?;
        let snapshot = snapshot?;
        if let Some(record) = &snapshot.record
            && (!before.matches(&record.identity)?
                || !before.matches(&record.exclusion_identity)?)
        {
            return Err(unresolved());
        }
        self.validate()?;
        Ok(snapshot)
    }
    fn read_metadata(
        &mut self,
        snapshot: &SavedCustody,
    ) -> Result<Option<crate::SavedOperation>, SavedCustodyError> {
        self.record_index = None;
        self.no_markers()?;
        let parent = self.parent.ok_or_else(unresolved)?;
        let name = OsStr::new("operation-reconciliation.json");
        let index = match self.child(
            parent,
            name,
            false,
            false,
            GENERIC_READ | DELETE,
            FILE_SHARE_READ,
        ) {
            Ok(index) => index,
            Err(e) if Self::absent(&e) => {
                if !snapshot.current_record_matches(None) {
                    return Err(unresolved());
                }
                self.no_markers()?;
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        self.record_index = Some(index);
        let before = self.info(index)?;
        self.record_read = Some(Arc::new(ReadObservation {
            _before: before,
            _after: None,
            _raw: vec![],
            _prefix: 0,
        }));
        if before.0.nFileSizeHigh != 0 || before.0.nFileSizeLow == 0 || before.0.nFileSizeLow > 4096
        {
            return Err(unresolved());
        }
        let mut raw = vec![0; 4097];
        let mut prefix = 0;
        let outcome = loop {
            match self.handles[index]
                .file
                .seek_read(&mut raw[prefix..], prefix as u64)
            {
                Ok(0) => break Ok(()),
                Ok(n) => {
                    prefix += n;
                    if prefix == raw.len() {
                        break Err(unresolved());
                    }
                }
                Err(e) => break Err(cause(e)),
            }
        };
        let after = self.info(index);
        let agrees = after.as_ref().is_ok_and(|after| before.frozen(*after))
            && prefix == before.0.nFileSizeLow as usize;
        let observation = Arc::new(ReadObservation {
            _before: before,
            _after: after.as_ref().ok().copied(),
            _raw: raw,
            _prefix: prefix,
        });
        self.record_read = Some(observation.clone());
        outcome?;
        after?;
        let raw = &observation._raw[..prefix];
        if !agrees
            || !before.same(self.named(parent, name, false)?.ok_or_else(unresolved)?)
            || !snapshot.current_record_matches(Some(raw))
        {
            return Err(unresolved());
        }
        let record = crate::SavedOperation::decode(raw).map_err(cause)?;
        self.no_markers()?;
        Ok(Some(record))
    }
    fn finish(&mut self) -> Result<(), SavedCustodyError> {
        if self.uncertain_native || self.handles.iter().any(|h| h.closed == Closed::Unknown) {
            return Err(unresolved());
        }
        self.validate()?;
        let protected = [self.parent, self.custody];
        for index in (0..self.handles.len()).rev() {
            if !protected.contains(&Some(index)) {
                self.close_one(index)?
            }
        }
        if let Some(index) = self.custody {
            let parent = self.parent.ok_or_else(unresolved)?;
            let expected = self.handles[index].identity.ok_or_else(unresolved)?;
            if !expected.same(
                self.named(parent, OsStr::new(CUSTODY), false)?
                    .ok_or_else(unresolved)?,
            ) || !expected.same(self.info(index)?)
            {
                return Err(unresolved());
            }
            self.close_one(index)?
        }
        if let Some(index) = self.parent {
            self.close_one(index)?
        }
        Ok(())
    }
}
/// Original NTFS parent and same-file sharing exclusions only. This can create
/// the established empty custody file; it cannot publish or clear metadata.
pub struct WindowsCustodyOwner {
    inner: Option<Box<Owner>>,
    result: Option<Result<(), WindowsOwnerError>>,
}
impl fmt::Debug for WindowsCustodyOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private Windows original custody]")
    }
}
impl WindowsCustodyOwner {
    pub fn acquire(directory: &Path) -> Result<Self, WindowsOwnerError> {
        let mut owner = Box::new(Owner::new());
        if let Err(primary) = owner.acquire(directory) {
            let cleanup = owner.finish().err();
            let error = owner.report(primary, cleanup.clone());
            if cleanup.is_some() {
                owner.failure = Some(error.clone());
                retain(owner)
            }
            return Err(error);
        }
        Ok(Self {
            inner: Some(owner),
            result: None,
        })
    }
    pub fn snapshot(&mut self) -> Result<SavedCustody, WindowsOwnerError> {
        let owner = self.inner.as_mut().ok_or_else(|| {
            WindowsOwnerError(Arc::new(Report {
                primary: unresolved(),
                publication_effect: WindowsPublicationEffect::Unresolved,
                _cleanup: None,
                _calls: vec![],
                _infos: vec![],
                _facts: vec![],
                _read: None,
                _record_read: None,
                _writes: vec![],
                _deletes: vec![],
                _temporaries: vec![],
                _renames: vec![],
            }))
        })?;
        owner.snapshot().map_err(|e| owner.report(e, None))
    }
    pub fn close(&mut self) -> Result<(), WindowsOwnerError> {
        if let Some(result) = &self.result {
            return result.clone();
        }
        let Some(mut owner) = self.inner.take() else {
            return Err(WindowsOwnerError(Arc::new(Report {
                primary: unresolved(),
                publication_effect: WindowsPublicationEffect::Unresolved,
                _cleanup: None,
                _calls: vec![],
                _infos: vec![],
                _facts: vec![],
                _read: None,
                _record_read: None,
                _writes: vec![],
                _deletes: vec![],
                _temporaries: vec![],
                _renames: vec![],
            })));
        };
        let result = owner.finish().map_err(|e| owner.report(e, None));
        if let Err(e) = &result {
            owner.failure = Some(e.clone());
            retain(owner)
        }
        self.result = Some(result.clone());
        result
    }
}
impl Drop for WindowsCustodyOwner {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Frozen V2/V3 inspection only. No metadata publication, migration or clearing.
pub struct WindowsSavedRecord {
    owner: WindowsCustodyOwner,
    record: Option<crate::SavedOperation>,
    snapshot: SavedCustody,
}
impl fmt::Debug for WindowsSavedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private Windows saved record]")
    }
}
impl WindowsSavedRecord {
    pub fn open(directory: &Path) -> Result<Self, WindowsOwnerError> {
        let mut owner = WindowsCustodyOwner::acquire(directory)?;
        let result = owner.snapshot().and_then(|snapshot| {
            let inner = owner.inner.as_mut().expect("live original owner");
            inner
                .read_metadata(&snapshot)
                .map(|record| (record, snapshot))
                .map_err(|error| inner.report(error, None))
        });
        match result {
            Ok((record, snapshot)) => Ok(Self {
                owner,
                record,
                snapshot,
            }),
            Err(primary) => match owner.close() {
                Ok(()) => Err(primary),
                Err(cleanup) => Err(WindowsOwnerError(Arc::new(Report {
                    publication_effect: primary.publication_effect(),
                    primary: cause(primary),
                    _cleanup: Some(cause(cleanup)),
                    _calls: vec![],
                    _infos: vec![],
                    _facts: vec![],
                    _read: None,
                    _record_read: None,
                    _writes: vec![],
                    _deletes: vec![],
                    _temporaries: vec![],
                    _renames: vec![],
                }))),
            },
        }
    }
    pub fn record(&self) -> Option<&crate::SavedOperation> {
        self.record.as_ref()
    }
    /// Validates an absent slot under the same original exclusions. No writes.
    pub fn admit_absent_write(&mut self) -> Result<(), WindowsOwnerError> {
        let Some(owner) = self.owner.inner.as_deref_mut() else {
            return self.owner.snapshot().map(|_| ());
        };
        let result = (|| {
            if self.record.is_some() {
                return Err(unresolved());
            }
            let current = owner.snapshot()?;
            if current.original_custody_bytes() != self.snapshot.original_custody_bytes() {
                return Err(unresolved());
            }
            let custody = owner.custody.ok_or_else(unresolved)?;
            let info = owner.info(custody)?;
            if info.0.nNumberOfLinks != 1
                || info.0.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_READONLY)
                    != 0
            {
                return Err(unresolved());
            }
            let parent = owner.parent.ok_or_else(unresolved)?;
            if owner
                .named(parent, OsStr::new("operation-reconciliation.json"), false)?
                .is_some()
            {
                return Err(unresolved());
            }
            owner.no_markers()
        })();
        result.map_err(|error| owner.report(error, None))
    }
    pub fn close(&mut self) -> Result<(), WindowsOwnerError> {
        self.owner.close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        process::Command,
        sync::atomic::{AtomicUsize, Ordering},
    };
    const CHILD: &str = "custody::windows_native::tests::child_owner";
    fn fixture() -> std::path::PathBuf {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!(
            "tui374-windows-owner-{}",
            nonce.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        fs::create_dir(&path).unwrap();
        fs::write(
            path.join(".owned-custody-fixture"),
            b"generated-native-owner-v1",
        )
        .unwrap();
        path
    }
    fn child(root: &Path, mode: &str) {
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD, "--nocapture", "--test-threads=1"])
            .env("TUI374_WIN_OWNER_ROOT", root)
            .env("TUI374_WIN_OWNER_MODE", mode)
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "owned Windows child failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    static UNKNOWN_CALLS: AtomicUsize = AtomicUsize::new(0);
    fn unknown_after_actual_close(handle: HANDLE, custody: bool) -> io::Result<()> {
        close_native(handle)?;
        if custody {
            UNKNOWN_CALLS.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "controlled native release ambiguity",
            ))
        } else {
            Ok(())
        }
    }
    #[test]
    fn child_owner() {
        let Ok(mode) = std::env::var("TUI374_WIN_OWNER_MODE") else {
            return;
        };
        let root = std::path::PathBuf::from(std::env::var_os("TUI374_WIN_OWNER_ROOT").unwrap());
        assert_eq!(
            fs::read(root.join(".owned-custody-fixture")).unwrap(),
            b"generated-native-owner-v1"
        );
        let directory = root.join("service-lasso-tui");
        if mode == "busy" {
            assert!(WindowsCustodyOwner::acquire(&directory).is_err());
            return;
        }
        let mut owner = WindowsCustodyOwner::acquire(&directory).unwrap();
        assert!(owner.snapshot().unwrap().generation().is_none());
        if mode == "unknown" {
            let original = &**owner.inner.as_ref().unwrap() as *const Owner as usize;
            let files: Vec<_> = owner
                .inner
                .as_ref()
                .unwrap()
                .handles
                .iter()
                .map(|h| &h.file as *const ManuallyDrop<File> as usize)
                .collect();
            owner.inner.as_mut().unwrap().close_hook = Some(unknown_after_actual_close);
            let first = owner.close().unwrap_err();
            let second = owner.close().unwrap_err();
            assert!(Arc::ptr_eq(&first.0, &second.0));
            drop(owner);
            assert_eq!(UNKNOWN_CALLS.load(Ordering::SeqCst), 1);
            let retained = RETAINED.get().unwrap().lock().unwrap();
            let same = retained
                .iter()
                .find(|v| &***v as *const Owner as usize == original)
                .unwrap();
            assert_eq!(
                same.handles
                    .iter()
                    .take(files.len())
                    .map(|h| &h.file as *const ManuallyDrop<File> as usize)
                    .collect::<Vec<_>>(),
                files
            );
            assert!(same.handles.iter().any(|h| h.closed == Closed::Unknown));
            return;
        }
        assert_eq!(mode, "free");
        owner.close().unwrap();
        owner.close().unwrap();
        assert!(owner.snapshot().is_err());
    }
    #[test]
    fn native_ntfs_exclusions_and_once_only_release() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        let mut owner = WindowsCustodyOwner::acquire(&directory).unwrap();
        assert!(owner.snapshot().unwrap().generation().is_none());
        child(&root, "busy");
        owner.close().unwrap();
        owner.close().unwrap();
        child(&root, "free");
        assert_eq!(fs::read(directory.join(CUSTODY)).unwrap(), b"");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unknown_release_preserves_actual_owner_without_retry() {
        let root = fixture();
        child(&root, "unknown");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_reparse_and_regular_ancestor_refusals_preserve_foreign_data() {
        let root = fixture();
        let foreign = fixture();
        fs::write(foreign.join("sentinel"), b"unchanged").unwrap();
        std::os::windows::fs::symlink_dir(&foreign, root.join("linked"))
            .expect("native reparse fixture requires Windows symlink privilege");
        assert!(WindowsCustodyOwner::acquire(&root.join("linked/service-lasso-tui")).is_err());
        assert!(!foreign.join("service-lasso-tui").exists());
        fs::write(root.join("regular"), b"unchanged-file").unwrap();
        assert!(WindowsCustodyOwner::acquire(&root.join("regular/service-lasso-tui")).is_err());
        assert_eq!(fs::read(foreign.join("sentinel")).unwrap(), b"unchanged");
        assert_eq!(fs::read(root.join("regular")).unwrap(), b"unchanged-file");
        assert!(WindowsCustodyOwner::acquire(Path::new(r"\\server\share\custody")).is_err());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(foreign).unwrap();
    }
    #[test]
    fn native_v2_v3_record_reads_preserve_bytes_and_refuse_partial_or_marked_state() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../.governance/project/evidence/374/retained-cases.json"
        ))
        .unwrap();
        let v3 = cases[0]["raw"].as_str().unwrap().as_bytes().to_vec();
        let v2 = br#"{ "version":2, "operationId":"legacy-root", "connectionName":"profile", "reconciliationContext":"slrc1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" }"#.to_vec();
        for raw in [v2, v3] {
            let root = fixture();
            let directory = root.join("service-lasso-tui");
            private_fixture::create_dir(&directory);
            private_fixture::write(directory.join("operation-reconciliation.json"), &raw);
            let mut record = WindowsSavedRecord::open(&directory).unwrap();
            assert_eq!(record.record().unwrap().original_record_bytes(), raw);
            record.close().unwrap();
            record.close().unwrap();
            assert_eq!(
                fs::read(directory.join("operation-reconciliation.json")).unwrap(),
                raw
            );
            assert_eq!(fs::read(directory.join(CUSTODY)).unwrap(), b"");
            private_fixture::create_dir(
                directory.join("operation-reconciliation.json.publication"),
            );
            assert!(WindowsSavedRecord::open(&directory).is_err());
            assert_eq!(
                fs::read(directory.join("operation-reconciliation.json")).unwrap(),
                raw
            );
            fs::remove_dir_all(root).unwrap();
        }
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        private_fixture::write(directory.join("operation-reconciliation.json"), b"{partial");
        let error = WindowsSavedRecord::open(&directory).unwrap_err();
        assert!(
            error
                .0
                ._record_read
                .as_ref()
                .is_some_and(|read| read._prefix == 8 && read._raw.len() == 4097)
        );
        assert_eq!(
            fs::read(directory.join("operation-reconciliation.json")).unwrap(),
            b"{partial"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_absent_admission_keeps_original_exclusions_and_refuses_new_names_or_aliases() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        let mut record = WindowsSavedRecord::open(&directory).unwrap();
        record.admit_absent_write().unwrap();
        child(&root, "busy");
        assert!(
            record
                .owner
                .snapshot()
                .unwrap()
                .original_custody_bytes()
                .is_empty()
        );
        assert!(
            !directory
                .join("operation-reconciliation.json.publication")
                .exists()
        );
        let metadata = directory.join("operation-reconciliation.json");
        private_fixture::write(&metadata, b"foreign-not-read");
        assert!(record.admit_absent_write().is_err());
        assert_eq!(fs::read(&metadata).unwrap(), b"foreign-not-read");
        record.close().unwrap();
        fs::remove_file(&metadata).unwrap();
        let alias = directory.join("custody-alias");
        fs::hard_link(directory.join(CUSTODY), &alias).unwrap();
        let mut record = WindowsSavedRecord::open(&directory).unwrap();
        assert!(record.admit_absent_write().is_err());
        record.close().unwrap();
        assert_eq!(fs::read(&alias).unwrap(), b"");
        fs::remove_file(alias).unwrap();
        let mut record = WindowsSavedRecord::open(&directory).unwrap();
        record.admit_absent_write().unwrap();
        record.close().unwrap();
        assert!(record.admit_absent_write().is_err());
        child(&root, "free");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn native_saved_record_reparse_target_is_never_read_or_rewritten() {
        let root = fixture();
        let directory = root.join("service-lasso-tui");
        private_fixture::create_dir(&directory);
        let foreign = root.join("foreign-record");
        fs::write(&foreign, b"foreign-sentinel").unwrap();
        std::os::windows::fs::symlink_file(
            &foreign,
            directory.join("operation-reconciliation.json"),
        )
        .expect("native reparse fixture requires Windows symlink privilege");
        assert!(WindowsSavedRecord::open(&directory).is_err());
        assert_eq!(fs::read(foreign).unwrap(), b"foreign-sentinel");
        fs::remove_dir_all(root).unwrap();
    }
}

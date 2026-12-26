//! Original native owner primitive. No operation record/publication/cleanup API.
use super::{Failure, PrivateCause, SavedCustody, SavedCustodyError, bad, cause};
use std::{
    error::Error as StdError,
    ffi::CString,
    fmt,
    fs::{File, Metadata},
    io,
    mem::ManuallyDrop,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{FileExt, MetadataExt},
        },
    },
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};
const NAME: &str = "operation-reconciliation.json.custody";
#[derive(Clone, Copy)]
struct ObjectId {
    dev: u64,
    ino: u64,
    mode: u32,
    uid: u32,
}
#[derive(Clone, Copy)]
struct Identity {
    dev: u64,
    ino: u64,
    mode: u32,
    uid: u32,
    regular: bool,
    nlink: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}
impl Identity {
    fn object(&self) -> ObjectId {
        ObjectId {
            dev: self.dev,
            ino: self.ino,
            mode: self.mode,
            uid: self.uid,
        }
    }
    fn same_named(&self, other: &ObjectId) -> bool {
        self.dev == other.dev
            && self.ino == other.ino
            && self.mode == other.mode
            && self.uid == other.uid
    }
    fn metadata(m: &Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            mode: m.mode(),
            uid: m.uid(),
            regular: m.is_file(),
            nlink: m.nlink(),
            size: m.size(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }
    fn same_object(&self, other: &Self) -> bool {
        self.dev == other.dev && self.ino == other.ino && self.mode == other.mode
    }
    fn frozen(&self, other: &Self) -> bool {
        self.same_object(other)
            && self.uid == other.uid
            && self.nlink == other.nlink
            && self.size == other.size
            && self.modified == other.modified
            && self.changed == other.changed
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Closed {
    Unattempted,
    Succeeded,
    Failed,
}
struct Held {
    file: ManuallyDrop<File>,
    identity: Option<Identity>,
    closed: Closed,
    close_error: Option<SavedCustodyError>,
    _named_in: Option<(usize, CString)>,
}
impl Held {
    // Only a successful native open creates an owned original descriptor.
    unsafe fn opened(fd: i32) -> Self {
        Self {
            file: ManuallyDrop::new(unsafe { File::from_raw_fd(fd) }),
            identity: None,
            closed: Closed::Unattempted,
            close_error: None,
            _named_in: None,
        }
    }
    fn fd(&self) -> Result<i32, SavedCustodyError> {
        if self.closed != Closed::Unattempted {
            return Err(unresolved());
        }
        Ok(self.file.as_raw_fd())
    }
    fn identify(&mut self) -> Result<(), SavedCustodyError> {
        self.fd()?;
        self.identity = Some(Identity::metadata(
            &self.file.metadata().map_err(native_cause)?,
        ));
        Ok(())
    }
    fn identity(&self) -> Result<Identity, SavedCustodyError> {
        self.identity.ok_or_else(unresolved)
    }
}
struct Link {
    parent: usize,
    child: usize,
    name: CString,
}
struct ReadObservation {
    _before: Identity,
    _after: Option<Identity>,
    _buffer: Vec<u8>,
    _confirmed_prefix: usize,
    _attempted: bool,
}
#[derive(Clone)]
struct MarkerObservation {
    _name: &'static str,
    _present: Option<ObjectId>,
    _absence: Option<SavedCustodyError>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativePublicationEffect {
    Unchanged,
    ReplacementApplied,
    ClearApplied,
    Unresolved,
}
#[derive(Clone)]
struct CleanupCheck {
    _fresh: bool,
    _same_owner: Option<bool>,
    _checked: std::time::Instant,
}
struct Owner {
    // Each original native File allocation remains stable as later handles arrive.
    #[allow(clippy::vec_box)]
    handles: Vec<Box<Held>>,
    links: Vec<Link>,
    primary: Option<usize>,
    custody: Option<usize>,
    parent_exclusive_acquired: bool,
    file_exclusive_acquired: bool,
    raw_observation: Option<Arc<ReadObservation>>,
    record_observation: Option<Arc<ReadObservation>>,
    record_absence: Option<SavedCustodyError>,
    journal_attempts: Vec<Arc<prepare::JournalAttempt>>,
    publication_effect: NativePublicationEffect,
    cleanup_permit: Option<Box<crate::SavedCleanup>>,
    cleanup_checks: Vec<CleanupCheck>,
    marker_observations: Vec<MarkerObservation>,
    failure: Option<NativeOwnerError>,
    mismatches: Vec<(ObjectId, ObjectId)>,
    #[cfg(test)]
    close_hook: Option<fn(i32, bool) -> io::Result<()>>,
}
// A failed close keeps the original File objects and facts process-resident.
// Numeric handles are never retried, inspected or reused as authority.
// Preserve the same owner allocation and original File objects after failed close.
#[allow(clippy::vec_box)]
static RETAINED: OnceLock<Mutex<Vec<Box<Owner>>>> = OnceLock::new();
#[derive(Clone)]
struct Report {
    primary: SavedCustodyError,
    _cleanup: Option<SavedCustodyError>,
    _observation: Option<Arc<ReadObservation>>,
    _mismatches: Vec<(ObjectId, ObjectId)>,
    _opened_facts: Vec<Option<Identity>>,
    _record_observation: Option<Arc<ReadObservation>>,
    _record_absence: Option<SavedCustodyError>,
    _journal_attempts: Vec<Arc<prepare::JournalAttempt>>,
    publication_effect: NativePublicationEffect,
    _cleanup_checks: Vec<CleanupCheck>,
    _markers: Vec<MarkerObservation>,
}
#[derive(Clone)]
pub struct NativeOwnerError(Arc<Report>);
impl NativeOwnerError {
    fn effect(mut self, effect: NativePublicationEffect) -> Self {
        Arc::make_mut(&mut self.0).publication_effect = effect;
        self
    }

    pub fn publication_effect(&self) -> NativePublicationEffect {
        self.0.publication_effect
    }
}
impl fmt::Display for NativeOwnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Local operation custody could not be confirmed; preserve recovery evidence")
    }
}
impl fmt::Debug for NativeOwnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PrivateNativeCustodyError")
    }
}
impl StdError for NativeOwnerError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.0.primary)
    }
}
fn report(primary: SavedCustodyError, cleanup: Option<SavedCustodyError>) -> NativeOwnerError {
    NativeOwnerError(Arc::new(Report {
        primary,
        _cleanup: cleanup,
        _observation: None,
        _mismatches: vec![],
        _opened_facts: vec![],
        _record_observation: None,
        _record_absence: None,
        _journal_attempts: vec![],
        publication_effect: NativePublicationEffect::Unchanged,
        _cleanup_checks: vec![],
        _markers: vec![],
    }))
}
fn unresolved() -> SavedCustodyError {
    SavedCustodyError {
        failure: Failure::Unresolved,
        cause: None,
    }
}
fn native_cause(e: io::Error) -> SavedCustodyError {
    SavedCustodyError {
        failure: Failure::Unresolved,
        cause: Some(Arc::new(PrivateCause {
            _original: Box::new(e),
        })),
    }
}
fn retained(owner: Box<Owner>) {
    RETAINED
        .get_or_init(|| Mutex::new(vec![]))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(owner)
}
fn native(result: i32) -> Result<i32, SavedCustodyError> {
    if result < 0 {
        Err(native_cause(io::Error::last_os_error()))
    } else {
        Ok(result)
    }
}
fn absolute(path: &Path) -> Result<PathBuf, SavedCustodyError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(native_cause)?.join(path)
    };
    let mut result = PathBuf::from("/");
    for part in path.components() {
        match part {
            Component::Normal(v) => result.push(v),
            Component::ParentDir => {
                result.pop();
            }
            Component::RootDir | Component::CurDir => (),
            _ => return Err(bad()),
        }
    }
    Ok(result)
}
fn named(parent: i32, name: &CString) -> Result<ObjectId, SavedCustodyError> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    native(unsafe {
        libc::fstatat(
            parent,
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    })?;
    let stat = unsafe { stat.assume_init() };
    #[cfg(target_os = "linux")]
    let (dev, mode) = (stat.st_dev, stat.st_mode);
    #[cfg(target_os = "macos")]
    let (dev, mode) = (stat.st_dev as u64, u32::from(stat.st_mode));
    Ok(ObjectId {
        dev,
        ino: stat.st_ino,
        mode,
        uid: stat.st_uid,
    })
}
fn identity_matches(
    stored: &super::NativeIdentity,
    actual: Identity,
) -> Result<bool, SavedCustodyError> {
    Ok(stored.identity_known
        && stored.platform == "linux"
        && stored.device.value()? == actual.dev
        && stored.inode.value()? == actual.ino
        && stored.mode.value()? == u64::from(actual.mode))
}
impl Owner {
    fn new() -> Self {
        Self {
            handles: vec![],
            links: vec![],
            primary: None,
            custody: None,
            parent_exclusive_acquired: false,
            file_exclusive_acquired: false,
            raw_observation: None,
            record_observation: None,
            record_absence: None,
            journal_attempts: vec![],
            publication_effect: NativePublicationEffect::Unchanged,
            cleanup_permit: None,
            cleanup_checks: vec![],
            marker_observations: vec![],
            failure: None,
            mismatches: vec![],
            #[cfg(test)]
            close_hook: None,
        }
    }
    fn add(&mut self, fd: i32) -> Result<usize, SavedCustodyError> {
        let index = self.handles.len();
        self.handles.push(Box::new(unsafe { Held::opened(fd) }));
        self.handles[index].identify()?;
        Ok(index)
    }
    fn fd(&self, index: usize) -> Result<i32, SavedCustodyError> {
        self.handles[index].fd()
    }
    fn validate(&mut self) -> Result<(), SavedCustodyError> {
        for link in &self.links {
            let expected = self.handles[link.child].identity()?;
            let observed = named(self.fd(link.parent)?, &link.name)?;
            if !expected.same_named(&observed) {
                self.mismatches.push((expected.object(), observed));
                return Err(unresolved());
            }
        }
        if let (Some(parent), Some(custody)) = (self.primary, self.custody) {
            let name = CString::new(NAME).map_err(cause)?;
            let expected = self.handles[custody].identity()?;
            let observed = named(self.fd(parent)?, &name)?;
            if !expected.same_named(&observed) {
                self.mismatches.push((expected.object(), observed));
                return Err(unresolved());
            }
        }
        Ok(())
    }
    fn acquire(&mut self, path: &Path, create_parents: bool) -> Result<(), SavedCustodyError> {
        let path = absolute(path)?;
        let parts: Vec<_> = path
            .components()
            .filter_map(|c| {
                if let Component::Normal(v) = c {
                    Some(CString::new(v.as_bytes()).map_err(cause))
                } else {
                    None
                }
            })
            .collect::<Result<_, _>>()?;
        let root = native(unsafe {
            libc::open(
                c"/".as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        })?;
        let mut parent = self.add(root)?;
        for (i, part) in parts.iter().enumerate() {
            let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
            let mut fd = unsafe { libc::openat(self.fd(parent)?, part.as_ptr(), flags) };
            let mut created = false;
            if fd < 0
                && io::Error::last_os_error().raw_os_error() == Some(libc::ENOENT)
                && (create_parents || i == parts.len() - 1)
            {
                self.validate()?;
                native(unsafe { libc::mkdirat(self.fd(parent)?, part.as_ptr(), 0o700) })?;
                created = true;
                fd = unsafe { libc::openat(self.fd(parent)?, part.as_ptr(), flags) };
            }
            let child = self.add(native(fd)?)?;
            self.links.push(Link {
                parent,
                child,
                name: part.clone(),
            });
            if created {
                self.validate()?;
                let identity = self.handles[child].identity()?;
                if identity.mode & 0o7777 != 0o700 || identity.uid != unsafe { libc::geteuid() } {
                    return Err(unresolved());
                }
                native(unsafe { libc::fsync(self.fd(child)?) })?;
                native(unsafe { libc::fsync(self.fd(parent)?) })?;
            }
            parent = child;
        }
        self.primary = Some(parent);
        self.validate()?;
        native(unsafe { libc::flock(self.fd(parent)?, libc::LOCK_EX | libc::LOCK_NB) })?;
        self.parent_exclusive_acquired = true;
        let name = CString::new(NAME).map_err(cause)?;
        let fd = native(unsafe {
            libc::openat(
                self.fd(parent)?,
                name.as_ptr(),
                libc::O_RDWR
                    | libc::O_CREAT
                    | libc::O_NOFOLLOW
                    | libc::O_CLOEXEC
                    | libc::O_NONBLOCK,
                0o600,
            )
        })?;
        let custody = self.add(fd)?;
        self.custody = Some(custody);
        let identity = self.handles[custody].identity()?;
        if !identity.regular
            || identity.mode & 0o777 != 0o600
            || identity.uid != unsafe { libc::geteuid() }
        {
            return Err(unresolved());
        }
        native(unsafe { libc::flock(self.fd(custody)?, libc::LOCK_EX | libc::LOCK_NB) })?;
        self.file_exclusive_acquired = true;
        self.validate()?;
        native(unsafe { libc::fsync(self.fd(parent)?) })?;
        Ok(())
    }
    fn writable_file(&mut self) -> Result<(), SavedCustodyError> {
        if !self.parent_exclusive_acquired || !self.file_exclusive_acquired {
            return Err(unresolved());
        }
        self.validate()?;
        let held = &self.handles[self.custody.ok_or_else(unresolved)?];
        held.fd()?;
        let actual = Identity::metadata(&held.file.metadata().map_err(native_cause)?);
        if !held.identity()?.same_object(&actual)
            || !actual.regular
            || actual.nlink != 1
            || actual.mode & 0o7777 != 0o600
            || actual.uid != unsafe { libc::geteuid() }
        {
            return Err(unresolved());
        }
        self.validate()?;
        Ok(())
    }
    fn snapshot(&mut self) -> Result<SavedCustody, SavedCustodyError> {
        // A failed new attempt must not borrow an earlier read's observations.
        self.raw_observation = None;
        if !self.parent_exclusive_acquired || !self.file_exclusive_acquired {
            return Err(unresolved());
        }
        self.validate()?;
        let file = &self.handles[self.custody.ok_or_else(unresolved)?];
        file.fd()?;
        let before = Identity::metadata(&file.file.metadata().map_err(native_cause)?);
        self.raw_observation = Some(Arc::new(ReadObservation {
            _before: before,
            _after: None,
            _buffer: vec![],
            _confirmed_prefix: 0,
            _attempted: false,
        }));
        if !file.identity()?.same_object(&before) || !matches!(before.size, 0 | 131072) {
            return Err(unresolved());
        }
        let mut raw = vec![0; before.size as usize];
        let mut offset = 0;
        let attempted = !raw.is_empty();
        while offset < raw.len() {
            match file.file.read_at(&mut raw[offset..], offset as u64) {
                Ok(0) => {
                    self.raw_observation = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _buffer: raw,
                        _confirmed_prefix: offset,
                        _attempted: attempted,
                    }));
                    return Err(unresolved());
                }
                Ok(n) => offset += n,
                Err(e) => {
                    self.raw_observation = Some(Arc::new(ReadObservation {
                        _before: before,
                        _after: None,
                        _buffer: raw,
                        _confirmed_prefix: offset,
                        _attempted: attempted,
                    }));
                    return Err(native_cause(e));
                }
            }
        }
        let after = match file.file.metadata() {
            Ok(metadata) => Identity::metadata(&metadata),
            Err(e) => {
                self.raw_observation = Some(Arc::new(ReadObservation {
                    _before: before,
                    _after: None,
                    _buffer: raw,
                    _confirmed_prefix: offset,
                    _attempted: attempted,
                }));
                return Err(native_cause(e));
            }
        };
        let frozen = before.frozen(&after);
        let snapshot = if frozen {
            SavedCustody::decode(&raw)
        } else {
            Err(unresolved())
        };
        self.raw_observation = Some(Arc::new(ReadObservation {
            _before: before,
            _after: Some(after),
            _buffer: raw,
            _confirmed_prefix: offset,
            _attempted: attempted,
        }));
        let snapshot = snapshot?;
        self.validate()?;
        if let Some(record) = &snapshot.record
            && (!identity_matches(&record.identity, before)?
                || !identity_matches(
                    &record.exclusion_identity,
                    self.handles[self.primary.ok_or_else(unresolved)?].identity()?,
                )?)
        {
            return Err(unresolved());
        }
        Ok(snapshot)
    }
    fn close_one(&mut self, index: usize) -> Result<(), SavedCustodyError> {
        let held = &mut self.handles[index];
        if held.closed != Closed::Unattempted {
            return if held.closed == Closed::Succeeded {
                Ok(())
            } else {
                Err(held.close_error.clone().unwrap_or_else(unresolved))
            };
        };
        let fd = held.fd()?;
        held.closed = Closed::Failed;
        #[cfg(test)]
        let result = if let Some(hook) = self.close_hook {
            hook(fd, self.custody == Some(index))
        } else {
            native_close(fd)
        };
        #[cfg(not(test))]
        let result = native_close(fd);
        if let Err(e) = result {
            let error = native_cause(e);
            held.close_error = Some(error.clone());
            return Err(error);
        }
        held.closed = Closed::Succeeded;
        Ok(())
    }
    fn finish(&mut self) -> Result<(), SavedCustodyError> {
        if self.parent_exclusive_acquired {
            self.validate()?
        }
        for index in (0..self.handles.len()).rev() {
            if Some(index) != self.primary && Some(index) != self.custody {
                self.close_one(index)?
            }
        }
        if let Some(custody) = self.custody {
            self.close_one(custody)?
        }
        // Compare the held object's old identity through the live parent, never
        // inspect a closed/reused descriptor number after its once-owned close.
        if let (Some(parent), Some(custody)) = (self.primary, self.custody) {
            let name = CString::new(NAME).map_err(cause)?;
            let expected = self.handles[custody].identity()?;
            let observed = named(self.fd(parent)?, &name)?;
            if !expected.same_named(&observed) {
                self.mismatches.push((expected.object(), observed));
                return Err(unresolved());
            }
        }
        if let Some(parent) = self.primary {
            self.close_one(parent)?
        }
        Ok(())
    }
}
fn native_close(fd: i32) -> io::Result<()> {
    if unsafe { libc::close(fd) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
/// Original parent and same-file kernel exclusion only. Successful construction
/// is not operation-record admission, publication, rollback or cleanup authority.
/// It may create the established empty persistent exclusion file when absent.
pub struct NativeCustodyOwner {
    inner: Option<Box<Owner>>,
    result: Option<Result<(), NativeOwnerError>>,
}
impl fmt::Debug for NativeCustodyOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private native custody owner]")
    }
}
impl NativeCustodyOwner {
    pub fn acquire(directory: &Path) -> Result<Self, NativeOwnerError> {
        Self::acquire_mode(directory, false)
    }
    fn acquire_config_directory(directory: &Path) -> Result<Self, NativeOwnerError> {
        Self::acquire_mode(directory, true)
    }
    fn acquire_mode(directory: &Path, create_parents: bool) -> Result<Self, NativeOwnerError> {
        let mut owner = Box::new(Owner::new());
        if let Err(primary) = owner.acquire(directory, create_parents) {
            let cleanup = owner.finish().err();
            let keep = cleanup.is_some();
            let error = NativeOwnerError(Arc::new(Report {
                primary,
                _cleanup: cleanup,
                _observation: owner.raw_observation.clone(),
                _mismatches: owner.mismatches.clone(),
                _opened_facts: owner.handles.iter().map(|h| h.identity).collect(),
                _record_observation: owner.record_observation.clone(),
                _record_absence: owner.record_absence.clone(),
                _journal_attempts: owner.journal_attempts.clone(),
                publication_effect: owner.publication_effect,
                _cleanup_checks: owner.cleanup_checks.clone(),
                _markers: owner.marker_observations.clone(),
            }));
            if keep {
                owner.failure = Some(error.clone());
                retained(owner)
            }
            return Err(error);
        }
        Ok(Self {
            inner: Some(owner),
            result: None,
        })
    }
    /// Frozen format plus actual original file/parent identity matching. This
    /// does not open, publish or clear the operation-record pathname.
    pub fn snapshot(&mut self) -> Result<SavedCustody, NativeOwnerError> {
        let owner = self
            .inner
            .as_mut()
            .ok_or_else(|| report(unresolved(), None))?;
        owner.snapshot().map_err(|e| {
            NativeOwnerError(Arc::new(Report {
                primary: e,
                _cleanup: None,
                _observation: owner.raw_observation.clone(),
                _mismatches: owner.mismatches.clone(),
                _opened_facts: owner.handles.iter().map(|h| h.identity).collect(),
                _record_observation: owner.record_observation.clone(),
                _record_absence: owner.record_absence.clone(),
                _journal_attempts: owner.journal_attempts.clone(),
                publication_effect: owner.publication_effect,
                _cleanup_checks: owner.cleanup_checks.clone(),
                _markers: owner.marker_observations.clone(),
            }))
        })
    }

    /// Necessary single-link/private-file fact only, not publication or clear authority.
    /// A future transaction must recheck this before every custody-file write.
    pub fn check_write_file(&mut self) -> Result<(), NativeOwnerError> {
        let owner = self
            .inner
            .as_mut()
            .ok_or_else(|| report(unresolved(), None))?;
        owner.writable_file().map_err(|e| {
            NativeOwnerError(Arc::new(Report {
                primary: e,
                _cleanup: None,
                _observation: None,
                _mismatches: owner.mismatches.clone(),
                _opened_facts: owner.handles.iter().map(|h| h.identity).collect(),
                _record_observation: owner.record_observation.clone(),
                _record_absence: owner.record_absence.clone(),
                _journal_attempts: owner.journal_attempts.clone(),
                publication_effect: owner.publication_effect,
                _cleanup_checks: owner.cleanup_checks.clone(),
                _markers: owner.marker_observations.clone(),
            }))
        })
    }
    pub fn close(&mut self) -> Result<(), NativeOwnerError> {
        if let Some(result) = &self.result {
            return result.clone();
        }
        let Some(mut owner) = self.inner.take() else {
            return Err(report(unresolved(), None));
        };
        let result = match owner.finish() {
            Ok(()) => Ok(()),
            Err(e) => {
                let error = NativeOwnerError(Arc::new(Report {
                    primary: e,
                    _cleanup: None,
                    _observation: owner.raw_observation.clone(),
                    _mismatches: owner.mismatches.clone(),
                    _opened_facts: owner.handles.iter().map(|h| h.identity).collect(),
                    _record_observation: owner.record_observation.clone(),
                    _record_absence: owner.record_absence.clone(),
                    _journal_attempts: owner.journal_attempts.clone(),
                    publication_effect: owner.publication_effect,
                    _cleanup_checks: owner.cleanup_checks.clone(),
                    _markers: owner.marker_observations.clone(),
                }));
                owner.failure = Some(error.clone());
                retained(owner);
                Err(error)
            }
        };
        self.result = Some(result.clone());
        result
    }
}
impl Drop for NativeCustodyOwner {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;

#[path = "native_record.rs"]
mod record;
pub use record::NativeSavedRecord;

#[path = "native_prepare.rs"]
mod prepare;
pub use prepare::NativePreparedRecord;

#[cfg(test)]
// Process creation can inherit another test's flock description until exec even
// with CLOEXEC. Isolate native fixtures so unrelated fork/exec windows cannot
// make a confirmed last-close test transiently appear busy.
static NATIVE_TESTS: Mutex<()> = Mutex::new(());

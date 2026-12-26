//! Literal editor invocation. Credentials and forms never enter diagnostics.
use std::{env, ffi::OsString, path::Path};
const ENVIRONMENT: &[&str] = &[
    "PATH",
    "HOME",
    "USERPROFILE",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "PATHEXT",
    "TEMP",
    "TMP",
    "TMPDIR",
    "TERM",
    "COLORTERM",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "USER",
    "LOGNAME",
];
pub fn words(text: &str) -> Result<Vec<String>, &'static str> {
    if text.contains('\0') {
        return Err("EDITOR is invalid");
    }
    let chars: Vec<_> = text.chars().collect();
    let (mut words, mut word, mut quote, mut started, mut i) =
        (vec![], String::new(), None, false, 0);
    while i < chars.len() {
        let c = chars[i];
        if c == '\\'
            && i + 1 < chars.len()
            && (quote.is_some_and(|q| q != '\'' && chars[i + 1] == q)
                || quote.is_none() && matches!(chars[i + 1], ' ' | '\t' | '"' | '\''))
        {
            i += 1;
            word.push(chars[i]);
            started = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
            started = true;
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
            started = true;
        } else if matches!(c, ' ' | '\t' | '\n') {
            if started {
                words.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(c);
            started = true;
        }
        i += 1;
    }
    if quote.is_some() {
        return Err("EDITOR has an incomplete quoted argument");
    }
    if started {
        words.push(word);
    }
    if words.first().is_none_or(String::is_empty) {
        return Err("Set EDITOR to an editor executable");
    }
    Ok(words)
}
pub fn environment() -> Vec<(OsString, OsString)> {
    ENVIRONMENT
        .iter()
        .filter_map(|key| env::var_os(key).map(|v| ((*key).into(), v)))
        .collect()
}
fn executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
pub fn resolve(text: &str) -> Result<Vec<OsString>, &'static str> {
    let mut args = words(text)?.into_iter();
    let command = args.next().unwrap();
    let path = Path::new(&command);
    let found = if path.is_absolute() || path.components().count() > 1 {
        path.canonicalize().ok().filter(|p| executable(p))
    } else {
        env::var_os("PATH").and_then(|paths| {
            env::split_paths(&paths).find_map(|directory| {
                if !directory.is_absolute() {
                    return None;
                }
                let candidate = directory.join(path);
                if executable(&candidate) {
                    return candidate.canonicalize().ok();
                }
                #[cfg(windows)]
                {
                    if candidate.extension().is_none() {
                        for extension in ["exe", "com"] {
                            let candidate = candidate.with_extension(extension);
                            if executable(&candidate) {
                                return candidate.canonicalize().ok();
                            }
                        }
                    }
                }
                None
            })
        })
    }
    .ok_or("EDITOR executable is unavailable")?;
    #[cfg(windows)]
    if found.extension().is_none_or(|e| {
        !e.as_encoded_bytes().eq_ignore_ascii_case(b"exe")
            && !e.as_encoded_bytes().eq_ignore_ascii_case(b"com")
    }) {
        return Err("EDITOR must be a directly executable program");
    }
    let mut out = vec![found.into_os_string()];
    out.extend(args.map(OsString::from));
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_arguments_are_literal_and_shell_syntax_is_not_evaluated() {
        assert_eq!(
            words(r#""/path with spaces/editor" --wait 'literal $TOKEN'"#).unwrap(),
            ["/path with spaces/editor", "--wait", "literal $TOKEN"]
        );
        assert_eq!(
            words(r#"'/opt/editor path/bin/edit' --flag="a b""#).unwrap(),
            ["/opt/editor path/bin/edit", "--flag=a b"]
        );
        assert_eq!(
            words(r#"/path\ with\ spaces/editor '' '$HOME' `id` ; echo nope"#).unwrap(),
            [
                "/path with spaces/editor",
                "",
                "$HOME",
                "`id`",
                ";",
                "echo",
                "nope"
            ]
        );
        for bad in ["", " ", "''", "editor 'unfinished", "editor\0"] {
            assert!(words(bad).is_err());
        }
    }
    #[test]
    fn absolute_editor_is_resolved_before_private_working_directory() {
        let executable = env::current_exe().unwrap();
        let text = format!("\"{}\" --wait 'literal value'", executable.display());
        let args = resolve(&text).unwrap();
        assert_eq!(args[0], executable.canonicalize().unwrap().into_os_string());
        assert_eq!(
            args[1..],
            [OsString::from("--wait"), OsString::from("literal value")]
        );
        assert!(resolve("/missing-generated-editor-374").is_err());
    }
    #[test]
    fn only_allowlisted_environment_names_can_cross_editor_boundary() {
        assert!(
            environment()
                .iter()
                .all(|(name, _)| ENVIRONMENT.iter().any(|allowed| name == allowed))
        );
        for denied in [
            "SERVICE_LASSO_API_TOKEN",
            "LASSO_OBSERVER_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "EDITOR",
            "SSH_AUTH_SOCK",
            "LD_PRELOAD",
            "HTTP_PROXY",
        ] {
            assert!(!ENVIRONMENT.contains(&denied));
        }
    }
}

const LIMIT: usize = 65536;
struct Workspace {
    root: std::path::PathBuf,
    held: Option<std::fs::File>,
}
fn directory(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        options
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(3);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_dir() || std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
    }
    Ok(file)
}
#[cfg(unix)]
fn identity(file: &std::fs::File) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = file.metadata()?;
    Ok((m.dev(), m.ino()))
}
#[cfg(windows)]
fn identity(file: &std::fs::File) -> std::io::Result<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // The output is read only after the OS confirms a successful handle query.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let info = unsafe { info.assume_init() };
    Ok((
        u64::from(info.dwVolumeSerialNumber),
        u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow),
    ))
}
impl Workspace {
    fn new(document: &[u8]) -> Result<Self, &'static str> {
        Self::new_with(document, directory)
    }
    fn new_with(
        document: &[u8],
        open: impl FnOnce(&Path) -> std::io::Result<std::fs::File>,
    ) -> Result<Self, &'static str> {
        use std::io::Write;
        if document.len() > LIMIT {
            return Err("Editor projection exceeds the public limit");
        }
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|_| "Cannot create private editor workspace")?;
        let root = env::temp_dir()
            .canonicalize()
            .map_err(|_| "Cannot create private editor workspace")?
            .join(format!(
                "service-lasso-config-{:032x}",
                u128::from_le_bytes(nonce)
            ));
        let builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder
            .create(&root)
            .map_err(|_| "Cannot create private editor workspace")?;
        let held = match open(&root) {
            Ok(file) => file,
            Err(_) => {
                // No child or projection exists yet. Remove only the new empty directory.
                std::fs::remove_dir(&root)
                    .map_err(|_| "Cannot clean private editor workspace; no changes applied")?;
                return Err("Cannot open private editor workspace");
            }
        };
        let workspace = Self {
            root,
            held: Some(held),
        };
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(workspace.root.join("editable.yaml"))
            .map_err(|_| "Cannot create private editor projection")?;
        file.write_all(document)
            .map_err(|_| "Cannot save private editor projection")?;
        Ok(workspace)
    }
    fn read(&self) -> Result<Vec<u8>, &'static str> {
        use std::io::Read;
        let bad = "Editor document must be a bounded regular file";
        let path = self.root.join("editable.yaml");
        let before = std::fs::symlink_metadata(&path).map_err(|_| bad)?;
        if !before.is_file() || before.file_type().is_symlink() || before.len() > LIMIT as u64 {
            return Err(bad);
        }
        #[cfg(unix)]
        let file = {
            use std::os::fd::{AsRawFd, FromRawFd};
            // Fixed leaf under the held owned directory, without following links or blocking on a FIFO.
            let fd = unsafe {
                libc::openat(
                    self.held.as_ref().ok_or(bad)?.as_raw_fd(),
                    c"editable.yaml".as_ptr(),
                    libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
                )
            };
            if fd < 0 {
                return Err(bad);
            }
            unsafe { std::fs::File::from_raw_fd(fd) }
        };
        #[cfg(windows)]
        let file = {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .share_mode(0)
                .open(&path)
                .map_err(|_| bad)?
        };
        let actual = file.metadata().map_err(|_| bad)?;
        if !actual.is_file() || actual.file_type().is_symlink() || actual.len() > LIMIT as u64 {
            return Err(bad);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if actual.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(bad);
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (before.dev(), before.ino()) != (actual.dev(), actual.ino()) {
                return Err(bad);
            }
        }
        let mut bytes = vec![];
        file.take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| bad)?;
        if bytes.len() > LIMIT {
            return Err(bad);
        }
        Ok(bytes)
    }
    fn cleanup(&mut self) -> bool {
        let same = self
            .held
            .as_ref()
            .and_then(|held| {
                let current = directory(&self.root).ok()?;
                Some(identity(held).ok()? == identity(&current).ok()?)
            })
            .unwrap_or(false);
        self.held = None;
        same && std::fs::remove_dir_all(&self.root).is_ok()
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        if self.held.is_some() {
            let _ = self.cleanup();
        }
    }
}
#[cfg(unix)]
struct Interrupt(libc::sigaction);
#[cfg(unix)]
impl Interrupt {
    fn enter() -> Result<Self, &'static str> {
        let mut old = std::mem::MaybeUninit::<libc::sigaction>::uninit();
        let mut ignore: libc::sigaction = unsafe { std::mem::zeroed() };
        ignore.sa_sigaction = libc::SIG_IGN;
        // Parent retains cleanup custody while the direct editor receives Ctrl+C.
        if unsafe { libc::sigaction(libc::SIGINT, &ignore, old.as_mut_ptr()) } != 0 {
            return Err("Cannot prepare editor interruption");
        }
        Ok(Self(unsafe { old.assume_init() }))
    }
}
#[cfg(unix)]
impl Drop for Interrupt {
    fn drop(&mut self) {
        unsafe {
            libc::sigaction(libc::SIGINT, &self.0, std::ptr::null_mut());
        }
    }
}
#[cfg(windows)]
struct Interrupt;
#[cfg(windows)]
unsafe extern "system" fn editor_control(code: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    i32::from(matches!(code, CTRL_C_EVENT | CTRL_BREAK_EVENT))
}
#[cfg(windows)]
impl Interrupt {
    fn enter() -> Result<Self, &'static str> {
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
        if unsafe { SetConsoleCtrlHandler(Some(editor_control), 1) } == 0 {
            return Err("Cannot prepare editor interruption");
        }
        Ok(Self)
    }
}
#[cfg(windows)]
impl Drop for Interrupt {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(editor_control), 0);
        }
    }
}
#[cfg(unix)]
struct ExecVector {
    _storage: Vec<std::ffi::CString>,
    pointers: Vec<*const libc::c_char>,
}
// Pointers refer to immutable owned CString allocations. The complete object
// moves into the pre-exec closure and outlives its single exec attempt.
#[cfg(unix)]
unsafe impl Send for ExecVector {}
#[cfg(unix)]
unsafe impl Sync for ExecVector {}
#[cfg(unix)]
impl ExecVector {
    fn new(values: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        use std::os::unix::ffi::OsStrExt;
        let storage = values
            .into_iter()
            .map(|v| {
                std::ffi::CString::new(v.as_bytes()).map_err(|_| "EDITOR arguments are invalid")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers: Vec<_> = storage.iter().map(|s| s.as_ptr()).collect();
        pointers.push(std::ptr::null());
        Ok(Self {
            _storage: storage,
            pointers,
        })
    }
    fn as_ptr(&self) -> *const *const libc::c_char {
        self.pointers.as_ptr()
    }
}
/// Call only after suspending the UI's terminal modes. No shell is inserted.
pub fn run(arguments: Vec<OsString>, document: &[u8]) -> Result<Vec<u8>, &'static str> {
    use std::process::{Command, Stdio};
    let Some(executable) = arguments.first() else {
        return Err("Set EDITOR to an editor executable");
    };
    // Keep cleanup custody before mkdir/file creation until explicit cleanup and all drops.
    let _interrupt = Interrupt::enter()?;
    let mut workspace = Workspace::new(document)?;
    let result = (|| {
        let mut command = Command::new(executable);
        command
            .args(&arguments[1..])
            .arg(workspace.root.join("editable.yaml"))
            .current_dir(&workspace.root)
            .env_clear()
            .envs(environment())
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        #[cfg(unix)]
        {
            use std::{
                ffi::CString,
                os::unix::{ffi::OsStrExt, process::CommandExt},
            };
            let executable =
                CString::new(executable.as_bytes()).map_err(|_| "EDITOR arguments are invalid")?;
            let mut words = arguments.clone();
            words.push(workspace.root.join("editable.yaml").into_os_string());
            let argv = ExecVector::new(words)?;
            let envp = ExecVector::new(environment().into_iter().map(|(mut k, v)| {
                k.push("=");
                k.push(v);
                k
            }))?;
            // Prebuilt argv/env and only async-signal-safe calls after fork.
            // execve refuses ENOEXEC instead of execvp's implicit shell fallback.
            unsafe {
                command.pre_exec(move || {
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = libc::SIG_DFL;
                    if libc::sigaction(libc::SIGINT, &action, std::ptr::null_mut()) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    libc::execve(executable.as_ptr(), argv.as_ptr(), envp.as_ptr());
                    Err(std::io::Error::last_os_error())
                });
            }
        }
        if !command
            .status()
            .map_err(|_| "Cannot start EDITOR; no changes applied")?
            .success()
        {
            return Err("Editor did not save successfully; no changes applied");
        }
        workspace.read()
    })();
    if !workspace.cleanup() {
        return Err("Cannot clean private editor workspace; no changes applied");
    }
    result
}

#[cfg(test)]
mod process_tests {
    use super::*;
    #[test]
    fn failed_directory_open_removes_its_new_empty_directory() {
        let mut created = None;
        let result = Workspace::new_with(b"public\n", |root| {
            assert!(root.is_dir());
            created = Some(root.to_owned());
            Err(std::io::ErrorKind::PermissionDenied.into())
        });
        assert!(matches!(
            result,
            Err("Cannot open private editor workspace")
        ));
        assert!(!created.unwrap().exists());
    }
    #[test]
    fn private_workspace_accepts_atomic_save_and_refuses_invalid_files() {
        let mut w = Workspace::new(b"enabled: false\n").unwrap();
        assert_eq!(w.read().unwrap(), b"enabled: false\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&w.root).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                std::fs::metadata(w.root.join("editable.yaml"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        std::fs::write(w.root.join("replacement.yaml"), b"enabled: true\n").unwrap();
        std::fs::rename(
            w.root.join("replacement.yaml"),
            w.root.join("editable.yaml"),
        )
        .unwrap();
        assert_eq!(w.read().unwrap(), b"enabled: true\n");
        std::fs::write(w.root.join("editable.yaml"), vec![b'x'; LIMIT + 1]).unwrap();
        assert!(w.read().is_err());
        std::fs::remove_file(w.root.join("editable.yaml")).unwrap();
        std::fs::create_dir(w.root.join("editable.yaml")).unwrap();
        assert!(w.read().is_err());
        let root = w.root.clone();
        assert!(w.cleanup());
        assert!(!root.exists());
    }
    #[cfg(unix)]
    #[test]
    fn editor_leaf_symlink_never_reads_the_link_target() {
        use std::os::unix::fs::symlink;
        let mut w = Workspace::new(b"public\n").unwrap();
        let mut other = Workspace::new(b"PRIVATE-CANARY\n").unwrap();
        std::fs::remove_file(w.root.join("editable.yaml")).unwrap();
        symlink(
            other.root.join("editable.yaml"),
            w.root.join("editable.yaml"),
        )
        .unwrap();
        assert!(w.read().is_err());
        assert!(w.cleanup());
        assert_eq!(other.read().unwrap(), b"PRIVATE-CANARY\n");
        assert!(other.cleanup());
    }
    #[cfg(unix)]
    #[test]
    fn failed_spawn_and_nonzero_exit_cleanup_without_returning_edit() {
        let missing = run(
            vec![OsString::from("/missing-generated-editor-374")],
            b"enabled: false\n",
        );
        assert!(missing.is_err());
        let mut script = Workspace::new(b"fixture\n").unwrap();
        let executable = script.root.join("editor");
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(
            &executable,
            b"#!/bin/sh\nprintf 'enabled: true\\n' > \"$1\"\nexit 7\n",
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            run(
                vec![executable.clone().into_os_string()],
                b"enabled: false\n"
            )
            .is_err()
        );
        let marker = script.root.join("must-not-run");
        std::fs::write(
            &executable,
            format!("printf fallback > '{}'\n", marker.display()),
        )
        .unwrap();
        assert!(matches!(
            run(vec![executable.into_os_string()], b"enabled: false\n"),
            Err("Cannot start EDITOR; no changes applied")
        ));
        assert!(
            !marker.exists(),
            "invalid executable was evaluated by a shell"
        );
        assert!(script.cleanup());
    }
}

pub struct Request {
    form: lasso_core::forms::ConfigForm,
    arguments: Vec<OsString>,
    staged: Vec<u8>,
}
impl Request {
    pub fn new(
        form: lasso_core::forms::ConfigForm,
        staged: &[serde_json::Value],
    ) -> Result<Self, &'static str> {
        let editor = env::var("EDITOR").map_err(|_| "Set EDITOR to an editor executable")?;
        let arguments = resolve(&editor)?;
        Ok(Self {
            form,
            arguments,
            staged: serde_json::to_vec(staged).map_err(|_| "Invalid staged scalar edits")?,
        })
    }
    pub fn run(self) -> Result<Option<lasso_core::forms::ConfigBatch>, &'static str> {
        let document = self
            .form
            .external_scalar_yaml(&self.staged)
            .map_err(|_| "Core does not admit this public scalar projection")?;
        let saved = run(self.arguments, &document)?;
        self.form
            .parse_external_scalar_yaml(&saved)
            .map_err(|_| "Editor document does not match the original public scalar form")
    }
}

//! Session-bound UTF-8 documents. No frontend-provided local paths or executable arguments.
use crate::{
    sftp::{path, replace_staged, retry},
    ssh::SshTerminal,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};
const MAX: usize = 2 * 1024 * 1024;
#[derive(Default)]
pub struct Documents(pub Mutex<HashMap<String, Document>>);
pub struct Document {
    path: PathBuf,
    hash: String,
    mode: i32,
    local: Option<PathBuf>,
    recovery_lease: Option<Arc<std::fs::File>>,
}

fn remove_working_copy(path: &std::path::Path) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| std::io::Error::other("missing working directory"))?;
    if !crate::local_files::safe_directory(dir) || dir.canonicalize()? != dir {
        return Err(std::io::Error::other("working directory changed"));
    }
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Some(dir) = path.parent() {
        // Other files may have been created by the external editor.
        if std::fs::remove_dir(dir).is_ok() && dir.file_name().and_then(|name| name.to_str()) == Some("contents") {
            if let Some(record) = dir.parent() {
                let _ = std::fs::remove_file(record.join("recovery.json"));
                let _ = std::fs::remove_file(record.join("recovery.lock"));
                let _ = std::fs::remove_dir(record);
            }
        }
    }
    Ok(())
}

struct PendingWorkingCopy(Option<PathBuf>);

impl Drop for PendingWorkingCopy {
    fn drop(&mut self) {
        if let Some(path) = self.0.as_deref() {
            let _ = remove_working_copy(path);
        }
    }
}

#[derive(Default)]
pub struct OutputCopies(std::sync::Mutex<Vec<OutputCopy>>);

struct OutputCopy(std::path::PathBuf);

impl Drop for OutputCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("Terminal output.txt"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

impl OutputCopies {
    pub fn clear(&self) {
        if let Ok(mut copies) = self.0.lock() {
            copies.clear();
        }
    }
    pub fn open(&self, executable: &str, text: &str) -> Result<(), String> {
        if text.len() > MAX {
            return Err("editor_large".into());
        }
        crate::editors::validate_path(executable, true)?;
        let mut copies = self.0.lock().map_err(|_| "editor_launch")?;
        if copies.len() >= 32 {
            return Err("editor_launch".into());
        }
        let dir = std::env::temp_dir().join(format!("termix-output-{}", uuid::Uuid::new_v4()));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir).map_err(|_| "sftp_local")?;
        let copy = OutputCopy(dir);
        let path = copy.0.join("Terminal output.txt");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| "sftp_local")?;
        file.write_all(text.as_bytes()).map_err(|_| "sftp_local")?;
        drop(file);
        let mut command = std::process::Command::new(executable);
        command.arg(path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|_| "editor_launch")?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        copies.push(copy);
        Ok(())
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub token: String,
    pub path: String,
    pub text: String,
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn read(
    terminal: &SshTerminal,
    sftp: &ssh2::Sftp,
    remote: &std::path::Path,
) -> Result<(Vec<u8>, i32), String> {
    let stat = retry(terminal, None, || sftp.lstat(remote))?;
    if stat.perm.unwrap_or(0) & 0o170000 != 0o100000 || stat.size.unwrap_or(u64::MAX) > MAX as u64 {
        return Err("editor_type".into());
    }
    let mut handle = crate::sftp::Handle {
        file: retry(terminal, None, || sftp.open(remote))?,
        terminal,
        closed: false,
    };
    let mut bytes = Vec::new();
    let mut buffer = vec![0; 32768];
    loop {
        let n = crate::sftp::io_retry(terminal, None, || handle.read(&mut buffer))?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > MAX {
            return Err("editor_type".into());
        }
        bytes.extend_from_slice(&buffer[..n]);
    }
    Ok((bytes, (stat.perm.unwrap_or(0o600) & 0o777) as i32))
}
fn remote_exists(
    terminal: &SshTerminal,
    sftp: &ssh2::Sftp,
    path: &std::path::Path,
) -> Result<bool, String> {
    match retry(terminal, None, || sftp.lstat(path)) {
        Ok(_) => Ok(true),
        Err(error) if error == "sftp_missing" => Ok(false),
        Err(error) => Err(error),
    }
}
fn matches_remote(
    terminal: &SshTerminal,
    sftp: &ssh2::Sftp,
    path: &std::path::Path,
    expected_hash: &str,
    expected_mode: i32,
) -> Result<bool, String> {
    match read(terminal, sftp, path) {
        Ok((bytes, mode)) => Ok(digest(&bytes) == expected_hash && mode == expected_mode),
        Err(error) if error == "sftp_missing" => Ok(false),
        Err(error) => Err(error),
    }
}
fn replace_without_overwrite(
    terminal: &SshTerminal,
    sftp: &ssh2::Sftp,
    original: &std::path::Path,
    temporary: &std::path::Path,
    old_hash: &str,
    new_hash: &str,
    mode: i32,
) -> Result<(), String> {
    if !matches_remote(terminal, sftp, temporary, new_hash, mode)? {
        return Err("sftp_failed".into());
    }
    if !matches_remote(terminal, sftp, original, old_hash, mode)? {
        return Err("editor_conflict".into());
    }
    let parent = original.parent().ok_or("sftp_path")?;
    let backup = parent.join(format!(".termix-{}.backup", uuid::Uuid::new_v4()));
    let empty = Some(ssh2::RenameFlags::empty());
    let moved = retry(terminal, None, || sftp.rename(original, &backup, empty));
    if moved.is_err() {
        let backup_has_original = matches_remote(terminal, sftp, &backup, old_hash, mode)?;
        let original_exists = remote_exists(terminal, sftp, original)?;
        if !backup_has_original || original_exists {
            return Err(moved.unwrap_err());
        }
    }
    if !matches_remote(terminal, sftp, &backup, old_hash, mode)? {
        if !remote_exists(terminal, sftp, original)? {
            let restored = retry(terminal, None, || sftp.rename(&backup, original, empty));
            if restored.is_ok() {
                return Err("editor_conflict".into());
            }
        }
        return Err("editor_recovery".into());
    }
    if remote_exists(terminal, sftp, original)? {
        // A concurrent writer recreated the path. Never overwrite it; keep the
        // verified original copy in the randomized backup for recovery.
        return Err("editor_recovery".into());
    }
    let installed = retry(terminal, None, || sftp.rename(temporary, original, empty));
    if installed.is_err() {
        if matches_remote(terminal, sftp, original, new_hash, mode)? {
            let _ = retry(terminal, None, || sftp.unlink(&backup));
            return Ok(());
        }
        if !remote_exists(terminal, sftp, original)? {
            let restored = retry(terminal, None, || sftp.rename(&backup, original, empty));
            if restored.is_ok() && matches_remote(terminal, sftp, original, old_hash, mode)? {
                return Err(installed.unwrap_err());
            }
        }
        return Err("editor_recovery".into());
    }
    if !matches_remote(terminal, sftp, original, new_hash, mode)? {
        return Err("editor_recovery".into());
    }
    // Saving succeeded. A server may refuse removal of the hidden recovery
    // copy; this does not undo the committed file contents.
    let _ = retry(terminal, None, || sftp.unlink(&backup));
    Ok(())
}
pub fn open(terminal: &SshTerminal, value: &str) -> Result<View, String> {
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let mut documents = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    if documents.len() >= 8 {
        return Err("editor_limit".into());
    }
    let mut subsystem = terminal.remote.subsystem.lock().map_err(|_| "ssh_state")?;
    if subsystem.is_none() {
        *subsystem = Some(retry(terminal, None, || terminal.ssh_session().sftp())?);
    }
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    let requested = path(value)?;
    // Reject a symlink before canonicalization; never silently edit its target.
    let (bytes, mode) = read(terminal, sftp, &requested)?;
    let remote = retry(terminal, None, || sftp.realpath(&requested))?;
    let (canonical_bytes, _) = read(terminal, sftp, &remote)?;
    if digest(&bytes) != digest(&canonical_bytes) {
        return Err("editor_conflict".into());
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "editor_encoding")?
        .to_owned();
    if text.contains('\0') {
        return Err("editor_encoding".into());
    }
    let token = uuid::Uuid::new_v4().to_string();
    let name = remote.to_str().ok_or("sftp_path")?.replace('\\', "/");
    documents.insert(
        token.clone(),
        Document {
            path: remote,
            hash: digest(&bytes),
            mode,
            local: None,
            recovery_lease: None,
        },
    );
    Ok(View {
        token,
        path: name,
        text,
    })
}
pub fn save(terminal: &SshTerminal, token: &str, text: String) -> Result<(), String> {
    if text.len() > MAX || text.contains('\0') {
        return Err("editor_type".into());
    }
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let mut docs = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    let document = docs.get_mut(token).ok_or("editor_closed")?;
    let subsystem = terminal.remote.subsystem.lock().map_err(|_| "ssh_state")?;
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    let (before, before_mode) = read(terminal, sftp, &document.path)?;
    if digest(&before) != document.hash || before_mode != document.mode {
        return Err("editor_conflict".into());
    }
    let parent = document
        .path
        .parent()
        .and_then(|p| p.to_str())
        .ok_or("sftp_path")?
        .replace('\\', "/");
    let temporary = path(&format!("{}/.termix-{}.part", parent.trim_end_matches('/'), uuid::Uuid::new_v4()))?;
    let mut handle = crate::sftp::Handle {
        file: retry(terminal, None, || {
            sftp.open_mode(
                &temporary,
                ssh2::OpenFlags::WRITE | ssh2::OpenFlags::CREATE | ssh2::OpenFlags::EXCLUSIVE,
                document.mode,
                ssh2::OpenType::File,
            )
        })?,
        terminal,
        closed: false,
    };
    let result = (|| -> Result<(), String> {
        let mut offset = 0;
        while offset < text.len() {
            let end = (offset + 65536).min(text.len());
            let n = crate::sftp::io_retry(terminal, None, || {
                handle.write(&text.as_bytes()[offset..end])
            })?;
            if n == 0 {
                return Err("sftp_failed".into());
            }
            offset += n;
        }
        retry(terminal, None, || handle.close())?;
        // Set permissions by path after closing the handle. Some SFTP servers
        // reject FSETSTAT on an open staging file, while SETSTAT is supported.
        retry(terminal, None, || {
            sftp.setstat(
                &temporary,
                ssh2::FileStat {
                    size: None,
                    uid: None,
                    gid: None,
                    perm: Some(document.mode as u32),
                    atime: None,
                    mtime: None,
                },
            )
        })?;
        let verify_target = || {
            let (now, now_mode) = read(terminal, sftp, &document.path)?;
            if digest(&now) != document.hash || now_mode != document.mode {
                return Err("editor_conflict".into());
            }
            Ok(())
        };
        let new_hash = digest(text.as_bytes());
        let replace = replace_staged(terminal, sftp, &temporary, &document.path, None, verify_target);
        if let Err(error) = replace {
            // Retain the verified editor backup path for servers without the
            // extension. An explicit refusal or missing reply stops the save.
            if error != "sftp_unsupported" {
                return Err(error);
            }
            let (current, current_mode) = read(terminal, sftp, &document.path)?;
            if digest(&current) == new_hash && current_mode == document.mode {
                document.hash = new_hash;
                return Ok(());
            }
            if digest(&current) != document.hash || current_mode != document.mode {
                return Err("editor_conflict".into());
            }
            replace_without_overwrite(
                terminal,
                sftp,
                &document.path,
                &temporary,
                &document.hash,
                &new_hash,
                document.mode,
            )?;
        }
        document.hash = new_hash;
        Ok(())
    })();
    drop(handle);
    if result.as_ref().is_err_and(|error| error != "editor_recovery") {
        let _ = retry(terminal, None, || sftp.unlink(&temporary));
    }
    result
}
pub fn close(terminal: &SshTerminal, token: &str, discard_external: bool) -> Result<(), String> {
    let mut docs = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    if discard_external {
        if let Some(file) = docs.get(token).and_then(|document| document.local.as_deref()) {
            remove_working_copy(file).map_err(|_| "sftp_local")?;
        }
    }
    docs.remove(token);
    Ok(())
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalCopy {
    pub digest: String,
    pub local_path: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryRecord {
    filename: String,
    remote_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryCopy {
    pub id: String,
    pub remote_path: String,
    pub local_path: String,
    pub active: bool,
}

fn recovery_root(root: &std::path::Path, create: bool) -> Result<Option<PathBuf>, String> {
    let path = root.join("editor-recovery");
    if create {
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("sftp_local".into()),
        }
    }
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(metadata) if metadata.is_dir() && !crate::local_files::is_link(&metadata) => {
            let base = root.canonicalize().map_err(|_| "sftp_local")?;
            let canonical = path.canonicalize().map_err(|_| "sftp_local")?;
            if canonical != base.join("editor-recovery") {
                return Err("sftp_local".into());
            }
            Ok(Some(canonical))
        }
        _ => Err("sftp_local".into()),
    }
}

// Discover only TermiX-created recovery records. Paths are displayed locally
// for explicit recovery; this never opens an editor or sends data to SSH.
pub fn recovery_copies(root: &std::path::Path) -> Result<Vec<RecoveryCopy>, String> {
    let Some(base) = recovery_root(root, false)? else { return Ok(Vec::new()) };
    let mut copies = Vec::new();
    for entry in std::fs::read_dir(&base).map_err(|_| "sftp_local")?.take(1000).flatten() {
        let filename = entry.file_name();
        let Some(id) = filename.to_str().filter(|id| valid_recovery_id(id)) else { continue };
        let dir = entry.path();
        let Ok((record, local)) = recovery_file(&dir) else { continue };
        let active = match std::fs::symlink_metadata(dir.join("recovery.lock")) {
            Ok(_) => recovery_lease(&dir).is_err(),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        };
        copies.push(RecoveryCopy {id: id.to_owned(), remote_path: record.remote_path, local_path: crate::local_files::windows_display_path(&local), active});
    }
    copies.sort_by(|a, b| a.local_path.cmp(&b.local_path));
    Ok(copies)
}

fn valid_recovery_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok_and(|value| value.to_string() == id)
}

fn recovery_file(dir: &std::path::Path) -> Result<(RecoveryRecord, PathBuf), String> {
    let contents = dir.join("contents");
    if !crate::local_files::safe_directory(dir) || !crate::local_files::safe_directory(&contents)
        || contents.canonicalize().ok().as_deref() != Some(contents.as_path()) {
        return Err("sftp_local".into());
    }
    let file = crate::local_files::open_verified_file(&dir.join("recovery.json"))?;
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes).map_err(|_| "sftp_local")?;
    if bytes.len() > 8192 { return Err("sftp_local".into()); }
    let record: RecoveryRecord = serde_json::from_slice(&bytes).map_err(|_| "sftp_local")?;
    path(&record.remote_path)?;
    if record.filename != working_name(std::path::Path::new(&record.filename)) || record.filename.contains(['/', '\\']) {
        return Err("sftp_local".into());
    }
    let local = contents.join(&record.filename);
    if !std::fs::symlink_metadata(&local).is_ok_and(|meta| meta.is_file() && !crate::local_files::is_link(&meta)) {
        return Err("sftp_local".into());
    }
    Ok((record, local))
}

fn recovery_lease(dir: &std::path::Path) -> Result<std::fs::File, String> {
    if !crate::local_files::safe_directory(dir) || dir.canonicalize().ok().as_deref() != Some(dir) {
        return Err("sftp_local".into());
    }
    let lock = dir.join("recovery.lock");
    match std::fs::symlink_metadata(&lock) {
        Ok(meta) if !meta.is_file() || crate::local_files::is_link(&meta) => return Err("sftp_local".into()),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err("sftp_local".into()),
        _ => {}
    }
    crate::atomic::lock_store(&dir.join("recovery.json")).map_err(|_| "editor_recovery_active".into())
}

pub fn discard_recovery(root: &std::path::Path, id: &str) -> Result<(), String> {
    if !valid_recovery_id(id) { return Err("sftp_local".into()); }
    let base = recovery_root(root, false)?.ok_or("sftp_local")?;
    let dir = base.join(id);
    let _lease = recovery_lease(&dir)?;
    let (_, local) = recovery_file(&dir)?;
    drop(crate::local_files::open_verified_file(&local)?);
    remove_working_copy(&local).map_err(|_| "sftp_local".into())
}

pub fn external(terminal: &SshTerminal, token: &str, executable: String, data_root: &std::path::Path) -> Result<ExternalCopy, String> {
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    crate::editors::validate_path(&executable, true)?;
    let mut docs = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    let doc = docs.get_mut(token).ok_or("editor_closed")?;
    if doc.local.is_some() {
        return Err("editor_external_open".into());
    }
    // The recovery directory is selected by the backend inside the app data root.
    // Random working directories inherit its permissions.
    let subsystem = terminal.remote.subsystem.lock().map_err(|_| "ssh_state")?;
    let (bytes, _) = read(
        terminal,
        subsystem.as_ref().ok_or("sftp_failed")?,
        &doc.path,
    )?;
    if digest(&bytes) != doc.hash {
        return Err("editor_conflict".into());
    }
    let base = recovery_root(data_root, true)?.ok_or("sftp_local")?;
    let dir = base.join(uuid::Uuid::new_v4().to_string());
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(|_| "sftp_local")?;
    let contents = dir.join("contents");
    if builder.create(&contents).is_err() {
        let _ = std::fs::remove_dir(&dir);
        return Err("sftp_local".into());
    }
    let filename = working_name(&doc.path);
    let local = contents.join(&filename);
    let mut cleanup = PendingWorkingCopy(Some(local.clone()));
    let lease = Arc::new(recovery_lease(&dir)?);
    let verified = contents.canonicalize().map_err(|_| "sftp_local")?;
    if verified != contents { return Err("sftp_local".into()); }
    let verified = verified.join(&filename);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&verified)
        .map_err(|_| "sftp_local")?;
    file.write_all(&bytes).map_err(|_| "sftp_local")?;
    file.sync_all().map_err(|_| "sftp_local")?;
    drop(file);
    let record = RecoveryRecord {filename, remote_path: doc.path.to_string_lossy().replace('\\', "/")};
    let bytes = serde_json::to_vec(&record).map_err(|_| "sftp_local")?;
    crate::atomic::write(&dir.join("recovery.json"), &bytes).map_err(|_| "sftp_local")?;
    let mut command = std::process::Command::new(executable);
    command.arg(crate::local_files::windows_display_path(&local));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|_| "editor_launch")?;
    let editor_lease = Arc::clone(&lease);
    std::thread::spawn(move || {
        let _ = child.wait();
        drop(editor_lease);
    });
    cleanup.0 = None;
    doc.local = Some(verified);
    doc.recovery_lease = Some(lease);
    Ok(ExternalCopy { digest: doc.hash.clone(), local_path: crate::local_files::windows_display_path(&local) })
}
pub fn reload_external(terminal: &SshTerminal, token: &str) -> Result<String, String> {
    let docs = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    let file = docs
        .get(token)
        .and_then(|d| d.local.as_ref())
        .ok_or("editor_closed")?;
    let mut bytes = Vec::new();
    #[cfg(windows)]
    let mut input = crate::local_files::open_editor_copy(file)?;
    #[cfg(not(windows))]
    let mut input = crate::local_files::open_verified_file(file)?;
    let metadata = input.metadata().map_err(|_| "sftp_local")?;
    Read::by_ref(&mut input).take(MAX as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "sftp_local")?;
    if bytes.len() > MAX || bytes.contains(&0) {
        return Err("editor_type".into());
    }
    let after = std::fs::symlink_metadata(file).map_err(|_| "sftp_local")?;
    if metadata.len() != after.len()
        || metadata.modified().ok() != after.modified().ok()
        || !after.is_file()
        || crate::local_files::is_link(&after)
    {
        return Err("editor_local_changed".into());
    }
    String::from_utf8(bytes).map_err(|_| "editor_encoding".into())
}
pub fn reload(terminal: &SshTerminal, token: &str) -> Result<View, String> {
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let mut docs = terminal.documents.0.lock().map_err(|_| "ssh_state")?;
    let doc = docs.get_mut(token).ok_or("editor_closed")?;
    let subsystem = terminal.remote.subsystem.lock().map_err(|_| "ssh_state")?;
    let (bytes, mode) = read(
        terminal,
        subsystem.as_ref().ok_or("sftp_failed")?,
        &doc.path,
    )?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "editor_encoding")?
        .to_owned();
    if text.contains('\0') {
        return Err("editor_encoding".into());
    }
    doc.hash = digest(&bytes);
    doc.mode = mode;
    Ok(View {
        token: token.into(),
        path: doc.path.to_str().ok_or("sftp_path")?.replace('\\', "/"),
        text,
    })
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalState {
    pub digest: String,
    pub text: Option<String>,
}
pub fn external_state(
    terminal: &SshTerminal,
    token: &str,
    previous: &str,
) -> Result<ExternalState, String> {
    let text = reload_external(terminal, token)?;
    let hash = digest(text.as_bytes());
    Ok(ExternalState {
        text: if hash == previous { None } else { Some(text) },
        digest: hash,
    })
}
fn working_name(path: &std::path::Path) -> String {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| s.len() <= 12 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("txt");
    let basename = path.file_name().and_then(|s| s.to_str()).filter(|s| {
        let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
        let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && matches!(stem.as_bytes()[3], b'1'..=b'9'));
        !reserved
            && !s.is_empty()
            && s.len() <= 160
            && !s
                .chars()
                .any(|c| c.is_control() || "<>:\\\"/\\\\|?*".contains(c))
            && !s.ends_with([' ', '.'])
    });
    basename
        .map(str::to_owned)
        .unwrap_or_else(|| format!("remote-file.{extension}"))
}
#[cfg(test)]
mod filename_tests {
    #[test]
    fn discards_only_the_requested_inactive_recovery_copy() {
        let parent = std::env::temp_dir().join(format!("termix-discard-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&parent).unwrap();
        let base = super::recovery_root(&parent, true).unwrap().unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let directory = base.join(&id);
        std::fs::create_dir(&directory).unwrap();
        let contents = directory.join("contents");
        std::fs::create_dir(&contents).unwrap();
        let file = contents.join("config.yaml");
        std::fs::write(&file, "local edits").unwrap();
        std::fs::write(
            directory.join("recovery.json"),
            br#"{"filename":"config.yaml","remotePath":"/srv/config.yaml"}"#,
        ).unwrap();
        let neighbor = parent.join("config.yaml");
        std::fs::write(&neighbor, "untouched").unwrap();

        assert!(super::discard_recovery(&parent, "..").is_err());
        let lease = super::recovery_lease(&directory).unwrap();
        assert_eq!(super::discard_recovery(&parent, &id).unwrap_err(), "editor_recovery_active");
        assert!(file.is_file());
        drop(lease);
        super::discard_recovery(&parent, &id).unwrap();
        assert!(!file.exists());
        assert_eq!(std::fs::read_to_string(neighbor).unwrap(), "untouched");
        assert!(super::recovery_copies(&parent).unwrap().is_empty());
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn failed_editor_launch_removes_the_pending_working_copy() {
        let path = std::env::temp_dir().join(format!("termix-edit-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        let file = path.canonicalize().unwrap().join("working.txt");
        std::fs::write(&file, b"fixture data").unwrap();
        drop(super::PendingWorkingCopy(Some(file)));
        assert!(!path.exists());
    }
    #[test]
    fn preserves_remote_basename_and_handles_windows_reserved_names() {
        use std::path::Path;
        assert_eq!(
            super::working_name(Path::new("/home/test/docker-compose.yaml")),
            "docker-compose.yaml"
        );
        assert_eq!(
            super::working_name(Path::new("/home/test/CON.txt")),
            "remote-file.txt"
        );
        assert_eq!(
            super::working_name(Path::new("/home/test/bad?.yaml")),
            "remote-file.yaml"
        );
    }
}

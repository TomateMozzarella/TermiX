//! Bounded SFTP work over the already verified/authenticated SSH transport.
//! Local paths come only from owner-bound native pickers, never from IPC.
mod extensions;

use crate::ssh::SshTerminal;
use serde::Serialize;
use std::{
    collections::VecDeque,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Remote {
    pub gate: Arc<tokio::sync::Mutex<()>>,
    pub(crate) monitor_cleanup: Mutex<Option<ssh2::Channel>>,
    pub(crate) extension_cleanup: Mutex<Option<ssh2::Channel>>,
    account_names: Mutex<AccountNames>,
    pub(crate) monitor_platform: Mutex<Option<crate::monitor::Platform>>,
    pub local_browser: Mutex<Option<crate::local_files::Browser>>,
    pub(crate) subsystem: Mutex<Option<ssh2::Sftp>>,
    browse_subsystem: Mutex<Option<ssh2::Sftp>>,
    subsystem_open: Mutex<()>,
    transfer: Mutex<TransferQueue>,
}
// Explicit nonblocking close avoids ssh2::File's blocking Drop path while a
// terminal shares the transport. The subsystem is retained until TCP shutdown.
pub(crate) struct Handle<'a> {
    pub(crate) file: ssh2::File,
    pub(crate) terminal: &'a SshTerminal,
    pub(crate) closed: bool,
}
impl std::ops::Deref for Handle<'_> {
    type Target = ssh2::File;
    fn deref(&self) -> &Self::Target {
        &self.file
    }
}
impl std::ops::DerefMut for Handle<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.file
    }
}
impl Handle<'_> {
    pub(crate) fn close(&mut self) -> Result<(), ssh2::Error> {
        if self.closed {
            return Ok(());
        }
        let result = self.file.close();
        // ssh2 consumes the handle on success or a definitive error.
        self.closed = !matches!(&result, Err(error) if error.code() == ssh2::ErrorCode::Session(-37));
        result
    }
}
impl Drop for Handle<'_> {
    fn drop(&mut self) {
        if !self.closed {
            let terminal = self.terminal;
            let _ = retry(terminal, None, || self.close());
        }
    }
}
pub struct Transfer {
    cancel: AtomicBool,
    conflict_policy: Option<UploadConflictPolicy>,
    status: Mutex<Progress>,
}
type TransferWork = Box<dyn FnOnce(&SshTerminal, &Transfer) -> Result<(), String> + Send>;

struct Job {
    task: Arc<Transfer>,
    run: TransferWork,
}

#[derive(Default)]
struct TransferQueue {
    active: Option<Arc<Transfer>>,
    pending: VecDeque<Job>,
    recent: VecDeque<Progress>,
    worker: bool,
}

const QUEUE_LIMIT: usize = 8;
const RECENT_LIMIT: usize = 8;

impl TransferQueue {
    fn record(&mut self, progress: Progress) {
        if self.recent.len() == RECENT_LIMIT {
            self.recent.pop_back();
        }
        self.recent.push_front(progress);
    }

    fn cancel(&mut self, id: &str) {
        if let Some(task) = &self.active {
            if task.status.lock().is_ok_and(|status| status.id == id) {
                task.cancel.store(true, Ordering::Release);
                return;
            }
        }
        if let Some(index) = self.pending.iter().position(|job|
            job.task.status.lock().is_ok_and(|status| status.id == id)
        ) {
            if let Some(job) = self.pending.remove(index) {
                if let Ok(status) = finish(&job.task, Err("sftp_cancelled".into())) {
                    self.record(status);
                }
            }
        }
    }
}

#[derive(Serialize)]
pub struct QueueSnapshot {
    pub active: Option<Progress>,
    pub queued: Vec<Progress>,
    pub recent: Vec<Progress>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferState {
    Queued,
    Running,
    Paused,
    Done,
    Cancelled,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferDirection {
    Upload,
    Download,
    Delete,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    pub name: String,
    pub direction: TransferDirection,
    pub bytes: u64,
    pub total: u64,
    pub state: TransferState,
    pub error: Option<String>,
    pub skipped_links: u32,
    pub conflict: Option<UploadConflict>,
    #[serde(skip)]
    conflict_decision: Option<bool>,
}
#[derive(Clone, Serialize)]
pub struct UploadConflict {
    pub id: String,
    pub path: String,
    pub directory: bool,
}
#[derive(Clone, Copy)]
pub enum UploadConflictPolicy {
    Ask,
    Replace,
    Skip,
}
impl UploadConflictPolicy {
    pub fn parse(value: Option<&str>) -> Result<Option<Self>, String> {
        match value {
            None => Ok(None),
            Some("ask") => Ok(Some(Self::Ask)),
            Some("replace") => Ok(Some(Self::Replace)),
            Some("skip") => Ok(Some(Self::Skip)),
            _ => Err("sftp_failed".into()),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub directory: bool,
    pub link: bool,
    pub regular: bool,
    pub size: Option<u64>,
    pub modified: Option<u64>,
    pub owner_id: Option<u32>,
    pub group_id: Option<u32>,
    pub owner_name: Option<String>,
    pub group_name: Option<String>,
    pub mode: Option<u32>,
}
#[derive(Serialize)]
pub struct Listing {
    pub path: String,
    pub entries: Vec<Entry>,
}

pub fn path(value: &str) -> Result<PathBuf, String> {
    if value.is_empty()
        || value.len() > 4096
        || value.chars().any(|c| c.is_control())
        || value.contains('\\')
    {
        return Err("sftp_path".into());
    }
    // Remote paths are protocol data, never interpolated into commands.
    Ok(PathBuf::from(value))
}
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 255
        || matches!(name, "." | "..")
        || name.contains(['/', '\\'])
        || name.chars().any(|c| c.is_control())
    {
        return Err("sftp_path".into());
    }
    Ok(())
}
fn remote_string(value: &Path) -> Result<String, String> {
    value
        .to_str()
        .map(|s| s.replace('\\', "/"))
        .ok_or("sftp_path".into())
}
pub fn retry<T>(
    terminal: &SshTerminal,
    cancelled: Option<&AtomicBool>,
    operation: impl FnMut() -> Result<T, ssh2::Error>,
) -> Result<T, String> {
    retry_with_sftp_failure(terminal, cancelled, "sftp_failed", operation)
}
/// Commit a fully written staged file, with the caller's conflict check
/// immediately before each possible rename.
pub(crate) fn replace_staged(
    terminal: &SshTerminal,
    sftp: &ssh2::Sftp,
    temporary: &Path,
    target: &Path,
    cancelled: Option<&AtomicBool>,
    verify_target: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    verify_target()?;
    match retry_with_sftp_failure(terminal, cancelled, "sftp_failure", || {
        sftp.rename(temporary, target, Some(
            ssh2::RenameFlags::ATOMIC | ssh2::RenameFlags::OVERWRITE | ssh2::RenameFlags::NATIVE,
        ))
    }) {
        Err(error) if matches!(error.as_str(), "sftp_failure" | "sftp_unsupported") => {
            // SFTP v3 cannot transmit overwrite flags. Use the advertised
            // extension after a definitive rejection of the standard rename.
            extensions::replace(terminal, temporary, target, cancelled, verify_target)
        }
        Err(error) if error == "sftp_timeout" => Err("sftp_replace_unconfirmed".into()),
        result => result,
    }
}
fn retry_with_sftp_failure<T>(
    terminal: &SshTerminal,
    cancelled: Option<&AtomicBool>,
    sftp_failure: &str,
    mut operation: impl FnMut() -> Result<T, ssh2::Error>,
) -> Result<T, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pending = false;
    loop {
        if terminal.is_closed()
            || (!pending && cancelled.is_some_and(|c| c.load(Ordering::Acquire)))
        {
            return Err("sftp_cancelled".into());
        }
        match operation() {
            Ok(value) => return Ok(value),
            Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => {
                pending = true;
                if Instant::now() >= deadline {
                    terminal.close_after_sftp_timeout();
                    return Err("sftp_timeout".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) if e.code() == ssh2::ErrorCode::Session(-16) => return Err("sftp_eof".into()),
            Err(e) if e.code() == ssh2::ErrorCode::SFTP(2) => return Err("sftp_missing".into()),
            Err(e) if e.code() == ssh2::ErrorCode::SFTP(3) => return Err("sftp_permission".into()),
            Err(e) if e.code() == ssh2::ErrorCode::SFTP(4) => return Err(sftp_failure.into()),
            Err(e) if e.code() == ssh2::ErrorCode::SFTP(8) => {
                return Err("sftp_unsupported".into())
            }
            Err(_) => return Err("sftp_failed".into()),
        }
    }
}
pub(crate) fn subsystem(terminal: &SshTerminal) -> Result<std::sync::MutexGuard<'_, Option<ssh2::Sftp>>, String> {
    open_subsystem(terminal, &terminal.remote.subsystem, None)
}

fn open_subsystem<'a>(
    terminal: &SshTerminal,
    slot: &'a Mutex<Option<ssh2::Sftp>>,
    cancelled: Option<&AtomicBool>,
) -> Result<std::sync::MutexGuard<'a, Option<ssh2::Sftp>>, String> {
    let mut subsystem = slot.try_lock().map_err(|_| "sftp_busy")?;
    if subsystem.is_none() {
        // libssh2 retains pending channel-open state on the SSH session.
        let _opening = terminal.remote.subsystem_open.lock().map_err(|_| "ssh_state")?;
        *subsystem = Some(retry(terminal, cancelled, || terminal.ssh_session().sftp())?);
    }
    Ok(subsystem)
}

pub fn list(terminal: &SshTerminal, value: &str) -> Result<Listing, String> {
    list_with_details(terminal, value, false)
}

pub fn terminal_directory(terminal: &SshTerminal, pid: u32) -> Result<String, String> {
    if pid == 0 {
        return Err("sftp_invalid_path".into());
    }
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let slot = subsystem(terminal)?;
    let sftp = slot.as_ref().ok_or("sftp_failed")?;
    let name = format!("/proc/{pid}/cwd");
    let directory = retry(terminal, None, || sftp.readlink(std::path::Path::new(&name)))?;
    let directory = directory.to_str().filter(|directory| directory.starts_with('/'))
        .ok_or("sftp_invalid_path")?;
    path(directory)?;
    Ok(directory.to_owned())
}

pub fn list_with_details(terminal: &SshTerminal, value: &str, details: bool) -> Result<Listing, String> {
    let started = Instant::now();
    let requested = path(value)?;
    let gate = terminal.remote.gate.try_lock().ok();
    let subsystem = if gate.is_some() {
        subsystem(terminal)?
    } else {
        let active = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?
            .active.as_ref().is_some_and(|task| task.status.lock().is_ok_and(|status|
                matches!(status.state, TransferState::Running | TransferState::Paused)));
        if !active {
            return Err("sftp_busy".into());
        }
        open_subsystem(terminal, &terminal.remote.browse_subsystem, None).map_err(|error|
            if matches!(error.as_str(), "sftp_failed" | "sftp_unsupported") {
                "sftp_browse_unavailable".into()
            } else {
                error
            }
        )?
    };
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    let canonical = retry(terminal, None, || sftp.realpath(&requested))?;
    let mut directory = Handle {
        file: retry(terminal, None, || sftp.opendir(&canonical))?,
        terminal,
        closed: false,
    };
    let mut entries = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if Instant::now() >= deadline {
            return Err("sftp_timeout".into());
        }
        let entry = retry(terminal, None, || directory.readdir());
        let (name, stat) = match entry {
            Ok(e) => e,
            Err(e) if e == "sftp_eof" => break,
            Err(e) => return Err(e),
        };
        let Some(name) = name.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name == "." || name == ".." {
            continue;
        }
        if name.contains(['/', '\\']) || name.chars().any(|c| c.is_control()) {
            continue;
        }
        if entries.len() >= 5000 {
            return Err("sftp_limit".into());
        }
        let kind = stat.perm.unwrap_or(0) & 0o170000;
        entries.push(Entry {
            name: name.into(),
            path: remote_string(&canonical.join(name))?,
            directory: kind == 0o040000,
            link: kind == 0o120000,
            regular: kind == 0o100000,
            size: stat.size,
            modified: stat.mtime,
            owner_id: stat.uid,
            group_id: stat.gid,
            owner_name: None,
            group_name: None,
            mode: stat.perm,
        });
    }
    drop(directory);
    if details { fill_account_names(terminal, &mut entries, gate.is_some()); }
    entries.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    tracing::debug!(target: "termix::ssh_timing", phase = "sftp_listing", elapsed_ms = started.elapsed().as_millis() as u64);
    Ok(Listing {
        path: remote_string(&canonical)?,
        entries,
    })
}
#[derive(Default)]
struct AccountNames {
    unsupported: bool,
    users: std::collections::HashMap<u32, Option<String>>,
    groups: std::collections::HashMap<u32, Option<String>>,
}

fn fill_account_names(terminal: &SshTerminal, entries: &mut [Entry], request_missing: bool) {
    let Ok(mut cache) = terminal.remote.account_names.lock() else { return };
    if cache.unsupported { return; }
    // Bound the optional request and cache. Unresolved IDs remain usable.
    let missing = |ids: Vec<u32>, names: &std::collections::HashMap<u32, Option<String>>| {
        let mut ids = ids;
        ids.sort_unstable();
        ids.dedup();
        ids.retain(|id| !names.contains_key(id));
        ids.truncate(128.min(1024usize.saturating_sub(names.len())));
        ids
    };
    let users = request_missing.then(|| missing(entries.iter().filter_map(|entry| entry.owner_id).collect(), &cache.users)).unwrap_or_default();
    let groups = request_missing.then(|| missing(entries.iter().filter_map(|entry| entry.group_id).collect(), &cache.groups)).unwrap_or_default();
    if !users.is_empty() || !groups.is_empty() {
        match extensions::account_names(terminal, &users, &groups) {
            Ok((user_names, group_names)) => {
                cache.users.extend(users.into_iter().zip(user_names));
                cache.groups.extend(groups.into_iter().zip(group_names));
            }
            Err(error) if error == "sftp_unsupported" => { cache.unsupported = true; }
            Err(_) => {}
        }
    }
    for entry in entries {
        entry.owner_name = entry.owner_id.and_then(|id| cache.users.get(&id).cloned().flatten());
        entry.group_name = entry.group_id.and_then(|id| cache.groups.get(&id).cloned().flatten());
    }
}

pub fn progress(terminal: &SshTerminal) -> Result<Option<Progress>, String> {
    let queue = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?;
    if let Some(task) = &queue.active {
        return snapshot(task).map(Some);
    }
    if let Some(job) = queue.pending.front() {
        let mut status = snapshot(&job.task)?;
        status.state = TransferState::Running;
        return Ok(Some(status));
    }
    Ok(queue.recent.front().cloned())
}

fn snapshot(task: &Arc<Transfer>) -> Result<Progress, String> {
    task.status.lock().map(|status| status.clone()).map_err(|_| "ssh_state".into())
}

pub fn queue_snapshot(terminal: &SshTerminal) -> Result<QueueSnapshot, String> {
    let queue = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?;
    Ok(QueueSnapshot {
        active: queue.active.as_ref().map(snapshot).transpose()?,
        queued: queue.pending.iter().map(|job| snapshot(&job.task)).collect::<Result<_, _>>()?,
        recent: queue.recent.iter().cloned().collect(),
    })
}
pub fn cancel(terminal: &SshTerminal, id: &str) {
    if let Ok(mut queue) = terminal.remote.transfer.lock() {
        queue.cancel(id);
    }
}
pub fn has_work(terminal: &SshTerminal) -> bool {
    terminal.remote.transfer.lock().map_or(true, |queue| queue.worker)
}

pub fn set_transfer_paused(terminal: &SshTerminal, id: &str, paused: bool) -> Result<(), String> {
    let slot = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?;
    let task = slot.active.as_ref().ok_or("sftp_missing")?;
    let mut status = task.status.lock().map_err(|_| "ssh_state")?;
    let expected = if paused { TransferState::Running } else { TransferState::Paused };
    if status.id != id || status.state != expected || status.direction == TransferDirection::Delete
        || task.cancel.load(Ordering::Acquire) {
        return Err("sftp_busy".into());
    }
    status.state = if paused { TransferState::Paused } else { TransferState::Running };
    Ok(())
}

pub fn resolve_upload_conflict(
    terminal: &SshTerminal, transfer: &str, conflict: &str, replace: bool,
) -> Result<(), String> {
    let slot = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?;
    let task = slot.active.as_ref().ok_or("sftp_missing")?;
    let mut status = task.status.lock().map_err(|_| "ssh_state")?;
    if status.id != transfer || status.state != TransferState::Running
        || task.cancel.load(Ordering::Acquire)
        || status.conflict.as_ref().is_none_or(|item| item.id != conflict)
        || status.conflict_decision.is_some()
    {
        return Err("sftp_busy".into());
    }
    status.conflict_decision = Some(replace);
    Ok(())
}

fn ask_upload_conflict(terminal: &SshTerminal, task: &Transfer, remote: &Path, directory: bool) -> Result<bool, String> {
    let conflict = UploadConflict {
        id: uuid::Uuid::new_v4().to_string(),
        path: remote_string(remote)?,
        directory,
    };
    task.status.lock().map_err(|_| "ssh_state")?.conflict = Some(conflict);
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if terminal.is_closed() || task.cancel.load(Ordering::Acquire) {
            return Err("sftp_cancelled".into());
        }
        {
            let mut status = task.status.lock().map_err(|_| "ssh_state")?;
            if let Some(decision) = status.conflict_decision.take() {
                status.conflict = None;
                return Ok(decision);
            }
        }
        if Instant::now() >= deadline {
            return Err("sftp_conflict_expired".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn wait_for_transfer(terminal: &SshTerminal, task: &Transfer) -> Result<bool, String> {
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut paused = false;
    loop {
        if terminal.is_closed() || task.cancel.load(Ordering::Acquire) {
            return Err("sftp_cancelled".into());
        }
        if task.status.lock().map_err(|_| "ssh_state")?.state != TransferState::Paused {
            return Ok(paused);
        }
        if Instant::now() >= deadline {
            return Err("sftp_pause_expired".into());
        }
        paused = true;
        std::thread::sleep(Duration::from_millis(100));
    }
}

enum LocalTransfer<'a> {
    UploadPath(&'a Path),
    UploadFile(std::fs::File),
    UploadBytes(Vec<u8>),
    Download(&'a DownloadTarget),
}

struct DownloadTarget {
    path: PathBuf,
    identity: Option<(u64, std::time::SystemTime)>,
}

impl DownloadTarget {
    fn select(path: &Path) -> Result<Self, String> {
        let parent = std::fs::canonicalize(path.parent().ok_or("sftp_local")?)
            .map_err(|_| "sftp_local")?;
        let path = parent.join(path.file_name().ok_or("sftp_local")?);
        let identity = Self::identity(&path)?;
        Ok(Self { path, identity })
    }

    fn identity(path: &Path) -> Result<Option<(u64, std::time::SystemTime)>, String> {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.is_file() && !crate::local_files::is_link(&meta) => {
                let modified = meta.modified().map_err(|_| "sftp_local")?;
                Ok(Some((meta.len(), modified)))
            }
            Ok(_) => Err("sftp_type".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("sftp_local".into()),
        }
    }

    fn verify(&self) -> Result<(), String> {
        let parent = self.path.parent().ok_or("sftp_local")?;
        if std::fs::canonicalize(parent).map_err(|_| "sftp_local")? != parent
            || Self::identity(&self.path)? != self.identity
        {
            return Err("sftp_changed".into());
        }
        Ok(())
    }
}
pub fn start(
    terminal: Arc<SshTerminal>,
    remote: String,
    local: PathBuf,
    upload: bool,
    overwrite: bool,
) -> Result<String, String> {
    start_inner(terminal, remote, local, upload, overwrite, None, None)
}
pub fn start_upload(
    terminal: Arc<SshTerminal>, remote: String, local: PathBuf, overwrite: bool,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    start_inner(terminal, remote, local, true, overwrite, None, policy)
}

pub fn start_local_upload(
    terminal: Arc<SshTerminal>,
    remote: String,
    file: std::fs::File,
    overwrite: bool,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    start_inner(
        terminal,
        remote,
        PathBuf::new(),
        true,
        overwrite,
        Some(LocalTransfer::UploadFile(file)),
        policy,
    )
}
pub fn start_dropped_upload(
    terminal: Arc<SshTerminal>,
    remote: String,
    bytes: Vec<u8>,
    overwrite: bool,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    start_inner(
        terminal,
        remote,
        PathBuf::new(),
        true,
        overwrite,
        Some(LocalTransfer::UploadBytes(bytes)),
        policy,
    )
}
fn start_inner(
    terminal: Arc<SshTerminal>,
    remote: String,
    local: PathBuf,
    upload: bool,
    overwrite: bool,
    source: Option<LocalTransfer<'static>>,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    let remote = path(&remote)?;
    let name = remote.file_name().and_then(|name| name.to_str()).ok_or("sftp_path")?.to_owned();
    let direction = if upload { TransferDirection::Upload } else { TransferDirection::Download };
    let download = if upload { None } else { Some(DownloadTarget::select(&local)?) };
    start_operation(terminal, name, direction, policy, move |terminal, task| {
        let local = match source {
            Some(source) => source,
            None if upload => LocalTransfer::UploadPath(&local),
            None => LocalTransfer::Download(download.as_ref().ok_or("sftp_local")?),
        };
        transfer(terminal, task, &remote, local, overwrite, false)
    })
}

fn start_operation(
    terminal: Arc<SshTerminal>,
    name: String,
    direction: TransferDirection,
    policy: Option<UploadConflictPolicy>,
    run: impl FnOnce(&SshTerminal, &Transfer) -> Result<(), String> + Send + 'static,
) -> Result<String, String> {
    let mut queue = terminal.remote.transfer.lock().map_err(|_| "ssh_state")?;
    if terminal.is_closed() {
        return Err("ssh_closed".into());
    }
    if direction == TransferDirection::Delete && queue.worker {
        return Err("sftp_busy".into());
    }
    if queue.pending.len() == QUEUE_LIMIT {
        return Err("sftp_queue_full".into());
    }
    let id = uuid::Uuid::new_v4().to_string();
    let task = Arc::new(Transfer {
        cancel: AtomicBool::new(false),
        conflict_policy: policy,
        status: Mutex::new(Progress {
            id: id.clone(),
            name,
            direction,
            bytes: 0,
            total: 0,
            state: TransferState::Queued,
            error: None,
            skipped_links: 0,
            conflict: None,
            conflict_decision: None,
        }),
    });
    if !queue.worker {
        let terminal = Arc::clone(&terminal);
        std::thread::Builder::new().spawn(move || run_queue(&terminal))
            .map_err(|_| "sftp_failed")?;
        queue.worker = true;
    }
    queue.pending.push_back(Job { task, run: Box::new(run) });
    Ok(id)
}

fn finish(task: &Transfer, result: Result<(), String>) -> Result<Progress, String> {
    let mut status = task.status.lock().map_err(|_| "ssh_state")?;
    status.state = match result.as_ref().map_err(String::as_str) {
        Ok(_) => TransferState::Done,
        Err("sftp_cancelled" | "sftp_delete_cancelled") => TransferState::Cancelled,
        Err(_) => TransferState::Failed,
    };
    status.conflict = None;
    status.conflict_decision = None;
    status.error = result.err();
    Ok(status.clone())
}

fn run_queue(terminal: &SshTerminal) {
    loop {
        let job = {
            let Ok(mut queue) = terminal.remote.transfer.lock() else { return };
            let Some(job) = queue.pending.pop_front() else {
                queue.worker = false;
                return;
            };
            let Ok(mut status) = job.task.status.lock() else { continue };
            status.state = TransferState::Running;
            drop(status);
            queue.active = Some(Arc::clone(&job.task));
            job
        };
        let gate = terminal.remote.gate.blocking_lock();
        let result = if terminal.is_closed() || job.task.cancel.load(Ordering::Acquire) {
            Err("sftp_cancelled".into())
        } else {
            (job.run)(terminal, &job.task)
        };
        drop(gate);
        let Ok(mut queue) = terminal.remote.transfer.lock() else { return };
        if let Ok(status) = finish(&job.task, result) {
            queue.record(status);
        }
        queue.active = None;
        if queue.pending.is_empty() {
            queue.worker = false;
            return;
        }
    }
}

pub(crate) fn io_retry<T>(
    terminal: &SshTerminal,
    cancel: Option<&AtomicBool>,
    mut op: impl FnMut() -> std::io::Result<T>,
) -> Result<T, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pending = false;
    loop {
        if terminal.is_closed() || (!pending && cancel.is_some_and(|c| c.load(Ordering::Acquire))) {
            return Err("sftp_cancelled".into());
        }
        match op() {
            Ok(value) => return Ok(value),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                pending = true;
                if Instant::now() >= deadline {
                    terminal.close_after_sftp_timeout();
                    return Err("sftp_timeout".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return Err("sftp_failed".into()),
        }
    }
}
fn matching_prefix(
    terminal: &SshTerminal,
    task: &Transfer,
    remote: &mut ssh2::File,
    local: &mut dyn Read,
    length: u64,
    buffer: &mut [u8],
) -> Result<bool, String> {
    if length == 0 {
        return Ok(true);
    }
    let mut remaining = length;
    let mut expected = vec![0u8; buffer.len()];
    while remaining != 0 {
        wait_for_transfer(terminal, task)?;
        let limit = remaining.min(buffer.len() as u64) as usize;
        let count = io_retry(terminal, Some(&task.cancel), || {
            remote.read(&mut buffer[..limit])
        })?;
        if count == 0 {
            return Ok(false);
        }
        local
            .read_exact(&mut expected[..count])
            .map_err(|_| "sftp_local")?;
        if buffer[..count] != expected[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}

fn verify_upload_file(
    file: Option<&std::fs::File>,
    original: Option<&std::fs::Metadata>,
) -> Result<(), String> {
    if let (Some(file), Some(original)) = (file, original) {
        let current = file.metadata().map_err(|_| "sftp_local")?;
        if (original.len(), original.modified().ok()) != (current.len(), current.modified().ok()) {
            return Err("sftp_changed".into());
        }
    }
    Ok(())
}

fn transfer(
    terminal: &SshTerminal,
    task: &Transfer,
    remote: &Path,
    local: LocalTransfer<'_>,
    overwrite: bool,
    aggregate: bool,
) -> Result<(), String> {
    let cancelled = Some(&task.cancel);
    let subsystem = open_subsystem(terminal, &terminal.remote.subsystem, cancelled)?;
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    let mut buffer = vec![0u8; 65536];
    if !matches!(local, LocalTransfer::Download(_)) {
        let mut source_file = match local {
            LocalTransfer::UploadFile(file) => (Some(file), None),
            LocalTransfer::UploadBytes(bytes) => (None, Some(std::io::Cursor::new(bytes))),
            LocalTransfer::UploadPath(path) => (Some(crate::local_files::open_verified_file(path)?), None),
            LocalTransfer::Download(_) => unreachable!(),
        };
        let start_bytes = task.status.lock().map_err(|_| "ssh_state")?.bytes;
        let (file, contents) = &mut source_file;
        let original = file
            .as_ref()
            .map(std::fs::File::metadata)
            .transpose()
            .map_err(|_| "sftp_local")?;
        let size = if let Some(metadata) = original.as_ref() {
            if !metadata.is_file() {
                return Err("sftp_type".into());
            }
            metadata.len()
        } else {
            contents.as_ref().ok_or("sftp_local")?.get_ref().len() as u64
        };
        if !aggregate {
            task.status.lock().map_err(|_| "ssh_state")?.total = size;
        }
        let before = match retry(terminal, cancelled, || sftp.lstat(remote)) {
            Ok(stat) => Some(stat),
            Err(e) if e == "sftp_missing" => None,
            Err(e) => return Err(e),
        };
        let mut overwrite = overwrite;
        if let Some(stat) = before.as_ref() {
            if stat.perm.unwrap_or(0) & 0o170000 != 0o100000 {
                return Err("sftp_type".into());
            }
            // A folder retry keeps files already delivered by the previous attempt.
            if aggregate && !overwrite && stat.size == Some(size) {
                let file = file.as_mut().ok_or("sftp_local")?;
                let mut existing = Handle {
                    file: retry(terminal, cancelled, || sftp.open(remote))?,
                    terminal,
                    closed: false,
                };
                if matching_prefix(terminal, task, &mut existing, file, size, &mut buffer)? {
                    verify_upload_file(Some(file), original.as_ref())?;
                    let after = retry(terminal, cancelled, || sftp.lstat(remote))?;
                    if (stat.size, stat.mtime, stat.perm) != (after.size, after.mtime, after.perm) {
                        return Err("sftp_changed".into());
                    }
                    task.status.lock().map_err(|_| "ssh_state")?.bytes += size;
                    return Ok(());
                }
                file.seek(SeekFrom::Start(0)).map_err(|_| "sftp_local")?;
            }
            if let Some(policy) = task.conflict_policy {
                overwrite = match policy {
                    UploadConflictPolicy::Ask => ask_upload_conflict(terminal, task, remote, false)?,
                    UploadConflictPolicy::Replace => true,
                    UploadConflictPolicy::Skip => false,
                };
                if !overwrite {
                    let mut status = task.status.lock().map_err(|_| "ssh_state")?;
                    status.total = status.total.checked_sub(size).ok_or("sftp_changed")?;
                    return Ok(());
                }
            } else if !overwrite {
                return Err("sftp_exists".into());
            }
        }
        // SFTP cannot prove that a prior path still identifies the file we created.
        // Write only through a fresh exclusive handle and never reopen a partial for writing.
        let parent = remote_string(remote.parent().ok_or("sftp_path")?)?;
        let temporary = path(&format!(
            "{}/.termix-upload-{}.part",
            parent.trim_end_matches('/'),
            uuid::Uuid::new_v4()
        ))?;
        let mut destination = Handle {
            file: retry(terminal, cancelled, || {
                sftp.open_mode(
                    &temporary,
                    ssh2::OpenFlags::WRITE | ssh2::OpenFlags::CREATE | ssh2::OpenFlags::EXCLUSIVE,
                    0o600,
                    ssh2::OpenType::File,
                )
            })?,
            terminal,
            closed: false,
        };
        let result = (|| -> Result<(), String> {
            let verify_upload = || -> Result<(), String> {
                let now = match retry(terminal, cancelled, || sftp.lstat(remote)) {
                    Ok(stat) => Some(stat),
                    Err(error) if error == "sftp_missing" => None,
                    Err(error) => return Err(error),
                };
                if before.as_ref().map(|s| (s.size, s.mtime, s.perm))
                    != now.as_ref().map(|s| (s.size, s.mtime, s.perm))
                {
                    return Err("sftp_changed".into());
                }
                Ok(())
            };
            loop {
                if wait_for_transfer(terminal, task)? {
                    verify_upload()?;
                    verify_upload_file(file.as_ref(), original.as_ref())?;
                }
                let source: &mut dyn Read = if let Some(file) = file.as_mut() {
                    file
                } else {
                    contents.as_mut().ok_or("sftp_local")?
                };
                let n = source.read(&mut buffer).map_err(|_| "sftp_local")?;
                if n == 0 {
                    break;
                }
                let mut offset = 0;
                while offset < n {
                    let written = io_retry(terminal, Some(&task.cancel), || {
                        destination.write(&buffer[offset..n])
                    })?;
                    if written == 0 {
                        return Err("sftp_failed".into());
                    }
                    offset += written;
                    task.status.lock().map_err(|_| "ssh_state")?.bytes += written as u64;
                }
            }
            if task.status.lock().map_err(|_| "ssh_state")?.bytes - start_bytes != size {
                return Err("sftp_changed".into());
            }
            wait_for_transfer(terminal, task)?;
            verify_upload_file(file.as_ref(), original.as_ref())?;
            retry(terminal, cancelled, || destination.close())?;
            if overwrite && before.is_some() {
                replace_staged(terminal, sftp, &temporary, remote, cancelled, verify_upload)
                    .map_err(|error| {
                        if error == "sftp_unsupported" { "sftp_replace_refused".into() } else { error }
                    })
            } else {
                verify_upload()?;
                retry(terminal, cancelled, || {
                    sftp.rename(&temporary, remote, Some(ssh2::RenameFlags::empty()))
                })
            }
        })();
        drop(destination);
        if let Err(error) = result {
            let _ = retry(terminal, None, || sftp.unlink(&temporary));
            return Err(error);
        }
        Ok(())
    } else {
        let LocalTransfer::Download(target) = local else {
            unreachable!()
        };
        target.verify()?;
        let local = &target.path;
        let stat = retry(terminal, cancelled, || sftp.lstat(remote))?;
        if stat.perm.unwrap_or(0) & 0o170000 != 0o100000 {
            return Err("sftp_type".into());
        }
        let mut source = Handle {
            file: retry(terminal, cancelled, || sftp.open(remote))?,
            terminal,
            closed: false,
        };
        task.status.lock().map_err(|_| "ssh_state")?.total = stat.size.unwrap_or(0);
        let temporary = download_part_path(local, remote, &terminal.download_scope)?;
        let mut destination = crate::local_files::open_download_part(&temporary)?;
        let partial_size = destination.metadata().map_err(|_| "sftp_local")?.len();
        let mut verified = partial_size == 0;
        let result = (|| -> Result<(), String> {
            if partial_size > stat.size.unwrap_or(0) {
                return Err("sftp_partial_mismatch".into());
            }
            let verify_source = || -> Result<(), String> {
                let after = retry(terminal, cancelled, || sftp.lstat(remote))?;
                if (stat.size, stat.mtime, stat.perm) != (after.size, after.mtime, after.perm) {
                    return Err("sftp_changed".into());
                }
                Ok(())
            };
            if !matching_prefix(
                terminal,
                task,
                &mut source,
                &mut destination,
                partial_size,
                &mut buffer,
            )? {
                return Err("sftp_partial_mismatch".into());
            }
            verify_source()?;
            verified = true;
            task.status.lock().map_err(|_| "ssh_state")?.bytes = partial_size;
            loop {
                if wait_for_transfer(terminal, task)? {
                    verify_source()?;
                }
                let n = io_retry(terminal, Some(&task.cancel), || source.read(&mut buffer))?;
                if n == 0 {
                    break;
                }
                destination
                    .write_all(&buffer[..n])
                    .map_err(|_| "sftp_local")?;
                task.status.lock().map_err(|_| "ssh_state")?.bytes += n as u64;
            }
            if task.status.lock().map_err(|_| "ssh_state")?.bytes != stat.size.unwrap_or(0) {
                verify_source()?;
                return Err("sftp_failed".into());
            }
            destination.sync_all().map_err(|_| "sftp_local")?;
            wait_for_transfer(terminal, task)?;
            verify_source()?;
            if task.cancel.load(Ordering::Acquire) {
                return Err("sftp_cancelled".into());
            }
            target.verify()
        })();
        drop(destination);
        if let Err(error) = result {
            let cancelled_by_user = task.cancel.load(Ordering::Acquire);
            let keep = !cancelled_by_user
                && (terminal.is_closed()
                    || matches!(error.as_str(), "sftp_failed" | "sftp_timeout"));
            if verified && !keep {
                let _ = std::fs::remove_file(&temporary);
            }
            return Err(if keep {
                "sftp_partial_saved".into()
            } else {
                error
            });
        }
        crate::atomic::replace_file(&temporary, local).map_err(|_| "sftp_local".to_owned())
    }
}

pub(crate) fn download_part_path(
    local: &Path,
    remote: &Path,
    scope: &str,
) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let name = local
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("sftp_local")?;
    let mut digest = Sha256::new();
    digest.update(scope.as_bytes());
    digest.update([0]);
    digest.update(remote_string(remote)?.as_bytes());
    digest.update([0]);
    digest.update(name.as_bytes());
    Ok(local.with_file_name(format!(".termix-{:x}.part", digest.finalize())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_ambiguous_remote_paths() {
        for p in ["", "a\\b", "a\n", "a\0"] {
            assert!(path(p).is_err());
        }
        assert!(path("/home/user/ö space.txt").is_ok());
    }
}
pub fn file_action(terminal: &SshTerminal, value: &str, action: &str) -> Result<(), String> {
    let target = path(value)?;
    if target.parent().is_none() {
        return Err("sftp_path".into());
    }
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let subsystem = subsystem(terminal)?;
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    match action {
        "create" => {
            let handle = Handle {
                file: retry(terminal, None, || {
                    sftp.open_mode(
                        &target,
                        ssh2::OpenFlags::WRITE
                            | ssh2::OpenFlags::CREATE
                            | ssh2::OpenFlags::EXCLUSIVE,
                        0o600,
                        ssh2::OpenType::File,
                    )
                })?,
                terminal,
                closed: false,
            };
            drop(handle);
            Ok(())
        }
        "delete" => {
            let stat = retry(terminal, None, || sftp.lstat(&target))?;
            match stat.perm.unwrap_or(0) & 0o170000 {
                0o100000 => retry(terminal, None, || sftp.unlink(&target)),
                0o040000 => retry(terminal, None, || sftp.rmdir(&target)),
                _ => Err("sftp_type".into()),
            }
        }
        _ => Err("sftp_path".into()),
    }
}

pub fn start_deletion(terminal: Arc<SshTerminal>, root: String) -> Result<String, String> {
    path(&root)?;
    let tail = root.strip_prefix('/').ok_or("sftp_path")?;
    for name in tail.split('/') {
        validate_name(name)?;
    }
    let name = tail.rsplit('/').next().ok_or("sftp_path")?.to_owned();
    start_operation(terminal, name, TransferDirection::Delete, None, move |terminal, task| {
        let cancel = Some(&task.cancel);
        let result = (|| {
            let subsystem = open_subsystem(terminal, &terminal.remote.subsystem, cancel)?;
            let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
            delete_tree(terminal, sftp, &root, &task.cancel)
        })();
        match result {
            Err(error) if error == "sftp_cancelled" => {
                if terminal.is_closed() { return Err("ssh_closed".into()); }
                Err("sftp_delete_cancelled".into())
            }
            other => other,
        }
    })
}

fn delete_tree(terminal: &SshTerminal, sftp: &ssh2::Sftp, root: &str, cancelled: &AtomicBool) -> Result<(), String> {
    const ENTRY_LIMIT: usize = 5000;
    const DEPTH_LIMIT: usize = 32;
    let cancel = Some(cancelled);

    let deadline = Instant::now() + Duration::from_secs(300);
    let mut pending = vec![(root.to_owned(), 0, None)];
    let mut plan = Vec::new();
    let mut seen = std::collections::HashSet::new();
    while let Some((value, depth, listed_kind)) = pending.pop() {
        if cancelled.load(Ordering::Acquire) {
            return Err("sftp_cancelled".into());
        }
        if Instant::now() >= deadline {
            return Err("sftp_timeout".into());
        }
        if depth > DEPTH_LIMIT || !seen.insert(value.clone()) {
            return Err("sftp_too_many".into());
        }
        let target = path(&value)?;
        // READDIR supplies the file type. Recheck regular leaves before removal.
        let kind = if listed_kind == Some(0o100000) {
            0o100000
        } else {
            retry(terminal, cancel, || sftp.lstat(&target))?.perm.unwrap_or(0) & 0o170000
        };
        if !matches!(kind, 0o040000 | 0o100000) || (depth == 0 && kind != 0o040000) {
            return Err("sftp_type".into());
        }
        plan.push((value.clone(), kind));
        if kind != 0o040000 {
            continue;
        }
        let canonical = retry(terminal, cancel, || sftp.realpath(&target))?;
        if remote_string(&canonical)? != value {
            return Err("sftp_delete_changed".into());
        }
        let mut directory = Handle {
            file: retry(terminal, cancel, || sftp.opendir(&target))?,
            terminal,
            closed: false,
        };
        loop {
            if Instant::now() >= deadline {
                return Err("sftp_timeout".into());
            }
            let (name, stat) = match retry(terminal, cancel, || directory.readdir()) {
                Ok(entry) => entry,
                Err(error) if error == "sftp_eof" => break,
                Err(error) => return Err(error),
            };
            let name = name.to_str().ok_or("sftp_path")?;
            if matches!(name, "." | "..") {
                continue;
            }
            validate_name(name)?;
            if plan.len() + pending.len() >= ENTRY_LIMIT {
                return Err("sftp_too_many".into());
            }
            let listed_kind = stat.perm.map(|mode| mode & 0o170000);
            if listed_kind.is_some_and(|kind| !matches!(kind, 0 | 0o100000 | 0o040000)) {
                return Err("sftp_type".into());
            }
            pending.push((format!("{value}/{name}"), depth + 1, listed_kind));
        }
    }

    // Parents enter the plan before their children. Delete in reverse order
    // and recheck each path before mutation in case the tree changed.
    for (removed, (value, kind)) in plan.into_iter().rev().enumerate() {
        let result = (|| {
            if Instant::now() >= deadline {
                return Err("sftp_timeout".into());
            }
            let target = path(&value)?;
            let current = retry(terminal, cancel, || sftp.lstat(&target))?;
            let canonical = retry(terminal, cancel, || sftp.realpath(&target))?;
            if current.perm.unwrap_or(0) & 0o170000 != kind || remote_string(&canonical)? != value {
                return Err("sftp_delete_changed".into());
            }
            if kind == 0o040000 {
                retry(terminal, cancel, || sftp.rmdir(&target))
            } else {
                retry(terminal, cancel, || sftp.unlink(&target))
            }
        })();
        if let Err(error) = result {
            if error == "sftp_cancelled" && !terminal.is_closed() {
                return Err(error);
            }
            if removed > 0 || error == "sftp_timeout" {
                return Err("sftp_delete_partial".into());
            }
            return Err(error);
        }
    }
    Ok(())
}

pub fn rename_entry(terminal: &SshTerminal, value: &str, name: &str) -> Result<(), String> {
    validate_name(name)?;
    let (parent, old_name) = value.rsplit_once('/').ok_or("sftp_path")?;
    validate_name(old_name)?;
    if !value.starts_with('/') || old_name == name {
        return Err("sftp_path".into());
    }
    let source = path(value)?;
    let destination = path(&format!("{parent}/{name}"))?;
    let _gate = terminal.remote.gate.try_lock().map_err(|_| "sftp_busy")?;
    let subsystem = subsystem(terminal)?;
    let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
    let source_stat = retry(terminal, None, || sftp.lstat(&source))?;
    if !matches!(source_stat.perm.unwrap_or(0) & 0o170000, 0o100000 | 0o040000) {
        return Err("sftp_type".into());
    }
    match retry(terminal, None, || sftp.lstat(&destination)) {
        Ok(_) => return Err("sftp_rename_exists".into()),
        Err(error) if error == "sftp_missing" => {}
        Err(error) => return Err(error),
    }
    retry(terminal, None, || {
        sftp.rename(&source, &destination, Some(ssh2::RenameFlags::empty()))
    })
}

struct Planned {
    relative: PathBuf,
    directory: bool,
    size: u64,
    modified: Option<std::time::SystemTime>,
}
fn folder_plan(root: &Path, cancel: &AtomicBool) -> Result<(Vec<Planned>, u64, u32), String> {
    let meta = std::fs::symlink_metadata(root).map_err(|_| "sftp_local")?;
    if !meta.is_dir() || crate::local_files::is_link(&meta) {
        return Err("sftp_type".into());
    }
    let mut plan = vec![Planned {
        relative: PathBuf::new(),
        directory: true,
        size: 0,
        modified: None,
    }];
    let mut stack = vec![(PathBuf::new(), 0usize)];
    let (mut total, mut skipped, mut visited) = (0u64, 0u32, 0usize);
    while let Some((relative, depth)) = stack.pop() {
        if depth > 32 {
            return Err("sftp_too_many".into());
        }
        let local_directory = root.join(&relative);
        if !crate::local_files::safe_directory(&local_directory)
            || std::fs::canonicalize(&local_directory).map_err(|_| "sftp_local")? != local_directory
        {
            return Err("sftp_changed".into());
        }
        for entry in std::fs::read_dir(&local_directory).map_err(|_| "sftp_local")? {
            if cancel.load(Ordering::Acquire) {
                return Err("sftp_cancelled".into());
            }
            visited += 1;
            if visited > 10000 {
                return Err("sftp_too_many".into());
            }
            let entry = entry.map_err(|_| "sftp_local")?;
            let sub = relative.join(entry.file_name());
            path(&remote_string(&sub)?)?;
            let meta = std::fs::symlink_metadata(entry.path()).map_err(|_| "sftp_local")?;
            if crate::local_files::is_link(&meta) || (!meta.is_dir() && !meta.is_file()) {
                skipped += 1;
                continue;
            }
            if meta.is_dir() {
                stack.push((sub.clone(), depth + 1));
            } else {
                total = total.checked_add(meta.len()).ok_or("sftp_too_many")?;
            }
            plan.push(Planned {
                relative: sub,
                directory: meta.is_dir(),
                size: meta.len(),
                modified: meta.modified().ok(),
            });
        }
    }
    Ok((plan, total, skipped))
}
fn folder_transfer(
    terminal: &SshTerminal,
    task: &Transfer,
    destination: &Path,
    local: &Path,
    overwrite: bool,
    strict_path: bool,
) -> Result<(), String> {
    if !crate::local_files::safe_directory(local) {
        return Err("sftp_type".into());
    }
    let canonical = std::fs::canonicalize(local).map_err(|_| "sftp_local")?;
    if strict_path && canonical != local {
        return Err("sftp_changed".into());
    }
    let (plan, total, skipped) = folder_plan(&canonical, &task.cancel)?;
    {
        let mut p = task.status.lock().map_err(|_| "ssh_state")?;
        p.total = total;
        p.skipped_links = skipped;
    }
    for item in plan {
        wait_for_transfer(terminal, task)?;
        let remote = destination.join(&item.relative);
        {
            let subsystem = open_subsystem(terminal, &terminal.remote.subsystem, Some(&task.cancel))?;
            let sftp = subsystem.as_ref().ok_or("sftp_failed")?;
            // Every parent must remain a directory, never a symlink.
            let check = remote.parent();
            if let Some(parent) = check {
                for component in parent.ancestors() {
                    if component.as_os_str().is_empty() {
                        continue;
                    }
                    let stat = retry(terminal, Some(&task.cancel), || sftp.lstat(component))?;
                    if stat.perm.unwrap_or(0) & 0o170000 != 0o040000 {
                        return Err("sftp_type".into());
                    }
                }
            }
            if item.directory {
                match retry(terminal, Some(&task.cancel), || sftp.lstat(&remote)) {
                    Ok(stat) if stat.perm.unwrap_or(0) & 0o170000 == 0o040000 => {
                        if task.conflict_policy.is_some() && item.relative.as_os_str().is_empty()
                            && !ask_upload_conflict(terminal, task, &remote, true)?
                        {
                            task.status.lock().map_err(|_| "ssh_state")?.total = 0;
                            return Ok(());
                        }
                    }
                    Ok(_) => return Err("sftp_type".into()),
                    Err(e) if e == "sftp_missing" => {
                        retry(terminal, Some(&task.cancel), || sftp.mkdir(&remote, 0o700))?;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        if !item.directory {
            let source = crate::local_files::open_verified_file(&canonical.join(&item.relative))?;
            let meta = source.metadata().map_err(|_| "sftp_local")?;
            if meta.len() != item.size || meta.modified().ok() != item.modified {
                return Err("sftp_changed".into());
            }
            task.status.lock().map_err(|_| "ssh_state")?.name = remote_string(&item.relative)?;
            transfer(
                terminal,
                task,
                &remote,
                LocalTransfer::UploadFile(source),
                overwrite,
                true,
            )?;
        }
    }
    let status = task.status.lock().map_err(|_| "ssh_state")?;
    if status.bytes != status.total {
        return Err("sftp_changed".into());
    }
    Ok(())
}
pub fn start_folder(
    terminal: Arc<SshTerminal>,
    directory: String,
    local: PathBuf,
    overwrite: bool,
) -> Result<String, String> {
    start_folder_inner(terminal, directory, local, overwrite, false, None)
}

pub fn start_managed_folder(
    terminal: Arc<SshTerminal>,
    directory: String,
    local: PathBuf,
    overwrite: bool,
    strict_path: bool,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    start_folder_inner(terminal, directory, local, overwrite, strict_path, policy)
}

fn start_folder_inner(
    terminal: Arc<SshTerminal>,
    directory: String,
    local: PathBuf,
    overwrite: bool,
    strict_path: bool,
    policy: Option<UploadConflictPolicy>,
) -> Result<String, String> {
    let name = local
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("sftp_path")?;
    let remote = path(&directory)?.join(name);
    path(&remote_string(&remote)?)?;
    start_operation(terminal, name.into(), TransferDirection::Upload, policy, move |terminal, task| {
        folder_transfer(terminal, task, &remote, &local, overwrite, strict_path)
    })
}
#[cfg(test)]
mod folder_tests {
    #[test]
    fn plans_nested_files_and_empty_directories_without_reading_file_contents() {
        let root = std::env::temp_dir().join(format!("termix-folder-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("nested/empty")).unwrap();
        std::fs::write(root.join("nested/file.txt"), b"abc").unwrap();
        let (plan, total, skipped) = super::folder_plan(
            &std::fs::canonicalize(&root).unwrap(),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(total, 3);
        assert_eq!(skipped, 0);
        assert_eq!(plan.len(), 4);
        assert!(super::folder_plan(&root, &std::sync::atomic::AtomicBool::new(true)).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

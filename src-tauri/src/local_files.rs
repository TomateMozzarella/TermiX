use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const LIMIT: usize = 1000;

#[derive(Serialize)]
pub struct Entry {
    name: String,
    directory: bool,
    size: Option<u64>,
    token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    path: String,
    can_go_up: bool,
    truncated: bool,
    entries: Vec<Entry>,
}

pub struct Browser {
    root: PathBuf,
    current: PathBuf,
    entries: Vec<(String, PathBuf, bool)>,
}

pub(crate) fn safe_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && !is_link(&meta))
}

pub(crate) fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Also excludes junctions and other Windows reparse points.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

#[cfg(windows)]
pub fn open_verified_file(path: &Path) -> Result<fs::File, String> {
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    open_windows_file(path, FILE_SHARE_READ)
}

#[cfg(windows)]
pub fn open_editor_copy(path: &Path) -> Result<fs::File, String> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE};
    open_windows_file(path, FILE_SHARE_DELETE | FILE_SHARE_READ | FILE_SHARE_WRITE)
}

#[cfg(windows)]
fn open_windows_file(path: &Path, share: u32) -> Result<fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    // Open the selected file once. Validate the final name of that handle before transfer,
    // so changing a directory or replacing the file by a junction cannot redirect the upload.
    let path = windows_long_path(path)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&path)
        .map_err(|_| "sftp_local")?;
    let metadata = file.metadata().map_err(|_| "sftp_local")?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err("sftp_type".into());
    }
    verify_windows_path(&file, &path)?;
    Ok(file)
}

#[cfg(unix)]
pub fn open_verified_file(path: &Path) -> Result<fs::File, String> {
    use std::{
        ffi::CString,
        os::{fd::{AsRawFd, FromRawFd}, unix::ffi::OsStrExt},
        path::Component,
    };

    let mut components = path.components().peekable();
    if components.next() != Some(Component::RootDir) {
        return Err("sftp_local".into());
    }
    let mut parent = fs::File::open("/").map_err(|_| "sftp_local")?;
    while let Some(Component::Normal(name)) = components.next() {
        let name = CString::new(name.as_bytes()).map_err(|_| "sftp_local")?;
        let leaf = components.peek().is_none();
        let kind = if leaf { libc::O_NONBLOCK } else { libc::O_DIRECTORY };
        // Open relative to the already verified directory descriptor. Neither
        // a replaced ancestor nor a symlink can redirect this open.
        let fd = unsafe {
            libc::openat(parent.as_raw_fd(), name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | kind)
        };
        if fd < 0 {
            return Err("sftp_local".into());
        }
        let file = unsafe { fs::File::from_raw_fd(fd) };
        if leaf {
            return if file.metadata().map_err(|_| "sftp_local")?.is_file() {
                Ok(file)
            } else {
                Err("sftp_type".into())
            };
        }
        parent = file;
    }
    Err("sftp_local".into())
}
#[cfg(not(any(windows, unix)))]
pub fn open_verified_file(_path: &Path) -> Result<fs::File, String> {
    Err("sftp_local".into())
}

impl Browser {
    pub fn upload_file(&self, token: &str) -> Result<(String, fs::File), String> {
        let (_, path, _) = self
            .entries
            .iter()
            .find(|(id, _, directory)| id == token && !directory)
            .ok_or("sftp_local")?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("sftp_local")?;
        Ok((name.to_owned(), open_verified_file(path)?))
    }

    pub fn upload_folder(&self, token: &str) -> Result<PathBuf, String> {
        let (_, path, _) = self
            .entries
            .iter()
            .find(|(id, _, directory)| id == token && *directory)
            .ok_or("sftp_local")?;
        Ok(path.clone())
    }

    pub fn open(path: PathBuf) -> Result<(Self, Listing), String> {
        if !safe_directory(&path) {
            return Err("sftp_local".into());
        }
        let root = fs::canonicalize(path).map_err(|_| "sftp_local")?;
        let mut browser = Self {
            current: root.clone(),
            root,
            entries: Vec::new(),
        };
        let listing = browser.navigate(None, false, None)?;
        Ok((browser, listing))
    }

    pub fn current_directory(&self) -> Result<PathBuf, String> {
        if !safe_directory(&self.current)
            || fs::canonicalize(&self.current).map_err(|_| "sftp_local")? != self.current
        {
            return Err("sftp_local".into());
        }
        Ok(PathBuf::from(windows_display_path(&self.current)))
    }

    pub fn navigate(
        &mut self,
        token: Option<&str>,
        up: bool,
        typed_path: Option<&Path>,
    ) -> Result<Listing, String> {
        let typed_candidate;
        let candidate = if let Some(path) = typed_path {
            let display_root = PathBuf::from(windows_display_path(&self.root));
            let relative = path
                .strip_prefix(&display_root)
                .map_err(|_| "sftp_local_scope")?;
            if relative
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
            {
                return Err("sftp_local_scope".into());
            }
            typed_candidate = self.root.join(relative);
            &typed_candidate
        } else if let Some(token) = token {
            &self
                .entries
                .iter()
                .find(|(id, _, directory)| id == token && *directory)
                .ok_or("sftp_local")?
                .1
        } else if up && self.current != self.root {
            self.current.parent().ok_or("sftp_local")?
        } else {
            &self.current
        };
        let relative = candidate
            .strip_prefix(&self.root)
            .map_err(|_| "sftp_local")?;
        let mut current = self.root.clone();
        if !safe_directory(&current) {
            return Err("sftp_local".into());
        }
        for component in relative.components() {
            current.push(component);
            if !safe_directory(&current) {
                return Err("sftp_local".into());
            }
        }
        if fs::canonicalize(&current).map_err(|_| "sftp_local")? != current {
            return Err("sftp_local".into());
        }
        let mut entries = Vec::new();
        let mut tokens = Vec::new();
        let mut truncated = false;
        for (index, child) in fs::read_dir(&current)
            .map_err(|_| "sftp_local")?
            .enumerate()
        {
            if index == LIMIT {
                truncated = true;
                break;
            }
            let Ok(child) = child else { continue };
            let path = child.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_link(&meta) || !(meta.is_dir() || meta.is_file()) {
                continue;
            }
            let Some(name) = child.file_name().into_string().ok() else {
                continue;
            };
            let directory = meta.is_dir();
            let token = uuid::Uuid::new_v4().to_string();
            tokens.push((token.clone(), path, directory));
            entries.push(Entry {
                name,
                directory,
                size: (!directory).then(|| meta.len()),
                token,
            });
        }
        entries.sort_by(|a, b| {
            b.directory
                .cmp(&a.directory)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        let display_path = windows_display_path(&current);
        let can_go_up = current != self.root;
        self.current = current;
        self.entries = tokens;
        Ok(Listing {
            path: display_path,
            can_go_up,
            truncated,
            entries,
        })
    }
}

pub(crate) fn windows_display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
}

#[cfg(windows)]
fn windows_long_path(path: &Path) -> Result<PathBuf, String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let absolute = std::path::absolute(path).map_err(|_| "sftp_local")?;
    let input: Vec<u16> = absolute.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut output = vec![0u16; 32768];
    // Expand 8.3 aliases (including Windows runner temporary directories)
    // before opening. This expands names, without canonicalizing junction targets.
    // SAFETY: input is NUL-terminated and output is writable for its declared length.
    let length = unsafe {
        GetLongPathNameW(input.as_ptr(), output.as_mut_ptr(), output.len() as u32)
    } as usize;
    if length == 0 || length >= output.len() {
        return Ok(absolute);
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&output[..length])))
}

#[cfg(windows)]
fn same_windows_path(requested: &Path, actual: &Path) -> bool {
    if requested == actual {
        return true;
    }
    // Drive letters are case-insensitive even on volumes with
    // case-sensitive directories. Keep every other character exact.
    let (Some(requested), Some(actual)) = (requested.to_str(), actual.to_str()) else {
        return false;
    };
    let drive_path = |value: &str| {
        value.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && value.as_bytes().get(1) == Some(&b':')
    };
    let requested = requested.strip_prefix(r"\\?\").unwrap_or(requested);
    let actual = actual.strip_prefix(r"\\?\").unwrap_or(actual);
    drive_path(requested) && drive_path(actual)
        && requested.as_bytes()[0].eq_ignore_ascii_case(&actual.as_bytes()[0])
        && requested[1..] == actual[1..]
}

#[cfg(all(test, windows))]
#[test]
fn verified_windows_paths_allow_only_drive_letter_case_differences() {
    assert!(same_windows_path(Path::new(r"c:\Files\upload.txt"), Path::new(r"\\?\C:\Files\upload.txt")));
    assert!(!same_windows_path(Path::new(r"c:\files\upload.txt"), Path::new(r"\\?\C:\Files\upload.txt")));
    assert!(!same_windows_path(Path::new(r"d:\Files\upload.txt"), Path::new(r"\\?\C:\Files\upload.txt")));
}

#[cfg(windows)]
fn verify_windows_path(file: &fs::File, path: &Path) -> Result<(), String> {
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut target = vec![0u16; 32768];
    // SAFETY: The owned file handle is open and target is writable for the supplied length.
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle().cast(),
            target.as_mut_ptr(),
            target.len() as u32,
            0,
        )
    } as usize;
    if length == 0 || length >= target.len() {
        return Err("sftp_local".into());
    }
    let final_path = PathBuf::from(std::ffi::OsString::from_wide(&target[..length]));
    // Native file pickers return ordinary DOS or UNC paths, whereas the
    // handle API returns a verbatim path. Compare lexical forms only; a
    // filesystem canonicalize here would follow a replaced junction.
    let requested = std::path::absolute(path).map_err(|_| "sftp_local")?;
    let actual = final_path.to_str().ok_or("sftp_local")?;
    let plain = if let Some(unc) = actual.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(dos) = actual.strip_prefix(r"\\?\") {
        PathBuf::from(dos)
    } else {
        final_path.clone()
    };
    if !same_windows_path(&requested, &final_path) && !same_windows_path(&requested, &plain) {
        #[cfg(test)]
        eprintln!("Verified path mismatch: requested={requested:?}, handle={final_path:?}");
        return Err("sftp_local".into());
    }
    Ok(())
}

pub fn open_download_part(path: &Path) -> Result<fs::File, String> {
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    // Opening an existing part never truncates it. The caller must validate its contents.
    let file = match options.create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if !fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file() && !is_link(&meta)) {
                return Err("sftp_type".into());
            }
            options
                .create_new(false)
                .open(path)
                .map_err(|_| "sftp_local")?
        }
        Err(_) => return Err("sftp_local".into()),
    };
    let metadata = file.metadata().map_err(|_| "sftp_local")?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err("sftp_type".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        verify_windows_path(&file, path)?;
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: the file handle is open and the output buffer has the required size.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle().cast(), info.as_mut_ptr()) }
            == 0
            || unsafe { info.assume_init() }.nNumberOfLinks != 1
        {
            return Err("sftp_type".into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() != 1 || fs::canonicalize(path).map_err(|_| "sftp_local")? != path {
            return Err("sftp_type".into());
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_paths_keep_navigation_inside_the_selected_folder() {
        let root = std::env::temp_dir().join(format!("termix-local-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("docs")).unwrap();
        let (mut browser, listing) = Browser::open(root.clone()).unwrap();
        let display_root = PathBuf::from(listing.path);
        let docs = browser
            .navigate(None, false, Some(&display_root.join("docs")))
            .unwrap();
        assert!(docs.can_go_up);
        let current = browser.current_directory().unwrap();
        assert_eq!(current, display_root.join("docs"));
        assert!(browser
            .navigate(None, false, Some(&display_root.join("..")))
            .is_err());
        assert!(browser
            .navigate(None, false, display_root.parent())
            .is_err());
        assert_eq!(browser.current_directory().unwrap(), current);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, unix))]
mod unix_path_tests {
    #[test]
    fn refuses_symlinks_in_any_path_component() {
        use super::{fs, open_verified_file};
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().canonicalize().unwrap()
            .join(format!("termix-upload-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("actual")).unwrap();
        fs::write(root.join("actual/file.txt"), b"fixture").unwrap();
        symlink(root.join("actual"), root.join("alias")).unwrap();
        symlink(root.join("actual/file.txt"), root.join("alias.txt")).unwrap();
        assert!(open_verified_file(&root.join("actual/file.txt")).is_ok());
        assert!(open_verified_file(&root.join("alias/file.txt")).is_err());
        assert!(open_verified_file(&root.join("alias.txt")).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}

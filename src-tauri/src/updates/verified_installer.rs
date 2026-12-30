use crate::update_provenance::{self, VERIFIER, VERIFIER_HASH};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_SHARE_READ: u32 = 1;
const PREFIX: &str = "termix-update-";

pub(super) fn verifier_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.join(VERIFIER);
    path.is_file().then_some(path)
}

fn read_locked(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
}

fn sha256(mut file: &File) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

pub(super) struct VerifiedInstaller {
    // Drop the read handle before the temporary path is deleted on Windows.
    _lock: File,
    path: tempfile::TempPath,
    pub(super) version: String,
}

impl VerifiedInstaller {
    pub(super) fn prepare(
        directory: &Path, verifier: &Path, version: String, commit: &str, installer: &[u8], proof: &[u8],
    ) -> Result<Self, &'static str> {
        let verifier_lock = read_locked(verifier).map_err(|_| "update_provenance")?;
        if sha256(&verifier_lock).map_err(|_| "update_provenance")? != VERIFIER_HASH
            || !update_provenance::valid_commit(commit)
        {
            return Err("update_provenance");
        }
        fs::create_dir_all(directory).map_err(|_| "update_storage")?;
        remove_old_installers(directory);
        let mut stage = tempfile::Builder::new().prefix(PREFIX).suffix(".exe")
            .rand_bytes(16).tempfile_in(directory).map_err(|_| "update_storage")?;
        stage.write_all(installer).map_err(|_| "update_storage")?;
        stage.flush().map_err(|_| "update_storage")?;
        let path = stage.into_temp_path();
        let lock = read_locked(&path).map_err(|_| "update_storage")?;
        let hash = sha256(&lock).map_err(|_| "update_storage")?;
        let scratch = tempfile::tempdir().map_err(|_| "update_storage")?;
        let bundle = scratch.path().join(update_provenance::PROOF);
        fs::write(&bundle, proof).map_err(|_| "update_storage")?;
        let output = tempfile::tempfile().map_err(|_| "update_storage")?;
        let mut command = update_provenance::verify_command(verifier, &path, &bundle, commit);
        command.env_clear();
        for key in ["SystemRoot", "WINDIR", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let mut child = command
            .creation_flags(CREATE_NO_WINDOW)
            .current_dir(scratch.path())
            .env("USERPROFILE", scratch.path())
            .env("LOCALAPPDATA", scratch.path())
            .env("TEMP", scratch.path())
            .env("TMP", scratch.path())
            .env("GH_CONFIG_DIR", scratch.path())
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::from(output.try_clone().map_err(|_| "update_storage")?))
            .spawn().map_err(|_| "update_provenance")?;
        let deadline = Instant::now() + Duration::from_secs(60);
        let accepted = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
            }
        };
        use std::io::{Seek, SeekFrom};
        let mut output = output;
        output.seek(SeekFrom::Start(0)).map_err(|_| "update_storage")?;
        let mut result = Vec::new();
        output.take(1024 * 1024).read_to_end(&mut result).map_err(|_| "update_storage")?;
        if !accepted || !update_provenance::matches_verified_subject(&result, &version, &hash) {
            return Err("update_provenance");
        }
        Ok(Self { _lock: lock, path, version })
    }

    pub(super) fn launch(self) -> Result<(), &'static str> {
        let Self { _lock, path, .. } = self;
        Command::new(&*path)
            .args(["/S", "/UPDATE", "/R"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .spawn().map_err(|_| "update_install_failed")?;
        // The installer can outlive TermiX. Leave it at this path for NSIS and
        // remove stale candidates during a later update attempt.
        let _ = path.keep();
        Ok(())
    }
}

fn remove_old_installers(directory: &Path) {
    let Ok(files) = fs::read_dir(directory) else { return };
    for file in files.flatten() {
        let name = file.file_name();
        let Some(name) = name.to_str() else { continue };
        let generated = name.strip_prefix(PREFIX).and_then(|part| part.strip_suffix(".exe"))
            .is_some_and(|id| id.len() == 16 && id.bytes().all(|b| b.is_ascii_alphanumeric()));
        if generated && file.file_type().is_ok_and(|kind| kind.is_file())
            && file.metadata().and_then(|meta| meta.modified()).ok()
                .and_then(|time| time.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(86400))
        {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attested_release_can_launch_only_after_verification() {
        let Ok(installer) = std::env::var("TERMIX_ATTESTED_TEST_EXE") else { return };
        let directory = tempfile::tempdir().unwrap();
        let cli = std::env::var("TERMIX_ATTESTED_TEST_CLI").unwrap();
        let version = std::env::var("TERMIX_ATTESTED_TEST_VERSION").unwrap();
        let commit = std::env::var("TERMIX_ATTESTED_TEST_COMMIT").unwrap();
        let proof = fs::read(std::env::var("TERMIX_ATTESTED_TEST_PROOF").unwrap()).unwrap();
        let bytes = fs::read(installer).unwrap();
        let prepare = |version: &str, bytes: &[u8], proof: &[u8]| {
            VerifiedInstaller::prepare(directory.path(), Path::new(&cli), version.into(), &commit, bytes, proof)
        };
        assert_eq!(prepare("999.0.0", &bytes, &proof).err(), Some("update_provenance"));
        let mut edited = bytes.clone();
        edited[0] ^= 1;
        assert_eq!(prepare(&version, &edited, &proof).err(), Some("update_provenance"));
        assert_eq!(prepare(&version, &bytes, b"{}").err(), Some("update_provenance"));
        prepare(&version, &bytes, &proof).unwrap().launch().unwrap();
        // NSIS can outlive this test process.
        let _ = directory.keep();
    }
}

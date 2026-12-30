use crate::error::AppError;
use reqwest::{Client, Url};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, State};
#[cfg(any(windows, test))]
use crate::update_provenance;
#[cfg(windows)]
mod verified_installer;

const REPO: &str = "TomateMozzarella/TermiX";
const LATEST: &str = "https://api.github.com/repos/TomateMozzarella/TermiX/releases/latest";
#[cfg(windows)]
const PUBLIC_KEY: Option<&str> = option_env!("TERMIX_UPDATER_PUBLIC_KEY");
const MAX_METADATA: usize = 1024 * 1024;
#[cfg(windows)]
const MAX_INSTALLER: usize = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    target_commitish: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
}

#[derive(Serialize)]
pub struct ReleaseInfo {
    version: String,
    notes: String,
    installable: bool,
}

#[derive(Clone, Serialize)]
pub struct DownloadStatus {
    state: String,
    version: String,
    bytes: u64,
    total: Option<u64>,
}

#[derive(Default)]
pub struct Updates(Mutex<Download>);

#[derive(Default)]
struct Download {
    status: Option<DownloadStatus>,
    #[cfg(windows)]
    ready: Option<ReadyUpdate>,
    #[cfg(windows)]
    cancel: Option<std::sync::Arc<tokio::sync::Notify>>,
}

#[cfg(windows)]
enum ReadyUpdate {
    Provenance(verified_installer::VerifiedInstaller),
    Signed(tauri_plugin_updater::Update, std::fs::File),
}

#[cfg(windows)]
impl ReadyUpdate {
    fn version(&self) -> &str {
        match self {
            Self::Provenance(installer) => &installer.version,
            Self::Signed(update, _) => &update.version,
        }
    }

    fn install(self) -> Result<(), &'static str> {
        match self {
            Self::Provenance(installer) => installer.launch(),
            Self::Signed(update, file) => {
                use std::io::Read;
                let mut bytes = Vec::new();
                file.take(MAX_INSTALLER as u64 + 1).read_to_end(&mut bytes).map_err(|_| "update_storage")?;
                if bytes.len() > MAX_INSTALLER {
                    return Err("update_too_large");
                }
                update.install(&bytes).map_err(|_| "update_install_failed")
            }
        }
    }
}

impl GitHubRelease {
    fn has_asset(&self, name: &str) -> bool {
        self.assets.iter().any(|asset| asset.name == name)
    }

    #[cfg(any(windows, test))]
    fn attested_commit(&self, version: &str) -> Option<&str> {
        (update_provenance::valid_commit(&self.target_commitish)
            && self.has_asset(update_provenance::PROOF)
            && self.has_asset(&update_provenance::installer_name(version)))
            .then_some(self.target_commitish.as_str())
    }
}

fn release_info(release: &GitHubRelease, current: &Version, signed: bool, attested: bool) -> Option<ReleaseInfo> {
    let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
    if release.draft || release.prerelease || !version.pre.is_empty() || !version.build.is_empty()
        || version <= *current
    {
        return None;
    }
    let version = version.to_string();
    #[cfg(any(windows, test))]
    let installable = if release.has_asset(update_provenance::PROOF) {
        attested && release.attested_commit(&version).is_some()
    } else {
        signed && release.has_asset("latest.json")
    };
    #[cfg(not(any(windows, test)))]
    let installable = {
        let _ = (&release.target_commitish, attested);
        signed && release.has_asset("latest.json")
    };
    Some(ReleaseInfo {
        version,
        notes: release.body.as_deref().unwrap_or_default().chars().take(24_000).collect(),
        installable,
    })
}

fn github_asset_url(url: &Url) -> bool {
    url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
        && url.port().is_none() && matches!(url.host_str(),
            Some("github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com"))
}

fn client(timeout: Duration) -> Result<Client, &'static str> {
    Client::builder()
        .user_agent("TermiX update checker")
        .https_only(true)
        .connect_timeout(Duration::from_secs(8))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 4 && github_asset_url(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("unrecognized update redirect")
            }
        }))
        .build().map_err(|_| "update_network")
}

async fn get_bytes(
    client: &Client,
    url: &str,
    limit: usize,
    report: impl Fn(u64, Option<u64>),
) -> Result<Vec<u8>, &'static str> {
    let mut response = client.get(url).send().await.map_err(|_| "update_network")?
        .error_for_status().map_err(|_| "update_network")?;
    let total = response.content_length();
    if total.is_some_and(|size| size > limit as u64) {
        return Err("update_too_large");
    }
    let mut bytes = Vec::new();
    report(0, total);
    while let Some(chunk) = response.chunk().await.map_err(|_| "update_network")? {
        if chunk.len() > limit - bytes.len() {
            return Err("update_too_large");
        }
        bytes.extend_from_slice(&chunk);
        report(bytes.len() as u64, total);
    }
    Ok(bytes)
}

fn installed_exe() -> bool {
    #[cfg(windows)]
    {
        std::env::current_exe().ok().is_some_and(|exe|
                crate::app_data::portable_root(&exe).is_none() &&
                exe.parent().is_some_and(|dir|
                    dir.join("termix-nsis.install").is_file() && dir.join("uninstall.exe").is_file()))
    }
    #[cfg(not(windows))]
    false
}

async fn latest() -> Result<GitHubRelease, &'static str> {
    let bytes = get_bytes(&client(Duration::from_secs(12))?, LATEST, MAX_METADATA, |_, _| {}).await?;
    serde_json::from_slice(&bytes).map_err(|_| "update_metadata")
}

fn update_paths() -> (bool, bool) {
    #[cfg(windows)]
    {
        let installed = installed_exe();
        (installed && PUBLIC_KEY.is_some_and(|key| !key.trim().is_empty()),
            installed && verified_installer::verifier_path().is_some())
    }
    #[cfg(not(windows))]
    (false, false)
}

pub async fn update_check(app: AppHandle) -> Result<Option<ReleaseInfo>, AppError> {
    let release = latest().await?;
    let (signed, attested) = update_paths();
    Ok(release_info(&release, &app.package_info().version, signed, attested))
}

pub fn update_progress(state: State<'_, Updates>) -> Result<Option<DownloadStatus>, AppError> {
    Ok(state.0.lock().map_err(|_| "update_unavailable")?.status.clone())
}

#[cfg(windows)]
async fn download(
    app: &AppHandle, state: &Updates, version: &str,
) -> Result<ReadyUpdate, &'static str> {
    use tauri_plugin_updater::UpdaterExt;
    let latest = latest().await?;
    let (signed, attested) = update_paths();
    let release = release_info(&latest, &app.package_info().version, signed, attested)
        .filter(|release| release.installable && release.version == version)
        .ok_or("update_unavailable")?;
    let prefix = format!("https://github.com/{REPO}/releases/download/v{}/", release.version);
    let client = client(Duration::from_secs(180))?;
    let report = |bytes, total| {
        if let Ok(mut download) = state.0.lock() {
            if let Some(status) = &mut download.status {
                status.bytes = bytes;
                status.total = total;
            }
        }
    };
    if let Some(commit) = latest.attested_commit(version) {
        let verifier = verified_installer::verifier_path().ok_or("update_unavailable")?;
        let directory = crate::app_data::directory(app).map_err(|_| "update_storage")?.join("update-installers");
        let proof = get_bytes(&client, &format!("{prefix}{}", update_provenance::PROOF), MAX_METADATA, |_, _| {}).await?;
        let name = update_provenance::installer_name(version);
        let bytes = get_bytes(&client, &format!("{prefix}{name}"), MAX_INSTALLER, report).await?;
        let (version, commit) = (version.to_owned(), commit.to_owned());
        return tauri::async_runtime::spawn_blocking(move || {
            verified_installer::VerifiedInstaller::prepare(&directory, &verifier, version, &commit, &bytes, &proof)
                .map(ReadyUpdate::Provenance)
        }).await.map_err(|_| "update_provenance")?;
    }
    let manifest = get_bytes(&client, &format!("{prefix}latest.json"), MAX_METADATA, |_, _| {}).await?;
    let manifest = serde_json::from_slice(&manifest).map_err(|_| "update_metadata")?;
    let update = app.updater_builder()
        .pubkey(PUBLIC_KEY.ok_or("update_unavailable")?)
        .target("windows-x86_64-nsis")
        .restart_after_install(true)
        .build().map_err(|_| "update_unavailable")?
        .restore_update(manifest).map_err(|_| "update_metadata")?
        .ok_or("update_unavailable")?;
    if update.version != release.version || !installer_url(&update.download_url, version) {
        return Err("update_metadata");
    }
    let bytes = get_bytes(&client, update.download_url.as_str(), MAX_INSTALLER, report).await?;
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::{Seek, Write};
        update.verify(&bytes).map_err(|_| "update_signature")?;
        // Keep only an automatically deleted file handle between download and install.
        let mut file = tempfile::tempfile().map_err(|_| "update_storage")?;
        file.write_all(&bytes).map_err(|_| "update_storage")?;
        file.rewind().map_err(|_| "update_storage")?;
        Ok(ReadyUpdate::Signed(update, file))
    })
    .await
    .map_err(|_| "update_storage")?
}

#[cfg(any(windows, test))]
fn installer_url(url: &Url, version: &str) -> bool {
    let base = format!("/{REPO}/releases/download/v{version}/");
    github_asset_url(url) && url.host_str() == Some("github.com")
        && url.query().is_none() && url.fragment().is_none()
        && url.path().strip_prefix(&base).is_some_and(|name|
            name.ends_with("_x64-setup.exe") && name.contains(&format!("_{version}_"))
            && name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')))
}

pub async fn update_download(app: AppHandle, state: State<'_, Updates>, version: String) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        if !installed_exe() { return Err("update_unavailable".into()); }
        let cancel = std::sync::Arc::new(tokio::sync::Notify::new());
        {
            let mut work = state.0.lock().map_err(|_| "update_unavailable")?;
            if work.cancel.is_some() || work.status.as_ref().is_some_and(|status| status.state == "installing") {
                return Err("update_busy".into());
            }
            work.ready = None;
            work.cancel = Some(cancel.clone());
            work.status = Some(DownloadStatus {
                state: "downloading".into(), version: version.clone(), bytes: 0, total: None,
            });
        }
        let result = tokio::select! {
            result = download(&app, &state, &version) => result,
            _ = cancel.notified() => Err("update_cancelled"),
        };
        let mut work = state.0.lock().map_err(|_| "update_unavailable")?;
        work.cancel = None;
        match result {
            Ok(verified) => {
                work.ready = Some(verified);
                if let Some(status) = &mut work.status { status.state = "ready".into(); }
                Ok(())
            }
            Err(error) => {
                work.status = None;
                Err(error.into())
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, state, version);
        Err("update_unavailable".into())
    }
}

pub fn update_cancel(state: State<'_, Updates>) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        let mut work = state.0.lock().map_err(|_| "update_unavailable")?;
        if let Some(cancel) = &work.cancel {
            cancel.notify_one();
        } else if work.ready.take().is_some() {
            work.status = None;
        }
    }
    #[cfg(not(windows))]
    let _ = state;
    Ok(())
}

#[cfg(windows)]
pub fn show_update_notification(app_id: &str, title: &str, body: &str) -> windows::core::Result<bool> {
    use windows::{
        core::HSTRING,
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    };
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?;
    if notifier.Setting()? != NotificationSetting::Enabled {
        return Ok(false);
    }
    let xml = XmlDocument::new()?;
    // Both strings are built from fixed translations and a validated stable version.
    xml.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{title}</text><text>{body}</text></binding></visual></toast>"
    )))?;
    notifier.Show(&ToastNotification::CreateToastNotification(&xml)?)?;
    Ok(true)
}

pub async fn update_install(
    state: State<'_, Updates>, ssh: State<'_, crate::ssh::SshManager>,
    tunnels: State<'_, crate::tunnels::Tunnels>, version: String,
) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        if !installed_exe() { return Err("update_unavailable".into()); }
        if ssh.has_file_operations() || tunnels.has_running() {
            return Err("update_workspace_busy".into());
        }
        let update = {
            let mut work = state.0.lock().map_err(|_| "update_unavailable")?;
            if work.ready.as_ref().is_none_or(|update| update.version() != version) {
                return Err("update_unavailable".into());
            }
            if let Some(status) = &mut work.status {
                status.state = "installing".into();
            }
            work.ready.take().ok_or("update_unavailable")?
        };
        let result = tauri::async_runtime::spawn_blocking(move || update.install()).await;
        state.0.lock().map_err(|_| "update_unavailable")?.status = None;
        result.map_err(|_| "update_install_failed")?.map_err(AppError::from)
    }
    #[cfg(not(windows))]
    {
        let _ = (state, ssh, tunnels, version);
        Err("update_unavailable".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_stable_release_with_an_update_manifest_offers_installation() {
        let current = Version::new(0, 15, 0);
        let release = |tag: &str, draft, prerelease, assets: &[&str]| GitHubRelease {
            tag_name: tag.into(), draft, prerelease, body: Some("Notes".into()),
            target_commitish: "a".repeat(40),
            assets: assets.iter().map(|name| GitHubAsset { name: (*name).into() }).collect(),
        };
        let signed = ["latest.json"];
        assert!(release_info(&release("v0.15.0", false, false, &signed), &current, true, false).is_none());
        assert!(release_info(&release("v0.15.1", true, false, &signed), &current, true, false).is_none());
        assert!(release_info(&release("v0.15.1-rc.1", false, true, &signed), &current, true, false).is_none());
        assert!(!release_info(&release("v0.15.1", false, false, &[]), &current, true, true).unwrap().installable);
        assert!(!release_info(&release("v0.15.1", false, false, &signed), &current, false, true).unwrap().installable);
        assert!(release_info(&release("v0.15.1", false, false, &signed), &current, true, false).unwrap().installable);
        let assets = [update_provenance::PROOF, "TermiX_0.16.1_x64-setup.exe", "latest.json"];
        let mut attested = release("v0.16.1", false, false, &assets);
        assert!(release_info(&attested, &current, false, true).unwrap().installable);
        assert!(!release_info(&attested, &current, true, false).unwrap().installable);
        attested.target_commitish = "main".into();
        assert!(!release_info(&attested, &current, true, true).unwrap().installable);
    }

    #[test]
    fn only_the_project_exe_for_the_announced_version_is_accepted() {
        let base = format!("https://github.com/{REPO}/releases/download/v0.15.1");
        let url = |suffix: &str| Url::parse(&format!("{base}/{suffix}")).unwrap();
        assert!(installer_url(&url("TermiX_0.15.1_x64-setup.exe"), "0.15.1"));
        assert!(!installer_url(&url("TermiX_0.15.0_x64-setup.exe"), "0.15.1"));
        assert!(!installer_url(&url("TermiX_0.15.1_x64.msi"), "0.15.1"));
        assert!(!installer_url(&url("TermiX_0.15.1_x64-setup.exe?token=abc"), "0.15.1"));
        assert!(!github_asset_url(&Url::parse("https://github.com.example.com/a").unwrap()));
    }
}

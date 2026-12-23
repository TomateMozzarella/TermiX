use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tab {
    pub session_id: Option<String>,
    pub profile: Option<String>,
    pub pinned: bool,
    pub color: Option<String>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workspace {
    pub schema_version: u8,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub sidebar_width: u16,
    pub files_width: u16,
    pub vertical_split: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_layout: Option<SplitLayout>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SplitLayout {
    pub tabs: Vec<usize>,
    pub column: u8,
    #[serde(default)]
    pub column_second: u8,
    pub row: u8,
}
fn validate(w: &Workspace) -> Result<(), String> {
    if w.schema_version != 1
        || w.tabs.len() > 16
        || w.active > 15
        || !(230..=1200).contains(&w.sidebar_width)
        || !(280..=1600).contains(&w.files_width)
    {
        return Err("workspace_invalid".into());
    }
    if let Some(layout) = &w.split_layout {
        let valid_size = |size| size == 0 || (20..=75).contains(&size);
        let mut seen = std::collections::HashSet::new();
        if layout.tabs.len() > 6 || !valid_size(layout.column) || !valid_size(layout.row)
            || (layout.column_second != 0 && !(35..=85).contains(&layout.column_second))
            || layout.tabs.iter().any(|index| *index >= w.tabs.len() || !seen.insert(index))
        {
            return Err("workspace_invalid".into());
        }
    }
    for tab in &w.tabs {
        if tab.session_id.is_some() == tab.profile.is_some() {
            return Err("workspace_invalid".into());
        }
        if let Some(id) = &tab.session_id {
            if id.is_empty() || id.len() > 128 || id.chars().any(|c| c.is_control()) {
                return Err("workspace_invalid".into());
            }
        }
        if let Some(profile) = &tab.profile {
            if !crate::terminal::profiles().iter().any(|p| p.id == profile) {
                return Err("invalid_profile".into());
            }
        }
        if let Some(color) = &tab.color {
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].chars().all(|c| c.is_ascii_hexdigit())
            {
                return Err("workspace_invalid".into());
            }
        }
    }
    Ok(())
}
pub fn read(path: &Path) -> Result<Option<Workspace>, String> {
    match crate::atomic::read_bounded(path, 16384) {
        Ok(bytes) if bytes.len() <= 16384 => {
            let value = serde_json::from_slice(&bytes).map_err(|_| "workspace_invalid")?;
            validate(&value)?;
            Ok(Some(value))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Err("workspace_invalid".into()),
    }
}
#[cfg(test)]
pub fn save(path: &Path, value: Workspace) -> Result<(), String> {
    save_checked(path, value, read(path)?.as_ref())
}

pub fn save_checked(path: &Path, value: Workspace, expected: Option<&Workspace>) -> Result<(), String> {
    validate(&value)?;
    let _lock = crate::atomic::lock_store(path).map_err(|_| "workspace_save_failed")?;
    if read(path)?.as_ref() != expected { return Err("workspace_changed".into()); }
    let bytes = serde_json::to_vec(&value).map_err(|_| "workspace_invalid")?;
    crate::atomic::write(path, &bytes).map_err(|_| "workspace_save_failed".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_rejects_invalid_write_without_changing_previous_layout() {
        let dir = std::env::temp_dir().join(format!("termix-workspace-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("workspace.json");
        assert!(read(&path).unwrap().is_none());
        let mut value = Workspace {
            schema_version: 1,
            tabs: vec![Tab {
                session_id: Some("server-ref".into()),
                profile: None,
                pinned: true,
                color: Some("#71c9bd".into()),
            }],
            active: 0,
            sidebar_width: 350,
            files_width: 400,
            vertical_split: true,
            split_layout: None,
        };
        save(&path, value.clone()).unwrap();
        let before = fs::read(&path).unwrap();
        let loaded = read(&path).unwrap().unwrap();
        assert_eq!(loaded.tabs[0].session_id.as_deref(), Some("server-ref"));
        assert_eq!(loaded.sidebar_width, 350);
        let mut newer = loaded.clone();
        newer.sidebar_width = 400;
        save_checked(&path, newer, Some(&loaded)).unwrap();
        assert_eq!(save_checked(&path, loaded.clone(), Some(&loaded)).unwrap_err(), "workspace_changed");
        save_checked(&path, loaded, read(&path).unwrap().as_ref()).unwrap();
        let guard = crate::atomic::lock_store(&path).unwrap();
        value.sidebar_width = 450;
        assert!(save(&path, value.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        drop(guard);
        value.sidebar_width = 0;
        assert!(save(&path, value).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn workspace_only_accepts_bounded_references_and_profiles() {
        let mut value = Workspace {
            schema_version: 1,
            tabs: vec![Tab {
                session_id: None,
                profile: Some(crate::terminal::profiles()[0].id.into()),
                pinned: false,
                color: None,
            }],
            active: 0,
            sidebar_width: 310,
            files_width: 390,
            vertical_split: false,
            split_layout: None,
        };
        assert!(validate(&value).is_ok());
        value.tabs[0].profile = Some("powershell -Command secret".into());
        assert!(validate(&value).is_err());
        value.tabs.clear();
        value.tabs.resize(
            17,
            Tab {
                session_id: Some("id".into()),
                profile: None,
                pinned: false,
                color: None,
            },
        );
        assert!(validate(&value).is_err());
        assert!(serde_json::from_str::<Workspace>(r#"{"schemaVersion":1,"tabs":[],"active":0,"sidebarWidth":310,"filesWidth":390,"verticalSplit":false,"password":"reject"}"#).is_err());
    }
}

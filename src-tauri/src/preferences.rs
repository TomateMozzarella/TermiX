use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub schema_version: u8,
    pub setup_complete: bool,
    pub default_shell: String,
    pub font_size: u16,
    #[serde(default)]
    pub setup_version: u8,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_editor")]
    pub editor: String,
    #[serde(default)]
    pub editor_path: String,
    #[serde(default = "default_editor")]
    pub editor_open_mode: String,
    #[serde(default = "default_editor_hide_after_save")]
    pub editor_hide_after_save: bool,
    #[serde(default = "default_sftp_layout")]
    pub sftp_layout: String,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: u16,
    #[serde(default = "default_sftp_side")]
    pub sftp_side: String,
    #[serde(default = "default_sftp_start")]
    pub sftp_start: String,
    #[serde(default = "default_sftp_open_on_connect")]
    pub sftp_open_on_connect: bool,
    #[serde(default = "default_sftp_script_buttons")]
    pub sftp_script_buttons: bool,
    #[serde(default)]
    pub sftp_follow_terminal: bool,
    #[serde(default = "default_terminal_palette")]
    pub terminal_palette: String,
    #[serde(default = "default_reminders")]
    pub external_file_reminders: bool,
    #[serde(default = "default_release_notifications")]
    pub release_notifications: bool,
    #[serde(default)]
    pub desktop_update_notifications: bool,
}

fn default_release_notifications() -> bool {
    true
}

fn default_editor_hide_after_save() -> bool {
    true
}
fn default_sftp_open_on_connect() -> bool {
    true
}
fn default_sftp_script_buttons() -> bool {
    true
}
fn default_reminders() -> bool {
    true
}
fn default_sftp_layout() -> String {
    "shared".into()
}
fn default_sftp_side() -> String {
    "left".into()
}
fn default_sftp_start() -> String {
    ".".into()
}
fn default_terminal_palette() -> String {
    "auto".into()
}
fn default_language() -> String {
    "en".into()
}
fn default_theme() -> String {
    "system".into()
}
fn default_accent() -> String {
    "#71c9bd".into()
}
fn default_editor() -> String {
    "integrated".into()
}
fn default_ui_scale() -> u16 {
    100
}

pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn read(&self) -> Result<Option<Preferences>, String> {
        match crate::atomic::read_bounded(&self.path, 131_072) {
            Ok(bytes) => {
                let mut value = serde_json::from_slice::<Preferences>(&bytes)
                    .map_err(|_| "preferences_invalid")?;
                if value.schema_version == 1 {
                    value.schema_version = 2;
                }
                validate(&value, false)?;
                Ok(Some(value))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("preferences_read_failed".into()),
        }
    }

    #[cfg(test)]
    pub fn save(&self, value: Preferences) -> Result<Preferences, String> {
        self.save_checked(value, self.read()?.as_ref())
    }

    pub fn save_checked(&self, value: Preferences, expected: Option<&Preferences>) -> Result<Preferences, String> {
        validate(&value, true)?;
        let _lock = crate::atomic::lock_store(&self.path).map_err(|_| "preferences_save_failed")?;
        if self.read()?.as_ref() != expected {
            return Err("preferences_changed".into());
        }
        let bytes = serde_json::to_vec_pretty(&value).map_err(|_| "preferences_save_failed")?;
        crate::atomic::write(&self.path, &bytes).map_err(|_| "preferences_save_failed")?;
        Ok(value)
    }
}

fn validate(value: &Preferences, check_file: bool) -> Result<(), String> {
    if value.schema_version != 2 || value.setup_version > 2 {
        return Err("preferences_version".into());
    }
    if !crate::terminal::profiles()
        .iter()
        .any(|p| p.id == value.default_shell)
    {
        return Err("invalid_profile".into());
    }
    if !(11..=22).contains(&value.font_size) {
        return Err("invalid_font".into());
    }
    if !(100..=150).contains(&value.ui_scale) {
        return Err("invalid_ui_scale".into());
    }
    if !["left", "right"].contains(&value.sftp_side.as_str())
        || !["auto", "dark", "light"].contains(&value.terminal_palette.as_str())
        || crate::sftp::path(&value.sftp_start).is_err()
    {
        return Err("preferences_invalid".into());
    }
    if !["en", "de"].contains(&value.language.as_str())
        || !["system", "dark", "light"].contains(&value.theme.as_str())
    {
        return Err("preferences_invalid".into());
    }
    if value.accent.len() != 7
        || !value.accent.starts_with('#')
        || !value.accent[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err("invalid_accent".into());
    }
    if !["integrated", "notepad++", "vscode", "custom"].contains(&value.editor.as_str())
        || value.editor_path.len() > 4096
        || value.editor_path.chars().any(|c| c.is_control())
    {
        return Err("invalid_editor".into());
    }
    if !["integrated", "external"].contains(&value.editor_open_mode.as_str())
        || !["shared", "panel"].contains(&value.sftp_layout.as_str())
        || (value.editor_open_mode == "external"
            && (value.editor == "integrated" || value.editor_path.is_empty()))
    {
        return Err("invalid_editor".into());
    }
    if value.editor == "custom" && !PathBuf::from(&value.editor_path).is_absolute() {
        return Err("invalid_editor".into());
    }
    if value.editor != "integrated" && !value.editor_path.is_empty() {
        crate::editors::validate_path(&value.editor_path, check_file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value() -> Preferences {
        Preferences {
            schema_version: 2,
            setup_complete: true,
            default_shell: crate::terminal::profiles()[0].id.into(),
            font_size: 15,
            setup_version: 2,
            language: default_language(),
            theme: default_theme(),
            accent: default_accent(),
            editor: default_editor(),
            editor_path: String::new(),
            editor_open_mode: default_editor(),
            editor_hide_after_save: true,
            sftp_layout: default_sftp_layout(),
            ui_scale: 100,
            sftp_side: default_sftp_side(),
            sftp_start: default_sftp_start(),
            sftp_open_on_connect: true,
            sftp_script_buttons: true,
            sftp_follow_terminal: false,
            terminal_palette: default_terminal_palette(),
            external_file_reminders: true,
            release_notifications: true,
            desktop_update_notifications: false,
        }
    }
    #[test]
    fn missing_preferences_then_repeated_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("termix-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let store = PreferencesStore::new(dir.join("preferences.json"));
        assert_eq!(store.read().unwrap(), None);
        store.save(value()).unwrap();
        let mut updated = value();
        updated.font_size = 18;
        let guard = crate::atomic::lock_store(&store.path).unwrap();
        assert!(store.save(updated.clone()).is_err());
        assert_eq!(store.read().unwrap(), Some(value()));
        drop(guard);
        updated.editor_hide_after_save = false;
        updated.release_notifications = false;
        store.save(updated.clone()).unwrap();
        assert_eq!(
            PreferencesStore::new(dir.join("preferences.json"))
                .read()
                .unwrap(),
            Some(updated)
        );
        let content = fs::read_to_string(&store.path).unwrap();
        assert!(!content.contains("password"));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rejects_stale_preferences_from_another_process() {
        let dir = std::env::temp_dir().join(format!("termix-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let store = PreferencesStore::new(dir.join("preferences.json"));
        let original = store.save_checked(value(), None).unwrap();
        let mut newer = original.clone();
        newer.font_size = 18;
        store.save_checked(newer.clone(), Some(&original)).unwrap();
        assert_eq!(store.save_checked(original.clone(), Some(&original)).unwrap_err(), "preferences_changed");
        assert_eq!(store.read().unwrap(), Some(newer));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rejects_invalid_values_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("termix-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let store = PreferencesStore::new(dir.join("preferences.json"));
        store.save(value()).unwrap();
        let mut invalid = value();
        invalid.default_shell = "cmd /c something".into();
        assert!(store.save(invalid).is_err());
        let mut invalid = value();
        invalid.font_size = 100;
        assert!(store.save(invalid).is_err());
        let mut invalid = value();
        invalid.schema_version = 3;
        assert!(store.save(invalid).is_err());
        assert_eq!(store.read().unwrap(), Some(value()));
        fs::write(&store.path, b"corrupt").unwrap();
        assert!(store.read().is_err());
        assert_eq!(fs::read(&store.path).unwrap(), b"corrupt");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn v7_defaults_and_choices_preserve_previous_settings() {
        let mut old = serde_json::to_value(value()).unwrap();
        old.as_object_mut().unwrap().remove("editorOpenMode");
        old.as_object_mut().unwrap().remove("editorHideAfterSave");
        old.as_object_mut().unwrap().remove("sftpLayout");
        let migrated: Preferences = serde_json::from_value(old).unwrap();
        assert_eq!(migrated.editor_open_mode, "integrated");
        assert!(migrated.editor_hide_after_save);
        assert_eq!(migrated.sftp_layout, "shared");
        let mut bad = migrated.clone();
        bad.sftp_layout = "arbitrary".into();
        assert!(validate(&bad, false).is_err());
        let mut bad = migrated.clone();
        bad.editor_open_mode = "external".into();
        assert!(validate(&bad, false).is_err());
        let mut panel = migrated;
        panel.sftp_layout = "panel".into();
        assert!(validate(&panel, false).is_ok());
    }
    #[test]
    fn reports_write_failure() {
        let store = PreferencesStore::new(
            std::env::temp_dir()
                .join(uuid::Uuid::new_v4().to_string())
                .join("missing/preferences.json"),
        );
        assert!(store.save(value()).is_err());
    }
    #[test]
    fn legacy_preferences_migrate_in_memory_without_losing_choices() {
        let dir = std::env::temp_dir().join(format!("termix-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let store = PreferencesStore::new(dir.join("preferences.json"));
        let legacy = serde_json::json!({ "schemaVersion":1, "setupComplete":true, "defaultShell":crate::terminal::profiles()[0].id, "fontSize":18 });
        let bytes = serde_json::to_vec(&legacy).unwrap();
        fs::write(&store.path, &bytes).unwrap();
        let migrated = store.read().unwrap().unwrap();
        assert_eq!(migrated.schema_version, 2);
        assert_eq!(migrated.font_size, 18);
        assert_eq!(migrated.language, "en");
        assert_eq!(migrated.theme, "system");
        assert_eq!(migrated.setup_version, 0);
        assert_eq!(migrated.ui_scale, 100);
        assert!(migrated.release_notifications);
        assert!(!migrated.desktop_update_notifications);
        assert_eq!(fs::read(&store.path).unwrap(), bytes);
        let mut bad = migrated.clone();
        bad.accent = "url(bad)".into();
        assert!(store.save(bad).is_err());
        let mut bad = migrated.clone();
        bad.language = "unknown".into();
        assert!(store.save(bad).is_err());
        let mut bad = migrated.clone();
        bad.theme = "unknown".into();
        assert!(store.save(bad).is_err());
        let mut bad = migrated;
        bad.editor = "custom".into();
        bad.editor_path = "relative.exe".into();
        assert!(store.save(bad).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
#[cfg(test)]
mod reminder_tests {
    #[test]
    fn old_preferences_enable_reminders_and_auto_sftp_and_save_opt_out() {
        let path =
            std::env::temp_dir().join(format!("termix-reminders-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(&path,r#"{"schemaVersion":2,"setupComplete":false,"defaultShell":"powershell","fontSize":15}"#).unwrap();
        let store = super::PreferencesStore::new(path.clone());
        let mut prefs = store.read().unwrap().unwrap();
        assert!(prefs.external_file_reminders);
        assert!(prefs.sftp_open_on_connect);
        assert!(!prefs.sftp_follow_terminal);
        prefs.sftp_follow_terminal = true;
        prefs.sftp_open_on_connect = false;
        prefs.external_file_reminders = false;
        store.save(prefs).unwrap();
        let saved = store.read().unwrap().unwrap();
        assert!(!saved.external_file_reminders);
        assert!(!saved.sftp_open_on_connect);
        assert!(saved.sftp_follow_terminal);
        std::fs::remove_file(path).unwrap();
    }
}

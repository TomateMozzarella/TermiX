use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SessionKind {
    Ssh,
    Local,
    Rdp,
    Serial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthMethod {
    Agent,
    Password,
    Stored,
    Key,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
    pub kind: SessionKind,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub group: FolderReference,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_method: Option<AuthMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_path: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sftp_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sftp_follow: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct FolderReference(Option<String>);

impl FolderReference {
    pub fn id(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl From<String> for FolderReference {
    fn from(value: String) -> Self {
        Self((!value.is_empty()).then_some(value))
    }
}

impl From<&str> for FolderReference {
    fn from(value: &str) -> Self {
        Self::from(value.to_owned())
    }
}

impl From<FolderReference> for String {
    fn from(value: FolderReference) -> Self {
        value.0.unwrap_or_default()
    }
}

pub struct SshProfile<'a> {
    pub host: &'a str,
    pub port: u16,
    pub username: &'a str,
}

pub enum SessionProtocol<'a> {
    Ssh(SshProfile<'a>),
    Local,
    Rdp,
    Serial,
}

impl Session {
    pub fn protocol(&self) -> SessionProtocol<'_> {
        match self.kind {
            SessionKind::Ssh => SessionProtocol::Ssh(SshProfile {
                host: &self.host,
                port: self.port,
                username: &self.username,
            }),
            SessionKind::Local => SessionProtocol::Local,
            SessionKind::Rdp => SessionProtocol::Rdp,
            SessionKind::Serial => SessionProtocol::Serial,
        }
    }

    pub fn ssh(&self) -> Option<SshProfile<'_>> {
        match self.protocol() {
            SessionProtocol::Ssh(profile) => Some(profile),
            _ => None,
        }
    }

    pub fn folder_id(&self) -> Option<&str> {
        self.group.id()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Folder {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Catalog {
    pub schema_version: u8,
    #[serde(default)]
    pub revision: u64,
    pub folders: Vec<Folder>,
    pub sessions: Vec<Session>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            schema_version: 2,
            revision: 0,
            folders: Vec::new(),
            sessions: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn legacy_sessions_load_and_secret_fields_are_not_serialized() {
        let json = serde_json::json!({ "id":"one", "name":"server", "kind":"ssh", "host":"example.test", "port":22, "username":"user", "group":"General", "password":"never-persist-this", "passphrase":"never-persist-passphrase", "authMethod":"key", "keyPath":"C:\\keys\\existing-key" });
        let session: super::Session = serde_json::from_value(json).unwrap();
        let serialized = serde_json::to_string(&session).unwrap();
        assert!(!serialized.contains("never-persist"));
        assert!(!serialized.contains("password"));
        assert!(serialized.contains("existing-key"));
        let legacy: super::Session = serde_json::from_str(r#"{"id":"one","name":"local","kind":"local","host":"","port":22,"username":"","group":"General"}"#).unwrap();
        assert!(legacy.auth_method.is_none());
        assert!(legacy.key_path.is_none());
        assert!(legacy.sftp_start.is_none());
    }
}

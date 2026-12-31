use super::{endpoint, validate_endpoint, SshManager, MAX_KNOWN_HOSTS_BYTES};
use crate::{models::Session, vault};
use serde::Serialize;
use std::{collections::HashSet, fs::{File, OpenOptions}};

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Credential,
    #[serde(rename = "hostKey")]
    HostKey,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub kind: EntryKind,
    pub endpoint: String,
    pub detail: String,
    pub in_use: bool,
}

#[derive(Default)]
struct References {
    endpoints: HashSet<String>,
    credentials: HashSet<String>,
}

impl References {
    fn from_profiles(profiles: &[Session]) -> Result<Self, String> {
        let mut refs = Self::default();
        for ssh in profiles.iter().filter_map(Session::ssh) {
            let host = validate_endpoint(ssh.host, ssh.port)?;
            refs.endpoints.insert(endpoint(&host, ssh.port));
            refs.credentials.insert(vault::credential_id(&host, ssh.port, ssh.username));
        }
        Ok(refs)
    }

    fn contains(&self, kind: EntryKind, id: &str) -> bool {
        match kind {
            EntryKind::Credential => self.credentials.contains(id),
            EntryKind::HostKey => self.endpoints.contains(id),
        }
    }
}

impl SshManager {
    fn connection_lock(&self) -> Result<File, String> {
        OpenOptions::new().create(true).truncate(false).read(true).write(true)
            .open(self.pins_path.with_extension("connections.lock"))
            .map_err(|_| "ssh_maintenance_failed".into())
    }

    pub(super) fn open_connection_guard(&self) -> Result<File, String> {
        let guard = self.connection_lock()?;
        guard.try_lock_shared().map_err(|_| "ssh_maintenance_busy")?;
        Ok(guard)
    }

    pub fn maintenance_entries(&self, profiles: &[Session]) -> Result<Vec<Entry>, String> {
        let refs = References::from_profiles(profiles)?;
        let mut entries: Vec<_> = self.pins()?.into_iter().map(|(id, pin)| {
            Entry {
                endpoint: id.clone(),
                in_use: refs.contains(EntryKind::HostKey, &id),
                id,
                kind: EntryKind::HostKey,
                detail: pin.fingerprint,
            }
        }).collect();
        entries.extend(vault::entries()?.into_iter().map(|entry| Entry {
            endpoint: entry.endpoint,
            in_use: refs.contains(EntryKind::Credential, &entry.id),
            id: entry.id,
            kind: EntryKind::Credential,
            detail: entry.username,
        }));
        entries.sort_by(|a, b| (&a.endpoint, &a.detail, &a.id).cmp(&(&b.endpoint, &b.detail, &b.id)));
        Ok(entries)
    }

    pub fn remove_maintenance_entry(
        &self,
        profiles: &[Session],
        kind: EntryKind,
        id: &str,
        detail: &str,
    ) -> Result<(), String> {
        let guard = self.connection_lock()?;
        guard.try_lock().map_err(|_| "ssh_maintenance_busy")?;
        if References::from_profiles(profiles)?.contains(kind, id) {
            return Err("ssh_maintenance_in_use".into());
        }
        match kind {
            EntryKind::Credential => vault::remove_entry(id),
            EntryKind::HostKey => {
                let _lock = self.lock_pins()?;
                let mut pins = self.pins()?;
                if pins.get(id).is_none_or(|pin| pin.fingerprint != detail) {
                    return Err("ssh_maintenance_changed".into());
                }
                pins.remove(id);
                let bytes = serde_json::to_vec_pretty(&pins).map_err(|_| "known_hosts_failed")?;
                if bytes.len() > MAX_KNOWN_HOSTS_BYTES {
                    return Err("known_hosts_failed".into());
                }
                crate::atomic::write(&self.pins_path, &bytes).map_err(|_| "known_hosts_failed".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssh::Pin;

    #[test]
    fn maintenance_preserves_saved_and_live_references_and_rechecks_selected_pin() {
        let dir = std::env::temp_dir().join(format!("termix-maintenance-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("known-hosts.json");
        let saved = "[saved.test]:2222";
        let unused = "[unused.test]:22";
        let pin = Pin { key: "key".into(), algorithm: "Ed25519".into(), fingerprint: "SHA256:fixture".into() };
        let pins = std::collections::HashMap::from([(saved, &pin), (unused, &pin)]);
        std::fs::write(&path, serde_json::to_vec(&pins).unwrap()).unwrap();
        let manager = SshManager::new(path.clone());
        let profile: Session = serde_json::from_value(serde_json::json!({
            "id": "saved", "name": "Saved", "kind": "ssh", "host": "SAVED.test",
            "port": 2222, "username": "alex", "group": ""
        })).unwrap();
        let profiles = [profile];
        let refs = References::from_profiles(&profiles).unwrap();
        assert!(refs.contains(EntryKind::Credential, &vault::credential_id("saved.test", 2222, "alex")));
        assert!(refs.contains(EntryKind::HostKey, saved));
        assert_eq!(manager.remove_maintenance_entry(&profiles, EntryKind::HostKey, saved, &pin.fingerprint).unwrap_err(), "ssh_maintenance_in_use");
        assert_eq!(manager.remove_maintenance_entry(&profiles, EntryKind::HostKey, unused, "SHA256:stale").unwrap_err(), "ssh_maintenance_changed");
        let live = manager.open_connection_guard().unwrap();
        let other_instance = SshManager::new(path.clone());
        assert_eq!(other_instance.remove_maintenance_entry(&profiles, EntryKind::HostKey, unused, &pin.fingerprint).unwrap_err(), "ssh_maintenance_busy");
        drop(live);
        manager.remove_maintenance_entry(&profiles, EntryKind::HostKey, unused, &pin.fingerprint).unwrap();
        assert!(manager.pins().unwrap().contains_key(saved));
        assert!(!manager.pins().unwrap().contains_key(unused));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

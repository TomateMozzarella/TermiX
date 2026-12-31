//! Parse only supported, explicit SSH session metadata. No includes, commands,
//! credential material, external paths, or implicit proxy configuration are run.
use crate::{address, models::{Session, SessionKind}};
use regex::Regex;
use serde::Deserialize;
use std::{collections::{HashMap, HashSet}, sync::LazyLock};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format { Openssh, Putty, Moba }

pub fn parse(format: Format, contents: &[u8], group: &str) -> Result<Vec<Session>, String> {
    if contents.len() > 256 * 1024 || group.len() > 128 || group.chars().any(char::is_control) {
        return Err("session_invalid".into());
    }
    let text = if matches!(format, Format::Putty) && contents.starts_with(&[0xff, 0xfe]) {
        let data = &contents[2..];
        if data.len() % 2 != 0 { return Err("session_invalid".into()); }
        let units: Vec<u16> = data.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        String::from_utf16(&units).map_err(|_| "session_invalid")?
    } else {
        std::str::from_utf8(contents.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(contents))
            .map_err(|_| "session_invalid")?.to_owned()
    };
    let sessions = match format {
        Format::Openssh => openssh(&text, group),
        Format::Putty => putty(&text, group),
        Format::Moba => moba(&text, group),
    };
    if sessions.is_empty() || sessions.len() > 200 { return Err("session_import_count".into()); }
    Ok(sessions)
}

fn session(name: &str, host: &str, port: u16, username: &str, group: &str) -> Option<Session> {
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control)
        || username.is_empty() || username.len() > 100
        || !username.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
        || !host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-')) {
        return None;
    }
    let value = if host.contains(':') {format!("[{host}]")} else {host.to_owned()};
    let address = address::normalize(&value, port).ok()?;
    Some(Session {
        id: uuid::Uuid::new_v4().to_string(), name: name.into(), kind: SessionKind::Ssh,
        host: address.host, port: address.port, username: username.into(), group: group.into(),
        auth_method: Some(crate::models::AuthMethod::Agent), key_path: None, favorite: false, last_used: None,
        shell_profile: None, font_size: None, sftp_start: None, sftp_follow: None,
    })
}

fn openssh(text: &str, group: &str) -> Vec<Session> {
    static LINE_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^([a-z]+)(?:\s*=\s*|\s+)(.*?)$").expect("valid import pattern"));
    static ALIAS_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]{1,100}$").expect("valid import pattern"));
    static INLINE_COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+#").expect("valid import pattern"));
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut entry: Option<HashMap<String, String>> = None;
    let mut finish = |entry: Option<HashMap<String, String>>| {
        let Some(entry) = entry else {return};
        let (Some(name), Some(host), Some(user)) = (entry.get("host"), entry.get("hostname"), entry.get("user")) else {return};
        let value = entry.get("port").map(String::as_str).unwrap_or("22");
        if !value.bytes().all(|c| c.is_ascii_digit()) {return}
        let Ok(port) = value.parse::<u16>() else {return};
        if let Some(item) = session(name, host, port, user, group) {
            if seen.insert(name.to_ascii_lowercase()) { result.push(item); }
        }
    };
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {continue}
        let Some(matches) = LINE_PATTERN.captures(line) else {entry = None; continue};
        let key = matches[1].to_ascii_lowercase();
        let value = INLINE_COMMENT.split(&matches[2]).next().unwrap_or("");
        if key == "host" {
            finish(entry.take());
            if ALIAS_PATTERN.is_match(value) {
                entry = Some(HashMap::from([(key, value.to_owned())]));
            }
        } else if let Some(fields) = entry.as_mut() {
            if matches!(key.as_str(), "hostname" | "user" | "port") && !fields.contains_key(&key) {
                fields.insert(key, value.to_owned());
            } else { entry = None; }
        }
    }
    finish(entry.take());
    result
}

fn decode_putty_name(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    for (i, c) in bytes.iter().enumerate() {
        if *c == b'%' && !bytes.get(i+1..i+3).is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit)) {return None}
    }
    let decoded = percent_encoding::percent_decode_str(value).decode_utf8().ok()?;
    let name = decoded.trim();
    if name.eq_ignore_ascii_case("default settings") {return None}
    Some(name.to_owned())
}

fn putty(text: &str, group: &str) -> Vec<Session> {
    let mut lines = text.lines();
    if !matches!(lines.next(), Some("Windows Registry Editor Version 5.00" | "REGEDIT4")) {return Vec::new()}
    static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\[HKEY_CURRENT_USER\\Software\\SimonTatham\\PuTTY\\Sessions\\([^\\\]]+)\]$").expect("valid import pattern"));
    static SETTING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"([A-Za-z]+)"=(.+)$"#).expect("valid import pattern"));
    static PORT_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^dword:([0-9a-f]{8})$").expect("valid import pattern"));
    let quote = |value: &str| value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).map(str::to_owned);
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut name = None::<String>;
    let mut values = HashMap::<String, String>::new();
    let mut finish = |name: Option<String>, values: &HashMap<String, String>| {
        let Some(name) = name else {return};
        if values.get("Protocol").map(String::as_str) != Some(r#""ssh""#)
            || values.get("ProxyMethod").is_some_and(|v| v != "dword:00000000") {return}
        let (Some(host), Some(user)) = (values.get("HostName").and_then(|s| quote(s)), values.get("UserName").and_then(|s| quote(s))) else {return};
        let Some(port) = PORT_PATTERN.captures(values.get("PortNumber").map(String::as_str).unwrap_or("dword:00000016")) else {return};
        let Ok(port) = u16::from_str_radix(&port[1], 16) else {return};
        if let Some(item) = session(&name, &host, port, &user, group) {
            if seen.insert(name.to_lowercase()) {result.push(item);}
        }
    };
    for line in lines {
        if line.starts_with('[') {
            finish(name.take(), &values);
            values.clear();
            name = KEY.captures(line).and_then(|m| decode_putty_name(&m[1]));
        } else if name.is_some() {
            if let Some(m) = SETTING.captures(line) {
                let k = &m[1];
                if matches!(k, "Protocol" | "HostName" | "UserName" | "PortNumber" | "ProxyMethod") {
                    if values.insert(k.to_owned(), m[2].to_owned()).is_some() {name = None;}
                }
            }
        }
    }
    finish(name, &values);
    result
}

fn moba(text: &str, group: &str) -> Vec<Session> {
    static SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\[Bookmarks(?:_[0-9]+)?\]$").expect("valid import pattern"));
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([^=]{1,100})=\s*#[0-9]+#0%([A-Za-z0-9_.:-]+)%([0-9]{1,5})%([^%#]*)").expect("valid import pattern"));
    let mut bookmarks = false;
    let mut result = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {bookmarks = SECTION.is_match(line); continue;}
        if !bookmarks {continue}
        if let Some(m) = ENTRY.captures(line) {
            if let Ok(port) = m[3].parse::<u16>() {
                if let Some(item) = session(m[1].trim(), &m[2], port, &m[4], group) {result.push(item);}
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_explicit_openssh_hosts_without_proxy_or_wildcard_settings() {
        let text = "Host *\nPort 2222\nHost app\nHostName app.example.org\nUser ops\nHost db\nHostName ::1\nUser db\nPort 2200\nHost proxy\nHostName proxy.example.org\nUser ops\nProxyCommand tool\nHost bad\nHostName bad.example.org\nUser ops\nPort 65536";
        let result = parse(Format::Openssh, text.as_bytes(), "folder").unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].host, "app.example.org");
        assert_eq!(result[0].port, 22);
        assert_eq!(result[1].host, "::1");
        assert_eq!(result[1].port, 2200);
        assert_eq!(result[1].folder_id(), Some("folder"));
    }
    #[test]
    fn parses_utf16_putty_and_skips_proxy_and_missing_username() {
        let text = r#"Windows Registry Editor Version 5.00
[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\Dev%20box]
"Protocol"="ssh"
"HostName"="dev.example"
"PortNumber"=dword:00000898
"UserName"="ops"
"RemoteCommand"="ignored"
[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\Proxy]
"Protocol"="ssh"
"HostName"="proxy.example"
"UserName"="ops"
"ProxyMethod"=dword:00000001
[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\Missing]
"Protocol"="ssh"
"HostName"="missing.example"
"#;
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let result = parse(Format::Putty, &bytes, "").unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "Dev box");
        assert_eq!(result[0].port, 2200);
        assert_eq!(result[0].username, "ops");
    }
    #[test]
    fn moba_only_imports_supported_bookmark_entries() {
        let text = "[Misc]\nOutside=#109#0%outside.example%22%ops\n[Bookmarks_1]\nDev box= #109#0%dev.example%2200%ops%startup-command\nOther=#98#1%other.example%23%ops\nMissing=#109#0%missing.example%22%<default>";
        let result = parse(Format::Moba, text.as_bytes(), "").unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].host, "dev.example");
        let text = format!("[Bookmarks]\n{}",(1..=201).map(|n|format!("Host {n}=#109#0%host-{n}.example%22%ops")).collect::<Vec<_>>().join("\n"));
        assert!(parse(Format::Moba, text.as_bytes(), "").is_err());
    }
}

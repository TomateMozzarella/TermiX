use crate::sftp::TransferState;
use super::*;
fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!("termix-ssh-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&path).unwrap();
    path
}
fn fixture() -> Option<(u16, PathBuf)> {
    if std::env::var_os("TERMIX_SSH_TEST_DIR").is_none() {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must run the SSH fixture"
        );
        return None;
    }
    Some((
        std::env::var("TERMIX_SSH_TEST_PORT")
            .unwrap_or_else(|_| "22222".into())
            .parse()
            .unwrap(),
        PathBuf::from(std::env::var_os("TERMIX_SSH_TEST_DIR").unwrap()),
    ))
}
fn auth(method: AuthMethod, username: &str) -> Auth {
    Auth {
        username: username.into(),
        method,
        password: "termix-test-password".into(),
        key_path: String::new(),
        passphrase: String::new(),
        save_password: false,
    }
}
fn finished_file_operation(terminal: &SshTerminal) -> crate::sftp::Progress {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let progress = crate::sftp::progress(terminal).unwrap().unwrap();
        if !matches!(progress.state, TransferState::Running | TransferState::Paused) {
            return progress;
        }
        assert!(Instant::now() < deadline, "file operation stalled");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn receive(session: &SshTerminal, needle: &str) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut output = Vec::new();
    while Instant::now() < deadline {
        match session.read().unwrap() {
            Output::Data { packet } => output.extend_from_slice(&packet[1..]),
            Output::Exit { .. } => panic!("Unexpected EOF"),
            _ => {}
        }
        assert!(output.len() < 1024 * 1024);
        if String::from_utf8_lossy(&output).contains(needle) {
            return output;
        }
    }
    panic!("SSH output timeout");
}
#[test]
fn rejects_invalid_endpoints_and_dimensions() {
    for host in ["", "-oProxyCommand=bad", "a b", "a/b", "host\n"] {
        assert!(validate_endpoint(host, 22).is_err());
    }
    assert!(validate_endpoint("localhost", 0).is_err());
    assert_eq!(validate_endpoint("[::1]", 22).unwrap(), "::1");
    assert!(size(0, 24).is_err());
    assert!(size(80, 501).is_err());
    assert!(validate_username("a\n").is_err());
}
#[test]
fn host_verification_precedes_authentication_and_changed_keys_block() {
    let Some((port, fixture)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let user = format!("verification-{}", uuid::Uuid::new_v4());
    let first = manager.probe("127.0.0.1", port).unwrap();
    assert_eq!(first.status, "unknown");
    assert!(manager
        .open(&first.ticket, "known", "", auth(AuthMethod::Password, &user), 80, 24)
        .is_err());
    let events = std::fs::read_to_string(fixture.join("events.jsonl")).unwrap_or_default();
    assert!(!events.contains(&user));
    let first = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(&first.ticket, "trust", "", auth(AuthMethod::Password, &user), 80, 24)
        .unwrap();
    manager.close(&id);
    let known = manager.probe("127.0.0.1", port).unwrap();
    assert_eq!(known.status, "known");
    manager.cancel(&known.ticket);
    let mut pins = manager.pins().unwrap();
    let pin = pins.values_mut().next().unwrap();
    pin.key = "changed-test-key".into();
    pin.fingerprint = "SHA256:previous-test-key".into();
    crate::atomic::write(&manager.pins_path, &serde_json::to_vec(&pins).unwrap()).unwrap();
    let changed = manager.probe("127.0.0.1", port).unwrap();
    assert_eq!(changed.status, "changed");
    assert_ne!(
        changed.previous_fingerprint.as_ref(),
        Some(&changed.fingerprint)
    );
    assert!(manager
        .open(
            &changed.ticket,
            "trust",
            "",
            auth(AuthMethod::Password, "blocked"),
            80,
            24
        )
        .is_err());
    let changed = manager.probe("127.0.0.1", port).unwrap();
    assert!(manager
        .open(
            &changed.ticket,
            "replace",
            "wrong-host",
            auth(AuthMethod::Password, "blocked"),
            80,
            24
        )
        .is_err());
    let changed = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &changed.ticket,
            "replace",
            "127.0.0.1",
            auth(AuthMethod::Password, &user),
            80,
            24,
        )
        .unwrap();
    manager.close(&id);
    let stored = std::fs::read_to_string(&manager.pins_path).unwrap();
    assert!(!stored.contains("termix-test-password"));
    assert!(!stored.contains("PRIVATE KEY"));
    assert!(!std::fs::read_to_string(fixture.join("events.jsonl"))
        .unwrap()
        .contains("blocked"));
    manager.close_all();
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn real_ssh_password_unicode_interactive_input_resize_exit_and_reconnect() {
    let Some((port, _)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &probe.ticket,
            "trust",
            "",
            auth(AuthMethod::Password, "terminal"),
            80,
            24,
        )
        .unwrap();
    let terminal = manager.get(&id).unwrap();
    receive(&terminal, "ö");
    let metrics = crate::monitor::sample(&terminal).unwrap();
    let next_metrics = crate::monitor::sample(&terminal).unwrap();
    assert_eq!(next_metrics.windows, metrics.windows);
    assert!(!terminal.is_closed());
    assert_eq!(metrics.ssh_sessions, Some(3));
    assert_eq!(metrics.memory_used, 1536 * 1024);
    terminal.write(b"after-monitor\r").unwrap();
    receive(&terminal, "remote:after-monitor");
    terminal.write("hello-ö\r".as_bytes()).unwrap();
    receive(&terminal, "remote:hello-ö");
    terminal.resize(120, 40).unwrap();
    receive(&terminal, "size:120:40");
    terminal.write(&[3]).unwrap();
    receive(&terminal, "^C");
    assert!(terminal.write(&vec![0; 65537]).is_err());
    terminal.write(b"exit\r").unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        assert!(Instant::now() < deadline);
        if let Output::Exit { code } = terminal.read().unwrap() {
            assert_eq!(code, Some(7));
            break;
        }
    }
    manager.close(&id);
    assert!(manager.get(&id).is_err());
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let next = manager
        .open(
            &probe.ticket,
            "known",
            "",
            auth(AuthMethod::Password, "terminal"),
            80,
            24,
        )
        .unwrap();
    assert_ne!(id, next);
    manager.close_all();
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn encrypted_key_auth_and_rejected_password_and_expired_ticket() {
    let Some((port, fixture)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let mut key = auth(AuthMethod::Key, "key-user");
    key.key_path = fixture.join("user-key.pem").to_string_lossy().into();
    key.passphrase = "fixture-only".into();
    let id = manager
        .open(&probe.ticket, "trust", "", key, 80, 24)
        .unwrap();
    receive(&manager.get(&id).unwrap(), "fixture ready");
    manager.close(&id);
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let mut key = auth(AuthMethod::Key, "openssh-ed25519-user");
    key.key_path = fixture
        .join("encrypted-openssh-key")
        .to_string_lossy()
        .into();
    key.passphrase = "fixture-only".into();
    let id = manager
        .open(&probe.ticket, "known", "", key, 80, 24)
        .unwrap();
    receive(&manager.get(&id).unwrap(), "fixture ready");
    manager.close(&id);
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let mut wrong = auth(AuthMethod::Password, "wrong");
    wrong.password = "wrong-test-only".into();
    assert_eq!(
        manager
            .open(&probe.ticket, "known", "", wrong, 80, 24)
            .unwrap_err(),
        "ssh_auth_failed"
    );
    let probe = manager.probe("127.0.0.1", port).unwrap();
    manager
        .pending
        .lock()
        .unwrap()
        .get_mut(&probe.ticket)
        .unwrap()
        .expires = Instant::now() - Duration::from_secs(1);
    assert_eq!(
        manager
            .open(
                &probe.ticket,
                "known",
                "",
                auth(AuthMethod::Password, "expired"),
                80,
                24
            )
            .unwrap_err(),
        "ssh_ticket_expired"
    );
    std::fs::write(&manager.pins_path, b"corrupt").unwrap();
    assert!(manager.probe("127.0.0.1", port).is_err());
    assert_eq!(std::fs::read(&manager.pins_path).unwrap(), b"corrupt");
    manager.close_all();
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(windows)]
#[test]
fn native_windows_agent_authentication() {
    let Some((port, _)) = fixture() else {
        return;
    };
    assert_eq!(
        std::env::var("TERMIX_SSH_AGENT_TEST").unwrap_or_default(),
        "1",
        "CI must prepare its isolated SSH agent"
    );
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &probe.ticket,
            "trust",
            "",
            auth(AuthMethod::Agent, "agent-user"),
            80,
            24,
        )
        .unwrap();
    receive(&manager.get(&id).unwrap(), "fixture ready");
    manager.close(&id);
    manager.close_all();
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(windows)]
#[test]
fn optional_saved_password_stays_in_os_vault_and_is_reused_in_rust() {
    let Some((port, _)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let username = format!("vault-{}", uuid::Uuid::new_v4());
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let mut password = auth(AuthMethod::Password, &username);
    password.save_password = true;
    let id = manager
        .open(&probe.ticket, "trust", "", password, 80, 24)
        .unwrap();
    manager.close(&id);
    assert_eq!(
        &**crate::vault::read("127.0.0.1", port, &username).unwrap(),
        "termix-test-password"
    );
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let mut stored = auth(AuthMethod::Stored, &username);
    stored.password.clear();
    let id = manager
        .open(&probe.ticket, "known", "", stored, 80, 24)
        .unwrap();
    receive(&manager.get(&id).unwrap(), "fixture ready");
    manager.close(&id);
    crate::vault::delete("127.0.0.1", port, &username).unwrap();
    assert!(!std::fs::read_to_string(&manager.pins_path)
        .unwrap()
        .contains("termix-test-password"));
    manager.close_all();
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn sftp_listing_streaming_transfers_overwrite_and_cancel() {
    let Some((port, _fixture)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &probe.ticket,
            "trust",
            "",
            auth(AuthMethod::Password, "sftp-test"),
            80,
            24,
        )
        .unwrap();
    let terminal = manager.get(&id).unwrap();
    let listing = crate::sftp::list(&terminal, ".").unwrap();
    assert!(listing
        .entries
        .iter()
        .any(|e| e.name == "hello.txt" && !e.directory));
    assert!(listing
        .entries
        .iter()
        .any(|e| e.name == "folder" && e.directory));
    let details = crate::sftp::list_with_details(&terminal, ".", true).unwrap();
    let hello = details.entries.iter().find(|entry| entry.name == "hello.txt").unwrap();
    if let Some(uid) = hello.owner_id {
        assert_eq!(hello.owner_name.as_deref(), Some(format!("fixture-user-{uid}").as_str()));
    }
    if let Some(gid) = hello.group_id {
        assert_eq!(hello.group_name.as_deref(), Some(format!("fixture-group-{gid}").as_str()));
    }
    fn finish(terminal: &SshTerminal) -> crate::sftp::Progress {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let p = crate::sftp::progress(terminal).unwrap().unwrap();
            if p.state != TransferState::Running {
                return p;
            }
            assert!(Instant::now() < deadline, "Transfer stalled");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let downloaded = dir.join("download.txt");
    let part = crate::sftp::download_part_path(
        &downloaded,
        std::path::Path::new("/hello.txt"),
        &terminal.download_scope,
    )
    .unwrap();
    std::fs::write(&part, b"wrong prefix").unwrap();
    crate::sftp::start(
        Arc::clone(&terminal),
        "/hello.txt".into(),
        downloaded.clone(),
        false,
        false,
    )
    .unwrap();
    assert_eq!(
        finish(&terminal).error.as_deref(),
        Some("sftp_partial_mismatch")
    );
    assert!(!downloaded.exists());
    std::fs::write(&part, b"fixture ").unwrap();
    crate::sftp::start(
        Arc::clone(&terminal),
        "/hello.txt".into(),
        downloaded.clone(),
        false,
        false,
    )
    .unwrap();
    assert_eq!(finish(&terminal).state, TransferState::Done);
    assert_eq!(std::fs::read(&downloaded).unwrap(), b"fixture content");
    assert!(!part.exists());
    let upload = dir.join("upload.txt");
    std::fs::write(&upload, b"new bytes").unwrap();
    let name = format!("race-replace-{}.txt", uuid::Uuid::new_v4());
    let remote = format!("/{name}");
    crate::sftp::start(
        Arc::clone(&terminal),
        remote.clone(),
        upload.clone(),
        true,
        false,
    )
    .unwrap();
    let p = finish(&terminal);
    assert_eq!(p.state, TransferState::Done, "{:?}", p.error);
    crate::sftp::start(
        Arc::clone(&terminal),
        remote.clone(),
        upload.clone(),
        true,
        false,
    )
    .unwrap();
    assert_eq!(finish(&terminal).error.as_deref(), Some("sftp_exists"));
    let interactive_id = crate::sftp::start_upload(
        Arc::clone(&terminal),
        remote.clone(),
        upload.clone(),
        false,
        Some(crate::sftp::UploadConflictPolicy::Ask),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let conflict = loop {
        if let Some(conflict) = crate::sftp::progress(&terminal).unwrap().unwrap().conflict {
            break conflict;
        }
        assert!(Instant::now() < deadline, "Missing upload conflict");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(conflict.path, remote);
    assert!(!conflict.directory);
    assert_eq!(crate::sftp::progress(&terminal).unwrap().unwrap().id, interactive_id);
    assert!(matches!(crate::sftp::file_action(&terminal, &remote, "delete"), Err(error) if error == "sftp_busy"));
    assert!(crate::sftp::resolve_upload_conflict(&terminal, &interactive_id, "stale", true).is_err());
    crate::sftp::resolve_upload_conflict(&terminal, &interactive_id, &conflict.id, false).unwrap();
    assert_eq!(finish(&terminal).state, TransferState::Done);
    assert_eq!(std::fs::read(_fixture.join("remote-files").join(remote.trim_start_matches('/'))).unwrap(), b"new bytes");

    let replacement_content = vec![0x67; 2_161_529];
    let replace_id = crate::sftp::start_dropped_upload(
        Arc::clone(&terminal),
        remote.clone(),
        replacement_content.clone(),
        false,
        Some(crate::sftp::UploadConflictPolicy::Ask),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let conflict = loop {
        if let Some(conflict) = crate::sftp::progress(&terminal).unwrap().unwrap().conflict {
            break conflict;
        }
        assert!(Instant::now() < deadline, "Missing replacement confirmation");
        std::thread::sleep(Duration::from_millis(10));
    };
    crate::sftp::resolve_upload_conflict(&terminal, &replace_id, &conflict.id, true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !_fixture.join(&name).is_file() {
        assert!(Instant::now() < deadline, "replacement did not open an extension channel");
        std::thread::sleep(Duration::from_millis(5));
    }
    let browsing = crate::sftp::list(&terminal, "/").unwrap();
    assert!(browsing.entries.iter().any(|entry| entry.path == remote));
    let replacement = finish(&terminal);
    assert_eq!(replacement.state, TransferState::Done, "{:?}", replacement.error);
    assert_eq!(replacement.bytes, replacement_content.len() as u64);
    crate::sftp::start(
        Arc::clone(&terminal),
        remote,
        downloaded.clone(),
        false,
        false,
    )
    .unwrap();
    assert_eq!(finish(&terminal).state, TransferState::Done);
    assert_eq!(std::fs::read(downloaded).unwrap(), replacement_content);

    let refusal = format!("refuse-replace-{}.txt", uuid::Uuid::new_v4());
    let fixture_files = _fixture.join("remote-files");
    let original = fixture_files.join(&refusal);
    std::fs::write(&original, b"original").unwrap();
    crate::sftp::start_dropped_upload(
        Arc::clone(&terminal),
        format!("/{refusal}"),
        b"new contents".to_vec(),
        true,
        None,
    )
    .unwrap();
    let failed = finish(&terminal);
    assert_eq!(failed.bytes, 12);
    assert_eq!(failed.state, TransferState::Failed);
    assert_eq!(failed.error.as_deref(), Some("sftp_replace_refused"));
    assert_eq!(std::fs::read(original).unwrap(), b"original");
    assert!(!std::fs::read_dir(fixture_files).unwrap().flatten().any(|entry| {
        entry.file_name().to_string_lossy().starts_with(".termix-upload-")
    }));
    assert!(!terminal.is_closed());

    let unconfirmed = format!("unconfirmed-replace-{}.txt", uuid::Uuid::new_v4());
    let destination = _fixture.join("remote-files").join(&unconfirmed);
    std::fs::write(&destination, b"old contents").unwrap();
    crate::sftp::start_dropped_upload(
        Arc::clone(&terminal),
        format!("/{unconfirmed}"),
        b"replacement without acknowledgement".to_vec(),
        true,
        None,
    )
    .unwrap();
    let result = finish(&terminal);
    assert_eq!(result.state, TransferState::Failed);
    assert_eq!(result.error.as_deref(), Some("sftp_replace_unconfirmed"));
    assert_eq!(std::fs::read(destination).unwrap(), b"replacement without acknowledgement");
    assert!(!terminal.is_closed());

    let folder = dir.join(format!("tree-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(folder.join("nested/empty")).unwrap();
    std::fs::write(folder.join("nested/example.txt"), b"folder bytes").unwrap();
    std::fs::write(folder.join("root.txt"), b"root").unwrap();
    crate::sftp::start_folder(Arc::clone(&terminal), "/".into(), folder.clone(), false).unwrap();
    let uploaded = finish(&terminal);
    assert_eq!(uploaded.state, TransferState::Done, "{:?}", uploaded.error);
    assert_eq!(uploaded.bytes, 16);
    assert_eq!(uploaded.total, 16);
    let remote_folder = format!("/{}", folder.file_name().unwrap().to_str().unwrap());
    assert!(
        crate::sftp::list(&terminal, &format!("{remote_folder}/nested"))
            .unwrap()
            .entries
            .iter()
            .any(|e| e.name == "empty" && e.directory)
    );
    crate::sftp::start(
        Arc::clone(&terminal),
        format!("{remote_folder}/nested/example.txt"),
        dir.join("folder-result.txt"),
        false,
        false,
    )
    .unwrap();
    assert_eq!(finish(&terminal).state, TransferState::Done);
    assert_eq!(
        std::fs::read(dir.join("folder-result.txt")).unwrap(),
        b"folder bytes"
    );
    crate::sftp::start_folder(Arc::clone(&terminal), "/".into(), folder.clone(), false).unwrap();
    assert_eq!(finish(&terminal).state, TransferState::Done);
    std::fs::write(folder.join("root.txt"), b"edit").unwrap();
    crate::sftp::start_folder(Arc::clone(&terminal), "/".into(), folder.clone(), false).unwrap();
    assert_eq!(finish(&terminal).error.as_deref(), Some("sftp_exists"));
    for (policy, expected) in [
        (crate::sftp::UploadConflictPolicy::Skip, b"root".as_slice()),
        (crate::sftp::UploadConflictPolicy::Replace, b"edit".as_slice()),
    ] {
        let task = crate::sftp::start_managed_folder(
            Arc::clone(&terminal), "/".into(), folder.clone(), false, false, Some(policy),
        ).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let conflict = loop {
            if let Some(conflict) = crate::sftp::progress(&terminal).unwrap().unwrap().conflict {
                break conflict;
            }
            assert!(Instant::now() < deadline, "Missing folder merge confirmation");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(conflict.directory);
        crate::sftp::resolve_upload_conflict(&terminal, &task, &conflict.id, true).unwrap();
        let result = finish(&terminal);
        assert_eq!(result.state, TransferState::Done, "{:?}", result.error);
        assert_eq!(std::fs::read(_fixture.join("remote-files").join(remote_folder.trim_start_matches('/')).join("root.txt")).unwrap(), expected);
    }
    let target = dir.join("cancel.bin");
    std::fs::write(&target, b"preserve").unwrap();
    let task = crate::sftp::start(
        Arc::clone(&terminal),
        "/large.bin".into(),
        target.clone(),
        false,
        false,
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while crate::sftp::progress(&terminal).unwrap().unwrap().bytes == 0 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let active = crate::sftp::progress(&terminal).unwrap().unwrap();
    assert_eq!(active.state, TransferState::Running);
    assert!(active.bytes < active.total);
    assert_eq!(crate::sftp::list(&terminal, "/folder").unwrap().path, "/folder");
    crate::sftp::cancel(&terminal, &task);
    assert_eq!(finish(&terminal).state, TransferState::Cancelled);
    assert_eq!(std::fs::read(target).unwrap(), b"preserve");
    assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".termix-")));
    assert!(!crate::sftp::list(&terminal, "/")
        .unwrap()
        .entries
        .iter()
        .any(|e| e.name.starts_with(".termix-")));
    terminal.write(b"still-live\r").unwrap();
    receive(&terminal, "remote:still-live");
    manager.close(&id);
}
#[test]
fn sftp_queue_retains_fifo_order_and_cancels_waiting_jobs() {
    let Some((port, _fixture)) = fixture() else { return };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager.open(&probe.ticket, "trust", "", auth(AuthMethod::Password, "sftp-queue"), 80, 24).unwrap();
    let terminal = manager.get(&id).unwrap();
    let gate = terminal.remote.gate.blocking_lock();
    let download = |name| crate::sftp::start(
        Arc::clone(&terminal), "/hello.txt".into(), dir.join(name), false, false,
    ).unwrap();
    let first = download("first.txt");
    let deadline = Instant::now() + Duration::from_secs(8);
    while crate::sftp::queue_snapshot(&terminal).unwrap().active.is_none() {
        assert!(Instant::now() < deadline, "queue worker did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    let second = download("second.txt");
    let cancelled = download("cancelled.txt");
    let third = download("third.txt");
    let changed = download("changed.txt");
    assert_eq!(
        crate::sftp::queue_snapshot(&terminal).unwrap().queued.iter().map(|p| &p.id).collect::<Vec<_>>(),
        [&second, &cancelled, &third, &changed]
    );
    crate::sftp::cancel(&terminal, &cancelled);
    assert_eq!(crate::sftp::queue_snapshot(&terminal).unwrap().recent[0].state, TransferState::Cancelled);
    std::fs::write(dir.join("changed.txt"), b"keep local edits").unwrap();
    drop(gate);
    let deadline = Instant::now() + Duration::from_secs(15);
    while crate::sftp::has_work(&terminal) {
        assert!(Instant::now() < deadline, "queue did not drain");
        std::thread::sleep(Duration::from_millis(10));
    }
    let snapshot = crate::sftp::queue_snapshot(&terminal).unwrap();
    assert_eq!(snapshot.recent.iter().map(|p| &p.id).collect::<Vec<_>>(), [&changed, &third, &second, &first, &cancelled]);
    assert_eq!(snapshot.recent[0].error.as_deref(), Some("sftp_changed"));
    assert!(snapshot.recent[1..4].iter().all(|p| p.state == TransferState::Done));
    assert_eq!(std::fs::read(dir.join("changed.txt")).unwrap(), b"keep local edits");
    assert!(!dir.join("cancelled.txt").exists());
    assert_eq!(std::fs::read(dir.join("first.txt")).unwrap(), std::fs::read(dir.join("third.txt")).unwrap());
    manager.close(&id);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn remote_editor_roundtrip_conflicts_and_session_bound_tokens() {
    let Some((port, fixture)) = fixture() else {
        return;
    };
    let dir = directory();
    let manager = SshManager::new(dir.join("pins.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &probe.ticket,
            "trust",
            "",
            auth(AuthMethod::Password, "editor-test"),
            80,
            24,
        )
        .unwrap();
    let terminal = manager.get(&id).unwrap();
    let name = format!("editor-{}.txt", uuid::Uuid::new_v4());
    let remote = format!("/{name}");
    let fixture_file = fixture.join("remote-files").join(&name);
    std::fs::write(&fixture_file, "original ö\r\n").unwrap();
    assert!(terminal.remote.subsystem.lock().unwrap().is_none());
    assert!(crate::sftp::file_action(&terminal, &remote, "create").is_err());
    let fresh = format!("/empty-{}.txt", uuid::Uuid::new_v4());
    crate::sftp::file_action(&terminal, &fresh, "create").unwrap();
    let fresh_local = fixture
        .join("remote-files")
        .join(fresh.trim_start_matches('/'));
    assert_eq!(std::fs::metadata(&fresh_local).unwrap().len(), 0);
    crate::sftp::file_action(&terminal, &fresh, "delete").unwrap();
    assert!(!fresh_local.exists());
    let doc = crate::document::open(&terminal, &remote).unwrap();
    assert_eq!(doc.text, "original ö\r\n");
    let folder = format!("delete-{}", uuid::Uuid::new_v4());
    let local_folder = fixture.join("remote-files").join(&folder);
    std::fs::create_dir(&local_folder).unwrap();
    std::fs::write(local_folder.join("keep.txt"), "keep").unwrap();
    assert!(crate::sftp::file_action(&terminal, &format!("/{folder}"), "delete").is_err());
    assert!(local_folder.join("keep.txt").is_file());
    let renamed = format!("renamed-{folder}");
    let renamed_folder = fixture.join("remote-files").join(&renamed);
    std::fs::create_dir(&renamed_folder).unwrap();
    assert_eq!(
        crate::sftp::rename_entry(&terminal, &format!("/{folder}"), &renamed).unwrap_err(),
        "sftp_rename_exists"
    );
    assert!(local_folder.join("keep.txt").is_file());
    std::fs::remove_dir(&renamed_folder).unwrap();
    assert!(crate::sftp::rename_entry(&terminal, &format!("/{folder}"), "../invalid").is_err());
    crate::sftp::rename_entry(&terminal, &format!("/{folder}"), &renamed).unwrap();
    assert!(!local_folder.exists());
    assert_eq!(std::fs::read_to_string(renamed_folder.join("keep.txt")).unwrap(), "keep");
    let child = renamed_folder.join("nested");
    std::fs::create_dir(&child).unwrap();
    std::fs::write(child.join(".hidden.txt"), b"nested contents").unwrap();
    assert!(crate::sftp::start_deletion(Arc::clone(&terminal), "/".into()).is_err());
    assert!(crate::sftp::start_deletion(Arc::clone(&terminal), format!("/{renamed}/..")).is_err());
    assert!(child.join(".hidden.txt").is_file());
    let deep = (0..33).fold(renamed_folder.clone(), |parent, _| parent.join("d"));
    std::fs::create_dir_all(&deep).unwrap();
    let remote_folder = format!("/{renamed}");
    crate::sftp::start_deletion(Arc::clone(&terminal), remote_folder.clone()).unwrap();
    assert_eq!(finished_file_operation(&terminal).error.as_deref(), Some("sftp_too_many"));
    assert!(child.join(".hidden.txt").is_file());
    std::fs::remove_dir_all(renamed_folder.join("d")).unwrap();
    std::fs::write(child.join("slow-delete.txt"), b"fixture").unwrap();
    let deletion = crate::sftp::start_deletion(Arc::clone(&terminal), remote_folder.clone()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !fixture.join("deleting").is_file() {
        assert!(Instant::now() < deadline, "deletion did not reach the server");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(crate::sftp::list(&terminal, "/folder").unwrap().path, "/folder");
    let progress = crate::sftp::progress(&terminal).unwrap().unwrap();
    assert_eq!(progress.id, deletion);
    assert_eq!(progress.state, TransferState::Running, "list waited for the deletion");
    assert!(crate::sftp::set_transfer_paused(&terminal, &deletion, true).is_err());
    assert!(matches!(crate::monitor::sample(&terminal), Err(error) if error == "monitor_busy"));
    crate::sftp::cancel(&terminal, &deletion);
    std::fs::write(fixture.join("finish-delete-request"), []).unwrap();
    let cancelled = finished_file_operation(&terminal);
    assert_eq!(cancelled.state, TransferState::Cancelled);
    assert_eq!(cancelled.error.as_deref(), Some("sftp_delete_cancelled"));
    assert!(!child.join("slow-delete.txt").exists());
    assert!(child.is_dir());
    crate::sftp::start_deletion(Arc::clone(&terminal), remote_folder).unwrap();
    assert_eq!(finished_file_operation(&terminal).state, TransferState::Done);
    assert!(!renamed_folder.exists());
    assert_eq!(std::fs::read_to_string(&fixture_file).unwrap(), "original ö\r\n");
    crate::document::save(&terminal, &doc.token, "updated\r\n".into()).unwrap();
    assert_eq!(std::fs::read_to_string(&fixture_file).unwrap(), "updated\r\n");
    assert!(!std::fs::read_dir(fixture.join("remote-files"))
        .unwrap()
        .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".termix-")));

    if let Some(executable) = std::env::var_os("TERMIX_EDITOR_TEST_EXE") {
        crate::document::external(
            &terminal,
            &doc.token,
            executable.to_string_lossy().into_owned(),
            &dir,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match crate::document::reload_external(&terminal, &doc.token) {
                Ok(text) if text == "external fixture edit" => break,
                Ok(_) => {}
                // The editor can still be writing when the first read starts.
                Err(error) if error == "editor_local_changed" => {}
                Err(error) => panic!("Could not read the external editor copy: {error}"),
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        let recovered = crate::document::recovery_copies(&dir).unwrap();
        assert_eq!(recovered.len(), 1);
        assert!(recovered[0].active);
        assert_eq!(crate::document::discard_recovery(&dir, &recovered[0].id).unwrap_err(), "editor_recovery_active");
        assert_eq!(recovered[0].remote_path, doc.path);
        assert_eq!(std::fs::read_to_string(&recovered[0].local_path).unwrap(), "external fixture edit");
        let record = std::path::Path::new(&recovered[0].local_path).parent().unwrap()
            .parent().unwrap().join("recovery.json");
        let valid_record = std::fs::read(&record).unwrap();
        let mut invalid_record: serde_json::Value = serde_json::from_slice(&valid_record).unwrap();
        invalid_record["remotePath"] = serde_json::json!("/invalid\npath");
        std::fs::write(&record, serde_json::to_vec(&invalid_record).unwrap()).unwrap();
        assert!(crate::document::recovery_copies(&dir).unwrap().is_empty());
        std::fs::write(&record, valid_record).unwrap();
        let changed = crate::document::external_state(&terminal, &doc.token, "").unwrap();
        assert_eq!(changed.text.as_deref(), Some("external fixture edit"));
        assert!(
            crate::document::external_state(&terminal, &doc.token, &changed.digest)
                .unwrap()
                .text
                .is_none()
        );
        assert_ne!(
            std::fs::read_to_string(&fixture_file).unwrap(),
            "external fixture edit",
            "External editor must not auto-upload"
        );
    }
    std::fs::write(&fixture_file, "remote change").unwrap();
    assert_eq!(
        crate::document::save(&terminal, &doc.token, "my edit".into()).unwrap_err(),
        "editor_conflict"
    );
    assert_eq!(
        std::fs::read_to_string(&fixture_file).unwrap(),
        "remote change"
    );
    assert_eq!(
        crate::document::reload(&terminal, &doc.token).unwrap().text,
        "remote change"
    );
    for (prefix, expected_error) in [
        ("unsupported-replace-", None),
        ("unconfirmed-replace-", Some("sftp_replace_unconfirmed")),
        ("refuse-replace-", Some("sftp_replace_refused")),
    ] {
        let name = format!("{prefix}editor-{}.txt", uuid::Uuid::new_v4());
        let target = fixture.join("remote-files").join(&name);
        std::fs::write(&target, b"original").unwrap();
        let remote = crate::document::open(&terminal, &format!("/{name}")).unwrap();
        let result = crate::document::save(&terminal, &remote.token, "new contents".into());
        assert_eq!(result.err().as_deref(), expected_error, "{prefix}");
        let expected = if prefix == "refuse-replace-" { "original" } else { "new contents" };
        assert_eq!(std::fs::read_to_string(target).unwrap(), expected);
        crate::document::close(&terminal, &remote.token, false).unwrap();
    }
    assert!(crate::document::save(&terminal, "another-token", "no".into()).is_err());
    std::fs::write(&fixture_file, [0, 255, 0]).unwrap();
    assert!(crate::document::open(&terminal, &remote).is_err());
    assert!(crate::document::open(&terminal, "/large.bin").is_err());
    crate::document::close(&terminal, &doc.token, true).unwrap();
    assert!(crate::document::recovery_copies(&dir).unwrap().is_empty());
    assert!(crate::document::save(&terminal, &doc.token, "closed".into()).is_err());
    manager.close(&id);
}
#[test]
fn terminal_directory_follows_a_shell_without_sending_setup_input() {
    let Some((port, _)) = fixture() else { return };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager.open(&probe.ticket, "trust", "", auth(AuthMethod::Password, "folder-observer"), 80, 24).unwrap();
    let terminal = manager.get(&id).unwrap();
    let greeting = receive(&terminal, "fixture ready");
    assert!(greeting.windows(b"termix-cwd-pid=4242".len()).any(|part| part == b"termix-cwd-pid=4242"));
    assert_eq!(crate::sftp::terminal_directory(&terminal, 4242).unwrap(), "/");
    terminal.write(b"cd /folder\r").unwrap();
    receive(&terminal, "remote:cd /folder");
    assert_eq!(crate::sftp::terminal_directory(&terminal, 4242).unwrap(), "/folder");
    manager.close(&id);
}

#[test]
fn tcp_tunnels_forward_both_directions_and_stop_without_restarting_ssh() {
    let Some((port, _)) = fixture() else { return };
    use std::{
        io::{Read, Write},
        net::{Shutdown, TcpListener, TcpStream},
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
    };
    let echo = TcpListener::bind("127.0.0.1:0").unwrap();
    let echo_port = echo.local_addr().unwrap().port();
    echo.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let worker = std::thread::spawn(move || {
        while !done.load(Ordering::Acquire) {
            match echo.accept() {
                Ok((mut peer, _)) => {
                    std::thread::spawn(move || {
                        // Winsock accept inherits the listener\'s nonblocking mode.
                        // The fixture uses blocking reads with a bounded timeout.
                        peer.set_nonblocking(false).unwrap();
                        peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                        let mut buf = [0u8; 8192];
                        loop {
                            match peer.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    if peer.write_all(&buf[..n]).is_err() {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager
        .open(
            &probe.ticket,
            "trust",
            "",
            auth(AuthMethod::Password, "tunnel"),
            80,
            24,
        )
        .unwrap();
    let terminal = manager.get(&id).unwrap();
    receive(&terminal, "fixture ready");
    // Keep an active terminal while exercising the independent forwarder.
    terminal.ssh_session().keepalive_send().unwrap();
    let tunnels = crate::tunnels::Tunnels::default();
    for direction in ["local", "remote"] {
        let info = tunnels
            .start(
                id.clone(),
                terminal.clone(),
                crate::tunnels::Config {
                    direction: if direction == "local" { crate::tunnels::Direction::Local } else { crate::tunnels::Direction::Remote },
                    bind_ip: "127.0.0.1".into(),
                    bind_port: 0,
                    target_host: "127.0.0.1".into(),
                    target_port: echo_port,
                },
            )
            .unwrap();
        let address = format!("127.0.0.1:{}", info.config.bind_port);
        if direction == "local" {
            let gate = terminal.remote.gate.try_lock().unwrap();
            let mut waiting = TcpStream::connect(&address).unwrap();
            waiting.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            waiting.write_all(b"queued").unwrap();
            let mut reply = [0; 6];
            waiting.read_exact(&mut reply).unwrap();
            assert_eq!(&reply, b"queued");
            drop(gate);
        }
        let mut stream = TcpStream::connect(&address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let payload = vec![b'z'; 4 * 1024 * 1024];
        let mut writer = stream.try_clone().unwrap();
        writer
            .set_write_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let sending = payload.clone();
        let send = std::thread::spawn(move || {
            writer.write_all(&sending).unwrap();
            writer.shutdown(Shutdown::Write).unwrap();
        });
        std::thread::sleep(Duration::from_millis(250));
        let mut got = Vec::new();
        stream.read_to_end(&mut got).unwrap();
        send.join().unwrap();
        assert_eq!(
            got.len(),
            payload.len(),
            "Forwarded byte count differs for {direction}: {}",
            serde_json::to_string(&tunnels.list(&id)).unwrap()
        );
        assert!(got == payload, "Forwarded content differs for {direction}");
        let mut active = TcpStream::connect(&address).unwrap();
        active
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        active.write_all(b"active").unwrap();
        let mut check = [0u8; 6];
        active.read_exact(&mut check).unwrap();
        assert_eq!(&check, b"active");
        tunnels.stop(&info.id);
        let mut end = [0u8; 1];
        match active.read(&mut end) {
            Ok(0) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
                ) => {}
            other => panic!("Active forward did not stop: {:?}", other),
        }
        let until = Instant::now() + Duration::from_secs(3);
        while TcpStream::connect(&address).is_ok() {
            assert!(
                Instant::now() < until,
                "Tunnel listener remained after stop"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        terminal.write(b"tunnel-still-alive\r").unwrap();
        receive(&terminal, "remote:tunnel-still-alive");
    }
    let info = tunnels
        .start(
            id.clone(),
            terminal.clone(),
            crate::tunnels::Config {
                direction: crate::tunnels::Direction::Local,
                bind_ip: "127.0.0.1".into(),
                bind_port: 0,
                target_host: "127.0.0.1".into(),
                target_port: echo_port,
            },
        )
        .unwrap();
    manager.close(&id);
    let until = Instant::now() + Duration::from_secs(3);
    while TcpStream::connect(("127.0.0.1", info.config.bind_port)).is_ok() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
}

#[test]
fn tunnel_timeouts_leave_shell_and_sftp_usable() {
    let Some((port, _)) = fixture() else { return };
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let probe = manager.probe("127.0.0.1", port).unwrap();
    let id = manager.open(&probe.ticket, "trust", "", auth(AuthMethod::Password, "tunnel-timeout"), 80, 24).unwrap();
    let terminal = manager.get(&id).unwrap();
    receive(&terminal, "fixture ready");
    let tunnels = crate::tunnels::Tunnels::default();
    let mut config = crate::tunnels::Config {
        direction: crate::tunnels::Direction::Local,
        bind_ip: "127.0.0.1".into(),
        bind_port: 0,
        target_host: "127.0.0.1".into(),
        target_port: 1,
    };
    let local = tunnels.start(id.clone(), terminal.clone(), config.clone()).unwrap();
    let _peer = TcpStream::connect(("127.0.0.1", local.config.bind_port)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while tunnels.list(&id)[0].error.as_deref() != Some("tunnel_timeout") {
        assert!(Instant::now() < deadline, "Expected channel-open timeout");
        terminal.write(b"timeout-isolation\r").unwrap();
        receive(&terminal, "remote:timeout-isolation");
        assert_eq!(crate::sftp::list(&terminal, "/").unwrap().path, "/");
        std::thread::sleep(Duration::from_millis(100));
    }

    config.direction = crate::tunnels::Direction::Remote;
    config.bind_port = 1;
    assert_eq!(
        tunnels.start(id.clone(), terminal.clone(), config).err().as_deref(),
        Some("tunnel_timeout"),
    );
    terminal.write(b"listener-isolation\r").unwrap();
    receive(&terminal, "remote:listener-isolation");
    assert_eq!(crate::sftp::list(&terminal, "/").unwrap().path, "/");
    manager.close(&id);
}

#[test]
fn reserves_connection_capacity_before_credentials_can_be_saved() {
    let dir = directory();
    let manager = SshManager::new(dir.join("known-hosts.json"));
    let mut reservations: Vec<_> = (0..LIMIT).map(|_| manager.reserve_session().unwrap()).collect();
    assert!(matches!(manager.reserve_session(), Err(error) if error == "ssh_limit"));
    reservations.pop();
    assert!(manager.reserve_session().is_ok());
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn oversized_host_key_store_is_rejected_without_resetting_trust() {
    let dir = directory();
    let path = dir.join("known-hosts.json");
    let mut bytes = vec![b' '; MAX_KNOWN_HOSTS_BYTES + 1];
    bytes[..2].copy_from_slice(b"{}");
    std::fs::write(&path, &bytes).unwrap();
    let manager = SshManager::new(path.clone());
    assert!(matches!(manager.pins(), Err(error) if error == "known_hosts_invalid"));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn host_key_writers_share_the_same_os_lock() {
    let dir = directory();
    let pins = dir.join("known-hosts.json");
    let manager = SshManager::new(pins.clone());
    let first = manager.lock_pins().unwrap();
    let second = std::fs::OpenOptions::new().read(true).write(true)
        .open(pins.with_extension("lock")).unwrap();
    assert!(second.try_lock().is_err());
    drop(first);
    assert!(second.try_lock().is_ok());
    drop(second);
    std::fs::remove_file(pins.with_extension("lock")).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

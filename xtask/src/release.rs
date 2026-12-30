use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const BUNDLE: &str = "src-tauri/target/release/bundle";
const RECEIPT: &str = "release-manifest.json";
const SHA_SUMS: &str = "SHA256SUMS";
const UPDATE_MANIFEST: &str = "latest.json";
const UPDATE_TARGET: &str = "windows-x86_64-nsis";
const PROJECT: &str = "TomateMozzarella/TermiX";
const MANUAL_DOWNLOAD_RELEASES: &[&str] = &["0.15.0", "0.15.1", "0.16.0"];
#[path = "../../src-tauri/src/update_provenance.rs"]
mod provenance;

fn verify_provenance(root: &Path, installer: &Path, version: &str, commit: &str) -> Result<()> {
    let subject = asset(installer)?;
    ensure!(subject.name == provenance::installer_name(version) && provenance::valid_commit(commit), "invalid provenance subject");
    let result = provenance::verify_command(Path::new("gh"), installer, &root.join(provenance::PROOF), commit)
        .output().context("verify GitHub build provenance")?;
    ensure!(result.status.success(), "GitHub provenance verification failed: {}", String::from_utf8_lossy(&result.stderr));
    ensure!(provenance::matches_verified_subject(&result.stdout, version, &subject.sha256),
        "attestation repository ID, installer name or digest differs");
    Ok(())
}

fn verify_update_signature(installer: &Path, signature: &str, version: &str, public_key: &str) -> Result<()> {
    let key = minisign_verify::PublicKey::decode(&String::from_utf8(STANDARD.decode(public_key.trim())?)?)?;
    let signature = minisign_verify::Signature::decode(&String::from_utf8(STANDARD.decode(signature.trim())?)?)?;
    key.verify(&fs::read(installer)?, &signature, true)?;
    ensure!(
        signature.trusted_comment().split('\t').any(|field| field.strip_prefix("version:") == Some(version)),
        "update signature is not bound to the release version"
    );
    Ok(())
}

fn update_url(version: &str, filename: &str) -> String {
    format!("https://github.com/{PROJECT}/releases/download/v{version}/{filename}")
}

pub fn verify_upgrade(installer: &Path, version: &str, key: &Path) -> Result<()> {
    let signature = fs::read_to_string(installer.with_extension("exe.sig"))?;
    verify_update_signature(installer, &signature, version, &fs::read_to_string(key)?)?;
    println!("Verified the signed Windows installer for {version}.");
    Ok(())
}

fn signed_update(root: &Path, installer: &Path, version: &str) -> Result<PathBuf> {
    let key = env::var("TERMIX_UPDATER_PUBLIC_KEY").context("configure the updater public key")?;
    let signature_path = installer.with_extension("exe.sig");
    let signature = fs::read_to_string(&signature_path).context("missing signature from the Windows upgrade test")?;
    verify_update_signature(installer, &signature, version, &key)?;
    let filename = installer.file_name().and_then(|name| name.to_str()).context("installer filename")?;
    let path = root.join(UPDATE_MANIFEST);
    fs::write(&path, serde_json::to_vec_pretty(&serde_json::json!({
        "version": version,
        "platforms": { UPDATE_TARGET: { "signature": signature.trim(), "url": update_url(version, filename) } },
    }))?)?;
    Ok(path)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    version: String,
    commit: String,
    run_id: u64,
    files: Vec<Asset>,
}

#[derive(Deserialize, Serialize)]
struct Asset {
    name: String,
    sha256: String,
    bytes: u64,
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let result = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("run {program}"))?;
    ensure!(
        result.status.success(),
        "{program} failed: {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

fn version() -> Result<String> {
    let read = |file| -> Result<String> {
        let value: Value = serde_json::from_slice(&fs::read(file)?)?;
        Ok(value["version"]
            .as_str()
            .context("missing package version")?
            .to_owned())
    };
    let version = read("package.json")?;
    ensure!(
        Regex::new(r"^\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?$")?.is_match(&version),
        "invalid version"
    );
    ensure!(
        version == read("src-tauri/tauri.conf.json")?,
        "package versions differ"
    );
    Ok(version)
}

fn asset(path: &Path) -> Result<Asset> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_file(),
        "not a regular release file: {}",
        path.display()
    );
    let mut digest = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut digest)?;
    Ok(Asset {
        name: path
            .file_name()
            .and_then(|name| name.to_str())
            .context("invalid installer name")?
            .into(),
        sha256: format!("{:x}", digest.finalize()),
        bytes: meta.len(),
    })
}

fn checksum_list(manifest: &Manifest) -> String {
    manifest
        .files
        .iter()
        .map(|row| format!("{}  {}\n", row.sha256, row.name))
        .collect()
}

fn verify_portable(path: &Path, name: &str, version: &str) -> Result<()> {
    ensure!(
        name == format!("TermiX_{version}_x64-portable.zip"),
        "unexpected portable filename"
    );
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    use std::io::Read;
    file.take(64 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 64 * 1024 * 1024,
        "portable ZIP exceeds verification limit"
    );
    let archive = rawzip::ZipArchive::from_slice(&bytes)?;
    let mut actual = BTreeSet::new();
    for entry in archive.entries() {
        let entry = entry?;
        let name = std::str::from_utf8(entry.file_path().as_ref())?.to_owned();
        ensure!(actual.insert(name), "duplicate portable entry");
    }
    let required = BTreeSet::from([
        "TermiX.exe",
        "portable.flag",
        "README.txt",
        "termix-v3.ico",
        "THIRD_PARTY_LICENSES.txt",
    ]);
    ensure!(
        actual.len() as u64 == archive.entries_hint()
            && required.iter().all(|name| actual.contains(*name))
            && actual
                .iter()
                .all(|name| required.contains(name.as_str()) || name == "LICENSE.txt"),
        "unexpected portable files or included user data"
    );
    Ok(())
}

fn verify(root: &Path, version: &str, commit: &str, run_id: u64) -> Result<Vec<PathBuf>> {
    let receipt = root.join(RECEIPT);
    let manifest: Manifest = serde_json::from_slice(&fs::read(&receipt)?)?;
    ensure!(
        manifest.commit == commit && manifest.version == version && manifest.run_id == run_id,
        "installer receipt does not match the verified run"
    );
    let expected = match manifest.schema_version {
        1 => BTreeSet::from(["exe", "msi"]),
        2 => BTreeSet::from(["exe", "msi", "zip"]),
        3 => BTreeSet::from(["exe", "msi", "zip", "json"]),
        4 => BTreeSet::from(["exe", "msi", "zip", "jsonl"]),
        _ => bail!("unsupported installer receipt"),
    };
    ensure!(
        manifest.files.len() == expected.len(),
        "unexpected asset count"
    );
    let all_files = crate::files_under(root)?;
    let mut assets = Vec::new();
    let mut kinds = BTreeSet::new();
    for row in &manifest.files {
        ensure!(
            (row.name == UPDATE_MANIFEST || row.name == provenance::PROOF || row.name.contains(&format!("_{version}_")))
                && !row.name.contains(['/', '\\', ':'])
                && !row.name.chars().any(char::is_control),
            "invalid installer name"
        );
        let ext = Path::new(&row.name)
            .extension()
            .and_then(|ext| ext.to_str())
            .context("missing asset extension")?;
        ensure!(
            expected.contains(ext) && kinds.insert(ext) && (ext != "json" || row.name == UPDATE_MANIFEST)
                && (ext != "jsonl" || row.name == provenance::PROOF),
            "unexpected installer type"
        );
        let mut matches = all_files.iter().filter(|entry| {
            entry
                .file_name()
                .is_some_and(|name| name == row.name.as_str())
        });
        let path = matches.next().context("missing installer asset")?;
        ensure!(matches.next().is_none(), "ambiguous installer asset");
        let actual = asset(path)?;
        ensure!(
            actual.bytes == row.bytes && actual.sha256 == row.sha256,
            "installer hash or size differs from receipt"
        );
        if ext == "zip" {
            verify_portable(path, &row.name, version)?;
        }
        assets.push(path.to_owned());
    }
    if manifest.schema_version == 3 {
        let installer = assets.iter().find(|path| path.extension().is_some_and(|ext| ext == "exe"))
            .context("missing updater installer")?;
        let filename = installer.file_name().and_then(|name| name.to_str()).context("installer filename")?;
        let metadata = assets.iter().find(|path| path.file_name().is_some_and(|name| name == UPDATE_MANIFEST))
            .context("missing signed update manifest")?;
        let data: Value = serde_json::from_slice(&fs::read(metadata)?)?;
        ensure!(data["version"] == version
            && data["platforms"].as_object().is_some_and(|platforms| platforms.len() == 1)
            && data["platforms"][UPDATE_TARGET]["url"] == update_url(version, filename),
            "update metadata does not point to this release EXE");
        let signature = data["platforms"][UPDATE_TARGET]["signature"].as_str().context("missing update signature")?;
        let key = env::var("TERMIX_UPDATER_PUBLIC_KEY").context("missing updater verification key")?;
        verify_update_signature(installer, signature, version, &key)?;
    }
    if manifest.schema_version == 4 {
        let installer = assets.iter().find(|path| path.extension().is_some_and(|ext| ext == "exe"))
            .context("missing attested installer")?;
        verify_provenance(root, installer, version, commit)?;
    }
    let checksums = root.join(SHA_SUMS);
    ensure!(
        fs::read_to_string(&checksums)?.replace("\r\n", "\n") == checksum_list(&manifest),
        "checksum list differs from receipt"
    );
    assets.extend([checksums, receipt]);
    Ok(assets)
}

pub fn record() -> Result<()> {
    let version = version()?;
    let root = Path::new(BUNDLE);
    let expected = [
        ("nsis", "-setup.exe"),
        ("msi", ".msi"),
        ("portable", "-portable.zip"),
    ];
    let mut files = Vec::new();
    for (folder, suffix) in expected {
        for entry in fs::read_dir(root.join(folder))? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().ends_with(suffix) {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    ensure!(files.len() == 3, "expected EXE, MSI and portable ZIP");
    let updater_required = env::var("GH_REPO").is_ok_and(|repo| repo.eq_ignore_ascii_case(PROJECT));
    let attested = root.join(provenance::PROOF).is_file();
    let signed = !attested && !MANUAL_DOWNLOAD_RELEASES.contains(&version.as_str())
        && (updater_required || env::var("TERMIX_UPDATER_PUBLIC_KEY").is_ok_and(|key| !key.trim().is_empty()));
    if attested {
        files.push(root.join(provenance::PROOF));
    } else if signed {
        let installer = files.iter().find(|path| path.extension().is_some_and(|ext| ext == "exe"))
            .context("missing installer for signing")?;
        files.push(signed_update(root, installer, &version)?);
    }
    let commit = output("git", &["rev-parse", "HEAD"])?;
    let run_id = env::var("GITHUB_RUN_ID")?.parse()?;
    let files = files
        .iter()
        .map(|path| asset(path))
        .collect::<Result<Vec<_>>>()?;
    let receipt = Manifest {
        schema_version: if attested { 4 } else if signed { 3 } else { 2 },
        version,
        commit,
        run_id,
        files,
    };
    fs::write(
        root.join(RECEIPT),
        serde_json::to_string_pretty(&receipt)? + "\n",
    )?;
    fs::write(root.join(SHA_SUMS), checksum_list(&receipt))?;
    verify(root, &receipt.version, &receipt.commit, run_id)?;
    println!("Recorded installer hashes for {}", receipt.commit);
    Ok(())
}

fn github(endpoint: &str) -> Result<Value> {
    Ok(serde_json::from_str(&output("gh", &["api", endpoint])?)?)
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    Ok(value[key]
        .as_array()
        .with_context(|| format!("missing GitHub field {key}"))?)
}

pub fn publish() -> Result<()> {
    let repo = env::var("GH_REPO")?;
    let commit = env::var("TERMIX_COMMIT")?;
    ensure!(
        Regex::new(r"^[a-f0-9]{40}$")?.is_match(&commit),
        "invalid source commit"
    );
    ensure!(
        Regex::new(r"^[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+$")?.is_match(&repo),
        "invalid GitHub repository"
    );
    let prefix = format!("repos/{repo}");
    let head = || github(&format!("{prefix}/git/ref/heads/main"));
    if head()?["object"]["sha"] != commit {
        println!("main moved; wait for its verified build");
        return Ok(());
    }
    let version = version()?;
    let tag = format!("v{version}");
    if let Ok(existing) = output(
        "gh",
        &[
            "release", "view", &tag, "--repo", &repo, "--json", "isDraft",
        ],
    ) {
        let existing: Value = serde_json::from_str(&existing)?;
        ensure!(existing["isDraft"] == false, "existing draft needs review");
        println!("{tag} already exists; keeping original assets and tag");
        return Ok(());
    }
    if let Ok(tag_commit) = output(
        "git",
        &["rev-parse", "--verify", &format!("{tag}^{{commit}}")],
    ) {
        ensure!(
            tag_commit == commit,
            "existing tag refers to another commit"
        );
    }
    let repo_id = github(&prefix)?["id"]
        .as_u64()
        .context("missing repository ID")?;
    let matches_run = |run: &Value| {
        run["path"] == ".github/workflows/windows-build.yml"
            && run["head_sha"] == commit
            && run["status"] == "completed"
            && run["conclusion"] == "success"
            && run["head_repository"]["id"] == repo_id
            && run["head_branch"] == "main"
            && matches!(run["event"].as_str(), Some("push" | "workflow_dispatch"))
    };
    let run_id = env::var("TERMIX_BUILD_RUN").unwrap_or_default();
    let candidates = if run_id.is_empty() {
        array(
            &github(&format!(
                "{prefix}/actions/runs?head_sha={commit}&per_page=100"
            ))?,
            "workflow_runs",
        )?
        .to_vec()
    } else {
        let id = run_id.parse::<u64>().context("invalid build ID")?;
        vec![github(&format!("{prefix}/actions/runs/{id}"))?]
    };
    let run = candidates
        .iter()
        .find(|run| matches_run(run))
        .context("no successful build for this exact commit")?;
    let id = run["id"].as_u64().context("missing build ID")?;
    let jobs = github(&format!("{prefix}/actions/runs/{id}/jobs?per_page=100"))?;
    for required in ["frontend", "windows", "linux-metrics"] {
        ensure!(
            array(&jobs, "jobs")?
                .iter()
                .any(|job| job["name"] == required && job["conclusion"] == "success"),
            "required job {required} did not succeed"
        );
    }
    let artifacts = github(&format!("{prefix}/actions/runs/{id}/artifacts"))?;
    ensure!(
        array(&artifacts, "artifacts")?
            .iter()
            .any(|entry| entry["name"] == "TermiX-Windows-Installer" && entry["expired"] == false),
        "installer artifact missing or expired"
    );
    let root = Path::new("release-assets");
    fs::create_dir(root).context("create isolated release download directory")?;
    output(
        "gh",
        &[
            "run",
            "download",
            &id.to_string(),
            "--repo",
            &repo,
            "--name",
            "TermiX-Windows-Installer",
            "--dir",
            "release-assets",
        ],
    )?;
    let assets = verify(root, &version, &commit, id)?;
    ensure!(
        MANUAL_DOWNLOAD_RELEASES.contains(&version.as_str()) || !repo.eq_ignore_ascii_case(PROJECT)
            || assets.iter().any(|path| path.file_name().is_some_and(|name| name == provenance::PROOF)),
        "the TermiX release requires verified GitHub build provenance"
    );
    let url = format!("https://github.com/{repo}");
    let downloads = format!("{url}/releases/download/{tag}");
    let notes = fs::read_to_string(format!("docs/releases/{tag}.md"))?;
    let (heading, body) = notes
        .split_once('\n')
        .context("release notes are missing a body")?;
    let title = heading
        .strip_prefix("# ")
        .context("release title is missing")?
        .trim();
    let mut links = Vec::new();
    for (extension, label) in [
        ("exe", "EXE installer"),
        ("zip", "Portable ZIP"),
        ("msi", "MSI package"),
    ] {
        if let Some(path) = assets
            .iter()
            .find(|path| path.extension().is_some_and(|ext| ext == extension))
        {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .context("invalid installer filename")?;
            links.push(format!("[{label}]({downloads}/{name})"));
        }
    }
    let rendered = format!("## Downloads · Windows x64\n\n{}\n\n[SHA-256 checksums]({downloads}/{SHA_SUMS}) · [Build receipt]({downloads}/{RECEIPT})\n\n{}\n\n## Validation\n\n[Source commit]({url}/commit/{commit}) · [Successful checks]({url}/actions/runs/{id})\n",
        links.join(" · "), body.trim());
    let notes_file = "release-assets/notes.md";
    fs::write(notes_file, rendered)?;
    ensure!(
        head()?["object"]["sha"] == commit,
        "main moved during verification"
    );
    let mut create = vec![
        "release",
        "create",
        &tag,
        "--repo",
        &repo,
        "--target",
        &commit,
        "--title",
        title,
        "--notes-file",
        notes_file,
        "--draft",
    ];
    if version.contains('-') {
        create.push("--prerelease");
    }
    for asset in &assets {
        create.push(asset.to_str().context("non-UTF-8 asset path")?);
    }
    output("gh", &create)?;
    let flag = if version.contains('-') {
        "--prerelease"
    } else {
        "--latest"
    };
    println!(
        "{}",
        output(
            "gh",
            &[
                "release",
                "edit",
                &tag,
                "--repo",
                &repo,
                "--draft=false",
                flag
            ]
        )?
    );
    println!("Published {tag} from verified workflow {id} at {commit}");
    Ok(())
}

pub fn build_windows() -> Result<()> {
    ensure!(cfg!(windows), "Windows packaging requires Windows");
    let directory = Path::new("src-tauri/windows/generated");
    let verifier = directory.join(provenance::VERIFIER);
    ensure!(asset(&verifier)?.sha256 == provenance::VERIFIER_HASH, "installer verifier hash mismatch");
    let overlay = serde_json::json!({"bundle": {"resources": {
        "windows/generated/termix-update-verifier.exe": provenance::VERIFIER,
        "windows/generated/GITHUB_CLI_LICENSE.txt": "GITHUB_CLI_LICENSE.txt"
    }}}).to_string();
    let transient = Regex::new(r"(?i)http status: 5\d\d|connection reset|operation timed out")?;
    for attempt in 1..=3 {
        let mut child = Command::new("node")
            .args(["node_modules/@tauri-apps/cli/tauri.js", "build", "--config", &overlay])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().context("missing build stdout")?;
        let stderr = child.stderr.take().context("missing build stderr")?;
        let status = thread::scope(|scope| -> Result<_> {
            let relay = |reader: &mut dyn BufRead| -> Result<bool> {
                let mut buffer = Vec::new();
                let mut retry = false;
                while reader.read_until(b'\n', &mut buffer)? > 0 {
                    let line = String::from_utf8_lossy(&buffer);
                    print!("{line}");
                    retry |= transient.is_match(&line);
                    buffer.clear();
                }
                Ok(retry)
            };
            let out = scope.spawn(move || relay(&mut BufReader::new(stdout)));
            let err = scope.spawn(move || relay(&mut BufReader::new(stderr)));
            let status = child.wait()?;
            let out = out
                .join()
                .map_err(|_| anyhow::anyhow!("build output reader failed"))??;
            let err = err
                .join()
                .map_err(|_| anyhow::anyhow!("build error reader failed"))??;
            Ok((status, out || err))
        })?;
        if status.0.success() {
            return Ok(());
        }
        ensure!(
            attempt < 3 && status.1,
            "Windows packaging failed: {}",
            status.0
        );
        println!("Transient packaging download failure. Retry {attempt} of 2.");
        thread::sleep(Duration::from_secs(5 * attempt));
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    const VERSION: &str = "0.14.3";
    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = env::temp_dir().join(format!(
                "termix-receipt-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn installers(&self) -> Manifest {
            let files = ["TermiX_0.14.3_x64-setup.exe", "TermiX_0.14.3_x64_en-US.msi"]
                .into_iter()
                .map(|name| {
                    let path = self.0.join(name);
                    fs::write(&path, "test installer").unwrap();
                    asset(&path).unwrap()
                })
                .collect();
            Manifest {
                schema_version: 1,
                version: VERSION.into(),
                commit: SHA.into(),
                run_id: 42,
                files,
            }
        }
        fn save(&self, manifest: &Manifest) {
            fs::write(self.0.join(RECEIPT), serde_json::to_vec(manifest).unwrap()).unwrap();
            fs::write(self.0.join(SHA_SUMS), checksum_list(manifest)).unwrap();
        }
        fn check(&self) -> Result<Vec<PathBuf>> {
            verify(&self.0, VERSION, SHA, 42)
        }
        fn portable(&self, extra: Option<&str>) -> Asset {
            let path = self.0.join("TermiX_0.14.3_x64-portable.zip");
            let file = fs::File::create(&path).unwrap();
            let mut writer = rawzip::ZipArchiveWriter::new(file);
            for name in [
                "TermiX.exe",
                "portable.flag",
                "README.txt",
                "termix-v3.ico",
                "THIRD_PARTY_LICENSES.txt",
                "LICENSE.txt",
            ]
            .into_iter()
            .chain(extra)
            {
                let (mut entry, config) = writer.new_file(name).start().unwrap();
                let mut data = config.wrap(&mut entry);
                data.write_all(b"fixture").unwrap();
                let (_, descriptor) = data.finish().unwrap();
                entry.finish(descriptor).unwrap();
            }
            writer.finish().unwrap();
            asset(&path).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn signed_update_rejects_tampered_bytes_and_a_different_version() {
        // Generated with the Tauri CLI for the bytes "test installer" and version 0.15.1.
        const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDhEQUE0MkQ0MDcyODVCNjIKUldSaVd5Z0gxRUtxamJoU3JlcG9oaHd6TDd6Znc4emtkS054VGZsTTRmbVNsQkxUT3Jud0NXU3UK";
        const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSaVd5Z0gxRUtxalFCSWJhWnA2dXpneFJEMTdQSjI1YmZkVUJ5cHlhdFZpMExyZGJjN1lkZHNmck83ZzNKODVXMUZ2V3dnZEVJenYrL0JrQkxBOVo1NzJWckttdVlZQ1FRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MzgyMDY2CWZpbGU6c2FtcGxlLmV4ZQl2ZXJzaW9uOjAuMTUuMQpFUTBuV202cktmcldFbTNhTnJZek51eVk5MkljWDdROUVlL2hZY29yK3RiU3ZmZ3cxdkY5MjJhcWhWNlFGWjdnME9jeXh4V1dRV29KVWt0WkVPUTVBQT09Cg==";
        let fixture = Fixture::new();
        fixture.installers();
        let installer = crate::files_under(&fixture.0).unwrap().into_iter()
            .find(|path| path.extension().is_some_and(|ext| ext == "exe")).unwrap();
        verify_update_signature(&installer, SIGNATURE, "0.15.1", KEY).unwrap();
        assert!(verify_update_signature(&installer, SIGNATURE, "0.15.2", KEY).is_err());
        fs::write(&installer, "changed installer").unwrap();
        assert!(verify_update_signature(&installer, SIGNATURE, "0.15.1", KEY).is_err());
    }

    #[test]
    fn exact_source_receipt_accepts_only_the_expected_files() {
        let fixture = Fixture::new();
        let mut receipt = fixture.installers();
        fixture.save(&receipt);
        assert_eq!(fixture.check().unwrap().len(), 4);
        receipt.schema_version = 2;
        receipt.files.push(fixture.portable(None));
        fixture.save(&receipt);
        assert_eq!(fixture.check().unwrap().len(), 5);
        for extra in ["data/commands.json", "README.txt"] {
            receipt.files[2] = fixture.portable(Some(extra));
            fixture.save(&receipt);
            assert!(
                fixture.check().is_err(),
                "accepted unexpected ZIP entry {extra}"
            );
        }
    }

    #[test]
    fn rejects_wrong_source_stale_run_and_traversal() {
        let fixture = Fixture::new();
        let mut receipt = fixture.installers();
        receipt.commit = "b".repeat(40);
        fixture.save(&receipt);
        assert!(fixture.check().is_err());
        receipt.commit = SHA.into();
        receipt.run_id = 41;
        fixture.save(&receipt);
        assert!(fixture.check().is_err());
        receipt.run_id = 42;
        receipt.files[0].name = format!("../{}", receipt.files[0].name);
        fixture.save(&receipt);
        assert!(fixture.check().is_err());
    }

    #[test]
    fn rejects_tampered_checksums_missing_and_changed_installers() {
        let fixture = Fixture::new();
        let receipt = fixture.installers();
        fixture.save(&receipt);
        fs::write(fixture.0.join(SHA_SUMS), "bad digest").unwrap();
        assert!(fixture.check().is_err());
        fixture.save(&receipt);
        let installer = fixture.0.join(&receipt.files[0].name);
        fs::write(&installer, "tampered").unwrap();
        assert!(fixture.check().is_err());
        fs::remove_file(installer).unwrap();
        assert!(fixture.check().is_err());
    }
}

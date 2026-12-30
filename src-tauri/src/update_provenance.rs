use serde_json::Value;
use std::{path::Path, process::Command};

pub const PROOF: &str = "update-provenance.jsonl";
pub const REPOSITORY: &str = "TomateMozzarella/TermiX";
pub const VERIFIER: &str = "termix-update-verifier.exe";
pub const VERIFIER_HASH: &str = "0f91a3524706cd8dd4842ba269d972952683e5380dbf73c86330195e7a6e8cab";
const REPOSITORY_ID: &str = "1442089112";
const WORKFLOW_IDENTITY: &str =
    "https://github.com/TomateMozzarella/TermiX/.github/workflows/windows-build.yml@refs/heads/main";

pub fn installer_name(version: &str) -> String {
    format!("TermiX_{version}_x64-setup.exe")
}

pub fn valid_commit(commit: &str) -> bool {
    commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn verify_command(cli: &Path, installer: &Path, proof: &Path, commit: &str) -> Command {
    let mut command = Command::new(cli);
    command.args(["attestation", "verify"]).arg(installer)
        .args(["--repo", REPOSITORY, "--hostname", "github.com", "--cert-identity", WORKFLOW_IDENTITY,
            "--source-ref", "refs/heads/main", "--source-digest", commit, "--deny-self-hosted-runners",
            "--predicate-type", "https://slsa.dev/provenance/v1", "--format", "json", "--bundle"])
        .arg(proof);
    command
}

// Only consume output after the verifier has exited successfully. Enforce the
// stable ID as well as the repository name, and bind the digest to its release name.
pub fn matches_verified_subject(output: &[u8], version: &str, hash: &str) -> bool {
    let Ok(results) = serde_json::from_slice::<Vec<Value>>(output) else { return false };
    let expected = installer_name(version);
    results.iter().any(|entry| {
        let result = &entry["verificationResult"];
        result["signature"]["certificate"]["sourceRepositoryIdentifier"] == REPOSITORY_ID
            && result["statement"]["subject"].as_array().is_some_and(|subjects| {
                subjects.len() == 1 && subjects[0]["name"] == expected
                    && subjects[0]["digest"]["sha256"] == hash
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_acceptance_binds_repository_id_installer_name_and_digest() {
        let mut result = serde_json::json!([{"verificationResult": {
            "signature": {"certificate": {"sourceRepositoryIdentifier": REPOSITORY_ID}},
            "statement": {"subject": [{"name": installer_name("0.16.1"), "digest": {"sha256": "digest"}}]}
        }}]);
        let check = |value: &Value, version, digest| matches_verified_subject(
            &serde_json::to_vec(value).unwrap(), version, digest,
        );
        assert!(check(&result, "0.16.1", "digest"));
        assert!(!check(&result, "0.16.2", "digest"));
        assert!(!check(&result, "0.16.1", "other"));
        result[0]["verificationResult"]["signature"]["certificate"]["sourceRepositoryIdentifier"] =
            Value::String("999".into());
        assert!(!check(&result, "0.16.1", "digest"));
    }
}

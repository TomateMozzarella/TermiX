use anyhow::{bail, Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

mod ipc;
mod release;

fn files_under(path: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut dirs = vec![path.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                dirs.push(entry.path());
            } else {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("missing repository root")?;
    env::set_current_dir(root)?;
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [task] if task == "generate-ipc" => ipc::run(false),
        [task] if task == "check-ipc" => ipc::run(true),
        [task] if task == "build-windows" => release::build_windows(),
        [task] if task == "release-receipt" => release::record(),
        [task] if task == "publish-release" => release::publish(),
        [task, installer, version, public_key] if task == "verify-upgrade" =>
            release::verify_upgrade(Path::new(installer), version, Path::new(public_key)),
        _ => bail!(
            "expected generate-ipc, check-ipc, build-windows, release-receipt, publish-release or verify-upgrade"
        ),
    }
}

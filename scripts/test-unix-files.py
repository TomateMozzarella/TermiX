"""Test the production Unix file-open policy without linking the desktop UI."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[1]
desktop_lock = root / "src-tauri" / "Cargo.lock"
lock = tomllib.loads(desktop_lock.read_text(encoding="utf-8"))
packages = {p["name"]: p["version"] for p in lock["package"]}
sources = root / "src-tauri" / "src" / "local_files.rs"
manifest = [
    '[package]',
    'name = "termix-unix-file-tests"',
    'version = "0.0.0"',
    'edition = "2021"',
    '[lib]',
    'path = ' + json.dumps(str(sources)),
    '[dependencies]',
    f'libc = "={packages["libc"]}"',
    f'serde = {{ version = "={packages["serde"]}", features = ["derive"] }}',
    f'uuid = {{ version = "={packages["uuid"]}", features = ["v4"] }}',
]
with tempfile.TemporaryDirectory(prefix="termix-unix-tests-") as directory:
    path = Path(directory) / "Cargo.toml"
    path.write_text("\n".join(manifest) + "\n", encoding="utf-8")
    # Seed resolution with the desktop lock so pinned, yanked versions still resolve.
    shutil.copyfile(desktop_lock, path.with_name("Cargo.lock"))
    subprocess.run(["cargo", "test", "--manifest-path", str(path)], check=True)

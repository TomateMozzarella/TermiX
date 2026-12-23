"""Verify the explicit Rust command, allowlist and frontend service names."""
from pathlib import Path
import re
import tomllib

root = Path(__file__).resolve().parents[1]
rust = root / "src-tauri/src"
definitions = set()
for file in (rust / "commands").glob("*.rs"):
    names = re.findall(r"(?m)^#\[tauri::command\]\s*pub (?:async )?fn (\w+)", file.read_text(encoding="utf-8"))
    definitions.update((file.stem, name) for name in names)

registered = set(re.findall(r"commands::(\w+)::(\w+)", (rust / "lib.rs").read_text(encoding="utf-8")))
allowed = {
    command
    for permission in tomllib.loads((root / "src-tauri/permissions/app.toml").read_text(encoding="utf-8"))["permission"]
    for command in permission.get("commands", {}).get("allow", [])
}
commands = {name for _, name in registered}
invoke_pattern = re.compile(r'\binvoke(?:<[^()]*?>)?\(\s*["\']([a-z0-9_]+)["\']')
frontend = set()
outside = []
for file in (root / "src").rglob("*.ts*"):
    calls = set(invoke_pattern.findall(file.read_text(encoding="utf-8")))
    frontend.update(calls)
    if calls and file.parent.name != "services":
        outside.append(str(file.relative_to(root)))

assert definitions == registered, f"Unregistered or missing handlers: {definitions ^ registered}"
assert commands == allowed, f"Permission mismatch: {commands ^ allowed}"
assert frontend == commands, f"Frontend service mismatch: {frontend ^ commands}"
assert not outside, f"Direct component IPC: {outside}"
print(f"Verified {len(commands)} IPC commands, permissions and frontend services")

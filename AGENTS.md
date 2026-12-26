# TermiX: contributor instructions

## Work with focused context

- Start with the requested outcome. For bugs, use the actual behavior, expected behavior and a reproduction or acceptance check. A clear one-line task is enough; don't demand a template or a project recap. Ask only when missing information would materially change the result.
- Read the relevant code, nearby tests and this file first. Expand the search if the cause crosses boundaries. Read only the sections of [the roadmap](docs/ROADMAP.md) or [README](README.md) needed for the task; don't load the full project history, generated output or long logs by default. In logs, start with the first relevant error and nearby lines.
- Make the smallest complete change. Avoid unrelated refactors, dependencies and reformatting. Add or update a regression test where practical. Run focused tests during iteration; run broader checks when shared behavior is affected and the full required CI before release. Report what actually ran and what could not be verified.
- After changing Rust IPC declarations, regenerate the TypeScript bindings with `cargo run --locked --manifest-path xtask/Cargo.toml -- generate-ipc`. CI checks the generated contract against the handlers, permissions and frontend services.
- Edit the repository rather than pasting entire files into chat, unless requested. Finish with the result, changed files, tests and open points. If handing off, give the commit, the unresolved issue and the next step.

## Project context

- Windows 11 first; preserve future Linux portability. Tauri 2 and Rust own processes, transports, credentials and persistence. React/TypeScript and xterm.js render the UI over narrow typed IPC. Preserve session data unless a deliberate migration is tested; validate and atomically replace non-secret preferences.
- Check the current release and the roadmap's opening status when the task depends on a version or milestone. Shipped features and historical requests are not a backlog. [Release history](https://github.com/TomateMozzarella/TermiX/releases) · [Earlier contributor notes](https://github.com/TomateMozzarella/TermiX/blob/34b1b5a9679677eb273ca740e80c3f67b26daf4b/AGENTS.md).
- Keep existing actions, English/German UI (English default), system/dark/light themes with readable contrast and a stable workspace. Appearance and layout changes must not restart shells. Setup chooses language first, then shell, appearance and editor; all are editable later. Keep Monaco local and lazy-loaded and allow a configured external editor such as Notepad++. Retain the shared logo and Windows installer icon; do not clear global icon caches or restart Explorer.

## Security and behavior to preserve

- Verify SSH host keys before credentials are used; new or changed keys require explicit confirmation. Saved passwords are opt-in and use Windows Credential Manager; prefer the SSH agent or existing encrypted key files for key authentication. Never persist secrets in JSON or browser storage, log credentials or package user data. Do not infer an SSH port from HTTP(S).
- Use least privilege and auditable dependencies. Do not weaken script CSP or add arbitrary IPC/monitor commands. Monitoring stays read-only. Workspace restore must not run commands, restore tunnels automatically or bypass SSH verification.
- Multi-Execute requires preview and confirmation of explicit recipients. Keep terminal clipboard consent and multi-line confirmation. Remote content conflicts must block overwrites, and external-editor transfers require explicit approval; do not execute editor paths during setup. Do not treat upload recovery as equivalent to download resume. See the roadmap for workflow limits and its security requirements.

## Delivery on main

- Integrate completed work directly on `main`. For application changes, verify the automatic Windows build starts and test the exact source. Publish only after required checks and source/hash receipt pass; never overwrite existing release tags or assets. Docs-only changes do not bump versions or rebuild releases.
- When publication is requested, a commit message ending in `[windows-release]` on `main` requests packaging and publication after the required checks pass. Use the marker only on the source intended for release. Manual workflow dispatch remains available.
- Keep the installer and portable packages working, including upgrade/data preservation and the `.ico` bundle. Update the roadmap, README, release notes and visual material when relevant. Link to downloadable GitHub Release assets (EXE, MSI, portable ZIP), not instructions to compile locally; provide the EXE directly where appropriate if a private artifact link fails.
- For each release, review the English and German README, feature lists, screenshots and demo GIF against the published app. Regenerate stale media from the built UI with mock data using [the project media workflow](docs/media/README.md). For an active release run, publish docs-only follow-up on `main` after the installer is available.
- Separate published behavior, tests actually run and manual checks still open. CI success is not an independent security audit.

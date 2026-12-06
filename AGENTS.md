# Codex / AI contributor instructions for TermiX

## Delivery on main
For each completed application update, push directly to main and verify that the automatic Windows build starts. Update the relevant product docs, release notes and project media with the same change. Keep docs-only pushes lightweight and preserve published release tags and assets.

Read [docs/ROADMAP.md](docs/ROADMAP.md) and [README.md](README.md) before changing code. The roadmap is the authoritative handoff for product goals, verified current state, milestone ordering, security requirements, and decisions from user discussions.

## Current verified baseline: v0.12.4

[v0.12.4](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.4) is the latest published Windows x64 release (2026-11-29). The [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/46285809196) passed for source commit `4c5d199d049734c6114c3ed14b47b9f83fcc9496`. GitHub Releases provides the EXE installer, MSI, portable ZIP, checksums and build receipt.

- A saved SSH session can sign in with an opt-in Windows Credential Manager password after host-key verification. New or changed host keys still require confirmation; missing or rejected passwords fall back to manual sign-in.
- The integrated editor briefly retries an open when SFTP or monitoring is busy and keeps identically named files in separate tabs by full path.
- [v0.11.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.11.0) shipped Multi-Execute: preview the targets and confirm before sending a command to at least two ready terminals in the visible split (up to six panes).
- [v0.12.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.0) shipped detached live terminals, adjustable and remembered split layouts, third-party session import, read-only monitoring on additional host OSes, and saved RDP sessions that launch Windows Remote Desktop. RDP is not embedded.
- [v0.12.2](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.2) shipped editor search and comparison with local read-only tabs; [v0.12.3](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.3) shipped Windows clipboard paste with consent and multi-line confirmation.

Before picking the next milestone, read the latest user request and check the current release and source. Do not treat historical plans as unshipped work or CI success as proof of manual interoperability or an independent security audit.

## Historical milestone: v0.10
v0.10.0 is implemented, integrated into main and published on 2026-11-08. Delivered: local/remote SSH tunnels, recursive folder upload, readable light mode, larger fixed-size settings, direct saved commands, optional aggregated external-file reminders, compact grouped tab menus and a factual SSH welcome. Keep the language split. No automatic command execution, external upload or tunnel restoration.

Application/tag commit `ce50cc0bb73cda73573aeed3a880bc6f80affe19`; [build 42489925990](https://github.com/TomateMozzarella/TermiX/actions/runs/42489925990) passed 126 checks (41 native Windows, 36 frontend, 40 production browser, 8 receipt checks and one exact Linux collector check). Both 4 MiB tunnel directions, active stop and SSH continuity passed, as did recursive SFTP content/empty-directory/overwrite checks. EXE/MSI packaging, a running-v0.9 upgrade preserving catalog/preferences/known-hosts/commands bytes, portable isolation and actual native close passed. [Publication 42491528367](https://github.com/TomateMozzarella/TermiX/actions/runs/42491528367) published the exact immutable EXE/MSI/portable ZIP. EXE SHA-256 `01777e131ac56cd93f6995195bbff510cbd32338055add010df556801d9c87e3` matches GitHub and the chat copy; portable ZIP SHA-256 `87e52cf6daaf7ee89fe38ba0accca93e4f9404e532b638098fc230df15893491`. Interactive folder-picker/gesture choices, broader interoperability and independent review remain manual validation areas.

The project uses direct delivery on main. Build and verify the exact application source before publishing; do not rebuild or replace release assets for docs-only follow-ups. Maintain the visual project README, screenshots/pointer demo and versioned changelogs.

## Historical milestone: v0.9
v0.9.0 is implemented, integrated into main and published on 2026-11-08. It fixes the installed terminal/Monaco runtime-style regressions and main-window close permission/guard coordination. Delivered: read-only Linux SSH monitoring, compact commands/context/double-click actions, SFTP mouse-back history, original safe external filenames, fixed-size scrollable settings, consistent rounded UI and up to six named existing terminal panes in a 3x2/2x3 grid. The displayed app version now derives from package.json.

Application/tag commit `4e54ab96b2ce798b1c0ee3aadc39ff1f65c041b2`; [build 42473674531](https://github.com/TomateMozzarella/TermiX/actions/runs/42473674531) passed 118 checks (37 native Windows, 36 frontend, 36 production browser, 8 receipt checks and one exact-collector check on real Linux). EXE/MSI packaging, a running-v0.8 upgrade preserving catalog/preferences/known-hosts/commands bytes, portable data/WebView isolation and a real native main-window close of the shipped portable app passed. [Publication 42475873920](https://github.com/TomateMozzarella/TermiX/actions/runs/42475873920) published the exact EXE/MSI/portable ZIP. EXE SHA-256 `38d79115a06f675ef9b2d3fc24f895debab99f2103a5d98a5fbdd347447616be` matches GitHub and the chat copy; portable ZIP SHA-256 `b352b8983c7185e279c7673d61a27944a47845fd1818712a61ee47bec7537c45`. Wider native gesture/editor/server interoperability, interactive uninstall choices, measured startup latency and independent review remain separate manual work.

At v0.9, Multi-Execute, non-Linux monitoring and adjustable/persistent split ratios were still follow-ups; see the current baseline above for their later delivery. Never disable script CSP protections to fix CSS, run arbitrary monitor commands, auto-upload edits or restart terminal processes during layout changes.

## Historical milestone: v0.8
The user requested v0.8 implementation on 2026-11-08: portable ZIP + installer in GitHub Releases, opt-in credential cleanup on EXE uninstall, saved command sidebar, compact SFTP icons/actions, no duplicate Files top button, styled first paint and nonmodal external editing with explicit transfer confirmation. This reprioritizes SSH tunnels to the following milestone. Portable data/WebView storage is executable-relative; Windows credentials remain on the PC in a separate portable namespace. Never package user data or auto-upload external edits. v0.8.0 is implemented, integrated into main and published on 2026-11-08.

Application/tag commit `81205dc3de017a3772955ecb9814ee8540efb8e9`; [build 42468504906](https://github.com/TomateMozzarella/TermiX/actions/runs/42468504906) passed 110 checks (35 native Windows, 35 frontend, 32 browser, 8 release-receipt), EXE/MSI packaging, a running-v0.7 upgrade with byte-identical catalog/preferences/known-hosts and portable startup from another working directory with isolated data/WebView. [Publication 42469661873](https://github.com/TomateMozzarella/TermiX/actions/runs/42469661873) published the exact EXE/MSI/portable ZIP. EXE SHA-256 `37cb0677fe93849221ecbb7e88774f922fc75d58e833092ec08af0a660244e24` matches GitHub and the chat copy. Portable ZIP SHA-256 `75a9db775685bea7eb9f96a1b6a9bd3ab14b5152d6e362c62c5e90597d45bf5e`. Interactive uninstall choices, wider editor/server interoperability and real startup timing remain manual validation items.

## Historical milestone: v0.7
**v0.7.0 is implemented, tested, integrated into main and published as a GitHub development prerelease (2026-11-04).** Application/tag commit: 1fe2f84a0412fb268b569351477f6cf25ef46131. Build 41901000165 passed 101 checks (31 native Windows, 34 frontend, 29 browser, 7 receipt tests), EXE/MSI packaging and an actual running-v0.6-to-v0.7 upgrade. Catalog/folders, preferences and known-hosts stayed byte-identical. Publication 41905892456 published the exact assets; EXE SHA-256 f632c2141da8e5847b1f9e2fda0fd93ead580991613cc1ac21c1ee7c4c94edf1 matches GitHub and the chat copy.

v0.7 adds direct external opening without Monaco or auto-upload; optional shared Sessions/SFTP navigation; expandable session/remote folders; categorized settings; visible find/replace, read-only comparison and editor maximize; richer context menus; two existing terminal panes; terminal search; a command palette and explicit-target memory-only snippets. Restoration saves bounded tab references/order/pins/colours and widths, never terminal output, commands or credentials. SSH reconnection always requires the normal explicit verification/authentication flow. Remote rendering is bounded and filters duplicate/cyclic paths. Keyboard focus and shortcut consumption are tested.

At v0.7, additional monitoring, recording, split restoration and detached windows had not yet shipped. Do not infer completion of configurable shortcuts or printing/output recording from terminal macros or scrollback export. Native gestures, interactive installer cancellation, broader interoperability and independent security review are separate validation areas. Browser tests use built production assets; the token-protected test preview lifecycle endpoint is not shipped.

## UX decisions and historical context
- 2026-11-04 v0.7 feedback is recorded and delivered as described above. MobaXterm screenshots are workflow references, not instructions to copy every tool. Default shared navigation stays left; separate SFTP placement is configurable. Snippets are deliberately memory-only in this first release.
- New v0.6 requirements: WebView2 HTML drag events, left/right and initial SFTP directory settings, context menus, ANSI/terminal contrast, installer close offer and upgrade preservation; see ROADMAP. Monaco must remain lazy/local, with no CDN, and remote content conflicts must block save.
- The user resumed implementation and main/release delivery on 2026-11-03; the previous planning-only pause is revoked.
- v0.5 shipped SFTP over the existing verified connection. Later releases added recursive transfer, a local pane, Explorer drag/drop, limited resumability and split/collapse restoration. See the roadmap for transfer limits; do not assume an interrupted upload survives reconnect.
- v0.4 includes editing sessions, folder assignment, favorites/recent/import/export, readable UI text/UI scaling independent of terminal font size, friendly pasted URL normalization to SSH hosts, and editor EXE configuration/detection with manual override. Preserve strict host-key verification and never silently infer SSH port 80/443 from HTTP(S).
- Integrate completed, tested milestones into main. Verify the exact source SHA and artifact hashes for published installers; label experimental releases as prereleases. Docs-only updates keep the version, tags and published assets unchanged.
- Modern, minimal, secure, fast and intuitive are persistent product priorities.
- English is the default; support English and German throughout the UI and settings. Setup asks language first, then shell, appearance and preferred editor; all remain editable later.
- Theme choices: automatic/system (default), dark and light. Support a few calm accent presets plus a custom colour with readable contrast. Appearance changes must not restart shells.
- Use a minimal flat >_ icon inspired by the user's terminal-symbol reference. Refresh this product's existing desktop/start-menu shortcuts with a separately named icon asset; do not clear global Windows icon caches or restart Explorer.
- Improve the Windows NSIS installer with matching icon, restrained header/sidebar artwork and English/German language choices. Do not claim modern web-style UI is possible in every native installer page.
- Preferred editor/path can be detected or selected manually. Monaco remains the default; v0.7 also offers direct configured external opening on a working copy. v0.8 detects stable external saves and asks to transfer; never execute editor paths during setup or auto-upload changes.
- Choose the default local shell in a first-run setup assistant, then change it in working settings. No raw shell dropdown in the sidebar.
- Use one shared logo source for the interface, title/taskbar icon and installer; preserve .ico bundling.
- Remove the floating top-bar “Bereit” label; keep a single meaningful footer status.
- Keep the dark interface consistent, readable and polished, including terminal scrollbars and font size. Changing settings must not restart running shells.
- Persist only typed non-secret preferences in Rust; validate and atomically replace settings. Test setup completion/relaunch, cancellation, save failures and tab continuity.

## Architecture
- Tauri 2 + Rust backend; React/TypeScript/Vite frontend; xterm.js renderer.
- Privileged processes and transports stay in Rust; UI uses narrowly scoped typed IPC.
- Preserve existing UI and session persistence unless migration is deliberate and tested.
- Windows 11 first, maintain future Linux portability.

## Required behavior
- Avoid security shortcuts: never persist secrets in JSON/localStorage, never auto-trust changed SSH host keys, never log passwords/private keys.
- Prefer the OS credential vault for opt-in saved passwords, and the SSH agent or existing encrypted key files for key authentication; see the roadmap.
- Use tests and CI for every milestone. Keep the Windows installer working; do not regress .ico bundle config.
- Prefer minimal, auditable dependencies; review privileges and error handling.
- Do not claim planned features are already implemented.
- User wants GitHub Releases with downloadable Windows installers backed by CI, not local compilation instructions. Also provide the EXE directly in chat outputs when possible because private artifact links previously produced browser 404 errors.
- Update docs/ROADMAP.md and README.md when milestones or verified behavior change.
- Monaco is the default integrated editor. Keep Notepad++ or another configured external editor selectable.

## Historical acceptance criteria for v0.2.0
Real interactive local shell in the app, streaming bidirectional PTY data, resize support, correct terminal cleanup, multi-tab behavior, Windows installer build and tested error handling. WSL/pwsh/Git Bash can be optional discovery after PowerShell/CMD.

### Recursive SFTP folder upload (2026-11-08)
Added to v0.10: native folder selection, nested files and empty directories, aggregate byte progress and cancellation. Replacement remains opt-in. Links and special files are skipped and counted; traversal is bounded to 10,000 entries and 32 levels. Completed files/directories remain after cancellation; the current partial file is cleaned up. This describes v0.10; later versions added Explorer drag/drop and limited recovery. See the roadmap for current behavior.

2026-11-08 workflow decision: user explicitly requests working directly on main and retiring old version branches. This supersedes PR-only work. Build the exact main commit and publish only after all required CI jobs and the source/hash receipt pass. Immutable tags/releases remain. Cleanup only expected old tips already contained in main. A redesigned README/project showcase with real UI captures and a labelled demonstration GIF is requested.
Release presentation decision (2026-11-08): every new release gets a concise highlight, clear EXE/MSI/portable downloads, grouped New/Improved/Fixed changes, upgrade notes, known limits and verified-source/checksum assets. Use actual screenshots when useful; do not claim planned work or unverified tests as delivered. Preserve already-published assets/tags.





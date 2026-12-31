# TermiX – Product Roadmap and Project Handoff

Last reviewed: 2026-12-31

## Current published baseline: v0.17.0

[v0.17.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.17.0) passed the [Windows build and upgrade](https://github.com/TomateMozzarella/TermiX/actions/runs/53017346584) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/53019624160). The verified EXE upgrade from v0.16.1 restarts TermiX and retains the catalog, workspace, preferences and known hosts.

## Previous published baseline: v0.16.1

[v0.16.1](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.16.1) passed the [Windows build and upgrade](https://github.com/TomateMozzarella/TermiX/actions/runs/52798458598) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/52802896204). The EXE supports one-click updates for later releases with verified GitHub build provenance. Install v0.16.1 manually to enable the flow. MSI and portable users continue to use GitHub downloads.

## Previous published baseline: v0.16.0

[v0.16.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.16.0) passed the [Windows build and upgrade](https://github.com/TomateMozzarella/TermiX/actions/runs/52788643423) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/52793105371). Windows Setup identifies the publisher as TermiX. The upgrade from v0.15.1 restarted the app and preserved the profile. See [Windows transport results](WINDOWS-TRANSPORT.md) for the forwarding tests, libssh2/russh comparison and installer decision.

## Previous published baseline: v0.15.1

[v0.15.1](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.15.1) passed the [Windows build and upgrade](https://github.com/TomateMozzarella/TermiX/actions/runs/52489437287) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/52494267422). Settings → Updates groups both notification options, shows the installed version beside the manual check and links to the Windows downloads. The upgrade smoke test verified an automatic restart and exact preservation of profiles. Public installation remains manual.

## Previous published baseline: v0.15.0

[v0.15.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.15.0) passed the [Windows build and upgrade](https://github.com/TomateMozzarella/TermiX/actions/runs/52308129637) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/52309741767). The EXE, MSI and portable ZIP are published with SHA-256 checksums and a build receipt. Settings → Updates checks for new versions and opens GitHub for manual installation.

## Previous published baseline: v0.14.8

[v0.14.8](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.8) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51962964255) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51964900029) for commit `81b7c19e25c4f3afc0e397a0e879abea68fb2daf`. The EXE, MSI and portable ZIP are published with SHA-256 digests and a build receipt. This release shows the terminal scrollbar and its native arrows when output overflows, insets clipboard notices and simplifies Help.

## v0.15.0 release scope

First implementation on `main`: adopt GPL-3.0-only for TermiX, enable release notifications for new or unset preferences, align the Help toolbar button, and show filenames on editor tabs while keeping full paths accessible. The release notice is remembered after dismissal or opening its release page. The Windows NSIS updater and per-connection SFTP transfer queue are implemented on main. v0.15.0 uses manual Windows downloads from GitHub Releases with SHA-256 checksums. The upgrade and restart passed on Windows CI with a disposable signing key. Production signing and in-app installation are deferred. Validate the queue on the Pi and Docker connections.

- Make GitHub release notifications enabled by default for new or unset preferences. Keep explicitly disabled preferences off and retain the toggle.
- Match the Help button's resting background to the other secondary toolbar buttons.
- Show only filenames and the unsaved-changes indicator on editor tabs, including duplicate filenames. Keep each file identified by its full path internally. Keep the full path in the tooltip and in the path display when the file is active.
- Ship Settings → Updates with a manual check, release notes, optional Windows notifications and GitHub downloads. Keep profile preservation and installer-upgrade checks in Windows CI.

### SFTP transfer queue and installed workflows

- Add a per-session queue for explicitly selected uploads and downloads. Keep one active transfer per connection, allow queued items and active transfers to be cancelled, and show each result without taking over the file browser. Reuse existing conflict and resume handling. Keep queued work within the live session.
- Exercise folder following, file replacement, navigation during transfers and disconnect recovery in the installed app on Pi and Docker. Use the existing SSH timing diagnostics to measure startup before working on performance.

The queue admits up to eight waiting jobs per live connection. It takes the target from the user's selection, uses the existing conflict prompts and verified download resume, and records the last eight results. Queued work is discarded on disconnect.

### Frontend, backend and release tooling

- Keep React responsible for interaction, rendering and editor state. Let the Rust updater service own release checks, update decisions, download and installation. Expose status and progress through the generated IPC contract.
- Start with Rust enums for a small set of stable preference choices such as theme and SFTP layout, and derive the TypeScript choices from that schema. Preserve existing serialized values and upgrade fixtures. Keep cosmetic UI state local and bring persisted settings into the Rust preference store when they need cross-window consistency.
- Consolidate portable archive staging and creation into the existing Rust xtask if it can preserve the current package and receipt checks. Keep the Windows installation smoke test and Paramiko test fixture where they exercise platform behavior directly.

### Windows updates with GitHub build provenance

- The installed Windows EXE offers a one-click download, verification, installation and restart. The first provenance-capable installer is applied manually. MSI and portable installations use the GitHub downloads.
- The release workflow attests the exact tested installer. TermiX verifies the artifact digest, stable repository ID, workflow, source commit and versioned installer name before setup starts. No TermiX signing secrets are needed.
- Validate successive public updates as new attested releases become available. Download cancellation, rejected artifacts, running work, installer restart and profile preservation are covered separately in CI.

See [Windows in-app updates](UPDATES.md) for workflow and recovery details.

## External review of v0.14.8

- The supplied review found no new critical issues in its scope. It confirmed the remaining update-notice, SSH lifecycle, persistence schema and portability work. The release plan below groups open findings by the behavior they affect.
- In v0.15, move update checks into Rust and remove the GitHub exception from WebView `connect-src` once the UI uses IPC. Mark a release as seen only after the user dismisses it or opens its release details. Test reopening TermiX after exiting without interacting with the notice.

## v0.16.0 — SSH transport and terminal responsiveness

- Compared libssh2 with a `russh` and Tokio prototype against the Windows loopback fixture. Keep libssh2 until the candidate has broader authentication, forwarding, recovery and SFTP-write coverage. See [measurements and decisions](WINDOWS-TRANSPORT.md).
- SSH forwarding uses a dedicated connection per tunnel. Windows integration tests cover both forwarding directions, stop and terminal/SFTP continuity after channel and listener startup timeouts. Event-driven forwarding remains a follow-up.
- Terminal read, write, resize and close now use an explicit local or SSH transport in the generated IPC contract on `main`. A binary Tauri-channel prototype verifies bounded delivery and consumer detach in process. WebView delivery and live handoff evaluation remain open.

- Evaluated Inno Setup and kept NSIS for v0.16. A future installer migration requires its own existing-install, profile preservation and signed-update restart tests.

## v0.17.0 — Session data and workspace maintenance

- SSH authentication, tunnel direction and state, and SFTP transfer state are typed in Rust and exposed in the generated IPC contract. Session validation uses protocol-specific branches and optional folder references. Existing profile JSON and imports preserve their wire format.
- Settings → SSH maintenance shows saved passwords and trusted host keys. Removal is explicit, rechecks saved profiles and requires active SSH connections to be closed. Windows Credential Manager enumeration and deletion are behind platform code.
- Workspace snapshots and the SSH maintenance panel have their own frontend modules. IPC failures retain their code and detail. The Windows upgrade test covers both saved profiles and their workspace references.
- The editor has a TermiX context menu and middle-click closes document tabs with the usual unsaved-changes confirmation. Folder following can be set per SSH profile, and multiline paste can remember approval for each profile.
- Keep the existing JSON store. Broader React and Win32 refactors can follow when a concrete workflow or port benefits. Linux and macOS desktop delivery remain deferred.

## Proposed v0.18.0 — SFTP synchronization

- Build on the transfer queue with one-way folder synchronization. Preview the changes, make deletions an explicit opt-in, retain conflict confirmation, and verify interrupted runs and changed files before retrying.
- Evaluate bidirectional sync after one-way workflows are reliable and conflict recovery is tested.

## Proposed v0.19.0 — Session organization and teams

- Add nested session folders with migration from flat folders, drag and drop, search across levels and import/export coverage.
- Start shared session management with read-only catalogs and explicit refresh. Share connection metadata and folder structure. Keep passwords, private keys and individual host-key trust decisions on each device. Evaluate writable collaboration separately with access control, change history and conflict resolution.
- Evaluate SQLite for local indexed search and connected session data using upgrade benchmarks and a tested recovery path. Keep local storage and cross-device sharing as separate design decisions.
- Detect installed Windows shells, preserve existing shell-profile IDs and allow a deliberate default selection. Test missing executables, GUI launch environments and custom shell paths.

## Proposed v0.21.0 — Additional connection types

- Add serial terminal support after testing enumeration, connection settings and unplug/reconnect behavior on real hardware.
- Evaluate X11 forwarding as an explicit SSH-session option. Verify compatibility with a local X server, authorization and session teardown before enabling it.
- Prototype embedded RDP while keeping the existing Windows Remote Desktop launcher available. Treat certificate validation, authentication and display/input behavior as acceptance criteria. Confirm scope and platform support before committing to delivery.

## Previous published baseline: v0.14.7

[v0.14.7](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.7) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51926887014) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51928239417) for commit `9102502a3905d8bd18d8dff624116b6e67098c5d`. The EXE, MSI and portable ZIP are published with SHA-256 digests and a build receipt.

## Previous published baseline: v0.14.6

[v0.14.6](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.6) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51832067019) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51834232030) for commit `1921dcc159c7746cd9aa9d88e1dabbf8de4bb825`. The EXE, MSI and portable ZIP are published with SHA-256 digests and a build receipt.

## Changes in v0.14.7

- Plain right-click opens the terminal context menu with Copy, Paste and Find. Ctrl+F opens search in the focused terminal. Menu paste retains clipboard consent and multiline confirmation.
- The New Connection dialog uses one address-feedback area for help, validated destinations and errors. The area keeps its height while a port or IPv6 address is being typed.
- Settings → Appearance offers an opt-in GitHub release check at startup and every six hours while TermiX is open. It shows a notice for newer stable versions and opens the project releases on request.
- Settings switches use a larger track and a centered thumb.

## Previous published baseline: v0.14.5


[v0.14.5](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.5) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51796096400) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51797539251) for commit `a1b110dc3baf51bdd07b9a66d65812f284718495`. All 58 native Windows tests and 98 browser tests passed. The public EXE, MSI and portable ZIP matched the published SHA-256 digests.

## Previous published baseline: v0.14.4

[v0.14.4](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.4) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51751729805) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51753749450) for commit `51bfc4ff23a92d418bd647587b4fc9b2d9cd18dc`. All 58 native Windows tests and 97 browser tests passed. The public EXE, MSI and portable ZIP matched the published SHA-256 digests.

## External v0.14.4 and v0.14.5 follow-up

- The supplied review reports no new concrete backend or security findings. It confirms cancellable recursive deletion, serialized SFTP channel startup, Windows recovery-directory cleanup and the deliberate folder merge confirmation.
- Longer-term work remains open: migrate string-backed session and preference fields to Rust enums with compatibility coverage, extract Win32 code when a second desktop platform needs it, and evaluate `russh` with Tokio for tunnel timeout isolation.
- v0.14.6 shipped the full-width themed terminal search, symmetric spacing in the single-pane view and settings tab glide across the same row.

## Previous published baseline: v0.14.3

[v0.14.3](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.3) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51669414944) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51672770495) for commit `1f8de26f1b851e06008c71bc3424f2d624e36300`. The Windows integration suite passed 58 tests and the local browser suite passed 97 tests. The public EXE, MSI and portable ZIP matched the published SHA-256 digests.

## Previous published baseline: v0.14.2

[v0.14.2](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.2) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51599600733) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51601692620) for commit `ffd22bf2c6f7311aaa2f21550a03855eac448907`. The EXE, MSI and portable ZIP were downloaded and their SHA-256 digests verified.

## Previous published baseline: v0.14.1

[v0.14.1](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.1) is the published Windows x64 baseline. The [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51592102317) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51593945794) passed for commit `cd1527392133c72ed83238cbabc06e4f8127dc9a`. The native suite passed 57 tests and the browser suite passed 93 tests. Windows installer and portable checks passed, and the public EXE matched its published SHA-256 digest.

## Previous published baseline: v0.14.0

[v0.14.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.14.0) passed the [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51560320943) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51561401862). The native suite passed 56 tests, the frontend unit suite 42 tests and the browser suite 91 tests.

## Previous published baseline: v0.13.2

[v0.13.2](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.13.2) passed its [Windows build](https://github.com/TomateMozzarella/TermiX/actions/runs/51133877577) and [publication checks](https://github.com/TomateMozzarella/TermiX/actions/runs/51135384127). The native suite passed 49 tests, the frontend unit suite 41 tests and the browser suite 87 tests.

- A saved SSH session can sign in with an opt-in Windows Credential Manager password after host-key verification. New or changed host keys still require confirmation; missing or rejected passwords fall back to manual sign-in.
- The integrated editor briefly retries an open when SFTP or monitoring is busy and keeps identically named files in separate tabs by full path.
- v0.12.5 fixes returning detached terminals without reopening the live xterm instance, and retries editor saves briefly while the SFTP channel is busy. Remote saves retain server-change checks and atomic staging-file replacement.
- [v0.11.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.11.0) shipped Multi-Execute: preview the targets and confirm before sending a command to at least two ready terminals in the visible split (up to six panes).
- [v0.12.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.0) shipped detached live terminals, adjustable and remembered split layouts, third-party session import, read-only monitoring on additional host OSes, and saved RDP sessions that launch Windows Remote Desktop. RDP is not embedded.

## SFTP and terminal follow-up in v0.12.7

- Keep the last successfully loaded directory and listing per SSH connection when switching between Sessions, Commands and SFTP, or between terminal tabs. Returning to SFTP should neither reset the directory nor require manual refresh.
- Investigate the initial listing and tab-return failures reporting `sftp_busy`. Reproduce with monitoring enabled, preserve the last successful listing, and retry temporary contention automatically. Show the empty-directory message only after a successful listing with no entries.
- Add an optional “Follow terminal folder” control for the corresponding SSH session. Follow the shell's confirmed working directory after commands such as `cd`, while keeping manual SFTP browsing available when following is off.
- Extend the existing global SFTP starting-directory setting with an optional per-session override. Inherit the global value by default. Allow an explicit server default (`.`) or absolute path per session. The Docker root-login screenshot shows an initial `sftp_busy` failure, so verify how the server resolves `.` after a successful listing and show a useful error if the configured path cannot be opened.
- Make “Local files” and “Choose folder…” use the available width of the SFTP sidebar and align with the rest of the panel.
- Add a clearly labeled “Show hidden files and folders” toggle to the remote SFTP toolbar next to refresh and the file actions. Apply it to the current directory and expanded folders so dotfiles such as `.env` can be shown again when needed.
- Recognize supported remote script files, initially shell scripts such as `.sh`. Offer “Run script” in the file context menu and an optional Play button in the file row that can be hidden in Settings. Both controls should show the exact remote path and target session for confirmation before running in the terminal linked to that verified SSH connection. Opening, selecting or downloading a script must never run it.
- Fix terminal copy on Windows. Ctrl+C copies when terminal text is selected and sends the usual interrupt otherwise. Right-click on selected text copies it, right-click without a selection pastes, and Shift+right-click opens the menu. Verify that copying works with the native Windows clipboard in both workspace and detached terminals.

## Theme and folder-following improvements in v0.12.8

- Use the same segmented controls for application and terminal themes.
- Expose the default SFTP follow preference under Settings → Files and offer confirmed, session-only Bash setup in the SFTP sidebar.

## SFTP and Windows improvements in v0.12.9

- Move the SFTP follow settings and reset for remembered upload choices to Settings → Files. Keep the start-folder action in the file list context menu and remember hidden-file visibility across restarts.
- Follow directories reported by the shell. Offer confirmed, session-only Bash reporting in Settings without installing packages or changing shell profiles.
- Ask about file conflicts and folder merges at upload time. A remembered file choice applies to the verified host and account.
- Use consistent checkboxes and switches. Match the Windows title bar to the selected TermiX theme while keeping native controls.

## What remains open

- Visually verify the native Windows title bar in the installed app. The published Windows build passed its native upload-conflict fixture.
- Verify the SFTP starting path and tab switches on the reported Pi and Docker hosts, shell reporting with a configured interactive Bash prompt, and clipboard writes in the installed Windows app including detached terminals.
- Manually validate representative installed Windows workflows and real remote hosts/editors beyond CI coverage. Keep the independent security review separate from a successful build.
- Add optional native Windows notifications for completed or failed transfers and unexpected SSH disconnections.
- Embedded RDP, serial and X11 remain open in the proposed milestones above. Linux desktop delivery is deferred.
- Before picking the next milestone, read the latest user request and check the current release and source. Do not treat historical plans as unshipped work or CI success as proof of manual interoperability or an independent security audit.

## Follow-up from the 2026-12-13 recording

- On the Pi, TermiX opens `/home` and shows the SSH user's home as a collapsed tree row. MobaXterm starts inside the home folder. Verify the effective session override, global value and how the server resolves `.`. The home-directory case should open the actual home directly. Preserve explicit start paths and validate a non-root session and a root login without guessing from the account name.
- The shell reaches `prusa_connect` while TermiX stays at `/home`. Check whether following was enabled and whether the shell provided a directory report. In TermiX, confirm the report against a successful SFTP listing before marking it consumed so a failed listing can be retried. Test relative and failed directory changes, saved settings and switching tabs. Investigate reporting without a persistent server-side setup. MobaXterm documents Follow SSH path, but its checkbox is off in this recording and the pointer is over the target folder before the pane changes.
- In this single recording, TermiX shows the shell prompt and first files about 3–3.5 seconds after the session starts. MobaXterm shows the prompt about 1.5–2 seconds after start and SFTP files about 2–2.5 seconds after start. Measure TCP/key exchange, authentication, PTY/shell launch, first terminal output and first SFTP listing separately over several comparable cold and warm runs. Keep monitoring out of the first-listing path if measurements show contention. The probe and authentication already reuse one SSH transport.

## v0.13.0 stability release (published)

- Successful integrated editor saves refresh SFTP for the matching connection. The editor hides by default and retains open tabs. The setting is persisted and older preferences inherit the enabled default.
- Folder following tracks a successful listing and accepts a fresh report after a failed listing. An explicit starting path takes priority at startup. SFTP settings take effect on save and the first listing takes priority over monitoring.
- With debug logging enabled for the SSH timing target, TermiX records resolution, TCP, handshake, authentication, SSH shell startup, first terminal data and listing durations. The timing messages contain no hostnames, paths, credentials or terminal contents.
- Windows project links use the system URL handler. SSH host key writes share an OS lock and opening a connection reserves capacity before changing credential state. Unix local file opens reject symlinks in path components. External editor launch failures remove their temporary directory, Unix directories are private from creation, and the launcher reaps child processes.
- An external working copy can outlive a disconnected session or closed app so the external editor can still save. Explicitly finishing an external edit removes its copy. Recovery and safe cleanup of abandoned copies remain open.
- Compare real Pi and Docker sessions with the same settings, confirm which effective start path selected the parent folder, and retest installed Windows workflows. A shell that emits no working-directory reports still needs temporary setup or manual navigation.

### Additional SFTP feedback

- **High priority for v0.13.0: replacing an existing file during SFTP upload fails.** The user reported the failure again on 2026-12-13. After confirming Replace, the transfer reached 2,161,529 / 2,161,529 bytes, then changed to Failed with "The server could not complete this SFTP operation." The directory listing still showed the old file size (2,161,465 bytes). Reproduce with an existing destination and different file contents, identify the exact finalization step and server response, and verify that the confirmed replacement installs the complete new file. Cancellation, refusal, or interruption must preserve the original; avoid deleting it as a fallback. Verify the fix with an SFTP integration test and on the affected server before marking this resolved.
- Upload replacement now negotiates the OpenSSH atomic rename extension on SFTP v3. The loopback regression covers confirmed replacement of a 2.16 MB upload and refusal with the original intact. If a server loses the reply after applying the rename, TermiX asks the user to verify the destination before retrying. Verify the installed build on the affected server before closing the report.
- **File details view.** Implemented for the next release. The optional details view shows owner/group IDs, permissions and modification time with empty cells for unavailable server metadata. v0.13.2 resolves names through the OpenSSH account-name extension when supported, with numeric fallbacks.
- **Terminal output shifts while resizing SFTP.** Widening the sidebar narrows the terminal, and the screenshot shows Docker Compose duration values wrapping onto separate lines. Previously, the resize observer refit xterm and forwarded dimensions to SSH during dragging. The dividers now show a guide during dragging and commit the width on release. The browser test checks that SSH receives one resize after release. Verify live Compose output on the installed Windows app.

### Review follow-up before release

- A transfer reserves its SFTP gate before starting and keeps it until the worker finishes, including between items in a folder transfer. A file handle is closed once, with retries only while the SSH library marks the close as pending.
- Monitoring retries a pending channel close before creating another channel. An established tunnel channel timing out during close no longer shuts down the SSH transport. A control timeout during channel or listener creation still closes the transport when libssh2 has no handle to cancel safely.
- External editor views show the local working copy path. A disconnected copy can be recovered from that path. Automatic removal of abandoned copies after a process crash is still open; a changed file can outlive the SSH session safely.
- Unix CI exercises the production local file-open policy separately from the desktop application. Read and save errors for preferences are localized.

## External v0.12.9 review status

| Review area | Status |
| --- | --- |
| Windows project-link launch, Unix upload symlinks, SSH host-key write locking, editor path validation | Implemented. |
| External editor temporary-file permissions and child process cleanup | Implemented. Explicit cleanup and copy-path recovery are available. Restart recovery and safe removal of abandoned copies remain open. |
| Session import and export, SFTP lazy initialization, credential-slot ordering, transfer lock and handle lifecycle, root editor staging, preferences errors and monitor cleanup | Implemented. |
| Folder upload conflict policy | The separate folder-merge confirmation is intentional. The remembered file policy governs individual file collisions. |
| Tunnel timeout scope | Established channel cleanup is fixed. Local tunnel peer opens serialize with other SSH channel operations so one pending request cannot acquire another peer's channel. Timeouts while creating a channel or listener still need an isolated recovery design. |
| Polling and shared SSH lock | Tunnel listeners reuse their validated configuration instead of cloning it under a mutex on every poll. Measure terminal, SFTP, monitoring and tunnel contention; prototype binary IPC with backpressure before deciding on an async SSH migration. |
| Persistence and API | Catalog validation now normalizes sessions once per pass. Store and lock boundaries, revisions, stale references, typed transports, session schemas, error codes, IPC contracts and blocking disk I/O remain open. |
| Module boundaries, platform separation, Unix feature gaps and foundation archive | Open. SQLite remains a separate decision based on persistence requirements. |

### SFTP replacement design for v0.13.0

- Keep staging and atomic server-side rename. The OpenSSH extension uses the already authenticated SSH transport. The current Rust binding does not expose the native libssh2 operation or the owned SFTP handle, so the extension uses a short-lived SFTP channel with bounded packets and waits. Keep this isolated until a maintained binding exposes the native operation or an evaluated backend migration provides it.
- Uploads and remote editor saves share atomic replacement and recheck conflicts before sending the extension request. Servers without the extension retain the editor’s verified backup workflow. Confirm successful replacement, refusal with the original intact and loss of the server acknowledgement. Verify the affected server in an installed Windows build and distinguish server permissions, extension support and dropped replies.
- Validate SFTP start paths and folder following on the Pi and Docker host. Compare cold and warm SSH timings using the existing per-stage instrumentation. Check installed Windows clipboard, window handling, native title bar and editor workflows before release.

## v0.13.1 terminal follow-up (published)

- Adjust terminal text contrast dynamically for colored backgrounds and preserve the original terminal byte stream. Test ANSI progress labels in both themes.
- Reconnect with R even when the editor retains hidden dialogs. The Reconnect button and shortcut reuse saved passwords after host-key verification; changed keys require explicit confirmation.

## v0.13.2 GUI and SFTP follow-up (published)

- **Secure connection.** Enter submits the validated SSH authentication form once. New or changed host keys still require confirmation.
- **Context menus.** TermiX-styled text/input context menu, with password copy and cut unavailable and dedicated terminal/editor actions preserved.
- **Sessions.** Folder-assigned sessions appear inside their folders, with unassigned sessions at the root. Clicking the selected folder clears the filter. Search, recent and favorites retain cross-folder access.
- **SFTP refresh.** Refresh the current directory after transfer completion, including uploads that finish before the first progress poll.
- **SFTP details.** Optional compact table with aligned name, size, owner, group, access and modification columns, horizontal scrolling at narrow widths, symbolic permissions and octal tooltip. Resolve owner and group names on supporting OpenSSH servers, fall back to numeric IDs, and leave unavailable cells empty.
- **SFTP toolbar.** Distribute four action groups across the available width in softly tinted groups with symmetric padding. All previous file actions and tooltips remain available.

## v0.14.0 workspace and architecture update (published)

- **Session folders collapsed by default.** Individual session folders start collapsed on every launch and newly created folders default to collapsed. Search still finds sessions in closed folders.
- **Clipboard notice without terminal layout shift.** Clipboard notices now overlay their affected terminal in workspace and detached windows. Showing or dismissing the notice does not occupy layout space.
- **Settings.** Hide the visible scrollbar and preserve scrolling within the fixed settings panel.
- **SFTP folder following.** Refresh retries a failed shell-reported folder while preserving the previous listing.
- **Installed baseline smoke test.** v0.13.2 opened the Pi's account home and listed the Prusa Connect subdirectory. On Docker, the verified session listed remote files, followed `cd` after session-only Bash reporting was enabled, and replaced a dedicated test upload. The listing updated from 28 to 74 bytes and reloading the file from the server showed the replacement text.
- **Workspace references.** Wait for the session catalog before restoring or saving workspace tabs. Skip missing session references on restore and exclude deleted sessions from later snapshots without closing live tabs.

- **Recovery.** New external-editor copies and their local recovery records reside in the app data directory. On restart TermiX lists recoverable file paths for manual recovery and comparison. Automatic upload and removal of abandoned copies remain excluded; older temporary copies remain discoverable manually.
- **IPC structure.** The Rust commands are now organized into eight feature modules. All fallible Rust IPC handlers use AppError at the boundary, preserving serialized codes. React components call typed feature services; CI checks registered handler names, permissions and service coverage. Automatically generated Rust/TypeScript payload declarations remain open.
- **Terminal throughput.** Output is carried as binary IPC responses rather than JSON byte arrays. The read loop remains demand-driven and waits for xterm parsing before requesting additional bytes. Real workload benchmarking and push-channel evaluation remain open.
- **Storage.** Preference, session workspace and command-library reads are bounded. The command library uses the common atomic store lock. Preference, workspace and command-library saves now compare the last loaded data under the writer lock and reject a stale snapshot. JSON schema remains unchanged; further reference and enum migrations remain open.

## External v0.13.1 follow-up review

Review supplied by the user for source commit `3c6282a` (15 commits since v0.12.9). The reviewer confirmed the previously addressed security and bug findings summarized above, including the shared SFTP replacement, transfer ownership, monitoring cleanup, validation and tunnel changes. v0.13.2 addresses the concrete upload and channel lifecycle findings below. Remaining proposals stay open.

### Priority bug and safety follow-up

- **Folder uploads and Replace/Skip.** The review notes that an existing destination root triggers a merge prompt whenever a file policy is present, even when it is Replace or Skip. The separate merge confirmation is intentional. Added native coverage for both Replace and Skip after explicit folder merge approval.
- **Windows UploadPath file identity.** The reviewer flags the Windows branch of the SFTP upload worker because it checks symlinks before opening a file without using the existing verified-open helper. The direct UploadPath worker now uses the same verified file-open helper as recursive transfers, including Windows handle identity and reparse-point checks. The Windows direct upload and conflict regression passed. The verified-open code expands Windows short path aliases before opening.
- **Atomic rename channel lifecycle.** The extension channel checks the closed-session state during bounded retries and retains pending channel cleanup. The replacement outcome distinction is preserved.
- **External editor recovery.** Working copies intentionally survive when the user has not explicitly discarded them. v0.14.0 adds durable app-data working copies with restart discovery. Safe cleanup of previously abandoned and active/unsaved copies remains open.

### Architecture and maintainability

- Keep Rust for networking, OS integration, validation and security, and TypeScript/React for xterm.js, Monaco and the interface. Retain the current Tauri separation.
- v0.14.0 routes address previews and normalization plus OpenSSH, PuTTY and MobaXterm import parsing through Rust. The TypeScript implementations are test-only IPC fixtures. Native parser tests cover explicit host/user entries, proxy exclusion, UTF-16 PuTTY and MobaXterm bookmarks.
- The Rust IPC command module is split by feature in v0.14.0. Continue splitting oversized frontend and backend implementations where justified. Consolidate Windows platform integration. Assess the purpose of the tracked foundation archive and existing Linux stubs, including vault, files, ping, shortcuts, clipboard and RDP.
- v0.14.0 uses AppError at the IPC boundary and typed feature services throughout the frontend. Introduce a generated Rust/TypeScript payload contract (evaluate tauri-specta or ts-rs). Preserve existing compatibility and localized error messages.
- v0.14.0 adopts binary output responses and retains pull backpressure. Measure real workloads and evaluate streaming channels plus binary input. Review tunnel polling and shared SSH lock contention. The documented libssh2 timeout limitation during tunnel channel/listener creation remains open.
- Preference and workspace writes now use a stable cross-process lock. Preference, workspace and command-library saves compare snapshots under the writer lock; the session catalog already checks revisions. The host-key store rejects files above 16 MiB and applies the same limit to writes. Remaining persistence work includes stale references beyond workspace tabs, strict session schema fields and typed enums. Consider migrations with backward-compatible fixtures before changing data formats.
- Evaluate consolidation of build/release helpers (Python with minimal Windows PowerShell wrappers, or a Rust xtask if justified). Keep the existing Paramiko SSH fixture where it is practical. Preserve package verification, checksums and release automation.

### Development build and release cadence

- Main pushes run native Windows integration, Linux metrics and frontend/browser checks. Installer and portable packaging and release publication run on explicit main workflow dispatch after approval, with the same exact-source tests and receipt validation.
- Windows compiler caches are keyed by Cargo.lock, Rust toolchain and build purpose, with registry archives cached separately. Do not write a large new target cache for each source-only commit.

## v0.14.1 SFTP file management (published)

- Hide the SFTP file list scrollbar in both views and preserve scrolling for long listings.
- Offer confirmed deletion of files and empty folders in the remote SFTP context menu.
- Match the SFTP transfer progress track and fill to the workspace theme.
- Select folders with one click for the toolbar actions. Open them with a double-click, Enter, or the context menu. Rename files and folders in place without replacing an existing target.

## v0.14.2 editor and review update (published)

- Delete populated SFTP folders through the toolbar or context menu after explicit confirmation of the remote path and its contents. Inspect the tree before deletion, reject links and special files, and refresh after an incomplete deletion.
- Theme app dropdown lists with rounded panels, a soft highlight for hovered options, and a visible selected state.
- Add regex search and reviewed replacement across open editable server files. Each tab retains its explicit save and undo workflow.
- Make abandoned external working copies individually discardable with confirmation and a lease protecting active copies.

## v0.14.3 SFTP and tooling follow-up (published)

- Keep folder navigation and directory refresh available during a transfer or recursive deletion over a dedicated read-only SFTP channel. Keep file operations that could conflict serialized.
- Give transfer captions a stable height and show the full path in the filename tooltip.
- Reuse regular file type information from SFTP directory entries during recursive deletion. Validate each path and file type directly before removal.
- Retain the last monitoring sample when a file operation occupies the connection. Report an SFTP timeout that closes the connection in the terminal.
- Generate the frontend services' argument and response types from Rust. Move the IPC checker, Windows build entry point, release receipt and publication to the Rust `xtask`. PowerShell still runs Windows installer and portable smoke tests. Python still provides the loopback SSH fixture and supporting test tools.

## v0.14.4 SFTP and recovery (published)

- Cancel recursive deletion between server requests while leaving the existing folder merge confirmation in place.
- Serialize browse and extension startup on the shared libssh2 session. Test concurrent navigation and atomic replacement against the loopback SSH server.
- Verify that discarding an inactive recovery copy removes its UUID directory and lock.

## External v0.14.0 follow-up review

The review covers source commit `8ab3795`. Prioritize reproducible compatibility problems and recovery validation while preserving existing safeguards.

- **Windows file paths.** v0.14.1 accepts drive-letter case differences in verified paths. Other path components still use exact checks. Broader compatibility cases when long-path expansion is unavailable remain open.
- **External editor recovery.** v0.14.2 adds explicit discard for abandoned copies and protects working copies leased by an active editing session.
- **Folder uploads.** The root-directory merge prompt is a separate confirmation from individual file Replace/Skip. Existing native tests cover honoring both file policies after the user approves the merge.
- **SSH and terminal performance.** v0.14.2 builds terminal packets without shifting the payload and yields blocking workers during idle SSH reads. Measure shared-session contention, tunnel polling and pull-based terminal reads. Channel/listener timeout isolation and binary streaming with backpressure remain open.
- **Storage and interfaces.** v0.14.2 returns structured IPC errors and moves several disk operations to blocking workers. v0.14.3 generates IPC argument and response types. Review stale credential and host-key entries and typed protocol/state fields and routing. Preserve old data and deliberate trust decisions. Consider SQLite when a future data requirement warrants it.
- **Maintainability and platform scope.** v0.14.2 caches session import regexes, names the SFTP extension module for its responsibilities and removes the unused foundation archive from the source tree. Windows integration boundaries, large frontend modules and Linux or macOS desktop integration remain open.

## Recent releases and historical milestones

### Terminal clipboard in v0.12.3

- Right-click, Ctrl+V, Ctrl+Shift+V and Shift+Insert paste using the Windows clipboard. Shift+right-click opens the menu.
- A TermiX dialog asks before first use and can remember consent. Multi-line pastes still require confirmation.

### Editor follow-up in v0.12.2

- Use the editor's own search, replace and line-navigation panels. Search supports case, whole words, wrap-around, previous and next, and a match count in the current file.
- Open native-picker-selected local UTF-8 files as read-only tabs, including without an SSH connection. Compare local files with remote files in the same editor workspace.
- Use the explicit End comparison action. Close the editor with X or Escape. Clicking outside keeps it open.

### Workspace follow-up after v0.12.0

- Settings opens on Appearance, which also contains language. First-run setup still starts with language.
- Macro recording captures text and Enter in the selected terminal while the Commands pane is visible. Review and edit the result before saving it. Line breaks replay as Enter, including at the end if present. Special keys stop capture. Stop recording before entering secrets or using interactive terminal programs.
- Closing or hiding the TermiX Editor retains its open tabs and unsaved buffers. Individual file tabs can still be closed. The limit is eight files per SSH connection, up to 2 MiB each. Compare any two open files using their full paths.
- The local SFTP list is resizable and filterable. Enter a path within the selected tree or choose a different root with the Windows folder picker.

### v0.12.0 release
- Detachable terminals retain the live process and scrollback. Split dividers are adjustable and split/collapse state is remembered. Window appearance and labels follow workspace settings.
- SFTP downloads verify a saved local prefix when the same source and destination are chosen again. Uploads retain in-session pause and resume. Following a disconnect, retrying a folder verifies completed files and skips identical ones; the interrupted file starts again in a new exclusive staging file.
- Third-party import reviews supported OpenSSH, PuTTY and MobaXterm entries. Entries without a saved SSH username are skipped.
- FreeBSD, macOS and Windows have read-only SSH monitoring collectors. The release workflow requires native Windows, browser and Linux collector checks. Broader live remote-host interoperability remains manual.
- Saved RDP sessions open in Windows Remote Desktop. Local SFTP browsing and confirmed uploads from Windows Explorer are available.
Repository: https://github.com/TomateMozzarella/TermiX

The user resumed v0.4 implementation/main/release work on 2026-11-03, revoking the preceding feedback-turn pause. That milestone is complete. SQLite is deferred: the existing JSON library was upgraded to a versioned catalog with atomic writes, OS writer locking, stale-snapshot checks and a legacy backup, covering the folder/session scope without a database migration dependency.

## Feedback recorded 2026-11-08 after v0.9 — implementation resumed
The initial documentation-only pause was revoked by the user's subsequent instruction to implement the new points and next version. Delivered in verified v0.10:
1. Improve light-mode readability throughout the interface: text/background contrast, muted and disabled text, controls, status/monitoring, terminal colours and editor/popover surfaces. The user reports dark mode is readable; retain its readability while checking both themes.
2. Make the settings dialog larger. Keep its dimensions stable across categories, bounded by the available viewport, with scrolling content and reachable navigation/footer.
3. Clicking Play on a saved command/macro should run it directly in the selected terminal, without another confirmation dialog. This explicitly supersedes the earlier confirmation requirement for that single-target Play action. Keep the active target clear; this does not decide the separate planned Multi-Execute workflow.
4. Make informational reminders about files still being edited optional in settings. Aggregate multiple open external files into one compact indicator/count with an expandable list, rather than accumulating per-file messages or a permanently expanded overlay. The attached dark-mode screenshot illustrates the current external-file status area. Hiding reminders does not imply automatic transfer or discarding edits.

## Workspace redesign before RDP (shipped in v0.11.0)

The v0.11 release added an empty initial workspace, collapsed session folders with global search, direct tools for split layouts and SSH tunnels, grouped context actions, Help, and an R shortcut for a focused disconnected SSH terminal. Reconnect goes through the existing verification and authentication flow. Saved RDP sessions followed in v0.12.0.

## Vision
Build a polished, modern, cross-platform MobaXterm-style terminal and remote-connection manager, initially optimized for Windows 11, with Linux support later. The user prefers downloadable GitHub Actions installers and does not want to compile locally. Keep a compact desktop interface with automatic/dark/light appearance and customizable accents.

## Early verified baselines (historical)
- v0.2.0: user confirmed “funktioniert” and supplied a screenshot of an interactive PowerShell terminal on 2026-11-01. This confirms basic installed-app operation, not every manual edge case.
- All five frontend lifecycle tests, six real Windows PTY tests, and both Windows installers passed [Actions run 41341535773](https://github.com/TomateMozzarella/TermiX/actions/runs/41341535773).
- Tauri 2 + Rust backend; React + TypeScript + Vite frontend; xterm.js terminal rendering; lucide-react icons.
- Dark UI with workspace/sidebar, search, session categories, saved-session area, terminal tabs and status bar.
- Rust-owned session edit/create/delete/duplicate, folders, favorites/recent and metadata import/export with a versioned JSON catalog (v0.4).
- The user installed and opened the Windows build successfully and provided a screenshot. The UI runs.
- GitHub Actions Windows installer build SUCCESS: https://github.com/TomateMozzarella/TermiX/actions/runs/41336575518
- The previous packaging issue was a missing Windows .ico bundle icon. Preserve bundle.icon = ["icons/icon.ico", "icons/icon.png"] in src-tauri/tauri.conf.json. v0.2.1 generates these from the shared public/termix.svg with the Tauri icon CLI, replacing the temporary TX artwork.
- Historical v0.1 had placeholder output. Local terminals arrived in v0.2, SSH in v0.3, SFTP in v0.5, editing in v0.6 and tunnels in v0.10. See the current baseline for later releases.
- Windows build artifacts are uploaded as TermiX-Windows-Installer by .github/workflows/windows-build.yml.
- v0.3.0 added a working SSH engine to the local-terminal baseline. Its test-build validation did not cover all manual failure paths or constitute an independent security review.

## Technology decisions
- KEEP Tauri 2 / Rust / React / TypeScript / xterm.js. Tauri is the desktop framework, not the design system; frontend appearance is independently customizable.
- Rust backend owns privileged operations, shell processes, authentication, file operations and protocol engines. React owns UI and xterm.js display.
- Use typed, narrow Tauri IPC and explicit capabilities. Avoid generic arbitrary command execution from webview.
- Consider a refined component system (e.g. Tailwind + shadcn/ui) later, without sacrificing the current dark look or blocking core functionality.
- On Windows use ConPTY via a maintained Rust PTY abstraction (evaluate portable-pty) for local interactive terminals; xterm.js is the renderer, not a shell.
- Default local shell: Windows PowerShell; support CMD, PowerShell 7, WSL distributions and optionally Git Bash with user-selectable profiles. MobaXterm's local Unix-like environment is Cygwin-based; TermiX intentionally uses native shell profiles instead of pretending xterm.js provides Unix commands.

## Milestone history
### v0.2.0 – Real local terminal [IMPLEMENTED; BASIC INSTALLED USE CONFIRMED]
Implementation update (2026-11-01):
- Added portable-pty 0.9.0 with native ConPTY, allowlisted Windows PowerShell/CMD profiles and a future-portable /bin/sh profile.
- Narrow open/read/write/resize/close IPC; raw UTF-8 bytes reach xterm without per-chunk string decoding. Pull-based output waits for xterm parsing; bounded backend queue, pending input, terminal count and scrollback.
- Tabs keep their processes when hidden; ResizeObserver refits visible panes; late startup after React unmount is closed. Closing the last tab leaves an explicit new-terminal action.
- Windows job objects own shell descendants; jobs close on tab/app shutdown and on shell exit. Shell profiles use fixed system paths with no user command interpolation; profiles are disabled for PowerShell startup. No shell secrets are persisted or logged by TermiX.
- Added real PTY tests for shell IO, resize, independent tabs, close/reopen, validation, natural exit, PowerShell Unicode/input/Ctrl+C. Frontend tests cover late-start cleanup, output backpressure, ordered/chunked input and startup failure.
- Verified locally: TypeScript/Vite production build, five frontend lifecycle tests, npm audit reports zero vulnerabilities. All six real Windows PTY tests passed in [Actions run 41340756174](https://github.com/TomateMozzarella/TermiX/actions/runs/41340756174), including Unicode, interactive input, Ctrl+C, resizing, lifecycle, saturated-output shutdown and descendant cleanup. Installer artifacts are published only by successful complete workflow runs; installed-app manual checks still required. Local Rust compilation is unavailable because the Visual C++ linker is absent.
- Optional pwsh/WSL/Git Bash discovery deferred; Linux desktop and descendant cleanup are not verified. User has confirmed basic installed PowerShell use; exhaustive manual copy/paste and window-close checks remain separate from the automated coverage.

- Implement Rust PTY lifecycle (spawn, stream output, write input, resize, terminate), initially Windows ConPTY; design for Linux PTYs.
- PowerShell and CMD profiles first; discover optional pwsh, WSL, Git Bash.
- Connect PTY byte streams to xterm.js with proper Unicode, resize handling, copy/paste, scrolling, tab lifecycle and cleanup.
- Make multiple independent tabs work; prevent orphan processes and uncontrolled memory growth.
- Never interpolate user input into a command shell or run user-entered commands outside the PTY by accident.
- Tests: launch shell, echo command, interactive input, resize, close, reopen; build Windows installer in CI.

### v0.2.1 – First-run setup, settings and visual refinement [DELIVERED; USER CONFIRMED IMPROVEMENT]
User feedback from the installed v0.2.0 screenshot (2026-11-01): the terminal works, but the design is not polished. In particular the logo, the disconnected “Bereit” text in the top bar, and the raw shell dropdown need attention. The shell should be chosen in a setup assistant and changed later through settings.

- First launch/upgrade without preferences: two-step assistant for default shell and readable terminal font size. Start the first shell only after preferences are successfully saved.
- Working settings button: change the default shell for new tabs; apply font size to running terminals without restarting them. Support cancel, errors and retry.
- Store only validated non-secret preferences in Rust; atomic writes and schema versioning. Do not alter existing saved sessions or persist credentials.
- Consistent shared logo for UI and packaged Windows icons; dark native title bar, restrained accent colors, readable typography and a themed terminal scrollbar.
- Remove the top-bar “Bereit” label and sidebar shell select; use a single footer status. Mark unavailable protocol features as planned.
- Tests: onboarding, relaunch without repeated setup, settings persistence/replacement, invalid/corrupt settings, save failure, cancellation, keyboard focus and continuing open tabs. Retain existing real PTY tests and build downloadable installers.
- Implementation present in source. All five frontend tests, four browser UI cases and nine Rust tests passed in [Windows Actions run 41343449310](https://github.com/TomateMozzarella/TermiX/actions/runs/41343449310). Use the successful workflow run tied to the delivered installer for build provenance; v0.2.1 installed-app validation is still required. This is a focused UX increment before SSH; do not present SSH as implemented.

### v0.3.0 – SSH, secure credentials and expanded setup [IMPLEMENTED; WINDOWS TEST BUILD VERIFIED]
- Verification: [Actions run 41487262956](https://github.com/TomateMozzarella/TermiX/actions/runs/41487262956), application commit `ddc70f55a2d9d9b087f36b45daa7ca7eef1c0c76`: 18 native tests, 7 frontend tests and 9 browser cases passed. EXE/MSI packaging passed; a silent installation verified executable/icon/license resources and refreshed an existing desktop shortcut to the dedicated ICO. The direct chat EXE was checked against CI SHA-256 `881ca996fa969e032dca8ef8a0d501e14be817b3c0b4e5d4ad81f122eec8ac77`.
- Native tests use debug builds; the shipped release installer is separately compiled and installation-tested. Browser visual previews use mocked desktop IPC. Do not conflate these checks with installed interactive SSH/UI validation or an independent audit; see docs/SECURITY.md.
- User authorized implementation on 2026-11-02 after reviewing the plan; the earlier request to wait is revoked.
- Persistent design goals: minimal/modern, secure, fast, intuitive. English default; English and German initially. Language selection first in setup and changeable later.
- Setup/settings: default shell, automatic/dark/light mode, accent presets/custom colour with contrast protection, font size and preferred editor (integrated planned/Notepad++/VS Code/custom executable reference). Do not launch an editor during setup; editor integration remains v0.6.0.
- Minimal flat >_ icon rather than the earlier detailed symbol. One source for UI and native icons. Dedicated v3 shortcut icon and NSIS refresh of existing TermiX shortcuts, without touching unrelated shortcuts or global icon caches.
- NSIS installer: consistent icon, clean header/sidebar artwork and English/German selection within native installer limits. Existing sessions survive preference migration; newly added setup choices are asked once after upgrade.
- Implementation uses Rust ssh2/libssh2 with bundled OpenSSL explicitly selected on Windows, modern algorithm preferences, a two-phase server-key check bound to the same connection, an app-owned public known-hosts file, password/key/agent authentication and opt-in Windows Credential Manager. Agent authentication tries bounded identities instead of assuming the first key matches. See docs/SECURITY.md for boundaries and remaining checks; do not call it production-ready.
- Interactive SSH with password, private-key and agent authentication, PTY allocation, resize, clean disconnect/reconnect, connection timeout.
- Strict server host-key verification; persistent known-hosts policy and explicit user review for first-seen/changed keys; NEVER silently accept changed keys.
- Windows Credential Manager / OS-protected keychain for optionally saved passwords; do not persist passwords in JSON/SQLite/localStorage/logs.
- Prefer OpenSSH agent or encrypted key files in existing ~/.ssh; save references/paths, not private key material. Support passphrase prompts without persistence by default.
- Rust-only handling of secrets; minimize frontend exposure, zeroize sensitive buffers where feasible, avoid accidental telemetry/logging.
- Do not claim OS credential storage protects against malware running as the same user.
- Security review and tests before calling SSH production-ready.

### v0.4.0 – Session manager [IMPLEMENTED; WINDOWS PRERELEASE PUBLISHED]
- Application/tag commit: fb51f303d07f3ea375156be3af57679d3a6720ac. [Build 41681128357](https://github.com/TomateMozzarella/TermiX/actions/runs/41681128357) passed 25 native Windows tests, 31 frontend tests, 17 browser workflows and 7 release-receipt checks (80 total). Native checks include migration/backup, rollback, concurrency/stale writes, import ID preservation, address normalization and editor-path validation. Existing PTY/SSH/vault checks passed.
- EXE/MSI packaging passed. Stale cached bundles are cleared safely before packaging; silent installation verifies the actual executable reports 0.4.0, licenses/icon resources exist and an existing desktop shortcut uses the dedicated ICO. Interactive file-picker behavior and broader installed UX/SSH checks remain manual.
- [Release publication 41684183118](https://github.com/TomateMozzarella/TermiX/actions/runs/41684183118) published [v0.4.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.4.0) with EXE, MSI, SHA256SUMS and a source manifest. main was fast-forwarded to the exact successful PR head; PR #1 was automatically marked merged. EXE SHA-256 `6757b55828e97cddbc1d68efba6024a8ca130061e73042b4a61a9efa5f3d86e9` matches the published asset digest and direct chat copy.
- Latest installed-app feedback (2026-11-02) makes editing existing sessions and assigning them to folders core acceptance criteria. Expose a clear edit action; prefill name/host/port/username/authentication references, preserve session identity and apply saved connection changes to subsequent connections without restarting active sessions.
- Create/edit/delete/duplicate sessions; groups/folders, favorites, search, recently used, profile defaults.
- Folder management: create/rename/delete folders, assign/move sessions and provide an unassigned/default location. Deleting a folder must not silently delete its sessions.
- Readability: increase small sidebar/session details, tab labels, form labels/help text and status text; improve light-theme contrast. Add UI scaling separate from terminal font size, respect Windows DPI, and check common resolutions/scales and dialog fit. Do not defer this screenshot-reported issue to v0.7.0.
- Friendly SSH address entry: accept bare IPs and DNS hostnames; normalize pasted http://, https:// and ssh:// addresses to a visible hostname/IP preview before save. Remove surrounding whitespace and optional trailing slash. HTTP(S) prefixes are input convenience only: the resulting connection remains SSH, normally port 22, with normal host-key verification. Never infer SSH port 80/443 from HTTP(S). Handle an explicitly supplied port visibly; reject ambiguous input, embedded credentials and non-root paths/query/fragment with a helpful explanation instead of silently guessing. Cover IPv6 and hostname cases. Validate normalized data in Rust as well as the UI.
- Editor configuration only: allow an explicit executable path and a browse button for Notepad++, VS Code and custom editors. Optionally detect installed editors through standard installation locations/registry/PATH, without scanning the whole disk. Show any detected path and allow overriding it; detection failure keeps manual selection available. Never execute a detected/editor path during setup. Actual file opening/editing remains v0.6.0.
- Save host, port, username, connection type, terminal settings and credential references; NEVER raw secrets.
- Evaluate migration from current sessions.json to SQLite with backward-compatible migration and backup.
- Validation, atomic writes, import/export of non-secret metadata; clear UX around missing credentials.

### v0.5.0 – SFTP and workspace interaction [IMPLEMENTED; WINDOWS PRERELEASE PUBLISHED]
- Application/tag commit: `df84e11e0bccee832cb0b643bf65981d0655ef2a`. [Build 41692187212](https://github.com/TomateMozzarella/TermiX/actions/runs/41692187212) passed 27 native Windows, 31 frontend, 20 browser and 7 release-receipt tests (85 total). SFTP integration covers listing, upload/download, refusal of unconfirmed replacement, safe atomic-overwrite fallback, mid-download cancellation with destination preservation/partial cleanup, and subsequent terminal use. Browser cases cover folder drag/drop, collapsible groups, resizing, tab reorder/middle-click and SFTP controls/errors.
- EXE/MSI packaging and silent installation passed, including executable version 0.5.0, licenses and desktop-shortcut icon. [Publication 41871779129](https://github.com/TomateMozzarella/TermiX/actions/runs/41871779129) published [v0.5.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.5.0) from the exact tested PR head. PR #2 was integrated into main. EXE SHA-256 `ad92f81c88ff438d25497eb8ab50b7d344ca76134fb6dd6af1921ba05aa9b4f0` matches the direct chat copy and published asset digest. Installed interactive file dialogs, wider server interoperability and independent security review remain separate.
- Sidebar/file-panel widths, collapse states and tab order currently last for the running workspace; persistent layout restoration remains v0.7.
- SFTP browser on the existing verified SSH connection: remote path navigation, bounded directory listing, streamed uploads/downloads, progress/cancellation and explicit replacement control. Native Windows Open/Save dialogs provide local navigation and grant the specific local file, rather than exposing arbitrary frontend filesystem access. Internal remote-file drag-to-download is included; OS Explorer drag/drop, a dual-pane local browser, recursive folders and resumable transfers remain follow-ups.
- 2026-11-03 user feedback: drag saved sessions into folders/unassigned, resize sidebar and file-browser panel, collapse Connections/Folders/Saved Sessions, reorder terminal tabs by drag and drop and close tabs with the middle mouse button. Include these in v0.5 without restarting active terminals. The native window is already resizable; split terminal panes remain v0.7.
- Transfers use exclusive sibling partial files and commit only after successful completion; never truncate the destination at start. Report permissions, existing targets, changed source/destination, unsupported SFTP/atomic replacement and cancellation. Best-effort partial cleanup; a lost connection may leave a clearly named .termix-UUID.part file. No automatic resume.
- SSH monitoring requested: show CPU usage, RAM used/total, disk used/total and connected SSH users. Originally scheduled before v0.6; still pending after the user advanced to editors, initially Linux with capability detection, opt-in low-frequency bounded polling, separate channel, no credentials/sudo, pause when hidden, explicit unsupported/unavailable states. Count SSH sessions separately from distinct users; do not claim who(1) entries are all SSH connections. Windows/BSD need platform-specific support. This was not implemented by the SFTP release; Linux monitoring shipped in v0.9 and additional collectors in v0.12.0.
- Secure path handling and permission/error reporting are implemented. Failed transfers clean their partial files when possible; automatic recovery/resume was not part of v0.5. See v0.12.0 for later transfer recovery.
- Integrate SFTP browsing with SSH sessions.

### v0.6.0 – Editors and installed Windows fixes [IMPLEMENTED; WINDOWS PRERELEASE PUBLISHED]
- Application/tag commit: `003aa027d8d6440089a10023ce109a383d8b6169`. [Build 41885597244](https://github.com/TomateMozzarella/TermiX/actions/runs/41885597244) passed all 92 tests: 28 native Windows, 34 frontend, 23 browser and 7 release-receipt checks. Native tests include remote editing, content conflicts, explicit reload, binary/size rejection and an external-editor fixture proving no automatic upload. Browser coverage includes editor save/conflict/discard, context menus, SFTP side/start preferences and compact editor save/transfer cancellation at 900x600/150%.
- EXE/MSI and the actual v0.5-to-v0.6 upgrade passed. The baseline v0.5 EXE was checksum-verified, started, then upgraded; process closure and byte-identical catalog/folders/preferences/known-hosts were verified alongside executable version/icon/licenses. [Publication 41887809158](https://github.com/TomateMozzarella/TermiX/actions/runs/41887809158) published [v0.6.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.6.0). PR #3 was integrated at the tested head. EXE SHA-256 `2778527934f3be61b16c3c696ce926ec8d3cc57653d40a6de47e65e1555a372c` matches GitHub and the direct chat copy.
- Native drag gestures are not covered by the mocked browser surface. The Windows integration cause was identified in Tauri's documented native file-drop interception; app.windows[].dragDropEnabled=false is protected by a configuration regression test. Interactive installer OK/Cancel, further real editors/servers and independent security review remain manual.

- 2026-11-04 feedback: fix installed session/folder and tab drag/drop (Tauri WebView2 native file interception must be disabled for HTML5 dragging), align upload controls, offer left/right SFTP placement, configurable SFTP starting directory, readable independent terminal palettes, session-list/SFTP context menus including folder creation, running-app close offer in the installer, upgrade data preservation and published GitHub EXE assets.
- Root SFTP startup is the authenticated user/server starting directory, not a hardcoded /root. A global path preference now selects another initial directory; it does not follow terminal cd automatically.
- Integrated editing supports bounded UTF-8 regular files (2 MiB, eight documents), language highlighting, tabs/search and explicit Ctrl+S; content hashes detect remote conflicts before atomic replacement. Unsupported atomic replacement fails safely.
- External editing uses a configured absolute executable, one argument containing a random per-user working-copy path, explicit reload and manual server save. No automatic watcher/upload, shell interpolation or execution from setup. Crash leftovers can remain in the user temp folder.
- Installer testing includes an existing running application and byte-for-byte preservation of sessions/preferences/known-hosts files. Interactive close/cancel and real native drag gestures still require installed checks.
- Embedded Monaco Editor as the default editor: tabs, syntax highlighting, line numbers, search, save, encoding awareness.
- Configurable external editor executable, e.g. Notepad++, VS Code or any user-selected program.
- Use the visible, user-confirmed editor executable configured earlier. v0.4 detects executable locations; v0.6 launches only after an explicit edit action.
- Open remote SFTP file -> safe local working copy -> edit -> explicit or controlled sync back via SFTP.
- Detect remote modifications/conflicts; avoid silently overwriting remote changes.
- Protect temporary working files and clean up securely; clearly communicate editor trust boundaries.

### v0.7.0 – Terminal productivity [IMPLEMENTED; WINDOWS PRERELEASE PUBLISHED]
- Application/tag commit: `1fe2f84a0412fb268b569351477f6cf25ef46131`. [Build 41901000165](https://github.com/TomateMozzarella/TermiX/actions/runs/41901000165) passed 101 checks: 31 native Windows, 34 frontend, 29 browser and 7 release-receipt tests. New checks cover preference defaults/validation, bounded metadata-only workspace storage, direct external opening without Monaco/auto-upload, actual replace-all and highlighted differences, shared/expandable SFTP including duplicate/cyclic entries, keyboard focus, terminal search/snippets and restoration without automatic SSH authentication.
- EXE/MSI packaging and a real running-v0.6-to-v0.7 upgrade passed; catalog/folders, preferences and known-hosts remained byte-identical. [Publication 41905892456](https://github.com/TomateMozzarella/TermiX/actions/runs/41905892456) published [v0.7.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.7.0). PR #4 was integrated at the exact tested head. EXE SHA-256 `f632c2141da8e5847b1f9e2fda0fd93ead580991613cc1ac21c1ee7c4c94edf1` matches GitHub and the direct chat copy.
- Browser workflows now use production assets, avoiding development-server lazy-module discovery/reloads. The test-only loopback preview shutdown route uses an ephemeral token and is not bundled in the application. Native desktop gestures, interactive installer choices, additional servers/editors and independent review remain manual items.
- 2026-11-04 installed v0.6 feedback accepted: direct external editor preference; shared Sessions/SFTP sidebar (default) or a separate left/right panel; expandable session and remote folders; categorized settings; visible search/replace (single/all), two-file read-only comparison; editor maximize; richer terminal/tab context menus and subtle rounding. MobaXterm screenshots are workflow references, not a requirement to clone every tool.
- Delivered and verified: two existing terminal panes without reconnecting, terminal search, command palette (Ctrl+Shift+P), tab rename/pin/colour/bulk close, clipboard/font/scrollback menus, explicit-target named snippets kept in memory for the current app session, and an explicit restore offer for tab references/order/colours/pins and widths. Restoring SSH tabs never authenticates automatically. No command/history/output/credentials are persisted in workspace.json.
- Follow-ups: persistent non-secret snippet library after a dedicated storage design, macro recording, customizable shortcut mapping, draggable split divider and persistent split/collapse layout, detached/multi-monitor windows, formatted clipboard/printing/output recording and SSH monitoring. These are not delivered by the first v0.7 prerelease. Existing standard terminal/editor shortcuts remain supported.

- Split panes, search, themes, fonts, font size, key bindings, session/tab restoration, context menus, command palette.
- Add named command snippets/macros with explicit execution in a clearly identified target session and optional shortcuts. Never store passwords/private keys in macros, auto-run them on connection, or run commands in a different/local session by surprise. Macro recording/advanced scripting needs separate scope decisions.
- Accessibility, performance, error states and responsive sizing.
- The embedded terminal already exists since v0.2.0 (xterm.js display, Rust PTY transport, PowerShell/CMD shell); SSH arrives in v0.3.0. A new shell interpreter or terminal emulator written from scratch is not currently planned. If "own terminal" means a bundled Unix environment like MobaXterm's, clarify that separately; optional WSL/pwsh/Git Bash discovery remains planned but is not a delivered bundled Unix environment.

### v0.8.0 – Portable delivery and everyday workflows [DELIVERED; WINDOWS PACKAGE AND PORTABLE VERIFIED]
- 2026-11-08 user feedback takes priority over the earlier tunnel-only milestone. Ship portable Windows ZIP and EXE as verified GitHub Release assets; retain the MSI as an alternative. A portable marker selects executable-relative data/WebView storage and an isolated Windows-vault namespace. The ZIP never includes user data. WebView2 Runtime remains required on Windows.
- NSIS EXE uninstall: ask whether to remove only installed TermiX:ssh credentials, default No; silent uninstall/upgrade retains them. Never remove other apps, portable credentials or private-key files. MSI uninstall retains credentials; interactive credential removal is currently specific to the EXE uninstaller.
- Replace memory-only snippets with a saved Commands tab beside Sessions/SFTP: create, edit, delete, search and explicitly execute in the identified terminal. Typed bounded local command definitions, no automatic execution; never store secrets. Basic secret-pattern rejection is not a general secret detector.
- Compact one-row SFTP icon toolbar with tooltips: download/upload/refresh/create file/create folder/delete selection. Exclusive file creation, nonrecursive deletion with confirmation, symbolic-link protection. Keep replacement opt-in under concise options; remove the long persistent help paragraph and duplicate top-right Files button.
- Show a themed startup surface and keep the native window hidden until the styled interface is ready, with a bounded fallback. Do not claim measured installed startup latency from browser mocks.
- External editing becomes nonmodal: unchanged return goes straight to the terminal; foreground/focus checks detect stable saved changes, then request server-transfer confirmation. No automatic upload; existing conflict checks remain. Working copies can remain in temp after a crash/disconnect and require explicit completion; external editors are trusted applications.
- Application/tag commit `81205dc3de017a3772955ecb9814ee8540efb8e9`; [build 42468504906](https://github.com/TomateMozzarella/TermiX/actions/runs/42468504906) passed 110 checks (35 native Windows, 35 frontend, 32 browser, 8 release-receipt), EXE/MSI packaging, a running-v0.7 upgrade with byte-identical catalog/preferences/known-hosts and portable startup from another working directory with isolated data/WebView. [Publication 42469661873](https://github.com/TomateMozzarella/TermiX/actions/runs/42469661873) published the exact EXE/MSI/portable ZIP. EXE SHA-256 `37cb0677fe93849221ecbb7e88774f922fc75d58e833092ec08af0a660244e24` matches GitHub and the chat copy. Portable ZIP SHA-256 `75a9db775685bea7eb9f96a1b6a9bd3ab14b5152d6e362c62c5e90597d45bf5e`. Interactive uninstall choices, wider editor/server interoperability and real startup timing remain manual validation items.
- Saved commands were verified across relaunch in native storage/browser workflows. The upgrade check covers existing catalog/preferences/known-hosts; wider portable update/move and interactive credential-uninstall scenarios remain manual. Official bundler downloads use pinned Tauri hashes and bounded retries after repeated transient HTTP-504 failures.

### v0.9.0 – Rendering, monitoring and daily workspace [DELIVERED; WINDOWS CLOSE AND LINUX COLLECTOR VERIFIED]
- 2026-11-08 installed screenshots exposed missing xterm runtime styles/cursor and overlapping Monaco lines after v0.8 added hashed startup CSS. Add explicit style-element/attribute policy while preserving self-only scripts/workers and all script hashing; production browser tests must include Tauri-style hashes.
- Fix native close with the main-window destroy capability and one coordinated unsaved-work guard. Cancel must keep all transports alive; accepted close performs normal native cleanup.
- Linux monitoring: bounded read-only fixed command over the existing verified SSH transport, separate channel, five-second foreground sampling, CPU deltas, RAM, root-filesystem usage, network rates, uptime, visible sshd session processes and logged-in user count. No sudo or remote installation. Unsupported/missing tools, namespaces and server permissions can limit values; do not show stale data as current. Other host operating systems were not included in v0.9; see v0.12.0.
- Compact named commands; hover/edit reveals text, right-click run/edit/delete and confirmed double-click execution. SFTP mouse back traverses successful visited directories without navigating/reloading the application.
- External editors still require a local copy; preserve safe original filenames in unique temporary folders. No direct remote-path claim, automatic upload or relaxed conflict checking.
- Keep settings a stable viewport-bounded size across categories; scroll content while navigation/footer stay visible. Standardize calm rounded controls/panels/menus without styling xterm/Monaco internals globally.
- User requested six visible terminals: arrange up to six existing tabs in a 3x2/2x3 grid, keep their processes/transports and explicit focused command target. Arbitrary draggable split ratios and persistent split geometry remain follow-ups.
- Multi-Execute is explicitly requested for planning: opt-in selected targets, visible recipient list and a confirmation before broadcasting; never automatically mirror passwords or input. Not shipped in v0.9.
- Application/tag commit `4e54ab96b2ce798b1c0ee3aadc39ff1f65c041b2`; [build 42473674531](https://github.com/TomateMozzarella/TermiX/actions/runs/42473674531) passed 118 checks (37 native Windows, 36 frontend, 36 production browser, 8 receipt checks and one exact-collector check on real Linux). EXE/MSI packaging, a running-v0.8 upgrade preserving catalog/preferences/known-hosts/commands bytes, portable data/WebView isolation and a real native main-window close of the shipped portable app passed. [Publication 42475873920](https://github.com/TomateMozzarella/TermiX/actions/runs/42475873920) published the exact EXE/MSI/portable ZIP. EXE SHA-256 `38d79115a06f675ef9b2d3fc24f895debab99f2103a5d98a5fbdd347447616be` matches GitHub and the chat copy; portable ZIP SHA-256 `b352b8983c7185e279c7673d61a27944a47845fd1818712a61ee47bec7537c45`. Wider native gesture/editor/server interoperability, interactive uninstall choices, measured startup latency and independent review remain separate manual work.
- The real Windows close test was added because the previous mocked browser checks did not exercise the SDK's final native destroy permission; the production-CSP test reproduces Tauri-style CSS hashes and checks visible terminal colours/cursor and Monaco line geometry.
- Move SSH tunnels after these reported stability/UX issues.

### v0.10.0 – SSH tunnels and daily workflow [DELIVERED]

Application/tag commit `ce50cc0bb73cda73573aeed3a880bc6f80affe19`; [build 42489925990](https://github.com/TomateMozzarella/TermiX/actions/runs/42489925990) passed 126 checks (41 native Windows, 36 frontend, 40 production browser, 8 receipt checks and one exact Linux collector check). Both 4 MiB tunnel directions, active stop and SSH continuity passed, as did recursive SFTP content/empty-directory/overwrite checks. EXE/MSI packaging, a running-v0.9 upgrade preserving catalog/preferences/known-hosts/commands bytes, portable isolation and actual native close passed. [Publication 42491528367](https://github.com/TomateMozzarella/TermiX/actions/runs/42491528367) published the exact immutable EXE/MSI/portable ZIP. EXE SHA-256 `01777e131ac56cd93f6995195bbff510cbd32338055add010df556801d9c87e3` matches GitHub and the chat copy; portable ZIP SHA-256 `87e52cf6daaf7ee89fe38ba0accca93e4f9404e532b638098fc230df15893491`. Interactive folder-picker/gesture choices, broader interoperability and independent review remain manual validation areas.

- Implement the four post-v0.9 UI requests above. Retain language split; no rewrite just to reduce GitHub language counts.
- Later screenshot feedback: compact tab menu, named colour circles instead of hex values, grouped layout/close actions, factual SSH connection welcome without claiming X11/compression support.
- Tunnel scope: existing verified/authenticated SSH session, explicit local/remote directions, loopback-only requested binds, target host/port, start/list/stop, no persistence/automatic restoration, eight tunnels and eight peers each, bounded buffers and shutdown on SSH/window close. Local target is resolved by the server; remote target uses a numeric client-side IP. Remote server binding policy can affect actual exposure. Cancellation uses the library listener lifecycle; interrupted transports can require disconnect for final server cleanup.
- Local and remote port forwarding, lifecycle UI, explicit binding configuration, secure defaults and errors.
- Review security implications of exposing listening ports.

### v0.11.0 – Workspace redesign [PUBLISHED]

See the [v0.11.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.11.0) release notes.

- Toolbar shortcuts, grouped context menus, searchable collapsed session folders, empty startup and SSH reconnect with R.
- Up to six visible terminals with explicit Multi-Execute confirmation for two or more ready panes.

### Additional protocols: shipped versus open
- v0.12.0 shipped saved RDP sessions that launch Windows Remote Desktop with a validated host and port. Windows handles sign-in and certificate prompts.
- Embedded RDP, serial connections and X11 still require separate feasibility and security evaluation.
- Do not conflate the shipped RDP launcher with validation against specific installed Windows/RDP environments.

### v0.11.2 — Sessions, saved commands and terminal output [PUBLISHED]

See the [v0.11.2](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.11.2) release notes.

- Choose a custom tab colour alongside the four presets.
- Import and export saved commands as local JSON. Preview imports and retain existing commands.
- Give sessions and folders their own context menus with scoped import/export and management actions. Alternate SSH login uses the normal host verification flow and leaves the saved login unchanged.
- Open a read-only snapshot of terminal scrollback in the integrated editor.
- Desktop shortcuts, session defaults, host ping, third-party imports and bulk connect followed in v0.12.0. Folder nesting and team sharing remain separate evaluation items.

### v0.11.1 — Visual follow-up [PUBLISHED]

See the [v0.11.1](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.11.1) release notes.

These are the original feedback and acceptance notes from 2026-11-14, not a list of unfinished release work. Retain every existing action and ask the user before removing any feature.

- Context menus: remove the stray rule above the first terminal menu group and use one separator between groups, including around the tab colour swatches. Keep named swatches, icons and direct access to actions.
- Toolbar and Help: group Settings and Help at the right edge, with Help last and consistent icon, spacing and hover/focus states. Keep Help in its own app dialog. Verify Project, Changelog, Updates and Documentation by actually opening each destination from the installed Windows build and checking logged-in access.
- SSH tunnels: style the form with the shared dialog fields. Visually group direction, listening address/port, and target host/port. Present active tunnels and their status/actions separately in the same dialog.
- Split view: show compact visual previews for one through six panes, including both two-pane orientations. Indicate the current choice and why a layout is unavailable. Omit the empty dialog footer. Keep running terminals and Multi-Execute target rules intact when changing the layout.
- Launch with a maximized window and the Connections section collapsed. Align the primary toolbar action with the sidebar navigation.
- Terminal tab strip: match the concept's spacing, rounded tab shapes and clear active state. Support mouse-wheel and arrow scrolling and keep the New Tab button visible. Preserve tab colours, drag reorder, middle-click close, pinning and direct access to tab actions.
- Additional differences from the concept: give split panes their own visible session headers and clear focus treatment, strengthen the primary New Connection action, and review whether Multi-Execute's recipient list makes each target easy to identify at a glance. Keep the approved separate dialogs for Settings, New Connection and Help.
- Compare the installed app with the approved concept in light and dark themes, at normal and narrow widths, with one and six terminal panes. Include screenshots of each affected surface in the review.

### Editor follow-up after v0.11.2 (historical acceptance notes)

This is the original editor brief. See [v0.12.0](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.0) and [v0.12.2](https://github.com/TomateMozzarella/TermiX/releases/tag/v0.12.2) for shipped behavior and the current baseline for later fixes. Keep installed-app checks separate from feature delivery.
- Fix the missing icons in Monaco's Find and Replace controls. The current production assets do not include the Codicon font. Verify the packaged Windows build in both themes with the existing content security policy.
- Investigate the yellow tint in the editor. Distinguish syntax colours from search matches, selections and the active line. Use TermiX theme colours with readable contrast for each state.
- Separate hiding the editor from closing a file. Keep open files, unsaved edits and the chosen comparison in memory when switching back to the terminal or SFTP. Provide a clear way to reopen the editor and an explicit close action with the existing unsaved-edits protection.
- Verify the comparison workflow across folders. Open file A from SFTP, hide the editor, browse to file B and open it, then select A and B by name and path in the editor. Keep the connection and file identity visible. Preserve explicit saving and remote conflict checks.
- Make “Open output in editor” use the preferred editor from Settings. Keep the integrated snapshot read-only. For an external editor, open a local temporary text copy using the configured executable and clean up the copy through the managed temporary-file lifecycle. Keep the output local. Verify the action on installed Windows for local and SSH terminals, including keyboard access and a clear error if the configured editor cannot launch.
- Apply the workspace redesign to the integrated editor and comparison view. Match terminal tabs with rounded shapes, a clear active state, readable truncated file names and visible close buttons. Show which files have unsaved edits and make the full path easy to find when names match. Align the toolbar, search and replace controls, and spacing in both themes.
- Give the main toolbar actions and the editor toolbar actions equal width and height within their respective toolbars. Verify English and German labels at narrow widths and increased UI scale. Preserve emphasis for primary actions and allow file tabs to accommodate long names.
- Rename “Remote editor” and “Remote-Editor” to “TermiX Editor.” Show the connection and file path where they help identify a remote document.
- Move the floating external-files indicator to a consistent spot in the workspace, such as the status bar. Use a readable file count and a clearly visible chevron with an accessible expanded state. Keep the grouped list, optional reminders and existing review before uploading changes.
- Replace generic WebView confirmation prompts for closing TermiX or discarding editor changes with themed, localized TermiX dialogs. Explain what is at risk, keep Cancel easy to reach, and verify that cancelling preserves working copies and unsaved buffers.
- Evaluate editor additions in this order. Add go-to-line and word wrap first, then check indentation controls and format-on-demand for supported file types. Formatting must be explicit, and changes remain in the buffer until saved.

## Security requirements (non-negotiable)
1. No plaintext password, private key or passphrase in persisted session metadata, localStorage, source control, build logs or telemetry.
2. OS credential vault for opt-in saved passwords; user can choose not to save.
3. SSH agent or passphrase-protected existing key files preferred. Never copy private keys into app storage by default.
4. Verify SSH host keys; changed keys require conspicuous blocking confirmation and context.
5. Minimize secrets in frontend IPC and process arguments; sanitize logs/errors; least privilege for Tauri capabilities.
6. Handle SFTP file permissions, temporary copies and overwrite conflicts carefully.
7. Do not mark security work complete without targeted tests and review.

## Release and quality workflow
- Work incrementally by milestone; use small, reviewable commits and keep documentation updated.
- Publish completed, tested milestones through GitHub Releases with downloadable Windows installers and notes. Label experimental builds as prereleases; do not publish every intermediate commit.
- Deliver directly on main. Build and test the exact application source and publish only after the required CI jobs and source/hash receipt pass. Docs-only follow-ups leave versions, tags and assets unchanged.
- GitHub Actions must produce a working Windows installer artifact; do not ask the user to compile locally.
- Build success is not functional correctness: test new functionality, not only compilation.
- Keep Rust, TypeScript, Tauri and Windows bundle paths consistent. Preserve .ico bundling fix.
- Prefer deterministic dependency versions/lockfiles, appropriate CI tests and explicit failure logs.
- Clearly state what works, what is stubbed, and what remains planned.
- Update this roadmap's status after each milestone.

## Open implementation choices
- Current transports are portable-pty and ssh2/libssh2/OpenSSL; Windows saved passwords use Credential Manager. SQLite remains deferred in favour of the versioned JSON catalog. Unsettled choices include non-Windows credential storage, UI component changes, SFTP sync semantics, optional shell detection, and embedded RDP/serial/X11 feasibility.
- Decide these during implementation with tests and threat-model awareness rather than presenting them as already settled.

## User preferences / decisions from discussions
- 2026-11-03/04: the user requested drag/drop, adjustable areas, collapsible groups, tab reorder/middle-click and SSH monitoring. Initial workspace items shipped in v0.5/v0.6. Read-only Linux monitoring shipped in v0.9; v0.12.0 added collectors for FreeBSD, macOS and Windows SSH hosts.
- 2026-11-02 feedback: editing sessions, folder assignment, readable/scalable UI, editor EXE detection plus manual override, friendly URL-to-SSH-host input, macros, clearer terminal/editor/file-browser milestone communication, and tested main integration/GitHub Releases are recorded above. No application code was requested in this feedback turn.
- User approved milestone order above.
- Wants strong security for SSH passwords and keys.
- Wants Notepad++ (or another external program) selectable as editor AND an integrated default editor.
- Wants PowerShell/CMD and Unix-like options including WSL, and eventually SSH.
- Wants modern polished MobaXterm-like design, not a clone of Cygwin's shell.
- Windows 11 first, future cross-platform.
- Build and distribute using GitHub Actions; user does not want local builds.
- For private GitHub artifact links, also provide the installer directly in this chat's outputs when possible; the user encountered a browser 404 on the private artifact URL.
- Default shell belongs in first-run setup and later settings, not a raw always-visible sidebar dropdown. Unify the logo and remove redundant/disconnected status text.
- 2026-11-04 installed v0.5 feedback and v0.6 delivery: drag interception, SFTP upload alignment/side/start directory, terminal contrast, context menus, GitHub EXE assets and tested upgrade preservation are recorded in the v0.6 section. Terminal prompt/true-colour output still depends on the remote shell/application; no remote startup files are modified automatically.

### Recursive SFTP folder upload (2026-11-08)
Added to v0.10: native folder selection, nested files and empty directories, aggregate byte progress and cancellation. Replacement remains opt-in. Links and special files are skipped and counted; traversal is bounded to 10,000 entries and 32 levels. Completed files/directories remain after cancellation; the current partial file is cleaned up. That release did not include Explorer drag/drop or resume; see v0.12.0 above for later transfer behavior. Native Windows protocol integration passed; interactive folder-picker coverage remains separate.

2026-11-08 workflow decision: user explicitly requests working directly on main and retiring old version branches. This supersedes PR-only work. Build the exact main commit and publish only after all required CI jobs and the source/hash receipt pass. Immutable tags/releases remain. Cleanup only expected old tips already contained in main. A redesigned README/project showcase with real UI captures and a labelled demonstration GIF is requested.
Release presentation decision (2026-11-08): every new release gets a concise highlight, clear EXE/MSI/portable downloads, grouped New/Improved/Fixed changes, upgrade notes, known limits and verified-source/checksum assets. Use actual screenshots when useful; do not claim planned work or unverified tests as delivered. Preserve already-published assets/tags.






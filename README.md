<div align="center">
  <img src="public/termix.svg" width="76" alt="TermiX terminal icon">
  <h1>TermiX</h1>
  <p>SSH, SFTP and local terminals for Windows, with an integrated editor.</p>
  <p><a href="https://github.com/TomateMozzarella/TermiX/releases"><strong>Download for Windows</strong></a> · <a href="#see-it-in-action">Watch the demo</a> · <a href="docs/ROADMAP.md">Roadmap</a> · <a href="docs/README.de.md">Deutsch</a></p>
</div>

![TermiX workspace in dark mode](docs/media/workspace-dark.png)

## A workspace that stays out of your way

Connect to your servers, browse remote files and keep your everyday commands close. TermiX combines a minimal interface with a Rust backend for native processes, SSH and file transfers.

**Windows 11 first. English and German. Dark, light or system appearance.** Other platforms remain a development goal; Windows downloads are available today.

## See it in action

![Terminal to SFTP to the integrated editor, with a visible pointer](docs/media/walkthrough.gif)

*Captured from the actual production UI using illustrative test data and mocked connections. The animation demonstrates navigation, not a real remote-server connection or a performance benchmark.*

## What you can do

| Workspace | Included |
| --- | --- |
| Terminals | Local shells and SSH, scrollable tabs with custom colours, up to six panes, detachable live terminals, and Multi-Execute with a preview of the targets. |
| Connections | Saved sessions, folder search, favourites, scoped JSON import/export, alternate SSH login, compatible OpenSSH/PuTTY/MobaXterm imports, SFTP from the session menu, and RDP via Windows Remote Desktop. |
| Remote files | Browse SFTP on the verified SSH connection; upload whole folders or files, resume downloads after interruption, and create or remove files and empty folders. |
| SSH tunnels | Explicit local/remote TCP forwarding with loopback defaults, active connection counts and Stop. |
| Editing | Integrated Monaco editor with find/replace, comparison, explicit server saves and terminal output in your preferred editor. Hide the editor to browse SFTP while retaining its tabs. |
| Commands | Search, run, import and export named commands. JSON imports show a preview before adding commands to the library. |
| Monitoring | Read-only SSH metrics for Linux, FreeBSD, macOS and Windows. Available counters depend on the remote system. |
| Appearance | Light/dark/system, accent colours, readable font and UI scaling; categorized settings and first-run setup. |

<table>
<tr>
<td width="50%"><img src="docs/media/sftp-dark.png" alt="Compact SFTP sidebar"><p><strong>Files alongside your terminal.</strong> A compact toolbar and shared sidebar keep the workspace focused.</p></td>
<td width="50%"><img src="docs/media/editor-dark.png" alt="Integrated remote editor"><p><strong>Edit without losing context.</strong> Search, replace and compare, with explicit server saves.</p></td>
</tr>
</table>

### Workspace updates

[v0.12.3](docs/releases/v0.12.3.md) restores Windows terminal paste through right-click and keyboard shortcuts. [Clipboard consent preview](docs/media/clipboard-dark.png).

[v0.12.2](docs/releases/v0.12.2.md) adds a dedicated search and navigation panel, clearer file comparison, and read-only local file tabs that can be compared with remote files. [See editor search](docs/media/editor-search-dark.png).

[v0.12.1](docs/releases/v0.12.1.md) brings direct terminal macro recording, persistent editor tabs, a larger two-file comparison and a resizable local SFTP list with search.

The [v0.12.0 development notes](docs/releases/v0.12.0.md) cover the TermiX Editor workspace, external file review and saved RDP sessions that open in Windows Remote Desktop.

[v0.11.2](docs/releases/v0.11.2.md) adds custom tab colours, saved command import/export, session and folder context menus, and a read-only terminal output view. The [v0.11.1 notes](docs/releases/v0.11.1.md) cover the toolbar, help, split previews and tab scrolling.

<table>
<tr>
<td width="50%"><img src="docs/media/split-layouts-dark.png" alt="Visual split layout options for one to six terminals"><p>Preview the terminal layout before switching.</p></td>
<td width="50%"><img src="docs/media/commands-light.png" alt="Saved commands with import and export controls"><p>Manage named commands and move them between installations.</p></td>
</tr>
</table>

In v0.12.0, interrupted downloads can resume after reconnect or restart when the local prefix matches. Folder upload retries skip byte-identical files and restart the interrupted file. See the [roadmap](docs/ROADMAP.md) for remaining work.

## Download and get started

1. Open [GitHub Releases](https://github.com/TomateMozzarella/TermiX/releases) and select the newest published development release.
2. Choose **`*-setup.exe`** for installation, **`*.msi`** for MSI deployment, or **`*-portable.zip`** to extract and run without installation.
3. Complete setup, then add a session or open a local shell.

Keep the portable `data` folder when updating. WebView2 Runtime is required. Downloads are currently unsigned, so Windows may show a reputation warning. Checksums and the source/build receipt accompany each release.

## Development and license

TermiX was developed primarily with AI assistance. The project uses the [PolyForm Noncommercial License 1.0.0](LICENSE). Commercial use and resale require separate permission. Third-party dependencies have their own licenses.

## Designed with explicit control

SSH host keys are verified; changed keys require explicit review. Passwords use the Windows credential vault rather than session JSON. External edits require transfer approval and retain remote-conflict checks. Monitoring is read-only. Commands run only when you invoke them; tunnels never restore automatically.

This is active development software. See [security scope and limitations](docs/SECURITY.md), [release notes](docs/releases) and [verified build history](docs/PROJECT-HISTORY.md).

## Build and contribute

Tauri 2 · Rust · React · TypeScript · xterm.js · Monaco

Development now takes place directly on `main`. Application pushes to main trigger CI. Linux runs the browser suite and Linux monitoring checks. Windows validates native integration, packaging, upgrades and portable isolation. Publication requires all three checks and the build receipt for the exact source. Docs-only pushes skip the build.

See the [contributor instructions](AGENTS.md), [development history and build guidance](docs/PROJECT-HISTORY.md) and [roadmap](docs/ROADMAP.md).

126 checks passed for v0.10.0, including both tunnel directions and recursive SFTP. Installer upgrades and portable isolation also passed. [Verified build and delivery history](docs/PROJECT-HISTORY.md).





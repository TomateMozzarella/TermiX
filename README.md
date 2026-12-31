<div align="center">
  <img src="public/termix.svg" width="80" alt="TermiX icon">
  <h1>TermiX</h1>
  <p><strong>SSH, SFTP and local terminals in one Windows workspace.</strong></p>
  <p><a href="https://github.com/TomateMozzarella/TermiX/releases"><strong>Download for Windows</strong></a> · <a href="#workspace-tour">Workspace tour</a> · <a href="docs/README.de.md">Deutsch</a></p>
</div>

![TermiX workspace showing a saved SSH session, terminal and remote monitoring](docs/media/workspace-dark.png)

## Download

Choose the newest published version on [GitHub Releases](https://github.com/TomateMozzarella/TermiX/releases). A version appears there after its build, tests and publication finish.

| Package | When to use it |
| --- | --- |
| **EXE setup** | Install or update on a Windows 11 PC. |
| **Portable ZIP** | Extract and run TermiX without setup. Keep the adjacent data folder when updating. |
| **MSI** | Install through Windows Installer. |

WebView2 Runtime is required. Release pages include checksums and a build receipt. Windows may warn about unsigned downloads. The installed EXE supports verified in-app upgrades starting with v0.16.1. Install newer releases from **Settings → Updates** using **Update and restart**. MSI and portable installations use the GitHub downloads. [Preview the Updates settings](docs/media/updates-settings.png).

[What's new in v0.17.0](docs/releases/v0.17.0.md) · [Release history](docs/releases)

## Workspace tour

![TermiX demo showing terminal search, SFTP browsing and finding text in the integrated editor](docs/media/walkthrough.gif)

*Captured from TermiX v0.17.0 with a simulated SSH session.*

| Tool | What you can do |
| --- | --- |
| **Terminals** | Open PowerShell, CMD or SSH. Find output with Ctrl+F or open the terminal menu with a right-click. Arrange up to six panes, detach live terminals or send a confirmed command to selected panes. |
| **Sessions** | Connect with a saved password after host-key verification, organize connections in folders, import compatible OpenSSH, PuTTY and MobaXterm entries, or launch saved RDP sessions in Windows Remote Desktop. Review unused credentials and trusted keys under Settings → SSH maintenance. |
| **SFTP** | Open SFTP automatically after SSH sign-in (configurable under Settings → Files), set a starting folder and [follow the terminal folder](docs/SFTP.md) per SSH profile. Browse local and remote files with an optional details table, upload folders, queue transfers, resume verified partial downloads and compare files in the integrated editor. |
| **Editor** | Search with regular expressions, preview replacements across open editable server files and compare files. Use the editor context menu to navigate or edit, and middle-click a document tab to close it. Review local files in read-only tabs and explicitly save each changed remote file. |
| **Commands and tunnels** | Record terminal input as an editable macro, import or export saved commands, and manage local and remote SSH forwards. |
| **Monitoring** | View available read-only metrics from Linux, FreeBSD, macOS or Windows SSH hosts. |

<table>
<tr>
<td colspan="2"><a href="docs/media/terminal-search-dark.png"><img src="docs/media/terminal-search-dark.png" alt="Full-width search in the SSH terminal"></a><br><strong>Terminal search with Ctrl+F</strong></td>
</tr>
<tr>
<td width="50%"><a href="docs/media/sftp-dark.png"><img src="docs/media/sftp-dark.png" alt="SFTP sidebar"></a><br><strong>SFTP beside the terminal</strong></td>
<td width="50%"><a href="docs/media/editor-search-dark.png"><img src="docs/media/editor-search-dark.png" alt="TermiX Editor search panel"></a><br><strong>Search in the TermiX Editor</strong></td>
</tr>
<tr>
<td width="50%"><a href="docs/media/split-layouts-dark.png"><img src="docs/media/split-layouts-dark.png" alt="Terminal split layout options"></a><br><strong>Layouts for up to six terminals</strong></td>
<td width="50%"><a href="docs/media/clipboard-dark.png"><img src="docs/media/clipboard-dark.png" alt="Terminal clipboard permission dialog"></a><br><strong>Clipboard permission in TermiX</strong></td>
</tr>
</table>

## Security and development

TermiX verifies SSH host keys and stores optional passwords in the Windows credential vault. Uploads from external editors require approval and check for server-side changes. Recovered external working copies are listed after restarting TermiX. [Security model](docs/SECURITY.md)

The application uses Tauri, Rust, React, TypeScript, xterm.js and Monaco. Development is primarily AI-assisted. GitHub Actions checks the browser workflows, native Windows integration, installer upgrades and portable startup before publishing. [Build history](docs/PROJECT-HISTORY.md) · [Contributor guide](AGENTS.md) · [Roadmap](docs/ROADMAP.md)

## License

TermiX is licensed under the **GNU General Public License, version 3 only** (`GPL-3.0-only`). Third-party components retain their respective licenses. [License text](LICENSE) · [Licensing and source code](docs/LICENSING.md)

[Release notes](docs/releases) · [Report an issue](https://github.com/TomateMozzarella/TermiX/issues)

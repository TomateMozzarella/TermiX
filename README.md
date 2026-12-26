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

WebView2 Runtime is required. Release pages include checksums and a build receipt. Windows may warn about unsigned downloads.

The [v0.13.0 release notes](docs/releases/v0.13.0.md) cover atomic SFTP replacement, configurable editor hiding after a successful save, directory refresh and stability improvements. Latest patch updates and grouped change notes are published on the [GitHub Releases page](https://github.com/TomateMozzarella/TermiX/releases); the versioned notes are also kept in [`docs/releases`](docs/releases).

## Workspace tour

![Demo showing the transition from SSH terminal to SFTP and the integrated editor](docs/media/walkthrough.gif)

*The demo uses the production interface with an illustrative, simulated SSH session.*

| Tool | What you can do |
| --- | --- |
| **Terminals** | Open PowerShell, CMD or SSH. Find output with Ctrl+F or open the terminal menu with a right-click. Arrange up to six panes, detach live terminals or send a confirmed command to selected panes. |
| **Sessions** | Connect with a saved password after host-key verification, organize connections in folders, import compatible OpenSSH, PuTTY and MobaXterm entries, or launch saved RDP sessions in Windows Remote Desktop. |
| **SFTP** | Open SFTP automatically after SSH sign-in (configurable under Settings → Files), set a starting folder per connection and optionally [follow the terminal folder](docs/SFTP.md). Browse local and remote files with an optional details table, upload folders, resume verified partial downloads and compare files in the integrated editor. |
| **Editor** | Search with regular expressions, preview replacements across open editable server files, compare files and save each changed file explicitly. |
| **Editor** | Find, replace, jump to a line and compare open files. Review local files in read-only tabs and explicitly save remote edits. |
| **Commands and tunnels** | Record terminal input as an editable macro, import or export saved commands, and manage local and remote SSH forwards. |
| **Monitoring** | View available read-only metrics from Linux, FreeBSD, macOS or Windows SSH hosts. |

<table>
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

TermiX is source-available under the **PolyForm Noncommercial License 1.0.0**. Commercial use and resale require separate permission. Third-party components retain their own licenses. [License notice](LICENSE) · [Licensing options](docs/LICENSING.md)

[Release notes](docs/releases) · [Report an issue](https://github.com/TomateMozzarella/TermiX/issues)

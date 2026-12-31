# Project media

The README screenshots and walkthrough show the built TermiX v0.17.0 interface with mock IPC. Hosts, accounts, files and metrics are illustrative.

From the repository root, capture the terminal search, SFTP and editor walkthrough and stills with `npx playwright test --config scripts/project-demo.config.ts`. Encode the GIF with `python scripts/make-project-gif.py` (requires Pillow).

Run the relevant Playwright tests with `TERMIX_PREVIEW_DIR` set to export the supplementary screenshots. Copy the following captures into this directory under their public filenames.

| Test file | Capture | Public filename |
| --- | --- | --- |
| `workspace-redesign.e2e.ts` | `TermiX-0.11.1-Split-layouts-dark` | `split-layouts-dark.png` |
| `preferences.e2e.ts` | `TermiX-0.11.1-Hilfe` | `help-de-dark.png` |
| `productivity.e2e.ts` | `TermiX-Clipboard-Consent` | `clipboard-dark.png` |
| `productivity.e2e.ts` | `TermiX-Clipboard-Notice` | `clipboard-notice.png` |
| `productivity.e2e.ts` | `TermiX-Recovered-Files` | `recovered-files.png` |
| `workspace.e2e.ts` | `TermiX-Collapsed-Folders` | `collapsed-folders.png` |
| `sftp-options.e2e.ts` | `TermiX-SFTP-details` | `sftp-details.png` |
| `v9.e2e.ts` | `TermiX-0.9.0-Commands` | `commands-light.png` |
| `preferences.e2e.ts` | `TermiX-Updates-settings` | `updates-settings.png` |

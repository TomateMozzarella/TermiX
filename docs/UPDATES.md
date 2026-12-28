# Windows in-app updates

The installed Windows x64 EXE supports checking, downloading and applying an update from **Settings → Updates**. On the first transition from an older release, install the normal NSIS EXE once to enroll that installation. MSI and portable builds use the GitHub download link.

## Signing a release

- Generate a dedicated Tauri updater signing key in a secure environment. Back up the private key separately. Add the public key's complete encoded value as the GitHub Actions repository variable `TERMIX_UPDATER_PUBLIC_KEY`.
- Add the private key as the Actions secret `TAURI_SIGNING_PRIVATE_KEY`. Set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as a secret when the key is password protected. Keep private material out of Git and build artifacts.
- On the requested release build, Windows CI embeds the public key and signs the exact EXE. The installed-upgrade test verifies the signature and its version binding, launches the installer with Tauri's upgrade and restart flags, and checks restart and profile preservation. The release receipt covers `latest.json` and the installer together. Publication verifies both again before exposing the draft as a release.
- If CI has no production key pair, the upgrade test uses a disposable key. This verifies the upgrade mechanics while keeping publication gated on a production signature.
- Keep using the same public key for upgrades to already installed copies. Plan and verify a key migration before rotating it. This updater signature is separate from Windows Authenticode.

## Before the first signed publication

Use an isolated Windows profile and two signed versions with the production workflow or a test key and repository. Check the manual update, cancellation and retry during download, a changed installer, a signed older installer advertised as newer, blocked installation with editor changes or active SFTP/tunnels, and a successful upgrade and restart with the original profile data. Also exercise the MSI and portable download links. Ordinary CI verifies the code and signature fixture without publishing or using the production signing secret.

If a download or signature check fails, keep using the open application and retry from Settings. If the Windows installer fails or is cancelled after TermiX closes, start the installed application from the Start menu. If it cannot start, run a verified EXE installer from GitHub over the existing installation and keep the TermiX profile data.

After verification, the candidate is kept in an automatically deleted temporary file. Choose **Discard download** to remove it without installing.

# Windows in-app updates

Install v0.16.1 from the GitHub EXE setup once. When a later eligible release appears, open **Settings → Updates**, check for the release and choose **Update and restart**. TermiX downloads the installer, checks its GitHub Actions build provenance and launches the Windows upgrade. The installer replaces the application files and restarts TermiX with the existing profile. MSI and portable users can download packages in the same tab and install them manually.

## How TermiX verifies the installer

The Windows workflow uses GitHub Actions OIDC and Sigstore to attest the setup executable. Publication verifies that proof, the receipt and the exact source commit before making the download public. The release includes the portable ZIP, MSI, EXE, provenance bundle and SHA-256 checksums. There is no TermiX-owned signing key to generate or store.

The EXE installer includes a checksum-pinned copy of the official GitHub CLI verifier. TermiX downloads the proof and executable from the project's release, then uses the verifier and its Sigstore trust roots. It checks the signed artifact digest, repository name and stable numeric ID, hosted runner, Windows workflow identity, main-branch source commit and exact versioned installer filename. This uses Sigstore to verify GitHub's attestation and is separate from Windows Authenticode.

## Recovering from a failed update

A failed download or verification leaves the running installation available. Retry from Updates or open GitHub for a manual installation. TermiX pauses installation when work needs to be saved or transfers or tunnels are active. Leaving the Updates tab during the download stops the pending automatic restart. You can reopen Updates to install a verified download later.

If the installer fails after TermiX closes, reopen TermiX from Start. If it cannot start, run the verified GitHub EXE over your installation and retain the existing profile. The app creates an isolated installer staging file and removes stale generated installers during later update attempts.

See [GitHub artifact attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations) for the provenance format.

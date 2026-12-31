$ErrorActionPreference = 'Stop'
# Runs only on the disposable Windows CI machine, never on the user's desktop.
if ($env:CI -ne 'true') { throw 'Installer smoke test requires isolated CI' }
$installDir = Join-Path $env:RUNNER_TEMP 'TermiX-installer-check'
$version = (Get-Content -Raw 'package.json' | ConvertFrom-Json).version
$installers = @(Get-ChildItem 'src-tauri/target/release/bundle/nsis/*-setup.exe' | Where-Object { $_.Name.StartsWith("TermiX_${version}_") })
if ($installers.Count -ne 1) { throw 'Expected exactly one installer for the current version' }
$installer = $installers[0].FullName
if (!$installer) { throw 'Installer missing' }

$bootstrapInstaller = $installer
$bootstrapVersion = $version
$upgradeBaselines = @{
 '0.17.0' = @{ Version = '0.16.1'; Hash = 'E1E52824D012058EA247370728C84F61ACF7F73F60D42F25C1666C6F0AD4CBA7' }
 '0.16.1' = @{ Version = '0.16.0'; Hash = '3BB617AF16D644D1A088048092004EDCBB0E5DA6653C8370EA3B30D25F22DBCC' }
 '0.16.0' = @{ Version = '0.15.1'; Hash = 'F17A38921F9FACDFF34A33F4FBE9ADF9287F79B3AABAFC7FE6C232D5DEDEAC8F' }
 '0.15.1' = @{ Version = '0.15.0'; Hash = '0E198C5C5BCA08E198226842B9DC120EEC789D8FFDBD3A770AA7F245672B3D9D' }
 '0.15.0' = @{ Version = '0.14.8'; Hash = '6553F2B2FAA9D13B508097D8742A8400952E3592A1A6B85242482D95BD5DA191' }
 '0.10.0' = @{ Version = '0.9.0'; Hash = '38D79115A06F675EF9B2D3FC24F895DEBAB99F2103A5D98A5FBDD347447616BE' }
 '0.11.0' = @{ Version = '0.10.0'; Hash = '01777E131AC56CD93F6995195BBFF510CBD32338055ADD010DF556801D9C87E3' }
 '0.12.4' = @{ Version = '0.12.3'; Hash = 'C6C2E82F7612AF12B3207BC7EDBFEE4C2A27846360DFA6825380A30388F89017' }
 '0.12.3' = @{ Version = '0.12.2'; Hash = '2E9B4C43052BB6875D46209AD2708457B401FA9A5748FD6A2EAFE9FEBD045169' }
 '0.12.2' = @{ Version = '0.12.1'; Hash = 'D769107DD5E82F466ECD0BA5D4A01B33689DF30F8E65E2C556DE589B49448309' }
 '0.12.1' = @{ Version = '0.12.0'; Hash = '0FBF82C50C0D0A0BBFC79EC7917DFD932C451C84748304FC68B9F54581451221' }
 '0.12.0' = @{ Version = '0.11.2'; Hash = '7331A41AB5C19BFCD80252FB86FDCE01958C5915D6A09FFAD7492EB61F05D1D6' }
}
$baseline = $upgradeBaselines[$version]
if ($baseline) {
 $bootstrapVersion = $baseline.Version
 $baselineDir = Join-Path $env:RUNNER_TEMP "termix-baseline-$bootstrapVersion"
 $baselineFile = "TermiX_${bootstrapVersion}_x64-setup.exe"
 New-Item -ItemType Directory -Force -Path $baselineDir | Out-Null
 gh release download "v$bootstrapVersion" --repo $env:GH_REPO --pattern $baselineFile --dir $baselineDir
 if ($LASTEXITCODE -ne 0) { throw "Could not download the v$bootstrapVersion upgrade baseline" }
 $bootstrapInstaller = Join-Path $baselineDir $baselineFile
 if ((Get-FileHash $bootstrapInstaller -Algorithm SHA256).Hash -ne $baseline.Hash) { throw 'Upgrade baseline checksum mismatch' }
}
$desktop = [Environment]::GetFolderPath('Desktop')
$linkPath = Join-Path $desktop 'TermiX.lnk'
if (Test-Path -LiteralPath $linkPath) { throw 'Unexpected pre-existing shortcut in CI' }
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($linkPath)
$shortcut.TargetPath = Join-Path $installDir 'termix.exe'
$shortcut.IconLocation = "$env:WINDIR\System32\shell32.dll,0"
$shortcut.Save()
$process = Start-Process -FilePath $bootstrapInstaller -ArgumentList @('/S', "/D=$installDir") -WindowStyle Hidden -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "Installer exit $($process.ExitCode)" }
foreach ($name in @('termix.exe', 'termix-v3.ico', 'THIRD_PARTY_LICENSES.txt')) {
  if (!(Test-Path -LiteralPath (Join-Path $installDir $name))) { throw "Missing installed resource: $name" }
}
$expectedVersion = [version]$bootstrapVersion
$installedVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $installDir 'termix.exe'))
if ($installedVersion.ProductMajorPart -ne $expectedVersion.Major -or $installedVersion.ProductMinorPart -ne $expectedVersion.Minor -or $installedVersion.ProductBuildPart -ne $expectedVersion.Build) { throw 'Installed executable is from another version' }
$installedIcon = Join-Path $installDir 'termix-v3.ico'
if ((Get-FileHash $installedIcon).Hash -ne (Get-FileHash 'src-tauri/icons/icon.ico').Hash) { throw 'Installed icon differs from source' }
$shortcut = $shell.CreateShortcut($linkPath)
if ($shortcut.TargetPath -ne (Join-Path $installDir 'termix.exe')) { throw 'Shortcut target changed' }
if ($shortcut.IconLocation -notlike "$installedIcon,*") { throw "Desktop shortcut still has old icon: $($shortcut.IconLocation)" }

# Upgrade with a live installed application and seeded per-user metadata.
$dataDir = Join-Path $env:APPDATA 'dev.termix.desktop'
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$seed = @{
 'sessions.json' = '{"schemaVersion":2,"revision":1,"folders":[{"id":"retained-folder","name":"Operations"}],"sessions":[{"id":"retained-session","name":"Keep this server","kind":"ssh","host":"example.test","port":22,"username":"test","group":"retained-folder","favorite":true,"authMethod":"stored","sftpStart":"/opt","sftpFollow":false},{"id":"retained-local","name":"Keep this shell","kind":"local","host":"","port":22,"username":"","group":"","fontSize":18}]}'
 'preferences.json' = '{"schemaVersion":2,"setupVersion":2,"setupComplete":true,"defaultShell":"powershell","fontSize":15,"language":"en","theme":"dark","accent":"#71c9bd","editor":"integrated","editorPath":"","uiScale":100}'
 'workspace.json' = '{"schemaVersion":1,"tabs":[{"sessionId":"retained-session","profile":null,"pinned":true,"color":"#71c9bd"},{"sessionId":"retained-local","profile":null,"pinned":false,"color":null}],"active":0,"sidebarWidth":310,"filesWidth":390,"verticalSplit":true,"splitLayout":{"tabs":[0,1],"column":50,"columnSecond":0,"row":50}}'
 'known-hosts.json' = '{}'
 'commands.json' = '{"schemaVersion":1,"entries":[{"id":"92111111-1111-4111-8111-111111111111","name":"Keep command","text":"echo keep"}]}'
}
$before = @{}
foreach ($fileName in $seed.Keys) {
 [IO.File]::WriteAllText((Join-Path $dataDir $fileName), $seed[$fileName])
 $before[$fileName] = (Get-FileHash (Join-Path $dataDir $fileName)).Hash
}
$appProcess = Start-Process -FilePath (Join-Path $installDir 'termix.exe') -WindowStyle Hidden -PassThru
$restart = $null
$installedExe = Join-Path $installDir 'termix.exe'
try {
 Start-Sleep -Seconds 4
 if ($appProcess.HasExited) { throw 'Installed app failed to remain running before upgrade' }
 $env:TERMIX_ATTESTED_TEST_EXE = $installer
 $env:TERMIX_ATTESTED_TEST_CLI = (Resolve-Path 'src-tauri/windows/generated/termix-update-verifier.exe').Path
 $env:TERMIX_ATTESTED_TEST_VERSION = $version
 $env:TERMIX_ATTESTED_TEST_COMMIT = (git rev-parse HEAD).Trim()
 $env:TERMIX_ATTESTED_TEST_PROOF = (Resolve-Path 'src-tauri/target/release/bundle/update-provenance.jsonl').Path
 cargo test --locked --lib --manifest-path src-tauri/Cargo.toml attested_release_can_launch_only_after_verification -- --nocapture
 if ($LASTEXITCODE -ne 0) { throw 'Attested upgrade verification or launch failed' }
 $deadline = (Get-Date).AddSeconds(90)
 while (!$restart -and (Get-Date) -lt $deadline) {
   Start-Sleep -Milliseconds 500
   $restart = Get-Process -Name 'termix' -ErrorAction SilentlyContinue | Where-Object {
     $_.Path -eq $installedExe -and $_.Id -ne $appProcess.Id
   } | Select-Object -First 1
 }
 if (!$restart) {
   python scripts/check-windows-imports.py $installedExe
   throw 'The verified installer did not restart TermiX'
 }
 Start-Sleep -Seconds 4
 $restart.Refresh()
 if ($restart.HasExited) { throw 'Updated TermiX exited during its first startup' }
 $appProcess.Refresh()
 if (!$appProcess.HasExited) { throw 'Upgrade did not close the exact installed application' }
 foreach ($fileName in $seed.Keys) { if ((Get-FileHash (Join-Path $dataDir $fileName)).Hash -ne $before[$fileName]) { throw "Upgrade changed user data: $fileName" } }
} finally {
 $appProcess.Refresh()
 if (!$appProcess.HasExited) { $appProcess.Kill() }
 if ($restart -and !$restart.HasExited) { $restart.Kill(); $restart.WaitForExit() }
}
$finalVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $installDir 'termix.exe'))
$expectedVersion = [version]$version
if ($finalVersion.ProductMajorPart -ne $expectedVersion.Major -or $finalVersion.ProductMinorPart -ne $expectedVersion.Minor -or $finalVersion.ProductBuildPart -ne $expectedVersion.Build) { throw 'Upgrade installed the wrong executable version' }
if ((Get-FileHash (Join-Path $installDir 'LICENSE.txt')).Hash -ne (Get-FileHash 'LICENSE').Hash) { throw 'Installed project license differs from source' }
if (!(Test-Path -LiteralPath (Join-Path $installDir 'termix-nsis.install') -PathType Leaf)) { throw 'In-app updater installation marker missing' }
if ((Get-FileHash (Join-Path $installDir 'termix-update-verifier.exe')).Hash -cne '0F91A3524706CD8DD4842BA269D972952683E5380DBF73C86330195E7A6E8CAB') {
  throw 'Installed GitHub verifier differs from the checked binary'
}
if (!(Test-Path -LiteralPath (Join-Path $installDir 'GITHUB_CLI_LICENSE.txt') -PathType Leaf)) { throw 'GitHub CLI license missing' }
$appEntry = @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
  Where-Object { $_.DisplayName -eq 'TermiX' -and $_.UninstallString -like "*$installDir*" })
if ($appEntry.Count -ne 1 -or $appEntry[0].Publisher -cne 'TermiX') { throw 'Windows uninstall entry does not show TermiX as publisher' }
Write-Output "Verified GitHub-attested upgrade and automatic restart from $bootstrapVersion to $version."
Write-Output 'Upgrade closes the running installed app and preserves catalog, preferences and known hosts byte-for-byte.'
Write-Output "Silent installation of $version, executable version, bundled licenses and existing desktop shortcut icon verified."

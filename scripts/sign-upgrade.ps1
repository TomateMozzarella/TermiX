$ErrorActionPreference = 'Stop'
if ($env:CI -ne 'true') { throw 'Upgrade signing requires isolated CI' }
$work = Join-Path $env:RUNNER_TEMP 'termix-signed-upgrade'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$version = (Get-Content -Raw 'package.json' | ConvertFrom-Json).version
$files = @(Get-ChildItem 'src-tauri/target/release/bundle/nsis/*-setup.exe' | Where-Object { $_.Name.StartsWith("TermiX_${version}_") })
if ($files.Count -ne 1) { throw 'Expected one NSIS installer to sign' }
$cli = 'node_modules/@tauri-apps/cli/tauri.js'
$keyFile = Join-Path $work 'fixture.key'
$releaseKey = $env:TERMIX_UPDATER_PUBLIC_KEY
$production = ![string]::IsNullOrWhiteSpace($releaseKey) -and ![string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY)
try {
  if (!$production) {
    $password = [Guid]::NewGuid().ToString()
    & node $cli signer generate --ci --password $password --write-keys $keyFile 2>$null | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Could not generate disposable upgrade test key' }
    $env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($keyFile).Trim()
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $password
    $releaseKey = [IO.File]::ReadAllText("$keyFile.pub").Trim()
  }
  & node $cli signer sign --app-version $version $files[0].FullName 2>$null | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'Could not sign the Windows upgrade candidate' }
  [IO.File]::WriteAllText((Join-Path $work 'public.key'), $releaseKey.Trim())
  [IO.File]::WriteAllText((Join-Path $work 'key-mode'), $(if ($production) { 'release' } else { 'fixture' }))
  if (!$production) { Write-Output 'Testing the signed upgrade with a disposable key. Publication still requires the production key.' }
} finally {
  if (Test-Path -LiteralPath $keyFile) { Remove-Item -LiteralPath $keyFile -Force }
}

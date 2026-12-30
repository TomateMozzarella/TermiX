$ErrorActionPreference = 'Stop'
$version = '2.108.0'
$archive = Join-Path $env:RUNNER_TEMP "gh_$($version)_windows_amd64.zip"
$unpacked = Join-Path $env:RUNNER_TEMP 'termix-verified-gh'
$generated = Join-Path $PSScriptRoot '../src-tauri/windows/generated'
$url = "https://github.com/cli/cli/releases/download/v$version/gh_$($version)_windows_amd64.zip"
& curl.exe --fail --silent --show-error --location --retry 3 --max-time 120 --proto '=https' --proto-redir '=https' --output $archive $url
if ($LASTEXITCODE -ne 0) { throw 'Could not download the pinned GitHub verifier' }
if ((Get-FileHash $archive).Hash -cne 'FBF16C540C4C167FD0B55DA15E52CD62EE47A36BDB54E3092583699EFF301EF7') {
  throw 'GitHub CLI archive hash mismatch'
}
Expand-Archive -LiteralPath $archive -DestinationPath $unpacked -Force
$executable = Join-Path $unpacked 'bin/gh.exe'
if ((Get-FileHash $executable).Hash -cne '0F91A3524706CD8DD4842BA269D972952683E5380DBF73C86330195E7A6E8CAB') {
  throw 'GitHub CLI executable hash mismatch'
}
Copy-Item -LiteralPath $executable -Destination (Join-Path $generated 'termix-update-verifier.exe')
Copy-Item -LiteralPath (Join-Path $unpacked 'LICENSE') -Destination (Join-Path $generated 'GITHUB_CLI_LICENSE.txt')

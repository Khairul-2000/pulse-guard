# Run from the repository root after a normal x64 release build.
param([switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
$version = (Get-Content Cargo.toml | Select-String '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
$builder = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'
if (!(Test-Path $builder)) { $builder = (Get-Command makensis.exe).Source }
$null = New-Item -ItemType Directory -Force dist
& $builder /V2 "/DVERSION=$version" packaging\windows\setup.nsi
if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed' }
$name = "pulse-guard_${version}_windows_x64_setup.exe"
$installer = (Resolve-Path "dist\$name").Path
$zip = "pulse-guard_${version}_windows_x64_portable.zip"
Compress-Archive -Path 'target\release\pulse-guard.exe','packaging\windows\pulse-guard.ico','docs\windows.md','LICENSE' -DestinationPath "dist\$zip" -Force
$lines = foreach ($asset in @($name, $zip)) {
    $hash = (Get-FileHash "dist\$asset" -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $asset"
}
[IO.File]::WriteAllText((Join-Path $PWD 'dist\SHA256SUMS-Windows.txt'), ($lines -join "`n") + "`n", [Text.Encoding]::ASCII)
if (!$SmokeTest) { return }

# Only run installation tests in a disposable CI account.
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Use a clean CI runner for the installer test' }
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Pulse Guard'
if (Test-Path $dir) { throw 'Existing installation detected' }
$exe = Join-Path $dir 'pulse-guard.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Pulse Guard.lnk'
function Invoke-Checked([string]$file, [string]$argument) {
    $job = Start-Process -FilePath $file -ArgumentList $argument -PassThru -Wait
    if ($job.ExitCode -ne 0) { throw "Failed to run $file" }
}
Invoke-Checked $installer '/S'
if (!(Test-Path $shortcut)) { throw 'Start menu entry missing' }
if ((Get-FileHash $exe).Hash -ne (Get-FileHash target\release\pulse-guard.exe).Hash) { throw 'Installed executable differs from build' }
Invoke-Checked $exe '--snapshot'
Invoke-Checked (Join-Path $dir 'Uninstall.exe') '/S'
if ((Test-Path $exe) -or (Test-Path $shortcut)) { throw 'Uninstall left executable or shortcut' }

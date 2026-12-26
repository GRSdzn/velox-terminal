param([switch]$InstallOnly)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. "$PSScriptRoot\rust-env.ps1"
Set-Location -LiteralPath $project

function Invoke-Checked([string]$program, [string[]]$arguments) {
    & $program @arguments
    if ($LASTEXITCODE -ne 0) { throw "$program exited with code $LASTEXITCODE" }
}

$rustup = Join-Path $bin 'rustup.exe'
if (!(Test-Path -LiteralPath $rustup)) {
    $url = 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe'
    $installer = Join-Path $tools 'rustup-init.exe'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Write-Host "Downloading rustup to $tools"
    Invoke-WebRequest -UseBasicParsing -Uri "$url.sha256" -OutFile "$installer.sha256"
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $installer
    $expected = ((Get-Content -LiteralPath "$installer.sha256" -Raw).Trim() -split '\s+')[0]
    if ($expected -notmatch '^[0-9a-f]{64}$' -or (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $expected) {
        throw 'Rustup SHA-256 mismatch.'
    }
    Invoke-Checked $installer @('-y','--no-modify-path','--default-host','x86_64-pc-windows-gnu','--profile','minimal','--default-toolchain','stable')
}
if (!(Test-Path "$env:RUSTUP_HOME\toolchains\$env:RUSTUP_TOOLCHAIN\bin\rustc.exe")) {
    Invoke-Checked $rustup @('toolchain','install',$env:RUSTUP_TOOLCHAIN,'--profile','minimal')
}
Invoke-Checked $rustup @('component','add','rustfmt','clippy')
. "$PSScriptRoot\rust-env.ps1"
Invoke-Checked "$bin\rustc.exe" @('-Vv')
$cargo = Join-Path $bin 'cargo.exe'
Invoke-Checked $cargo @('--version')
Invoke-Checked $cargo @('fetch','--target','x86_64-pc-windows-gnu')
if (!$InstallOnly) {
    Invoke-Checked $cargo @('test','--release','--locked')
    Invoke-Checked $cargo @('build','--release','--locked')
    Write-Host "Ready: $env:CARGO_TARGET_DIR\release\velox.exe"
}

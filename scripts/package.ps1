param([string]$Compiler = 'makensis.exe')

$ErrorActionPreference = 'Stop'
$temp = $null
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = (Select-String '^version = "([^"]+)"' Cargo.toml).Matches[0].Groups[1].Value
    $base = "velox-terminal-$version-windows-x64"
    $outputDir = (New-Item -ItemType Directory -Force -Path "dist\v$version").FullName
    $zip = Join-Path $outputDir "$base-portable.zip"
    $installer = Join-Path $outputDir "$base-setup.exe"
    $sums = Join-Path $outputDir 'SHA256SUMS.txt'
    $changes = [IO.File]::ReadAllText((Join-Path $PWD 'CHANGELOG.md'))
    $head = ($changes -split '(?m)^# Velox Terminal v', 3)[1]
    if (!$head -or ($head -split '\r?\n', 2)[0].Trim() -ne $version) {
        throw "The first CHANGELOG.md entry must describe v$version."
    }
    $notes = (($head -split '\r?\n', 2)[1] -replace '(?m)^---\s*\z', '').Trim()
    if (!$notes) { throw "Missing release notes for v$version." }
    if (!(Test-Path target\release\velox.exe)) { throw 'Run cargo build --release --locked first.' }
    & $Compiler /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DOUTPUT_DIR=$outputDir" installer\velox.nsi
    if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $temp = Join-Path $outputDir "$base-$([guid]::NewGuid()).zip"
    $archive = [IO.Compression.ZipFile]::Open($temp, 'Create')
    try {
        $items = @('target/release/velox.exe', 'themes/aurora.json', 'LICENSE', 'CHANGELOG.md')
        foreach ($file in $items) {
            $name = [IO.Path]::GetFileName($file)
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, (Join-Path $PWD $file), "$base/$name"
            ) | Out-Null
        }
        $entry = $archive.CreateEntry("$base/velox.lang")
        $writer = [IO.StreamWriter]::new($entry.Open(), [Text.Encoding]::ASCII)
        try { $writer.Write('en') } finally { $writer.Dispose() }
    } finally { $archive.Dispose() }
    Move-Item -LiteralPath $temp -Destination $zip -Force
    [IO.File]::WriteAllText((Join-Path $outputDir 'RELEASE_NOTES.md'), $notes + [Environment]::NewLine)
    Get-FileHash -LiteralPath $installer,$zip -Algorithm SHA256 |
        ForEach-Object { "$($_.Hash.ToLowerInvariant())  $([IO.Path]::GetFileName($_.Path))" } |
        Set-Content -LiteralPath $sums -Encoding ASCII
    Get-Content $sums
} finally {
    if ($temp -and (Test-Path -LiteralPath $temp)) {
        Remove-Item -LiteralPath $temp
    }
    Pop-Location
}

param([string]$Compiler = 'makensis.exe')

$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = (Select-String '^version = "([^"]+)"' Cargo.toml).Matches[0].Groups[1].Value
    $base = "velox-terminal-$version-windows-x64"
    $zip = "dist\$base-portable.zip"
    $installer = "dist\$base-setup.exe"
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    if (!(Test-Path target\release\velox.exe)) { throw 'Run cargo build --release --locked first.' }
    & $Compiler /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" installer\velox.nsi
    if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $temp = "dist\$base-$([guid]::NewGuid()).zip"
    $archive = [IO.Compression.ZipFile]::Open((Join-Path $PWD $temp), 'Create')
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
    Get-FileHash -LiteralPath $installer,$zip -Algorithm SHA256 |
        ForEach-Object { "$($_.Hash.ToLowerInvariant())  $([IO.Path]::GetFileName($_.Path))" } |
        Set-Content -LiteralPath dist\SHA256SUMS.txt -Encoding ASCII
    Get-Content dist\SHA256SUMS.txt
} finally {
    Pop-Location
}

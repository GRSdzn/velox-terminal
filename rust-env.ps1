$project = $PSScriptRoot
if ([IO.Path]::GetPathRoot($project) -ne 'D:\') {
    throw 'Keep this project on drive D: before running setup.'
}
$tools = Join-Path $project '.tools'
$env:CARGO_HOME = Join-Path $tools 'cargo'
$env:RUSTUP_HOME = Join-Path $tools 'rustup'
$env:CARGO_TARGET_DIR = Join-Path $project 'target'
$env:TEMP = Join-Path $tools 'tmp'
$env:TMP = $env:TEMP
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
$bin = Join-Path $env:CARGO_HOME 'bin'
if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
New-Item -ItemType Directory -Force -Path $tools,$env:TEMP | Out-Null
# rust-mingw ships GNU dlltool without its assembler. Use Rust's built-in LLVM librarian.
$env:VELOX_LLD = Join-Path $env:RUSTUP_HOME "toolchains\$env:RUSTUP_TOOLCHAIN\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe"
$adapter = Join-Path $tools 'import-lib.exe'
$source = Join-Path $project 'scripts\import-lib.rs'
if (Test-Path -LiteralPath $env:VELOX_LLD) {
    if (!(Test-Path -LiteralPath $adapter) -or (Get-Item $source).LastWriteTimeUtc -gt (Get-Item $adapter).LastWriteTimeUtc) {
        & "$bin\rustc.exe" --edition=2021 $source -o $adapter
        if ($LASTEXITCODE -ne 0) { throw 'Could not build the LLVM import library adapter.' }
    }
    # Keep both the import libraries and the final PE executable on LLVM.
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "-Cdlltool=$adapter", '-Clinker=rust-lld', '-Clinker-flavor=ld.lld', '-Clink-self-contained=yes'
    ) -join [char]31
}

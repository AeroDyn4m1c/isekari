# Build the Windows release file into dist\ (run on Windows; needs rustup and
# the Visual Studio Build Tools):  powershell -File build-windows.ps1
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo test --release --quiet
if ($LASTEXITCODE) { exit 1 }
cargo build --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\x86_64-pc-windows-msvc\release\maku.exe dist\maku-windows-x86_64.exe -Force
Get-Item dist\maku-windows-x86_64.exe | Format-List Name, Length

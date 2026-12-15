# maku installer for Windows (PowerShell):
#   irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$repo = if ($env:MAKU_REPO) { $env:MAKU_REPO } else { 'AeroDyn4m1c/maku' }

if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -ne 'AMD64') {
    Write-Host "maku has no Windows build for $($env:PROCESSOR_ARCHITECTURE) yet (64-bit Intel/AMD only)."
    exit 1
}
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13

$dest = if ($env:MAKU_INSTALL_DIR) { $env:MAKU_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\maku' }
New-Item -ItemType Directory -Force -Path $dest | Out-Null
$exe = Join-Path $dest 'maku.exe'
$tmp = Join-Path $dest 'maku.new'

Write-Host 'Downloading maku (maku-windows-x86_64.exe)...'
Invoke-WebRequest -UseBasicParsing "https://github.com/$repo/releases/latest/download/maku-windows-x86_64.exe" -OutFile $tmp
if ((Get-Item $tmp).Length -lt 100000) { Remove-Item $tmp; Write-Host 'Download failed.'; exit 1 }
# a running maku can't be overwritten, but it can be renamed away (maku -u does the same)
if (Test-Path $exe) { Move-Item -Force $exe "$exe.old" }
Move-Item -Force $tmp $exe
Remove-Item -ErrorAction SilentlyContinue "$exe.old"
Write-Host "Installed maku $(& $exe -V) to $exe"

# put the folder on the user's PATH (new terminals pick it up)
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $dest)) {
    [Environment]::SetEnvironmentVariable('Path', ($userPath.TrimEnd(';') + ';' + $dest), 'User')
    Write-Host "Added $dest to your PATH. Open a new terminal window to use 'maku'."
}

function Has($c) { [bool](Get-Command $c -ErrorAction SilentlyContinue) }
$vlc = (Test-Path "$env:ProgramFiles\VideoLAN\VLC\vlc.exe") -or (Test-Path "${env:ProgramFiles(x86)}\VideoLAN\VLC\vlc.exe")
if (-not (Has 'mpv') -and -not $vlc) {
    Write-Host 'You need a player: winget install VideoLAN.VLC   (or: winget install mpv)'
}
if (-not (Has 'fzf')) { Write-Host 'Tip: winget install fzf   for nicer menus (maku uses numbered menus without it).' }
if (-not (Has 'ffmpeg')) { Write-Host 'Optional: winget install ffmpeg   to save downloads as .mkv with subtitles inside.' }
Write-Host 'Done! Open a new terminal and run: maku'

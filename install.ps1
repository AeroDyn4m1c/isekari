# maku installer for Windows: everything from the console, no manual downloads.
#   irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.ps1 | iex
# Test version (prerelease):
#   $env:MAKU_TEST=1; irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/maku-test-branch/install.ps1 | iex
# Options (environment variables): MAKU_TEST=1 newest test version, MAKU_NO_DEPS=1 don't
# install the player/fzf/ffmpeg, MAKU_NO_PATH=1 don't touch PATH, MAKU_INSTALL_DIR=folder.
$ErrorActionPreference = 'Stop'
$repo = if ($env:MAKU_REPO) { $env:MAKU_REPO } else { 'AeroDyn4m1c/maku' }
$asset = 'maku-windows-x86_64.exe'

if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -ne 'AMD64') {
    Write-Host "maku has no Windows build for $($env:PROCESSOR_ARCHITECTURE) yet (64-bit Intel/AMD only)."
    exit 1
}
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13

# which release: the latest stable, or (MAKU_TEST) the newest including test versions
if ($env:MAKU_TEST) {
    $rels = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=30"
    $rel = $rels | Where-Object { $_.tag_name -like 'maku-*' -and -not $_.draft -and ($_.assets.name -contains $asset) } | Select-Object -First 1
    if (-not $rel) { Write-Host 'No Windows test release found.'; exit 1 }
    $url = ($rel.assets | Where-Object { $_.name -eq $asset }).browser_download_url
} else {
    $url = "https://github.com/$repo/releases/latest/download/$asset"
}

$dest = if ($env:MAKU_INSTALL_DIR) { $env:MAKU_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\maku' }
New-Item -ItemType Directory -Force -Path $dest | Out-Null
$exe = Join-Path $dest 'maku.exe'
$tmp = Join-Path $dest 'maku.new'

Write-Host 'Downloading maku...'
try { Invoke-WebRequest -UseBasicParsing $url -OutFile $tmp }
catch { Write-Host "Download failed ($($_.Exception.Message)). No stable Windows release yet? Try: `$env:MAKU_TEST=1 first."; exit 1 }
if ((Get-Item $tmp).Length -lt 100000) { Remove-Item $tmp; Write-Host 'Download failed.'; exit 1 }
# a running maku can't be overwritten, but it can be renamed away (maku -u does the same)
if (Test-Path $exe) { Move-Item -Force $exe "$exe.old" }
Move-Item -Force $tmp $exe
Remove-Item -ErrorAction SilentlyContinue "$exe.old"
Write-Host "Installed maku $(& $exe -V) to $exe"

# put the folder on the user's PATH (new terminals pick it up)
if (-not $env:MAKU_NO_PATH) {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not (($userPath -split ';') -contains $dest)) {
        [Environment]::SetEnvironmentVariable('Path', ($userPath.TrimEnd(';') + ';' + $dest), 'User')
        Write-Host "Added $dest to your PATH."
    }
}

# the rest, through winget (Windows 10/11 has it)
function Has($c) { [bool](Get-Command $c -ErrorAction SilentlyContinue) }
function Get-Winget($id, $what) {
    Write-Host "Installing $what..."
    winget install --id $id -e --silent --accept-source-agreements --accept-package-agreements | Out-Null
    if ($LASTEXITCODE -ne 0) { Write-Host "  could not install $what (winget install $id)" }
}
if (-not $env:MAKU_NO_DEPS) {
    if (-not (Has 'winget')) {
        Write-Host 'winget not found: install a player (VLC or mpv) yourself; fzf and ffmpeg are optional.'
    } else {
        $vlc = (Test-Path "$env:ProgramFiles\VideoLAN\VLC\vlc.exe") -or (Test-Path "${env:ProgramFiles(x86)}\VideoLAN\VLC\vlc.exe")
        if (-not (Has 'mpv') -and -not $vlc) { Get-Winget 'VideoLAN.VLC' 'VLC (player)' }
        if (-not (Has 'fzf')) { Get-Winget 'junegunn.fzf' 'fzf (nicer menus)' }
        if (-not (Has 'ffmpeg')) { Get-Winget 'Gyan.FFmpeg' 'ffmpeg (downloads as .mkv)' }
    }
}
Write-Host 'Done! Open a NEW terminal window and run: maku'

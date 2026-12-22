$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$archive = Join-Path $repoRoot 'mpv-dev.7z'
$mpvDir = Join-Path $repoRoot 'libmpv'
$url='https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-21-af4a2cd749/mpv-dev-x86_64-20261221-git-af4a2cd749.7z'
Invoke-WebRequest -Uri $url -OutFile $archive
if ((Get-FileHash $archive).Hash -ne '7bf0611052863ca38d99a69773d70e1f2c26d334520d6c2e31df4b282ebbfab8') { throw 'Unexpected libmpv archive checksum.' }
New-Item -ItemType Directory -Path $mpvDir -Force | Out-Null
$sevenZip = Get-Command 7z.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
if (-not $sevenZip) { $sevenZip = Join-Path $env:ProgramFiles '7-Zip\7z.exe' }
if (-not (Test-Path $sevenZip)) { throw '7-Zip is required to extract mpv-dev.7z.' }
& $sevenZip x -y "-o$mpvDir" $archive | Out-Host
if ($LASTEXITCODE -ne 0) { throw '7-Zip could not extract the mpv development archive.' }
$importLibrary = Join-Path $mpvDir 'libmpv.dll.a'
if (-not (Test-Path $importLibrary) -or -not (Test-Path (Join-Path $mpvDir 'libmpv-2.dll'))) { throw 'The archive is missing libmpv files.' }
Copy-Item $importLibrary (Join-Path $mpvDir 'mpv.lib') -Force
Copy-Item $importLibrary (Join-Path $mpvDir 'mpv-2.lib') -Force

Copy-Item $importLibrary (Join-Path $mpvDir 'libmpv.lib') -Force

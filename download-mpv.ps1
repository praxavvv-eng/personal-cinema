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

# This libmpv build imports the Vulkan loader even with OpenGL output.
# Keep a pinned copy next to libmpv. Do not install or replace graphics drivers.
$components='VulkanRT-X64-1.4.370.0-Components'
$runtime = Join-Path $mpvDir "$components.zip"
Invoke-WebRequest -Uri "https://sdk.lunarg.com/sdk/download/1.4.370.0/windows/$components.zip" -OutFile $runtime -MaximumRetryCount 2
if ((Get-FileHash $runtime).Hash -ne 'c6da9e9a9cd77302e93fa4d1c5e1bbe7587abad80108d5dbebebe0d9ee9dd82f') {throw 'Unexpected Vulkan archive checksum'}
& $sevenZip e -y "-o$mpvDir" $runtime "$components/x64/vulkan-1.dll" "$components/VulkanRT-License.txt" | Out-Host
if ($LASTEXITCODE -ne 0 -or (Get-FileHash "$mpvDir/vulkan-1.dll").Hash -ne '9498883131ff5cf0519700bdcda52713c917b2355cc277af8fade5fd2fe45969') {
    throw 'Cannot verify the x64 Vulkan loader'
}

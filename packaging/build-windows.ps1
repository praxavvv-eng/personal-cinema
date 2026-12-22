# Adapted from Valor's build-windows.sh and Valor.nsi.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$stage = 'dist/windows'
New-Item -ItemType Directory $stage -Force | Out-Null
Copy-Item -LiteralPath 'target/release/PersonalCinema.exe','libmpv/libmpv-2.dll','README.md','LICENSE' -Destination $stage -Force
$notices = "$stage/ThirdParty.txt"
@"
Personal Cinema uses Valor, MIT, Copyright (c) 2026 harsheye. See LICENSE.
Inter is bundled under the SIL Open Font License. TMDB's blue square is the original branding asset by Travis Bell, https://www.themoviedb.org/about/logos-attribution.
The bundled libmpv runtime is the x86_64 build from https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-21-af4a2cd749
Build sources and scripts are at https://github.com/zhongfly/mpv-winbuild and https://github.com/mpv-player/mpv/tree/af4a2cd749 .
This package is for private use. Check the bundled components' source and redistribution requirements before distributing a copy.
"@ | Set-Content $notices
Get-Content -Raw assets/Inter-OFL.txt,assets/mpv-copyright.txt,assets/GPL-3.txt | Add-Content $notices
$meta = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE -ne 0) {throw 'Cannot get component list'}
foreach ($pkg in $meta.packages | Sort-Object name,version) {
    if (!$pkg.source) { continue }
    "`n$($pkg.name) $($pkg.version) | $($pkg.license) | $($pkg.repository)" | Add-Content $notices
    Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path -Parent) -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|NOTICE|COPYING|COPYRIGHT|UNLICENSE)([-_.].*)?$' } | ForEach-Object {
        Get-Content -LiteralPath $_.FullName -Raw | Add-Content $notices
    }
}
Compress-Archive -Path "$stage/*" -DestinationPath dist/PersonalCinema-Portable-x64.zip -Force
$compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe'
if (!(Test-Path $compiler)) {$compiler = (Get-Command makensis.exe).Source}
& $compiler /V2 packaging/PersonalCinema.nsi
if ($LASTEXITCODE -ne 0) {throw 'NSIS failed'}
& 7z x -y -otarget/installer-check dist/PersonalCinema-Setup.exe | Out-Null
if ($LASTEXITCODE -ne 0) {throw 'Installer extraction failed'}
foreach ($file in Get-ChildItem -LiteralPath $stage -File) {
    if ((Get-FileHash $file.FullName).Hash -ne (Get-FileHash "target/installer-check/$($file.Name)").Hash) {throw "Payload mismatch for $($file.Name)"}
}
Get-ChildItem dist/*.exe,dist/*.zip | ForEach-Object { "$((Get-FileHash $_.FullName).Hash)  $($_.Name)" } | Set-Content dist/SHA256SUMS.txt

# Adapted from Valor's build-windows.sh and Valor.nsi.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$root=(Get-Location).ProviderPath
$stage=Join-Path $root 'dist\windows'
New-Item -ItemType Directory $stage -Force | Out-Null
Copy-Item -LiteralPath 'target/release/Lunar.exe','libmpv/libmpv-2.dll','libmpv/vulkan-1.dll','README.md','LICENSE' -Destination $stage -Force
# Use the MSVC tools already needed for building the x64 Rust workspace.
$dumpbin = (Get-Command dumpbin.exe -ErrorAction SilentlyContinue).Source
if (!$dumpbin) {
    $vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    $dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
}
if (!$dumpbin) {throw 'MSVC dumpbin.exe is required for runtime verification'}
foreach ($file in 'Lunar.exe','libmpv-2.dll','vulkan-1.dll') {
    $binary = Join-Path $stage $file
    $info = & $dumpbin /nologo /headers /dependents $binary
    if ($LASTEXITCODE -ne 0 -or !($info -match '8664 machine')) {throw "Expected an x64 binary for $file"}
    $imports = @($info | ForEach-Object {if ($_.Trim() -match '^[\w.-]+\.dll$') { $_.Trim() }})
    if (!$imports.Count -or ($file -eq 'Lunar.exe' -and $imports -notcontains 'libmpv-2.dll')) {throw "Failed to verify library imports for $file"}
    foreach ($dll in $imports) {
        if ($dll -match '^(vcruntime|msvcp|concrt)[0-9]+') {throw "Unexpected MSVC runtime dependency $dll"}
        if ($dll -notmatch '^(api-ms-|ext-ms-)' -and $dll -notin @('libmpv-2.dll','vulkan-1.dll') -and !(Test-Path -LiteralPath "$env:windir\System32\$dll")) {
            throw "Missing runtime dependency $dll for $file"
        }
    }
    Write-Output "Verified x64 imports for $file ($($imports -join ', '))"
}
$notices = "$stage/ThirdParty.txt"
@"
Lunar uses Valor, MIT, Copyright (c) 2026 harsheye. See LICENSE.
Inter and Inter Display are bundled under the SIL Open Font License. TMDB's blue square is the original branding asset by Travis Bell, https://www.themoviedb.org/about/logos-attribution.
The bundled libmpv runtime is the x86_64 build from https://github.com/zhongfly/mpv-winbuild/releases/tag/2026-12-21-af4a2cd749
Build sources and scripts are at https://github.com/zhongfly/mpv-winbuild and https://github.com/mpv-player/mpv/tree/af4a2cd749 .
Vulkan loader 1.4.370.0 is from https://sdk.lunarg.com/sdk/download/1.4.370.0/windows/VulkanRT-X64-1.4.370.0-Components.zip
Lucide icons and their license are included below. See the individual notices for component terms.
"@ | Set-Content $notices
Get-Content -Raw libmpv/VulkanRT-License.txt,assets/Inter-OFL.txt,assets/Lucide-LICENSE,assets/mpv-copyright.txt,assets/GPL-3.txt | Add-Content $notices
$meta = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE -ne 0) {throw 'Cannot get component list'}
foreach ($pkg in $meta.packages | Sort-Object name,version) {
    if (!$pkg.source) { continue }
    "`n$($pkg.name) $($pkg.version) | $($pkg.license) | $($pkg.repository)" | Add-Content $notices
    Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path -Parent) -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|NOTICE|COPYING|COPYRIGHT|UNLICENSE)([-_.].*)?$' } | ForEach-Object {
        Get-Content -LiteralPath $_.FullName -Raw | Add-Content $notices
    }
}
Compress-Archive -Path "$stage/*" -DestinationPath dist/Lunar-Portable-x64.zip -Force
$compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe'
if (!(Test-Path $compiler)) {$compiler = (Get-Command makensis.exe).Source}
$files = @('Lunar.exe','libmpv-2.dll','vulkan-1.dll','README.md','LICENSE','ThirdParty.txt')
foreach ($file in $files) {
    $payload = Get-Item -LiteralPath (Join-Path $stage $file)
    if (!$payload.Length) {throw "Empty payload $file"}
    Write-Output "Staged $file ($($payload.Length) bytes)"
}
$setups = @{
    'PersonalCinema' = 'Lunar-Setup.exe'
    'LunarRedesign' = 'Lunar-Redesign-Setup.exe'
}
foreach ($script in $setups.Keys) {
    $name = $setups[$script]
    & $compiler /V3 "/DROOT=$root" (Join-Path $root "packaging\$script.nsi")
    if ($LASTEXITCODE -ne 0) {throw "NSIS failed for $script"}
    $check = "target/installer-check-$script"
    & 7z x -y "-o$check" "dist/$name" | Out-Null
    if ($LASTEXITCODE -ne 0) {throw "Installer extraction failed for $name"}
    foreach ($file in $files) {
        if ((Get-FileHash "$stage/$file").Hash -ne (Get-FileHash "$check/$file").Hash) {throw "$name payload mismatch for $file"}
    }
    Write-Output "Verified $name payload."
}
Get-ChildItem dist/*.exe,dist/*.zip | ForEach-Object { "$((Get-FileHash $_.FullName).Hash)  $($_.Name)" } | Set-Content dist/SHA256SUMS.txt

# Exercise the per-user setup only on a disposable GitHub-hosted runner.
if ($env:GITHUB_ACTIONS -eq 'true' -and $env:RUNNER_ENVIRONMENT -eq 'github-hosted') {
    $installed = Join-Path $env:LOCALAPPDATA 'Programs\Personal Cinema'
    if (Test-Path $installed) {throw 'Expected a clean hosted runner'}
    # Pin the previous installer and exercise a real in-place migration.
    $legacy=Join-Path $root 'target\PersonalCinema-v1.exe'
    Invoke-WebRequest 'https://github.com/praxavvv-eng/personal-cinema/releases/download/v1.0.0/PersonalCinema-Setup.exe' -OutFile $legacy -MaximumRetryCount 2
    if((Get-FileHash $legacy).Hash -ne '647235CC420AB3DA2B8EA5CB61AB8A5D39704CB3F5EE60BEFC5BEC390F40AA4D'){throw 'Wrong v1 installer'}
    $proc=Start-Process -FilePath $legacy -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
    if($proc.ExitCode -or !(Test-Path "$installed\PersonalCinema.exe")){throw 'Baseline install failed'}
    $sentinel=Join-Path $env:LOCALAPPDATA 'Personal Cinema\library-test.txt'
    New-Item -Force -ItemType File $sentinel -Value "Keep my history" | Out-Null
    foreach ($pass in 'install','upgrade') {
        $proc=Start-Process -FilePath "$root\dist\Lunar-Setup.exe" -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
        if ($proc.ExitCode) {throw "NSIS $pass failed"}
        foreach ($file in $files) {
            if ((Get-FileHash (Join-Path $stage $file)).Hash -ne (Get-FileHash (Join-Path $installed $file)).Hash) {throw "$pass hash mismatch for $file"}
        }
        Write-Output "Verified $pass and $($files.Count) installed files."
    }
    if((Test-Path "$installed\PersonalCinema.exe") -or (Get-Content $sentinel) -ne "Keep my history"){throw 'Migration failed'}
    Write-Output 'Verified v1 to Lunar migration and preserved data marker.'
    $side = Join-Path $env:LOCALAPPDATA 'Programs\Lunar Redesign'
    if (Test-Path $side) {throw 'Unexpected side-by-side install'}
    $proc=Start-Process -FilePath "$root\dist\Lunar-Redesign-Setup.exe" -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
    if ($proc.ExitCode) {throw 'Side-by-side install failed'}
    foreach ($file in $files) {
        if ((Get-FileHash "$stage/$file").Hash -ne (Get-FileHash "$side/$file").Hash) {throw "Side-by-side mismatch for $file"}
    }
    $proc=Start-Process -FilePath "$side\Uninstall.exe" -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
    if ($proc.ExitCode -or (Test-Path "$side\Lunar.exe") -or !(Test-Path "$installed\Lunar.exe")) {throw 'Side-by-side removal failed'}
    Write-Output 'Verified independent Lunar Redesign install and removal.'
    $uninstall=Join-Path $installed 'Uninstall.exe'
    $proc=Start-Process -FilePath $uninstall -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode -or (Test-Path (Join-Path $installed 'Lunar.exe'))) {throw 'NSIS uninstall failed'}
    if ((Get-Content $sentinel) -ne "Keep my history"){throw 'Uninstaller touched data'}
    Write-Output 'Verified removal from the hosted test runner.'
}

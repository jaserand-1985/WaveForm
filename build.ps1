# Builds WaveForm: WaveForm.exe, which is the window and the engine (also copied to the project root, beside
# config.toml and shaders), the self-contained app folder (with ffmpeg and Microsoft's C++ runtime),
# WaveForm-Setup.exe and the signed update manifest. Run from PowerShell 7 (-ExeOnly: from any).
#
#   .\build.ps1                       next build number (x.y.z.W+1)
#   .\build.ps1 -Version 0.2.0.0      that version
#   .\build.ps1 -NoIncrement          the version in ui\VERSION as it is
#   .\build.ps1 -ExeOnly              WaveForm.exe only (no runtime, no installer)
#   .\build.ps1 -SignOnly             sign artifacts\WaveForm-Setup.exe's update manifest, nothing else (the
#                                     release workflow's own step: the key never meets the build)
param(
    [string]$Version,
    [switch]$NoIncrement,
    [switch]$ExeOnly,
    [switch]$SignOnly
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# gyan.dev's essentials build, the build the engine was verified with (stviz\encode.py), from its GitHub mirror. Pinned:
# the bytes are checked against this hash on every build.
$FfmpegVersion = "8.0.1"
$FfmpegZip = "ffmpeg-$FfmpegVersion-essentials_build.zip"
$FfmpegSha256 = "e2aaeaa0fdbc397d4794828086424d4aaa2102cef1fb6874f6ffd29c0b88b673"

$root = $PSScriptRoot
$ui = Join-Path $root "ui"
$versionPath = Join-Path $ui "VERSION"

function Run {
    & $args[0] @($args | Select-Object -Skip 1)
    if ($LASTEXITCODE -ne 0) { throw "$($args -join ' ') failed" }
}

function Get-Pinned([string]$Url, [string]$File, [string]$Sha256, [string]$Cache) {
    $path = Join-Path $Cache $File
    if (!(Test-Path $path)) {
        Write-Host "Downloading $File"
        Invoke-WebRequest $Url -OutFile "$path.download"
        Move-Item "$path.download" $path -Force
    }
    $actual = (Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $Sha256) {
        Remove-Item $path -Force
        throw "$File has SHA-256 $actual, expected $Sha256."
    }
    $path
}

function Write-SignedUpdateManifest([string]$Version, [string]$SetupPath, [string]$ManifestPath, [string]$SignaturePath) {
    $setup = Get-Item $SetupPath
    # Releases are tagged v<version>; the app accepts no other tag or asset name.
    $manifest = [ordered]@{
        schemaVersion = 1
        version = $Version
        tag = "v$Version"
        assetName = "WaveForm-Setup.exe"
        downloadUrl = "https://github.com/rockenrooster/WaveForm/releases/download/v$Version/WaveForm-Setup.exe"
        sha256 = (Get-FileHash $SetupPath -Algorithm SHA256).Hash.ToLowerInvariant()
        sizeBytes = $setup.Length
        createdUtc = (Get-Date).ToUniversalTime().ToString("o")
    } | ConvertTo-Json -Compress
    [IO.File]::WriteAllText($ManifestPath, $manifest, [Text.UTF8Encoding]::new($false))

    $key = $env:WAVEFORM_UPDATE_SIGNING_PRIVATE_KEY_PEM
    $keyFile = Join-Path $root "keys\update-signing-private.pem"
    if ([string]::IsNullOrWhiteSpace($key) -and (Test-Path $keyFile)) {
        $key = Get-Content $keyFile -Raw
    }
    if ([string]::IsNullOrWhiteSpace($key)) {
        Remove-Item $ManifestPath, $SignaturePath -Force -ErrorAction SilentlyContinue
        if ($SignOnly) { throw "WAVEFORM_UPDATE_SIGNING_PRIVATE_KEY_PEM (or keys\update-signing-private.pem) is required to sign." }
        if ($env:GITHUB_ACTIONS -ne "true") { Write-Warning "No signing key (keys\update-signing-private.pem); skipped the signed update manifest." }
        return
    }
    $rsa = [Security.Cryptography.RSA]::Create()
    try {
        $rsa.ImportFromPem($key)
        $signature = $rsa.SignData([IO.File]::ReadAllBytes($ManifestPath), [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1)
        [IO.File]::WriteAllBytes($SignaturePath, $signature)
    }
    finally {
        $rsa.Dispose()
    }

    # The key the installed copies trust is the one compiled into the app: a manifest it would refuse is not published.
    $source = Get-Content (Join-Path $ui "src\update\mod.rs") -Raw
    $match = [regex]::Match($source, 'PUBLIC_KEY_PEM: &str = "(-----BEGIN PUBLIC KEY-----[^"]+-----END PUBLIC KEY-----)"')
    if (!$match.Success) { throw "PUBLIC_KEY_PEM not found in ui\src\update\mod.rs." }
    $public = [Security.Cryptography.RSA]::Create()
    try {
        $public.ImportFromPem($match.Groups[1].Value)
        $ok = $public.VerifyData([IO.File]::ReadAllBytes($ManifestPath), [IO.File]::ReadAllBytes($SignaturePath),
            [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1)
    }
    finally {
        $public.Dispose()
    }
    if (!$ok) {
        Remove-Item $ManifestPath, $SignaturePath -Force -ErrorAction SilentlyContinue
        throw "The signing key is not the one the app trusts (ui\src\update\mod.rs): installed copies would refuse this update."
    }
}

# ---------------------------------------------------------------------------------- version
$current = (Get-Content $versionPath -Raw).Trim()
if ($current -notmatch '^(\d+)\.(\d+)\.(\d+)\.(\d+)$') { throw "ui\VERSION must be x.y.z.w" }
if ($Version) {
    if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw "Version must be x.y.z.w" }
    $newVersion = $Version
}
elseif ($NoIncrement -or $ExeOnly -or $SignOnly) {
    $newVersion = $current
}
else {
    $newVersion = "$($matches[1]).$($matches[2]).$($matches[3]).$([int]$matches[4] + 1)"
}
[IO.File]::WriteAllText($versionPath, "$newVersion`n")

if ($SignOnly) {
    $setup = Join-Path $root "artifacts\WaveForm-Setup.exe"
    if (!(Test-Path $setup)) { throw "Build first: $setup is missing." }
    Write-SignedUpdateManifest -Version $newVersion -SetupPath $setup -ManifestPath "$setup.manifest.json" -SignaturePath "$setup.manifest.sig"
    Write-Host "Signed the update manifest for $newVersion" -ForegroundColor Green
    return
}

# ---------------------------------------------------------------------------------- the exe
# Cargo reads ui\.cargo\config.toml (static C runtime) and ui\rust-toolchain.toml from the current folder.
Push-Location $ui
try { Run cargo build --release --locked } finally { Pop-Location }
$builtExe = Join-Path $ui "target\release\WaveForm.exe"

$exeText = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($builtExe))
if ($exeText -match '(?i)vcruntime\d+\.dll|api-ms-win-crt-') {
    throw "WaveForm.exe links the C runtime dynamically; ui\.cargo\config.toml was not applied."
}
$check = Start-Process $builtExe -ArgumentList "--self-check" -NoNewWindow -Wait -PassThru
if ($check.ExitCode -ne 0) { throw "WaveForm.exe --self-check failed with exit code $($check.ExitCode)" }

try {
    Copy-Item $builtExe (Join-Path $root "WaveForm.exe") -Force
}
catch {
    Write-Warning "Could not replace WaveForm.exe in the project folder (is it running?)."
}
if ($ExeOnly) {
    Write-Host "Built WaveForm.exe ($newVersion)" -ForegroundColor Green
    return
}

# ---------------------------------------------------------------------------------- the app folder
$cache = Join-Path $ui "target\runtime-cache"
$stage = Join-Path $ui "target\publish\WaveForm"
New-Item -ItemType Directory -Force $cache | Out-Null
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item $builtExe $stage
foreach ($file in "config.toml", "palettes.json", "README.md", "LICENSE", "THIRD-PARTY-NOTICES.md") {
    Copy-Item (Join-Path $root $file) $stage
}
# An installed copy keeps its videos in the user's Videos folder, not in the app's own folder (Settings changes it).
$stagedConfig = Join-Path $stage "config.toml"
$configText = [IO.File]::ReadAllText($stagedConfig)
$installedConfig = $configText -replace '(?m)^output_dir\s*=\s*"[^"]*"', 'output_dir   = "~/Videos/WaveForm"'
if ($installedConfig -eq $configText) { throw "config.toml has no output_dir line to set for the installed copy." }
[IO.File]::WriteAllText($stagedConfig, $installedConfig, [Text.UTF8Encoding]::new($false))
foreach ($dir in "shaders", "assets") {
    Copy-Item (Join-Path $root $dir) $stage -Recurse
}

# Microsoft's C++ runtime, as Visual Studio brings it to be passed on: the speech library (downloaded on request) needs
# it, and not every PC has it. WaveForm.exe itself does not (engine\src\whisper.rs loads these).
$vc = Join-Path $stage "runtime\vc"
New-Item -ItemType Directory -Force $vc | Out-Null
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$studios = @(& $vswhere -products * -prerelease -property installationPath)
$redist = $studios | ForEach-Object { Get-ChildItem (Join-Path $_ "VC\Redist\MSVC\14.*\x64") -ErrorAction SilentlyContinue } |
    Where-Object { (Get-ChildItem $_.FullName -Filter "*.OpenMP") -and (Get-ChildItem $_.FullName -Filter "*.CRT") } |
    Sort-Object { [version]$_.Parent.Name } | Select-Object -Last 1
if (!$redist) { throw "Visual Studio's C++ runtime files (VC\Redist\MSVC) were not found: install its C++ build tools." }
foreach ($file in "Microsoft.VC*.CRT\msvcp140.dll", "Microsoft.VC*.CRT\vcruntime140.dll", "Microsoft.VC*.CRT\vcruntime140_1.dll", "Microsoft.VC*.OpenMP\vcomp140.dll") {
    $dll = Get-Item (Join-Path $redist.FullName $file)
    if ((Get-AuthenticodeSignature $dll).Status -ne "Valid") { throw "$dll is not signed as Microsoft's." }
    Copy-Item $dll $vc
}

# ffmpeg and ffprobe, with their licence.
$ffmpeg = Join-Path $stage "runtime\ffmpeg"
$unpacked = Join-Path $cache "ffmpeg-$FfmpegVersion"
if (!(Test-Path (Join-Path $unpacked "bin\ffmpeg.exe"))) {
    $zip = Get-Pinned "https://github.com/GyanD/codexffmpeg/releases/download/$FfmpegVersion/$FfmpegZip" $FfmpegZip $FfmpegSha256 $cache
    Remove-Item $unpacked -Recurse -Force -ErrorAction SilentlyContinue
    Expand-Archive $zip $cache
    Rename-Item (Join-Path $cache "ffmpeg-$FfmpegVersion-essentials_build") $unpacked
}
New-Item -ItemType Directory -Force $ffmpeg | Out-Null
Copy-Item (Join-Path $unpacked "bin\ffmpeg.exe"), (Join-Path $unpacked "bin\ffprobe.exe") $ffmpeg
Copy-Item (Join-Path $unpacked "LICENSE") (Join-Path $ffmpeg "LICENSE.txt")
Copy-Item (Join-Path $unpacked "README.txt") (Join-Path $ffmpeg "README.txt")

# The installed copy must work with what it carries: its engine finds its scenes, settings, ffmpeg and ffprobe there.
$pathBefore = $env:PATH
$env:PATH = "$ffmpeg;$env:SystemRoot\System32"
Push-Location $stage
try {
    foreach ($command in "checks", "info") {
        # Through a pipe: PowerShell does not wait for a program with windows otherwise.
        $answer = & (Join-Path $stage "WaveForm.exe") --engine $command | Out-String
        if ($LASTEXITCODE -ne 0) { throw "The staged engine's '$command' failed: $answer" }
    }
    $info = $answer | ConvertFrom-Json
    $bad = @($info.problems | Where-Object { $_ -match "ffmpeg|ffprobe|scene|shader" -and $_ -notmatch "OpenGL|graphics" })
    if ($bad -or !$info.visuals) { throw "The staged engine is not whole: $($bad -join ' ')" }
    Write-Host "Staged engine: $($info.visuals.Count) looks" -ForegroundColor Cyan
}
finally {
    Pop-Location
    $env:PATH = $pathBefore
}
Remove-Item (Join-Path $stage ".cache") -Recurse -Force -ErrorAction SilentlyContinue

# ---------------------------------------------------------------------------------- installer
$artifacts = Join-Path $root "artifacts"
New-Item -ItemType Directory -Force $artifacts | Out-Null
$setup = Join-Path $artifacts "WaveForm-Setup.exe"
$manifest = "$setup.manifest.json"
$signature = "$setup.manifest.sig"
Remove-Item $setup, "$setup.sha256", $manifest, $signature -Force -ErrorAction SilentlyContinue

$iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
foreach ($candidate in (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"), (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")) {
    if (!$iscc -and (Test-Path $candidate)) { $iscc = $candidate }
}
if (!$iscc) { $iscc = "ISCC.exe" }
if (!(Test-Path $iscc)) {
    if ($env:GITHUB_ACTIONS -eq "true") { throw "Inno Setup 6 is required to build WaveForm-Setup.exe." }
    Write-Warning "Inno Setup 6 not found; skipped WaveForm-Setup.exe. The app folder is $stage"
    return
}
Run $iscc /Q "/DAppVersion=$newVersion" "/DSourceDir=$stage" "/DOutputDir=$artifacts" (Join-Path $root "installer\WaveForm.iss")
"$((Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant())  WaveForm-Setup.exe" | Set-Content "$setup.sha256"
Write-SignedUpdateManifest -Version $newVersion -SetupPath $setup -ManifestPath $manifest -SignaturePath $signature

Write-Host "Built $setup ($newVersion, $([math]::Round((Get-Item $setup).Length / 1MB, 1)) MB)" -ForegroundColor Green

param(
    [string]$Version = '',
    [string[]]$Locales = @('en-US.pak'),
    [string]$PfxPath = $env:BREXSEARCH_PFX_PATH,
    [string]$PfxPassword = $env:BREXSEARCH_PFX_PASSWORD,
    [string]$CertThumbprint = $env:BREXSEARCH_CERT_THUMBPRINT
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not $Version) {
    $cargoToml = Get-Content (Join-Path $repoRoot 'Cargo.toml') -Raw
    if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        throw 'Could not determine version from Cargo.toml'
    }
}

$signTool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -like '*\x64\signtool.exe' } |
    Sort-Object FullName -Descending |
    Select-Object -First 1 -ExpandProperty FullName

function Invoke-CodeSign([string]$FilePath) {
    if (-not $signTool) { return $false }
    if ($PfxPath -and (Test-Path $PfxPath)) {
        $args = @('sign', '/fd', 'SHA256', '/tr', 'http://timestamp.digicert.com', '/td', 'SHA256', '/f', $PfxPath)
        if ($PfxPassword) { $args += @('/p', $PfxPassword) }
        $args += $FilePath
        & $signTool @args
        if ($LASTEXITCODE -ne 0) { throw "signtool failed for $FilePath" }
        return $true
    }
    if ($CertThumbprint) {
        & $signTool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 $CertThumbprint $FilePath
        if ($LASTEXITCODE -ne 0) { throw "signtool failed for $FilePath" }
        return $true
    }
    return $false
}

Push-Location $repoRoot
try {
    if (-not (Test-Path (Join-Path $repoRoot 'third_party\cef\libcef.dll'))) {
        & (Join-Path $repoRoot 'scripts\fetch-cef.ps1')
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    Push-Location (Join-Path $repoRoot 'frontend')
    npm run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Pop-Location

    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    cargo build --release -p brex_app
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $relDir = Join-Path $repoRoot 'target\release'
    $publishDir = Join-Path $repoRoot 'publish\win-x64'
    if (Test-Path $publishDir) { Remove-Item $publishDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $publishDir | Out-Null

    $runtimeItems = @(
        'BrexzenSearch.exe',
        'BrexzenSearch.dll',
        'BrexzenSearch.exe.manifest',
        'chrome_100_percent.pak',
        'chrome_200_percent.pak',
        'chrome_elf.dll',
        'd3dcompiler_47.dll',
        'dxcompiler.dll',
        'icudtl.dat',
        'libcef.dll',
        'resources.pak',
        'v8_context_snapshot.bin',
        'vk_swiftshader.dll',
        'vk_swiftshader_icd.json',
        'vulkan-1.dll'
    )
    foreach ($item in $runtimeItems) {
        $src = Join-Path $relDir $item
        if (-not (Test-Path $src)) { throw "Missing release runtime file: $src" }
        Copy-Item $src (Join-Path $publishDir $item) -Force
    }
    $dstLocales = Join-Path $publishDir 'locales'
    New-Item -ItemType Directory -Force -Path $dstLocales | Out-Null
    foreach ($loc in $Locales) {
        $srcLoc = Join-Path (Join-Path $relDir 'locales') $loc
        if (-not (Test-Path $srcLoc)) {
            $srcLoc = Join-Path (Join-Path $repoRoot 'third_party\cef\locales') $loc
        }
        if (Test-Path $srcLoc) {
            Copy-Item $srcLoc (Join-Path $dstLocales $loc) -Force
        }
    }
    Copy-Item (Join-Path $repoRoot 'README.md') (Join-Path $publishDir 'README.md') -Force

    $exeOut = Join-Path $publishDir 'BrexzenSearch.exe'
    $dllOut = Join-Path $publishDir 'BrexzenSearch.dll'
    $null = Invoke-CodeSign $exeOut
    $null = Invoke-CodeSign $dllOut

    $dist = Join-Path $repoRoot 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null

    $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    if (-not (Test-Path $iscc)) { throw "Inno Setup ISCC.exe not found at $iscc" }

    $setupOut = Join-Path $dist "BrexzenSearchSetup-$Version-win-x64.exe"
    for ($i = 0; $i -lt 5; $i++) {
        try { if (Test-Path $setupOut) { Remove-Item $setupOut -Force }; break }
        catch { Start-Sleep -Milliseconds 800 }
    }
    & $iscc "/DMyAppVersion=$Version" (Join-Path $repoRoot 'installer\BrexzenSearchSetup.iss')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $null = Invoke-CodeSign $setupOut

    $zipOut = Join-Path $dist "BrexzenSearch-$Version-win-x64-portable.zip"
    if (Test-Path $zipOut) { Remove-Item $zipOut -Force }
    Compress-Archive -Path (Join-Path $publishDir '*') -DestinationPath $zipOut -CompressionLevel Optimal

    $lines = foreach ($f in @($setupOut, $zipOut)) {
        $h = (Get-FileHash $f -Algorithm SHA256).Hash.ToLowerInvariant()
        $name = Split-Path $f -Leaf
        "$h  $name"
    }
    Set-Content -Path (Join-Path $dist 'CHECKSUMS.txt') -Value $lines -Encoding ASCII
    Write-Output 'Built Checksums:'
    Get-Content (Join-Path $dist 'CHECKSUMS.txt')

    $defender = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe"
    if (Test-Path $defender) {
        & $defender -Scan -ScanType 3 -File $exeOut
        if ($LASTEXITCODE -ne 0) { throw "Defender flagged $exeOut" }
        & $defender -Scan -ScanType 3 -File $setupOut
        if ($LASTEXITCODE -ne 0) { throw "Defender flagged $setupOut" }
    }
}
finally {
    Pop-Location
}

param(
    [string]$Version = ''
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

Push-Location $repoRoot
try {
    Push-Location (Join-Path $repoRoot 'frontend')
    npm run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Pop-Location

    cargo test -p brex_app --no-default-features --features lite-webview2
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    cargo build --release -p brex_app --no-default-features --features lite-webview2 --bin BrexzenSearchLite
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $publishLite = Join-Path $repoRoot 'publish\win-x64-lite'
    if (Test-Path $publishLite) { Remove-Item $publishLite -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $publishLite | Out-Null

    $exeSrc = Join-Path $repoRoot 'target\release\BrexzenSearchLite.exe'
    $exeOut = Join-Path $publishLite 'BrexzenSearchLite.exe'
    Copy-Item $exeSrc $exeOut -Force
    Copy-Item (Join-Path $repoRoot 'README.md') (Join-Path $publishLite 'README.md') -Force

    $dist = Join-Path $repoRoot 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null

    $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    if (Test-Path $iscc) {
        & $iscc "/DMyAppVersion=$Version" (Join-Path $repoRoot 'installer\BrexzenSearchLiteSetup.iss')
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    $zipOut = Join-Path $dist "BrexzenSearchLite-$Version-win-x64-portable.zip"
    if (Test-Path $zipOut) { Remove-Item $zipOut -Force }
    Compress-Archive -Path (Join-Path $publishLite '*') -DestinationPath $zipOut -CompressionLevel Optimal

    $setupOut = Join-Path $dist "BrexzenSearchLiteSetup-$Version-win-x64.exe"
    Write-Output '=== Windows Lite Build Sizes ==='
    Get-Item $exeOut, $zipOut, $setupOut -ErrorAction SilentlyContinue |
        Select-Object Name, @{n='Bytes';e={$_.Length}}, @{n='MB';e={[math]::Round($_.Length/1MB, 2)}} |
        Format-Table -AutoSize
}
finally {
    Pop-Location
}

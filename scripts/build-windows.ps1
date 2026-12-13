# Build the app installer and a local checksum for the release checklist.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$target = 'x86_64-pc-windows-msvc'
$env:Path = "$(Join-Path $env:USERPROFILE '.cargo\bin');$env:Path"

Push-Location $root
try {
    cargo build --locked --release --target $target --bin quotaclock-statusline
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the Claude statusline helper.' }
    $sidecars = Join-Path $root 'desktop\src-tauri\binaries'
    New-Item -ItemType Directory -Path $sidecars -Force | Out-Null
    $helper = Join-Path $root "target\$target\release\quotaclock-statusline.exe"
    Copy-Item -LiteralPath $helper -Destination (Join-Path $sidecars "quotaclock-statusline-$target.exe") -Force

    Set-Location (Join-Path $root 'desktop')
    npm ci --no-audit --no-fund
    if ($LASTEXITCODE -ne 0) { throw 'Could not install the locked frontend dependencies.' }
    npm run tauri -- build --ci --target $target --bundles nsis --config bundle-windows.json -- --locked
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the Windows installer.' }

    $bundle = Join-Path $root "desktop\src-tauri\target\$target\release\bundle\nsis"
    $installer = Get-ChildItem -LiteralPath $bundle -Filter 'QuotaClock*setup.exe' -File |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $installer) { throw 'The installer was not produced.' }
    $artifacts = Join-Path $root 'artifacts'
    New-Item -ItemType Directory -Path $artifacts -Force | Out-Null
    $destination = Join-Path $artifacts $installer.Name
    Copy-Item -LiteralPath $installer.FullName -Destination $destination -Force
    $hash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($installer.Name)" | Set-Content -LiteralPath (Join-Path $artifacts 'windows-SHA256SUMS.txt') -Encoding ascii
    Get-Item -LiteralPath $destination | Select-Object Name,Length
    $hash
}
finally {
    Pop-Location
}

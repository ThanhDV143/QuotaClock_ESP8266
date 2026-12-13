# Verify the local current-user installer in an isolated target directory.
$ErrorActionPreference = 'Stop'
$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$installer = Join-Path $workspace 'artifacts\QuotaClock_0.1.0_x64-setup.exe'
$sumFile = Join-Path $workspace 'artifacts\windows-SHA256SUMS.txt'
$expected = ((Get-Content -Raw -LiteralPath $sumFile) -split '\s+')[0]
if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ine $expected) {
    throw 'The installer does not match the local SHA-256 manifest.'
}
$uninstallRoots = @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
foreach ($key in $uninstallRoots) {
    if (Get-ItemProperty -Path "$key\*" -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'QuotaClock' }) {
        throw 'An existing installation was found. Use a clean Windows profile for this test.'
    }
}
if (Test-Path -LiteralPath (Join-Path $env:APPDATA 'dev.quotaclock.desktop\preferences.json')) {
    throw 'Existing QuotaClock preferences were found. Use a clean Windows profile for this test.'
}
$target = Join-Path ([System.IO.Path]::GetTempPath()) ('quotaclock-install-test-' + [guid]::NewGuid().ToString('N'))
$test = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$target") -WindowStyle Hidden -PassThru -Wait
if ($test.ExitCode -ne 0) { throw "Installer failed with exit code $($test.ExitCode)." }
$actual = (Resolve-Path -LiteralPath $target).Path
if ($actual -ne $target) { throw 'Installer test used an unexpected directory.' }
$app = Join-Path $actual 'quotaclock-desktop.exe'
$helper = Join-Path $actual 'quotaclock-statusline.exe'
$uninstall = Join-Path $actual 'uninstall.exe'
$process = $null
try {
    if (!(Test-Path -LiteralPath $app) -or !(Test-Path -LiteralPath $helper)) { throw 'Expected installed binaries were not found.' }
    Write-Output 'PASS: per-user NSIS install includes the app and the passive helper'
    $process = Start-Process -FilePath $app -WorkingDirectory $actual -WindowStyle Hidden -PassThru
    $ready = $process.WaitForInputIdle(15000)
    Start-Sleep -Seconds 2
    if ($process.HasExited -or !$ready) { throw 'The application did not reach its native event loop.' }
    $webview = Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.ParentProcessId -eq $process.Id }
    if (!$webview) { throw 'WebView2 did not start under the application process.' }
    Write-Output 'PASS: packaged application and WebView2 start on Windows'
} finally {
    if ($process -and !$process.HasExited) {
        $null = $process.CloseMainWindow()
        if (!$process.WaitForExit(5000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
    }
    if (Test-Path -LiteralPath $uninstall) {
        $removal = Start-Process -FilePath $uninstall -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
        if ($removal.ExitCode -eq 0 -and !(Test-Path -LiteralPath $app)) {
            Write-Output 'PASS: isolated installation uninstalled'
        } else { throw "Isolated uninstallation did not remove the application: $target" }
    } else { throw "Isolated uninstaller not found: $target" }
}

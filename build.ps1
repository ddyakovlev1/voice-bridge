# Сборка release и копирование exe в dist\.
# Запуск: powershell -ExecutionPolicy Bypass -File build.ps1

$ErrorActionPreference = 'Stop'
$dist = Join-Path $PSScriptRoot 'dist'

Push-Location $PSScriptRoot
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
finally {
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $dist | Out-Null
try {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target\release\voice-bridge.exe') -Destination $dist -Force
}
catch {
    Write-Host "Не удалось скопировать exe в dist (программа запущена?): $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
Write-Host "Готово: $(Join-Path $dist 'voice-bridge.exe')"

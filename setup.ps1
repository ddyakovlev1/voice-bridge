# Разовая установка: модель распознавания и onnxruntime.dll в dist\.
# Запуск: powershell -ExecutionPolicy Bypass -File setup.ps1
# Для переносной сборки: powershell -ExecutionPolicy Bypass -File setup.ps1 -Target .
# Уже скачанное (с нужным размером) повторно не качается.

param([string]$Target)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$dist = if ([string]::IsNullOrWhiteSpace($Target)) {
    Join-Path $PSScriptRoot 'dist'
}
elseif ([IO.Path]::IsPathRooted($Target)) {
    $Target
}
else {
    Join-Path $PSScriptRoot $Target
}
$modelDir = Join-Path $dist 'model'

$modelCommit = '70b2e510c7d756ef5c4d6b98a74a9a8c53775ccf'
$modelUrl = "https://huggingface.co/istupakov/gigaam-v4-onnx/resolve/$modelCommit"
$modelFiles = [ordered]@{
    'v4_rnnt_encoder.int8.onnx'     = 246558713
    'v4_rnnt_e2e_decoder.int8.onnx' = 2156586
    'v4_rnnt_e2e_joint.int8.onnx'   = 695687
    'v4_rnnt_e2e_vocab.txt'         = 9982
}

$ortVersion = '1.32.0'
$ortName = "onnxruntime-win-x64-$ortVersion"
$ortUrl = "https://github.com/microsoft/onnxruntime/releases/download/v$ortVersion/$ortName.zip"
$ortZipSize = 96945131
$ortDllSize = 20602168

function Test-FileSize([string]$Path, [long]$Size) {
    (Test-Path -LiteralPath $Path -PathType Leaf) -and ((Get-Item -LiteralPath $Path).Length -eq $Size)
}

# Качает в .part и переименовывает только после проверки размера.
function Get-File([string]$Url, [string]$Path, [long]$Size) {
    $name = Split-Path $Path -Leaf
    if (Test-FileSize $Path $Size) {
        Write-Host "Уже есть: $name"
        return
    }
    if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Force }
    $part = "$Path.part"
    Write-Host "Скачиваю: $name ($([math]::Round($Size / 1MB, 1)) МБ)"
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $part
        $got = (Get-Item -LiteralPath $part).Length
        if ($got -ne $Size) { throw "размер $got байт вместо $Size" }
        Move-Item -LiteralPath $part -Destination $Path -Force
    }
    catch {
        throw "Не получен файл ${name}: $($_.Exception.Message)"
    }
    finally {
        if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force }
    }
}

function Install-OnnxRuntime {
    $dll = Join-Path $dist 'onnxruntime.dll'
    if (Test-FileSize $dll $ortDllSize) {
        Write-Host 'Уже есть: onnxruntime.dll'
        return
    }
    if (Test-Path -LiteralPath $dll) { Remove-Item -LiteralPath $dll -Force }
    $zip = Join-Path $dist "$ortName.zip"
    Get-File $ortUrl $zip $ortZipSize
    $part = "$dll.part"
    try {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $entry = $archive.GetEntry("$ortName/lib/onnxruntime.dll")
            if ($null -eq $entry) { throw 'в архиве нет lib/onnxruntime.dll' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $part, $true)
        }
        finally { $archive.Dispose() }
        $got = (Get-Item -LiteralPath $part).Length
        if ($got -ne $ortDllSize) { throw "размер $got байт вместо $ortDllSize" }
        Move-Item -LiteralPath $part -Destination $dll -Force
    }
    catch {
        throw "Не получен файл onnxruntime.dll: $($_.Exception.Message)"
    }
    finally {
        if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force }
        Remove-Item -LiteralPath $zip -Force
    }
}

try {
    New-Item -ItemType Directory -Force -Path $modelDir | Out-Null
    foreach ($file in $modelFiles.GetEnumerator()) {
        Get-File "$modelUrl/$($file.Key)" (Join-Path $modelDir $file.Key) $file.Value
    }
    Install-OnnxRuntime
    Write-Host "Готово: $dist"
}
catch {
    Write-Host "Ошибка: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

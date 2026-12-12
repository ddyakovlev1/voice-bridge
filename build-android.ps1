# Сборка Android-версии: модель из dist\model -> assets, release-APK, подписанный отладочным
# ключом этой машины, кладётся в dist\voice-bridge.apk.
# Запуск: powershell -ExecutionPolicy Bypass -File build-android.ps1
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$android = Join-Path $root 'android'
$dist = Join-Path $root 'dist'
$modelFiles = 'v4_rnnt_encoder.int8.onnx', 'v4_rnnt_e2e_decoder.int8.onnx', 'v4_rnnt_e2e_joint.int8.onnx', 'v4_rnnt_e2e_vocab.txt'

# 1. Модель: ставит setup.ps1, здесь только копируется в assets (в git не попадает).
foreach ($file in $modelFiles) {
    if (-not (Test-Path (Join-Path $dist "model\$file"))) {
        throw "Нет dist\model\$file. Сначала: powershell -ExecutionPolicy Bypass -File setup.ps1"
    }
}
$assets = Join-Path $android 'app\src\main\assets\model'
New-Item -ItemType Directory -Force $assets | Out-Null
foreach ($file in $modelFiles) {
    Copy-Item (Join-Path $dist "model\$file") (Join-Path $assets $file) -Force
}

# 2. Отладочный ключ машины. Пароль у него общеизвестный (android), секретом он не является.
$keystore = Join-Path $env:USERPROFILE '.android\debug.keystore'
if (-not (Test-Path $keystore)) {
    $javaHome = $env:JAVA_HOME
    if (-not $javaHome) {
        $line = (cmd /c 'java -XshowSettings:properties -version 2>&1' | Select-String 'java\.home').Line
        $javaHome = ($line -split '=', 2)[1].Trim()
    }
    New-Item -ItemType Directory -Force (Split-Path $keystore) | Out-Null
    & (Join-Path $javaHome 'bin\keytool.exe') -genkeypair -keystore $keystore -storepass android -keypass android `
        -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
    if ($LASTEXITCODE -ne 0) { throw 'Не удалось создать отладочный ключ' }
}

# 3. Сборка.
Push-Location $android
try {
    & .\gradlew.bat assembleRelease --console=plain
    if ($LASTEXITCODE -ne 0) { throw 'Сборка Android не прошла' }
} finally {
    Pop-Location
}

# 4. Результат в dist\.
$apk = Join-Path $android 'app\build\outputs\apk\release\app-release.apk'
if (-not (Test-Path $apk)) { throw "Нет $apk" }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $apk (Join-Path $dist 'voice-bridge.apk') -Force
Write-Host ('dist\voice-bridge.apk: {0:N1} МБ' -f ((Get-Item (Join-Path $dist 'voice-bridge.apk')).Length / 1MB))

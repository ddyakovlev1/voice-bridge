# 01 — Android-проект и распознавание на Kotlin

**Требования:** R02, R03i, R05i, G02, R06i
**Зависит от:** —
**Зона:** `android/` (кроме `android/app/src/main/java/**/dictation/`, `service/`, `ui/`, `src/debug`, `src/androidTest`) · `build-android.ps1` · `docs/adr/0007-*.md` · `.gitignore`
**Волна:** 1
**Ревью:** да — фундамент
**Модель:** обычная

## Что должно заработать

Есть Gradle-проект `android/`, который собирается одной командой в APK (пока с одним экраном-заглушкой). Внутри APK — модель GigaAM-v4, у приложения нет разрешения INTERNET. На JVM распознавание на Kotlin даёт на образце `tests/fixtures/privet-16k-mono.wav` тот же текст, что `dist\voice-bridge.exe --transcribe`, а очистка проходит те же пары, что `tests/cleanup.rs` на ПК.

## Из брифа, дословно

> «Мне нужна мобильная версия приложения»
> «Пункт 3, да, встраивай в ОПК.»
> «Используй опуск оркестратор Сонет для работы»

## Разделы спецификации

Истории 1, 26–29, 36; «Решения по реализации»: отдельный Gradle-проект, переписано на Kotlin, ONNX Runtime, модель, мел-признаки, нарезка, minSdk/targetSdk, подпись, сборка, тестовые швы. Границы `….asr`, `….text`, `….lang`, `….audio` (только `AudioRules`), `….ui.Theme`, `ApkModelSource` — в `interfaces.md`.

## Критерии приёмки

- [ ] `android/` с Gradle wrapper собирается без Android Studio (JDK 17, SDK в `%LOCALAPPDATA%\Android\Sdk`; если для сборки чего-то не хватает в SDK — поставить официальными cmdline-tools с dl.google.com); `.gitignore` закрывает `android/.gradle`, `android/**/build`, `android/local.properties`, `android/app/src/main/assets/model/`
- [ ] `build-android.ps1` копирует `dist\model` в assets, собирает release, подписанный отладочным ключом машины, и кладёт `dist\voice-bridge.apk`; модель в APK без сжатия; в манифесте нет INTERNET
- [ ] `Cleanup.clean` и `Cleanup.forInsertion` проходят все тестовые пары и кейсы из `tests/cleanup.rs` ПК (перенесены в JVM-тест)
- [ ] `MelFeatures`, `Chunks`, `Engine` повторяют ПК; `EngineTest` на JVM (настольный onnxruntime 1.32.0, модель из `dist/model`) даёт на `privet-16k-mono.wav` ровно тот же текст, что `--transcribe` у `dist\voice-bridge.exe` (эталон получить запуском exe командой из `AGENTS.md`)
- [ ] `AudioRules` (`hasSound`, `level`, `MIN_RECORDING_MS`, `MAX_SECONDS`), `Lang.tr`, `Theme` (токены из `notes.md` §5) — с тестами там, где есть логика
- [ ] `ApkModelSource` отдаёт буферы из несжатых assets (отображение в память, запасной путь — копия в `noBackupFilesDir`)
- [ ] ADR `docs/adr/0007-android-na-kotlin.md`: почему Kotlin, а не Rust-ядро через JNI
- [ ] `cd android; .\gradlew.bat test` зелёный; проверка ПК (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`) остаётся зелёной, `src/` и `tests/` ПК не тронуты

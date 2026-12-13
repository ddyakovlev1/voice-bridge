# Границы и правила проекта

- Правила `AGENTS.md`, раздел «Подводные камни», Android-пункты — обязательны: тексты через `Lang.tr`, hex-цвета только в `ui/Theme.kt` (`ThemeTest`), `android/` не трогает код ПК, INTERNET не возвращать, `noCompress` модели не менять, служба обязана отвечать `DictationMachine`.
- Договорились (из `PROGRESS.md`): «Пока держишь — записывается, отпускаешь — сразу вставляет»; по умолчанию «режим с галочкой»; версии Android `android-vX.Y.Z`, релиз `--latest=false`.
- `TextComposer`/новое правило пустого поля — чистый Kotlin без `android.*`, проверяется JVM-тестом.
- `Settings` — через `KeyValueStore`; тест — `MemoryStore`.

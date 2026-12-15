# 01 — Перетаскивание без вспышки записи

**Требования:** R01, R02, R03, R06i
**Зависит от:** —
**Зона:** `android/app/src/main/java/io/github/ddyakovlev1/voicebridge/dictation/GestureController.kt` · `android/app/src/main/java/io/github/ddyakovlev1/voicebridge/service/DictationService.kt` · `android/app/src/test/` · `android/app/src/androidTest/` · `android/app/build.gradle.kts`
**Волна:** 1
**Ревью:** нет
**Модель:** обычная

## Что должно заработать

Касание кнопки сразу проседает её (и вибрирует, если включено), запись звука идёт с касания, но волны и
столбики появляются только через 250 мс, если палец не поехал. Повёл пальцем в эти 250 мс — кнопка
переезжает, вида записи не было ни кадра.

## Из брифа, дословно

> «когда я хочу передвинуть иконку … она сразу начинает как бы реагировать, как на запись. … нужно найти компромисс между тем, чтобы отклик ощущался достаточно быстрым, но и при этом не срабатывал сразу»

## Критерии приёмки

- [x] `GestureController.revealAt()` и JVM-тесты на него
- [x] `DictationService.render` откладывает только вид `Recording`; `buttonState` не меняется
- [x] Тест на эмуляторе: на касании вид не `Recording`, через окно — `Recording`
- [x] `gradlew test` зелёный (302), `connectedDebugAndroidTest` — два полных прогона подряд
- [x] versionName 1.0.3, versionCode 4; APK собран

## Итог

DONE.

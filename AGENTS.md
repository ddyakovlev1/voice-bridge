<!-- autopilot:start -->
# Voice Bridge

Локальная диктовка голосом: программа в трее для Windows и приложение для Android — зажал клавишу или кнопку, говоришь, текст вставляется туда, где курсор.

Устройство, потоки данных, соглашения: `docs/architecture.md` (Android — раздел «Android»). Решения и их причины: `docs/adr/`.

## Команды

- Установка модели и `onnxruntime.dll` в `dist\` (один раз): `powershell -ExecutionPolicy Bypass -File setup.ps1`
- Сборка release, exe кладётся в `dist\`: `powershell -ExecutionPolicy Bypass -File build.ps1`
- Полная проверка (160 тестов): `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- Один тестовый файл (есть `app cleanup config focus hotkey icons language screens theme transcribe windows`): `cargo test --test hotkey`
- Распознать wav (у exe нет консоли, вывод читается только так): `Start-Process -Wait -NoNewWindow -RedirectStandardOutput out.txt -FilePath .\dist\voice-bridge.exe -ArgumentList '--transcribe','файл.wav'`
- Android, сборка release-APK в `dist\voice-bridge.apk` (модель из `dist\model` — сначала `setup.ps1`): `powershell -ExecutionPolicy Bypass -File build-android.ps1`
- Android, JVM-тесты (304 = 152 × debug/release): `cd android; .\gradlew.bat test`
- Android, инструментальные тесты (53, нужен запущенный эмулятор): `cd android; .\gradlew.bat connectedDebugAndroidTest`. Два полных прогона подряд — 53/53. Если что-то упало — перепроверить классом: `-Pandroid.testInstrumentationRunnerArguments.class=io.github.ddyakovlev1.voicebridge.service.ButtonStatesTest` (подставить класс). Эмулятор после долгой работы может завалить 10 тестов сразу — перезапуск с `-wipe-data`
- Android, debug-APK с x86_64 для эмулятора: `cd android; .\gradlew.bat assembleDebug -PwithX86`
- adb — `%LOCALAPPDATA%\Android\Sdk\platform-tools`, не в PATH. Эмулятор: `& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd vb_test -no-window -no-audio -no-snapshot -no-boot-anim`
- Служба и микрофон на эмуляторе: `adb shell settings put secure enabled_accessibility_services io.github.ddyakovlev1.voicebridge/io.github.ddyakovlev1.voicebridge.service.DictationService`, `adb shell settings put secure accessibility_enabled 1`, `adb shell pm grant io.github.ddyakovlev1.voicebridge android.permission.RECORD_AUDIO`
- Подать wav вместо микрофона (только debug; курсор должен стоять в поле, например `TestFieldActivity`): `adb push tests/fixtures/privet-16k-mono.wav /data/local/tmp/p.wav`, затем `adb shell am broadcast -a io.github.ddyakovlev1.voicebridge.debug.DICTATE -n io.github.ddyakovlev1.voicebridge/.debug.DebugDictateReceiver --es wav /data/local/tmp/p.wav`

## Где что

- `src/main.rs` — без аргументов `app::run()`, с `--transcribe <wav>` разовое распознавание и выход.
- `src/app/mod.rs` — окно-диспетчер, события хука и рабочей нити, таймеры, запись; `src/app/worker.rs` — нить с моделью, выгрузка в простое, печать текста.
- `src/hook/mod.rs` — низкоуровневые хуки клавиатуры и мыши в своей нити; `src/hotkey/mod.rs` — чистая логика жеста (`Recognizer`), `src/hotkey/combo.rs` — `ComboTrigger` (клавиша меню), без Win32.
- `src/asr/mod.rs` — `Engine` (энкодер, декодер, joint); `src/asr/runtime.rs` — загрузка dll и сессии; `src/asr/features.rs` — мел-признаки; `src/asr/chunks.rs` — нарезка длинной записи.
- `src/cleanup.rs` — очистка текста правилами; `src/inject/mod.rs` — `SendInput` и буфер обмена; `src/audio/mod.rs` — микрофон.
- `src/config.rs` — `settings.json` рядом с exe, типы клавиш; `src/autostart/mod.rs` — ключ реестра `Run`.
- `src/theme`, `src/icons`, `src/overlay`, `src/tray` — собственная отрисовка индикатора, меню и значка; `src/tray/menu.rs` — пункты, `NumberInput` (номера), отрисовка; `src/app/mod.rs` и `src/tray/mod.rs` — значок трея `NOTIFYICON_VERSION_4` (`NIN_SELECT`, `NIN_KEYSELECT`, `WM_CONTEXTMENU`), меню у значка или у курсора.
- `tests/transcribe.rs` — сквозной тест через exe; `tests/fixtures/privet-16k-mono.wav` — образец (его же берут тесты Android).
- Android (`android/app/src/main/java/io/github/ddyakovlev1/voicebridge/`, далее `…/`; поток данных — `docs/architecture.md`, раздел «Android»):
- `…/service/DictationService.kt` — служба специальных возможностей: фокус поля, окно кнопки, запись, исполнение команд, вставка (`TextInserter.kt`: подсказку поля, отданную как текст, `FieldText` считает пустым полем), вибрация при нажатии; `RecognitionWorker.kt` — нить с моделью.
- `…/dictation/` — чистые автоматы без `android.*`: `GestureController` (жест; мгновенный, запись с касания, окно перетаскивания `DRAG_WINDOW_MS` = 250 мс, вид записи — с `revealAt()` после окна), `DictationMachine` (состояния кнопки, выход — `Command`).
- `…/dictation/Haptics.kt` — `HapticPlan`, выбор вибрации по уровню API; `…/ui/Ripples.kt` — волны записи.
- `…/ui/FloatingButtonView.kt` — окно кнопки больше кнопки на поле под волны (`haloPx`); `…/ui/ButtonPosition.kt` — `ButtonPosition` и `SafeArea` (место кнопки в её координатах, не окна); `…/service/LabelPlacement.kt` — место подписи.
- Пустое поле: проба курсора и класс поля в `…/service/TextInserter.kt` (`FieldText`); микрофон открывается на нити `voice-bridge-mic` в `DictationService`.
- `…/asr/` — распознавание на Kotlin (`Engine`, `MelFeatures`, `Chunks`), повтор `src/asr`; `…/text/Cleanup.kt` — повтор `src/cleanup.rs`; `ApkModelSource` читает модель из assets.
- `…/ui/SettingsActivity.kt` — экран настроек (лаунчер: шаги разрешений, режим вставки, язык, память, вибрация, пробное поле); `Settings.kt` — ключи `SharedPreferences`; `ui/Theme.kt` — все цвета.
- `android/app/src/debug/…/debug/` — `DebugDictateReceiver` (подача wav), `TestFieldActivity` и `HintAsTextEditText` (поле, отдающее подсказку как текст, как Telegram: `am start -n …/.debug.TestFieldActivity --ez hintAsText true`); `android/app/src/test` — JVM-тесты, `android/app/src/androidTest` — на эмуляторе; `build-android.ps1` — сборка APK.

## Подводные камни

- Тулчейн Rust `windows-gnu` без gcc, windres, cmake: крейты с C-сборкой, `windows-link`/raw-dylib и ресурсы (иконка, манифест) не собираются. Иконку и DPI задавать в рантайме; Win32 брать из `windows-sys 0.59`, нужные модули включать в `features` в `Cargo.toml`.
- `ort` подключён без `load-dynamic`, dll грузится своим кодом через `ort::set_api` (`docs/adr/0003-ort-bez-load-dynamic-cherez-set-api.md`); набор функций не менять. `onnxruntime.dll` грузить только по абсолютному пути от `current_exe()`: в System32 лежит чужая старая.
- Все пути (`settings.json`, `model\`, dll) считаются от `current_exe()`, не от текущего каталога.
- Тесты `transcribe` падают, пока `dist\model` и `dist\onnxruntime.dll` не поставлены `setup.ps1`.
- Настоящий `settings.json` рядом с рабочим exe (создаётся при первом запуске) и ключ реестра `HKCU\...\Run` при проверках не трогать. `autostart::refresh()` на старте переписывает запись `Run` на путь любой запущенной копии — запускать копию exe из другой папки.
- Хуки и синтетический ввод в чужие окна не проверять. Тесты `tests/windows.rs` управляют только своими окнами.
- Фокус меню, открытого с клавиатуры, при отказе `SetForegroundWindow` добирается синтетическим Alt из `src/tray/window.rs` — единственное исключение из «SendInput только в inject» (записано в `docs/architecture.md`).
- Запущенный `dist\voice-bridge.exe` блокирует копирование: `build.ps1` упадёт, пока программа в трее не закрыта.
- `tests/screens/` — вывод `tests/screens.rs`, в git не коммитится; как и `dist/`, `target/`.
- Тексты для пользователя — на двух языках через `lang::tr(русский, английский)`, имена в коде по-английски; цвета в hex только в `src/theme` (тест `tests/theme.rs` это проверяет).
- Android: тексты — `Lang.tr`, hex-цвета только в `ui/Theme.kt` (и `res/values/colors.xml` для значков приложения — значения сверяет `ThemeTest`).
- Android: release-APK только arm64 и на x86_64-эмуляторе падает (ONNX Runtime) — для эмулятора собирать с `-PwithX86` или debug.
- Android: JVM-тесты идут на копии JDK `android/app/build/test-jdk` с системным VC runtime (Oracle JDK 17 + ORT 1.32 падают). Копия делается при конфигурации и при смене JDK не пересоздаётся — удалить `android/app/build/test-jdk`.
- Android: модель копируется в `android/app/src/main/assets/model/` из `dist\model` (`build-android.ps1`) и в git не попадает; без неё не соберётся APK; в APK она без сжатия (`noCompress`) — не менять.
- Android: `INTERNET` от `onnxruntime-android` снят `tools:node="remove"` в манифесте — не возвращать, сети у приложения нет.
- Android: подпись — `~/.android/debug.keystore`; потеряешь ключ — обновление поверх установленного не встанет. Поле-пароль служба игнорирует.
- Версии раздельные: Windows — `vX.Y.Z` (`Cargo.toml`), Android — свой счётчик с 1.0.0, тег `android-vX.Y.Z`, `versionName` и растущий `versionCode` в `android/app/build.gradle.kts`. Заголовки релизов: `Voice Bridge <версия> Desktop` и `Voice Bridge <версия> Android`. Android-релиз выпускать с `--latest=false` (кнопка «Скачать» в README ведёт на последний Windows-релиз) и менять ссылку на тег в разделе Android обоих README.
- Android: вибрация и волны на эмуляторе не проверяются (нет мотора, `-no-audio`) — только JVM-тесты и телефон; константы вибрации — в `HapticPlan`, анимаций и цветов — в `ui/Theme.kt`.
- Android: `adb shell am start -S` останавливает приложение вместе со службой — включать службу заново через `settings put` (см. «Команды»).
- Android: служба обязана отвечать `DictationMachine` (`modelLoaded`, `discarded`, `failed`, `recordingFailed`), иначе кнопка зависнет; команды машины исполняет очередь `exec`, не рекурсия.
- Android: тексты — `Lang.tr`, hex-цвета только в `ui/Theme.kt` (`ThemeTest`); `android/` не трогает код ПК и наоборот.

## Как здесь работает Autopilot

Сборка ведётся навыком `/autopilot`. Требования, спецификация и таски — в `.autopilot/`.
Прогресс — `.autopilot/dashboard.html`. Требование из `manifest.md` может снять
только пользователь. Прерванную сборку продолжает «продолжи автопилот».

### Правка без автопилота

Мелкий баг или доводка после сборки — обычная сессия, без прогона.

Сначала прочитай:
1. `.autopilot/PROGRESS.md` — что не доделано, известные баги, о чём договорились с пользователем.
2. Что правили после последней сборки — первая строка таблицы в «История git».
3. Только если правка их касается: почему сделано так — `docs/adr/`; что значат слова — `CONTEXT.md`;
   что именно просили — `manifest.md` в папке сборки (указана в начале `PROGRESS.md`).

После правки:
- коммит — по правилам из «История git»;
- строка в «Правки без автопилота» в `PROGRESS.md`: дата — что — почему;
- починенный пункт из «Не доделано» или «Известные баги» — удали;
- договорились с пользователем о том, что следующая сборка не должна пересматривать, —
  строка в «Договорились», его словами.

### История git

Целиком не читай — бери срез под вопрос:

| Вопрос | Команда |
|---|---|
| что правили после последней сборки | `git log --oneline "$(git log -1 --format=%h --grep='^Autopilot: сборка сдана')"..HEAD -- . ':(exclude).autopilot'` |
| всё, что делали ради требования | `git log --oneline --grep="R02"` |
| история файла | `git log --oneline -10 -- <файл>` |
| когда появился или исчез код | `git log --oneline -S "<фрагмент>"` |
| почему строка такая | `git blame -L <с>,<по> <файл>`, затем `git show <sha>` |
| что внутри коммита | `git show --stat <sha>` |

Срез длиннее ~30 коммитов — отдай его субагенту и возьми выжимку в десять строк.

Коммит: заголовок — что (`fix: даты в одном формате`), тело — почему, трейлер
`--trailer "Requirements: R02"`, если правка касается требования из `manifest.md`.
Заголовок `Autopilot: сборка сдана` пишет только автопилот — по нему находят последнюю сборку.
<!-- autopilot:end -->

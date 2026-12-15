# Передача: Android 1.0.3 — перетаскивание без вспышки записи (2026-12-15)

Инструкция для агента с доступом к репозиторию (через OpenRouter). Читай целиком до первого действия.

Проект: `C:\Users\Danil\Documents\Claude\Voice Bridge`. Правила проекта — `AGENTS.md`, обязательно. Android — `android/`, Kotlin. Пользователю отвечать по-русски, коротко.

## Что просил пользователь (полностью — `2026-12-15-brief.md`)

После того как запись стала начинаться с касания, при попытке передвинуть плавающую кнопку она «сразу начинает как бы реагировать, как на запись». Нужен компромисс: отклик быстрый, но перетаскивание спокойное. Параллельно идёт другая сессия над проектом — не конфликтовать с ней.

## Что уже сделано (коммиты на `main`, НЕ запушены)

- `30240af` T01: `GestureController.revealAt()` (`downAt + DRAG_WINDOW_MS` для мгновенной записи); `DictationService.render` откладывает только ВИД `Recording` до `revealAt`, состояние машины и звук — с касания; проседание и вибрация — на касании. Тесты: JVM `GestureControllerTest` (+2), эмулятор `InstantTouchTest.recordingLooksAppearOnlyAfterTheDragWindow`. Версия 1.0.3, `versionCode = 4`. ADR `docs/adr/0018-vid-zapisi-posle-okna-peretaskivaniya.md`.
- `995f00d` Autopilot: сборка сдана — папка этой сборки, реестр в `.autopilot/README.md`, `.autopilot/PROGRESS.md`.
- Проверка: `cd android; .\gradlew.bat test` — 302/302; `connectedDebugAndroidTest` — 53/53 два прогона подряд.
- `dist\voice-bridge.apk` (release, arm64, 1.0.3) собран `build-android.ps1`. На живом телефоне НЕ проверен.

## Параллельная сессия — главное ограничение

Другая сессия ведёт сборку автопилота `.autopilot/2026-12-15-tray-menu-marks--wip/` (ПК, меню трея). Ей принадлежат:
`.autopilot/state.js`, `.autopilot/dashboard.html`, `.autopilot/ap.py` (не запускать — перезапишет её состояние), папка `2026-12-15-tray-menu-marks--wip/`, весь `src/`, `tests/`, `Cargo.toml`.
**Не трогай и не коммить это.** Её незакоммиченные правки в рабочей копии — нормальны, не откатывай их (`git checkout`, `git stash`, `git reset` запрещены).
Коммить только явным списком путей: `git commit -m "…" -- <пути>`. Перед каждым коммитом — `git status --short` и `git diff --cached --name-only` (должно быть пусто или только твоё).

`main` впереди `origin/main` и на коммиты этой параллельной сборки ПК — их push без её «сдачи» отправил бы недоделанную работу.

## Шаг 1. Проверка на телефоне — делает пользователь

Ты телефон не проверяешь. Попроси пользователя поставить `dist\voice-bridge.apk` поверх 1.0.2 и ответить:
1. Касание и сразу повёл палец — кнопка едет, волн/столбиков нет ни на миг?
2. Чёткое нажатие и говоришь — волны через ~0,25 с не кажутся медленными? Первые слова распознаются?
3. Тап по галочке по-прежнему вставляет текст, удержание на галочке начинает новую запись?

Без ответа пользователя дальше шага 2 не идти.

## Шаг 2. Если пользователь просит другую задержку волн

- Сейчас вид ждёт `GestureController.DRAG_WINDOW_MS` (250 мс). Само окно перетаскивания 250 мс — договорённость с пользователем (`PROGRESS.md`, «Договорились»), его не менять без его слов.
- Чтобы волны шли раньше, заведи отдельную константу показа в `GestureController` (например `REVEAL_DELAY_MS`) и используй её в `revealAt()`. Предупреди пользователя: если палец поехал позже этой задержки, но раньше 250 мс, запись снова мелькнёт.
- Обнови тесты (`GestureControllerTest`, `InstantTouchTest`), ADR 0018 («Последствия»), `docs/architecture.md` (раздел «Android», п. 2), строку про `GestureController` в `AGENTS.md`.
- Проверка: `cd android; .\gradlew.bat test` (все зелёные), эмулятор — команды в `AGENTS.md`, «Команды»; `connectedDebugAndroidTest` два полных прогона подряд. Пересобрать APK `build-android.ps1`. Версию не поднимать, пока 1.0.3 не выпущена.
- Коммит: `fix: …`, тело — почему, `--trailer "Requirements: R01, R02"`, только явные пути в `android/`, `docs/`, `AGENTS.md`.

## Шаг 3. Выпуск — только после «ок» пользователя по телефону

1. Проверь, сдана ли параллельная сборка: `git log --oneline -15` должен содержать её «Autopilot: сборка сдана» с папкой `2026-12-15-tray-menu-marks` (без `--wip`), а рабочая копия — быть без её правок. **Если не сдана — остановись и спроси пользователя**, можно ли пушить `main` вместе с её коммитами или ждать. Не пушь сам по себе.
2. README, оба файла (`README.md`, `README.en.md`): бейдж Android `android-v1.0.2` / `v1.0.2` → `android-v1.0.3` / `v1.0.3`; в разделе установки Android имя файла `voice-bridge-android-1.0.2.apk` → `voice-bridge-android-1.0.3.apk` и ссылку на тег. Найти: `grep -n "1.0.2" README.md README.en.md`. Windows-ссылки (`releases/latest`, `v1.1.0`) не трогать.
   Коммит: `git commit -m "release: Android 1.0.3" -- README.md README.en.md`.
3. Скопировать APK: `Copy-Item dist\voice-bridge.apk "$env:TEMP\voice-bridge-android-1.0.3.apk"`.
4. С разрешения пользователя (шаг 3.1): `git push origin main`, затем `git tag android-v1.0.3 <sha коммита release>` и `git push origin android-v1.0.3`. Никакого `--force`.
5. Релиз — обязательно `--latest=false` (кнопка «Скачать» в README ведёт на последний Windows-релиз):
   `gh release create android-v1.0.3 "$env:TEMP\voice-bridge-android-1.0.3.apk" --title "Voice Bridge для Android 1.0.3" --latest=false --notes-file <файл>`
   Заметки — по образцу 1.0.2 (`gh release view android-v1.0.2`): русский блок, `---`, английский. Содержание:
   - «Кнопку можно спокойно перетаскивать: если сразу повести пальцем, она едет, не показывая записи. Запись по-прежнему начинается с касания — волны появляются через четверть секунды.»
   - «Ставится поверх 1.0.2, настройки сохраняются.»
   - EN: "Dragging the button is calm now: move your finger right away and it moves without showing a recording. Recording still starts on touch; the waves appear a quarter second later." / "Installs over 1.0.2; settings are kept."
6. `gh release view android-v1.0.3` — проверить: тег, файл `voice-bridge-android-1.0.3.apk`, не «Latest».

## Шаг 4. Записи после работы

- `.autopilot/PROGRESS.md`: из «Не доделано» убрать строку «Android 1.0.3 на живом телефоне…», если пользователь проверил; что не понравилось — в «Известные баги»; новая договорённость — в «Договорились» его словами; строка в «Правки без автопилота»: `2026-12-15 — что — почему`.
- `manifest.md` этой папки: в «Основание» R06i дописать тег и релиз.
- Коммит только этих путей: `git commit -m "docs: Android 1.0.3 выпущена" -- .autopilot/PROGRESS.md .autopilot/2026-12-15-android-drag-reveal`. Заголовок `Autopilot: сборка сдана` НЕ писать.

## Нельзя

- Запрашивать, выводить или записывать токены и ключи (`gh` уже авторизован — если нет, попросить пользователя войти самому).
- Трогать код ПК, `state.js`, дашборд, `ap.py`, чужую папку сборки.
- Пушить, тегать, выпускать без явного «ок» пользователя.
- Менять `noCompress` модели, возвращать `INTERNET` в манифест, менять подпись (`~/.android/debug.keystore`).

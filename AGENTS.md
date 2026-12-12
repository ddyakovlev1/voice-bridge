<!-- autopilot:start -->
# Voice Bridge

Локальная программа в трее: зажал горячую клавишу — говоришь — текст вставляется туда, где курсор.

Устройство, потоки данных, соглашения: `docs/architecture.md`. Решения и их причины: `docs/adr/`.

## Команды

- Установка модели и `onnxruntime.dll` в `dist\` (один раз): `powershell -ExecutionPolicy Bypass -File setup.ps1`
- Сборка release, exe кладётся в `dist\`: `powershell -ExecutionPolicy Bypass -File build.ps1`
- Полная проверка (76 тестов): `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- Один тестовый файл (есть `cleanup config focus hotkey icons language screens theme transcribe windows`): `cargo test --test hotkey`
- Распознать wav (у exe нет консоли, вывод читается только так): `Start-Process -Wait -NoNewWindow -RedirectStandardOutput out.txt -FilePath .\dist\voice-bridge.exe -ArgumentList '--transcribe','файл.wav'`

## Где что

- `src/main.rs` — без аргументов `app::run()`, с `--transcribe <wav>` разовое распознавание и выход.
- `src/app/mod.rs` — окно-диспетчер, события хука и рабочей нити, таймеры, запись; `src/app/worker.rs` — нить с моделью, выгрузка в простое, печать текста.
- `src/hook/mod.rs` — низкоуровневые хуки клавиатуры и мыши в своей нити; `src/hotkey/mod.rs` — чистая логика жеста (`Recognizer`), без Win32.
- `src/asr/mod.rs` — `Engine` (энкодер, декодер, joint); `src/asr/runtime.rs` — загрузка dll и сессии; `src/asr/features.rs` — мел-признаки; `src/asr/chunks.rs` — нарезка длинной записи.
- `src/cleanup.rs` — очистка текста правилами; `src/inject/mod.rs` — `SendInput` и буфер обмена; `src/audio/mod.rs` — микрофон.
- `src/config.rs` — `settings.json` рядом с exe, типы клавиш; `src/autostart/mod.rs` — ключ реестра `Run`.
- `src/theme`, `src/icons`, `src/overlay`, `src/tray` — собственная отрисовка индикатора, меню и значка.
- `tests/transcribe.rs` — сквозной тест через exe; `tests/fixtures/privet-16k-mono.wav` — образец.

## Подводные камни

- Тулчейн Rust `windows-gnu` без gcc, windres, cmake: крейты с C-сборкой, `windows-link`/raw-dylib и ресурсы (иконка, манифест) не собираются. Иконку и DPI задавать в рантайме; Win32 брать из `windows-sys 0.59`, нужные модули включать в `features` в `Cargo.toml`.
- `ort` подключён без `load-dynamic`, dll грузится своим кодом через `ort::set_api` (`docs/adr/0003-ort-bez-load-dynamic-cherez-set-api.md`); набор функций не менять. `onnxruntime.dll` грузить только по абсолютному пути от `current_exe()`: в System32 лежит чужая старая.
- Все пути (`settings.json`, `model\`, dll) считаются от `current_exe()`, не от текущего каталога.
- Тесты `transcribe` падают, пока `dist\model` и `dist\onnxruntime.dll` не поставлены `setup.ps1`.
- Настоящий `settings.json` рядом с рабочим exe (создаётся при первом запуске) и ключ реестра `HKCU\...\Run` при проверках не трогать. `autostart::refresh()` на старте переписывает запись `Run` на путь любой запущенной копии — запускать копию exe из другой папки.
- Хуки и синтетический ввод в чужие окна не проверять. Тесты `tests/windows.rs` управляют только своими окнами.
- Запущенный `dist\voice-bridge.exe` блокирует копирование: `build.ps1` упадёт, пока программа в трее не закрыта.
- `tests/screens/` — вывод `tests/screens.rs`, в git не коммитится; как и `dist/`, `target/`.
- Тексты для пользователя — на двух языках через `lang::tr(русский, английский)`, имена в коде по-английски; цвета в hex только в `src/theme` (тест `tests/theme.rs` это проверяет).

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

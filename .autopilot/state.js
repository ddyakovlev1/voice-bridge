window.STATE =
{
  "version": 2,
  "slug": "voice-bridge",
  "dir": "2026-12-11-voice-bridge--wip",
  "title": "Voice Bridge — голосовой ввод по горячей клавише",
  "mode": "interview",
  "depth": "deep",
  "tier": "T1",
  "briefFile": "2026-12-11-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-11T11:29:17-05:00",
  "updatedAt": "2026-12-11T11:41:44-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-11T11:29:17-05:00",
      "finishedAt": "2026-12-11T11:29:47-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-11T11:29:47-05:00",
      "finishedAt": "2026-12-11T11:30:15-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-11T11:30:15-05:00",
      "finishedAt": "2026-12-11T11:38:41-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-11T11:38:41-05:00",
      "finishedAt": "2026-12-11T11:40:49-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-11T11:40:49-05:00"
    },
    {
      "id": "build",
      "status": "pending"
    },
    {
      "id": "review",
      "status": "pending"
    },
    {
      "id": "final",
      "status": "pending"
    }
  ],
  "requirements": {
    "total": 23,
    "done": 0,
    "inTicket": 22,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 1
  },
  "tickets": [
    {
      "id": "01",
      "title": "Каркас, установка модели и распознавание из файла",
      "requirements": [
        "R01",
        "R06",
        "R10",
        "G01",
        "G02",
        "G03",
        "G04",
        "G07"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "Cargo.toml",
        "src/lib.rs",
        "src/main.rs",
        "src/config",
        "src/asr",
        "src/cleanup",
        "tests/",
        "setup.ps1",
        "build.ps1"
      ],
      "review": "да — фундамент",
      "model": "обычная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "02",
      "title": "Программа в трее: клавиша, запись, индикатор, ввод текста, настройки",
      "requirements": [
        "R02",
        "R03",
        "R04",
        "R05",
        "R07",
        "R08",
        "R11",
        "R12i",
        "R13i",
        "R14i",
        "G05",
        "G06",
        "G08",
        "G09",
        "A01"
      ],
      "blockedBy": [
        "01"
      ],
      "wave": 2,
      "zone": [
        "src/app",
        "src/hotkey",
        "src/hook",
        "src/audio",
        "src/inject",
        "src/overlay",
        "src/tray",
        "src/autostart",
        "src/main.rs",
        "src/lib.rs",
        "Cargo.toml",
        "tests/"
      ],
      "review": "нет",
      "model": "обычная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    }
  ],
  "tests": null,
  "debt": {
    "placeholders": [],
    "assumptions": [],
    "emptyEnv": []
  },
  "additions": [],
  "coverage": {
    "found": 5,
    "fixed": 4,
    "deferred": 1,
    "items": [
      "G06 — кнопки геймпада не поддерживаются как горячая клавиша"
    ]
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-11T11:29:17-05:00",
    "2026-12-11T11:29:47-05:00",
    "2026-12-11T11:29:48-05:00",
    "2026-12-11T11:30:15-05:00",
    "2026-12-11T11:30:16-05:00",
    "2026-12-11T11:32:09-05:00",
    "2026-12-11T11:36:27-05:00",
    "2026-12-11T11:38:41-05:00",
    "2026-12-11T11:40:48-05:00",
    "2026-12-11T11:40:49-05:00",
    "2026-12-11T11:41:42-05:00",
    "2026-12-11T11:41:43-05:00",
    "2026-12-11T11:41:44-05:00"
  ],
  "rev": 15,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-11T11:30:16-05:00",
      "to": "2026-12-11T11:38:41-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-11T11:29:17-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-11T11:29:47-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-11T11:30:15-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-11T11:30:16-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "первые четыре вопроса — где распознавать, языки, куда уходит текст, чистить ли речь"
    },
    {
      "t": "2026-12-11T11:32:09-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "второй раунд — что чистить, память, автозапуск, клавиша"
    },
    {
      "t": "2026-12-11T11:36:27-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "объяснил про память — осталось: держать модель в оперативной памяти или выгружать"
    },
    {
      "t": "2026-12-11T11:38:41-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-11T11:38:41-05:00",
      "k": "gate",
      "g": "G1",
      "ok": false,
      "open": 21,
      "total": 22
    },
    {
      "t": "2026-12-11T11:38:41-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-11T11:38:41-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 22
    },
    {
      "t": "2026-12-11T11:40:48-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 5,
      "fixed": 4,
      "deferred": 1
    },
    {
      "t": "2026-12-11T11:40:49-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-11T11:41:42-05:00",
      "k": "tier",
      "v": "T1"
    },
    {
      "t": "2026-12-11T11:41:43-05:00",
      "k": "tickets",
      "n": 2
    },
    {
      "t": "2026-12-11T11:41:44-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«локальная личная программа»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«работать по типу Wispr»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«я зажимаю горячую клавишу»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«которую сам назначил»",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "«появляется индикатор записи голоса»",
      "status": "in-ticket"
    },
    {
      "id": "R06",
      "text": "«этот голос переводится в текст»",
      "status": "in-ticket"
    },
    {
      "id": "R07",
      "text": "«не нужен какой-то сильно замысловатый интерфейс и прочее»",
      "status": "in-ticket"
    },
    {
      "id": "R08",
      "text": "«Просто программка в трее запускается, и всё»",
      "status": "in-ticket"
    },
    {
      "id": "R09",
      "text": "«Есть ровно одна настройка: настройка горячей клавиши для записи»",
      "status": "dropped",
      "why": "пользователь: «запуск вместе с Windows должен настраиваться в настройках трея вместе с горячей клавишей» — заменено на G05"
    },
    {
      "id": "R10",
      "text": "«Максимально оптимизированная, легковесная»",
      "status": "in-ticket"
    },
    {
      "id": "R11",
      "text": "«выполняющая ровно одну функцию»",
      "status": "in-ticket"
    },
    {
      "id": "R12i",
      "text": "(подразумевается) готовый текст появляется в том поле, где стоит курсор",
      "status": "in-ticket"
    },
    {
      "id": "R13i",
      "text": "(подразумевается) назначенная клавиша сохраняется после перезапуска",
      "status": "in-ticket"
    },
    {
      "id": "R14i",
      "text": "(подразумевается) программу можно закрыть из трея",
      "status": "in-ticket"
    },
    {
      "id": "G01",
      "text": "«для рутинных задач и процесса разработки использую Sonnet, но … где требуется доскональная проверка или какое-то четкое планирование, использую Opus»",
      "status": "in-ticket"
    },
    {
      "id": "G02",
      "text": "«основной язык русский, но если изучат явно английские слова, записывать английским»",
      "status": "in-ticket"
    },
    {
      "id": "G03",
      "text": "«слова-паразиты и повторы убираем», «текст нужно очищать от всяких эконей, меконей и прочего»",
      "status": "in-ticket"
    },
    {
      "id": "G04",
      "text": "«всё локально на компьютере, бесплатно»",
      "status": "in-ticket"
    },
    {
      "id": "G05",
      "text": "«запуск вместе с Windows должен настраиваться в настройках трея вместе с горячей клавишей»",
      "status": "in-ticket"
    },
    {
      "id": "G06",
      "text": "«любую горячую клавишу, сочетание горячих клавиш, все кнопки мыши и так далее, все что угодно»",
      "status": "in-ticket"
    },
    {
      "id": "G07",
      "text": "«1-2 ГБ видеопамяти для меня это слишком много»",
      "status": "in-ticket"
    },
    {
      "id": "G08",
      "text": "«Проработай в настройках переключатель: «держать всегда» или «выгружать простое». Два режима работы»",
      "status": "in-ticket"
    },
    {
      "id": "G09",
      "text": "«выбор микрофона тоже добавляй»",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-11T11:38:41-05:00",
      "open": 0,
      "total": 23
    },
    "G2": {
      "ok": true,
      "at": "2026-12-11T11:40:48-05:00",
      "found": 5,
      "fixed": 4,
      "deferred": 1
    },
    "G3": {
      "ok": true,
      "at": "2026-12-11T11:41:44-05:00",
      "problems": 0
    }
  },
  "result": null
}

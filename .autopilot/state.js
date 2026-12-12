window.STATE =
{
  "version": 2,
  "slug": "mobile-version",
  "dir": "2026-12-12-mobile-version--wip",
  "title": "Мобильная версия Voice Bridge",
  "mode": "interview",
  "depth": "normal",
  "tier": "T2",
  "briefFile": "2026-12-12-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-12T14:09:41-05:00",
  "updatedAt": "2026-12-12T14:26:50-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-12T14:09:41-05:00",
      "finishedAt": "2026-12-12T14:09:57-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-12T14:09:57-05:00",
      "finishedAt": "2026-12-12T14:10:13-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-12T14:10:13-05:00",
      "finishedAt": "2026-12-12T14:20:23-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-12T14:20:23-05:00",
      "finishedAt": "2026-12-12T14:26:41-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-12T14:26:41-05:00"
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
    "total": 21,
    "done": 0,
    "inTicket": 21,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Android-проект и распознавание на Kotlin",
      "requirements": [
        "R02",
        "R03i",
        "R05i",
        "G02",
        "R06i"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "android/",
        "android/app/src/main/java/**/dictation/",
        "service/",
        "ui/",
        "src/debug",
        "src/androidTest",
        "build-android.ps1",
        "docs/adr/0007-*.md",
        ".gitignore"
      ],
      "review": "да — фундамент",
      "model": "обычная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "02",
      "title": "Логика кнопки: жест, состояния, галочка",
      "requirements": [
        "R02",
        "G04",
        "G06",
        "G07",
        "G10",
        "G11",
        "G12",
        "G13",
        "G14",
        "R04i"
      ],
      "blockedBy": [
        "01"
      ],
      "wave": 2,
      "zone": [
        "android/app/src/main/java/**/dictation/",
        "android/app/src/test/**/dictation/",
        "android/app/src/main/java/**/ui/ButtonPosition.kt",
        "android/app/src/main/java/**/Settings.kt",
        "android/app/src/test/**/ui/ButtonPositionTest.kt"
      ],
      "review": "нет",
      "model": "обычная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "03",
      "title": "Кнопка на экране, вставка в поле, экран настроек",
      "requirements": [
        "R02",
        "R01",
        "G01",
        "G03",
        "G05",
        "G08",
        "G09",
        "R04i",
        "R05i",
        "R06i",
        "R07i"
      ],
      "blockedBy": [
        "01",
        "02"
      ],
      "wave": 3,
      "zone": [
        "android/app/src/main/java/**/service/",
        "android/app/src/main/java/**/ui/",
        "ButtonPosition.kt",
        "Theme.kt",
        "android/app/src/main/java/**/audio/Recorder.kt",
        "android/app/src/main/res/",
        "android/app/src/main/AndroidManifest.xml",
        "android/app/src/debug/",
        "android/app/src/androidTest/",
        "android/app/build.gradle.kts",
        "README.md",
        "README.en.md"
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
    "found": 0,
    "fixed": 0,
    "deferred": 0,
    "items": []
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-12T14:09:41-05:00",
    "2026-12-12T14:09:57-05:00",
    "2026-12-12T14:10:12-05:00",
    "2026-12-12T14:10:13-05:00",
    "2026-12-12T14:10:45-05:00",
    "2026-12-12T14:13:01-05:00",
    "2026-12-12T14:16:20-05:00",
    "2026-12-12T14:19:12-05:00",
    "2026-12-12T14:20:23-05:00",
    "2026-12-12T14:26:33-05:00",
    "2026-12-12T14:26:40-05:00",
    "2026-12-12T14:26:41-05:00",
    "2026-12-12T14:26:42-05:00",
    "2026-12-12T14:26:49-05:00",
    "2026-12-12T14:26:50-05:00"
  ],
  "rev": 17,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-12T14:10:45-05:00",
      "to": "2026-12-12T14:20:23-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-12T14:09:41-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-12T14:09:57-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-12T14:10:13-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-12T14:10:45-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "первый раунд: платформа, форма, модель, распространение, хвосты прошлой сборки"
    },
    {
      "t": "2026-12-12T14:13:01-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "второй раунд: кнопка, место кнопки, настройки, телефон, хвосты"
    },
    {
      "t": "2026-12-12T14:16:20-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "третий раунд: удержание для записи против перетаскивания"
    },
    {
      "t": "2026-12-12T14:19:12-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "четвёртый раунд: режим по умолчанию, срок галочки, отмена записи"
    },
    {
      "t": "2026-12-12T14:20:23-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-12T14:20:23-05:00",
      "k": "gate",
      "g": "G1",
      "ok": false,
      "open": 21,
      "total": 21
    },
    {
      "t": "2026-12-12T14:20:23-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-12T14:26:33-05:00",
      "k": "tier",
      "v": "T2"
    },
    {
      "t": "2026-12-12T14:26:33-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 21
    },
    {
      "t": "2026-12-12T14:26:40-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 0,
      "fixed": 0,
      "deferred": 0
    },
    {
      "t": "2026-12-12T14:26:41-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-12T14:26:42-05:00",
      "k": "tickets",
      "n": 3
    },
    {
      "t": "2026-12-12T14:26:42-05:00",
      "k": "gate",
      "g": "G3",
      "ok": false,
      "problems": 1
    },
    {
      "t": "2026-12-12T14:26:49-05:00",
      "k": "tickets",
      "n": 3
    },
    {
      "t": "2026-12-12T14:26:50-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«Мне нужна мобильная версия приложения»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«Используй опуск оркестратор Сонет для работы»",
      "status": "in-ticket"
    },
    {
      "id": "R03i",
      "text": "(подразумевается) на телефоне работает то же, что на компьютере: говоришь — получаешь текст",
      "status": "in-ticket"
    },
    {
      "id": "R04i",
      "text": "(подразумевается) текст попадает туда, где пользователь печатает на телефоне",
      "status": "in-ticket"
    },
    {
      "id": "R05i",
      "text": "(подразумевается) распознавание локально и бесплатно, как на компьютере (Договорились, G04)",
      "status": "in-ticket"
    },
    {
      "id": "R06i",
      "text": "(подразумевается) интерфейс на двух языках, русский и английский, как у программы",
      "status": "in-ticket"
    },
    {
      "id": "R07i",
      "text": "(подразумевается) приложение ставится на телефон пользователя",
      "status": "in-ticket"
    },
    {
      "id": "G01",
      "text": "«как у Виспера плавающая кнопка записи, когда ставишь курсор в область набора текста»",
      "status": "in-ticket"
    },
    {
      "id": "G02",
      "text": "«да, встраивай в ОПК»",
      "status": "in-ticket"
    },
    {
      "id": "G03",
      "text": "«добавляй в релизы на Гитхабе»",
      "status": "in-ticket"
    },
    {
      "id": "G04",
      "text": "«Пока держишь — записывается, отпускаешь — сразу вставляет»",
      "status": "in-ticket"
    },
    {
      "id": "G05",
      "text": "«на кнопке появляется такая же фигня, как на компьютере. То, что голос записывается»",
      "status": "in-ticket"
    },
    {
      "id": "G06",
      "text": "«Кнопка с разрешением работать поверх экрана перетаскивается куда угодно»",
      "status": "in-ticket"
    },
    {
      "id": "G07",
      "text": "«Запоминает последнее место появления»",
      "status": "in-ticket"
    },
    {
      "id": "G08",
      "text": "«когда ставишь курсор в область набора текста»",
      "status": "in-ticket"
    },
    {
      "id": "G09",
      "text": "«Пункт 3, всё верно»",
      "status": "in-ticket"
    },
    {
      "id": "G10",
      "text": "«после распознавания появляется галочка на кнопке. Если ты на эту галочку нажал, только тогда текст вставляется»",
      "status": "in-ticket"
    },
    {
      "id": "G11",
      "text": "«Если какое-то время прошло, и человек не нажал или убрал курсор с выделяемой области. Явно не подтвердил это вся история сбрасывается»",
      "status": "in-ticket"
    },
    {
      "id": "G12",
      "text": "«нужно добавить прямой режим записи, то есть ты записываешь и без подтверждения вставляется туда, где стоит курсор»",
      "status": "in-ticket"
    },
    {
      "id": "G13",
      "text": "«этот режим записи нужно в настройки внести»",
      "status": "in-ticket"
    },
    {
      "id": "G14",
      "text": "«Пункт 3, согласен» (отмена записи)",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-12T14:26:33-05:00",
      "open": 0,
      "total": 21
    },
    "G2": {
      "ok": true,
      "at": "2026-12-12T14:26:40-05:00",
      "found": 0,
      "fixed": 0,
      "deferred": 0
    },
    "G3": {
      "ok": true,
      "at": "2026-12-12T14:26:50-05:00",
      "problems": 0
    }
  },
  "result": null
}

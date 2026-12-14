window.STATE =
{
  "version": 2,
  "slug": "android-button-feel",
  "dir": "2026-12-14-android-button-feel--wip",
  "title": "Android: без «Сообщение», мгновенная кнопка, волны и вибрация",
  "mode": "interview",
  "depth": "deep",
  "tier": "T2",
  "briefFile": "2026-12-14-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-14T11:08:17-05:00",
  "updatedAt": "2026-12-14T11:19:10-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-14T11:08:17-05:00",
      "finishedAt": "2026-12-14T11:08:47-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-14T11:08:47-05:00",
      "finishedAt": "2026-12-14T11:08:51-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-14T11:08:51-05:00",
      "finishedAt": "2026-12-14T11:13:41-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-14T11:13:41-05:00",
      "finishedAt": "2026-12-14T11:18:55-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-14T11:18:55-05:00"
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
    "total": 15,
    "done": 0,
    "inTicket": 15,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Только распознанный текст, честная запись, стабильные тесты кнопки",
      "requirements": [
        "R01",
        "R02",
        "G01",
        "G03",
        "G04",
        "G05",
        "G06"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "android/app/src/main/java/io/github/ddyakovlev1/voicebridge/service/",
        "android/app/src/main/java/io/github/ddyakovlev1/voicebridge/audio/",
        "android/app/src/debug/",
        "android/app/src/test/",
        "android/app/src/androidTest/"
      ],
      "review": "нет",
      "model": "обычная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "02",
      "title": "Мгновенная кнопка: касание пишет, щелчок, волны, пружина; выпуск 1.0.2",
      "requirements": [
        "R03",
        "R04",
        "R05",
        "R06",
        "R07",
        "G02",
        "G03",
        "R08",
        "R09i"
      ],
      "blockedBy": [
        "01"
      ],
      "wave": 2,
      "zone": [
        "android/app/src/main/java/io/github/ddyakovlev1/voicebridge/",
        "dictation/",
        "ui/",
        "service/DictationService.kt",
        "android/app/src/test/",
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
    "found": 3,
    "fixed": 3,
    "deferred": 0,
    "items": []
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-14T11:08:17-05:00",
    "2026-12-14T11:08:46-05:00",
    "2026-12-14T11:08:47-05:00",
    "2026-12-14T11:08:51-05:00",
    "2026-12-14T11:09:47-05:00",
    "2026-12-14T11:12:40-05:00",
    "2026-12-14T11:13:40-05:00",
    "2026-12-14T11:13:41-05:00",
    "2026-12-14T11:16:09-05:00",
    "2026-12-14T11:18:55-05:00",
    "2026-12-14T11:18:56-05:00",
    "2026-12-14T11:18:57-05:00",
    "2026-12-14T11:19:09-05:00",
    "2026-12-14T11:19:10-05:00"
  ],
  "rev": 16,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-14T11:09:47-05:00",
      "to": "2026-12-14T11:13:40-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-14T11:08:17-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-14T11:08:47-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-14T11:08:51-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-14T11:09:47-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "5 вопросов: где видно «Сообщение», мгновенный старт, вибрация, волны, хвосты прошлой сборки"
    },
    {
      "t": "2026-12-14T11:12:40-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "уточнение: «все баги» — два предложенных или весь список Android"
    },
    {
      "t": "2026-12-14T11:13:40-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-14T11:13:41-05:00",
      "k": "gate",
      "g": "G1",
      "ok": false,
      "open": 15,
      "total": 15
    },
    {
      "t": "2026-12-14T11:13:41-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-14T11:16:09-05:00",
      "k": "tier",
      "v": "T2"
    },
    {
      "t": "2026-12-14T11:16:09-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 15
    },
    {
      "t": "2026-12-14T11:18:55-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-14T11:18:56-05:00",
      "k": "tickets",
      "n": 2
    },
    {
      "t": "2026-12-14T11:18:57-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    },
    {
      "t": "2026-12-14T11:19:09-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 3,
      "fixed": 3,
      "deferred": 0
    },
    {
      "t": "2026-12-14T11:19:10-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«после распознавания пишет \"сообщение\" И только потом распознанный текст» — баг убрать, «он просто сразу текст отдавал»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«Проверь оба режима есть галочка и тот, который сразу пишет»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«кнопка нажимается с задержкой, нужно, чтобы она сразу реагировала … примерно секунда задержки»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«вибрацию более отчётливой, более такой тактильной, приятной»",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "«кнопка как бы должна вокруг себя такие волны небольшие как бы отдавать, где-то +20 к размеру от изначальной кнопки»",
      "status": "in-ticket"
    },
    {
      "id": "R06",
      "text": "«Может, какую-то пульсацию небольшую добавить анимацию?»",
      "status": "in-ticket"
    },
    {
      "id": "R07",
      "text": "«сейчас это всё максимально топорно выглядит и неприятно. А должно красиво и приятно»",
      "status": "in-ticket"
    },
    {
      "id": "R08",
      "text": "«Опус оркестратор сонет работает»",
      "status": "in-ticket"
    },
    {
      "id": "R09i",
      "text": "(подразумевается) новая версия Android и релиз на GitHub, как в прошлый раз",
      "status": "in-ticket"
    },
    {
      "id": "G01",
      "text": "«исправляй все баги» — слово, равное подсказке, заменяется диктовкой при курсоре в начале",
      "status": "in-ticket"
    },
    {
      "id": "G02",
      "text": "«исправляй все баги» — кнопку можно увести под строку состояния / вырез",
      "status": "in-ticket"
    },
    {
      "id": "G03",
      "text": "«и те, которые появятся в процессе»",
      "status": "in-ticket"
    },
    {
      "id": "G04",
      "text": "«Да, бери три» — обрыв микрофона перед отпусканием отдаёт обрезанную запись",
      "status": "in-ticket"
    },
    {
      "id": "G05",
      "text": "«Да, бери три» — буфер долгой записи держится до перезапуска службы",
      "status": "in-ticket"
    },
    {
      "id": "G06",
      "text": "«Да, бери три» — 1–3 теста ButtonStatesTest не дожидаются кнопки",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-14T11:16:09-05:00",
      "open": 0,
      "total": 15
    },
    "G3": {
      "ok": true,
      "at": "2026-12-14T11:18:57-05:00",
      "problems": 0
    },
    "G2": {
      "ok": true,
      "at": "2026-12-14T11:19:09-05:00",
      "found": 3,
      "fixed": 3,
      "deferred": 0
    }
  },
  "result": null
}

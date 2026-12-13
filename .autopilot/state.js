window.STATE =
{
  "version": 2,
  "slug": "android-polish",
  "dir": "2026-12-13-android-polish--wip",
  "title": "Android: слово «сообщение», квадратная кнопка, вибрация",
  "mode": "semi",
  "depth": "normal",
  "tier": null,
  "briefFile": "2026-12-13-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-13T01:52:38-05:00",
  "updatedAt": "2026-12-13T01:54:42-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-13T01:52:38-05:00",
      "finishedAt": "2026-12-13T01:52:56-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-13T01:52:56-05:00",
      "finishedAt": "2026-12-13T01:54:05-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-13T01:54:05-05:00",
      "finishedAt": "2026-12-13T01:54:06-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-13T01:54:06-05:00",
      "finishedAt": "2026-12-13T01:54:28-05:00"
    },
    {
      "id": "plan",
      "status": "done",
      "startedAt": "2026-12-13T01:54:28-05:00",
      "finishedAt": "2026-12-13T01:54:42-05:00"
    },
    {
      "id": "build",
      "status": "active",
      "startedAt": "2026-12-13T01:54:42-05:00"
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
    "total": 6,
    "done": 0,
    "inTicket": 6,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Без слова «сообщение», квадратная кнопка, вибрация, версия 1.0.1",
      "requirements": [
        "R01",
        "R02",
        "R03",
        "R04",
        "R06i",
        "R05"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "android/app/src/main/java/**/service/",
        "android/app/src/main/java/**/ui/",
        "android/app/src/main/java/**/Settings.kt",
        "android/app/src/main/AndroidManifest.xml",
        "android/app/src/test/",
        "android/app/src/androidTest/",
        "android/app/build.gradle.kts"
      ],
      "review": "да — правка вставки в чужие поля",
      "model": "обычная",
      "status": "in-progress",
      "retries": 0,
      "repairs": 0,
      "startedAt": "2026-12-13T01:54:42-05:00"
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
    "found": 4,
    "fixed": 4,
    "deferred": 0,
    "items": []
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-13T01:52:38-05:00",
    "2026-12-13T01:52:56-05:00",
    "2026-12-13T01:54:05-05:00",
    "2026-12-13T01:54:06-05:00",
    "2026-12-13T01:54:28-05:00",
    "2026-12-13T01:54:29-05:00",
    "2026-12-13T01:54:41-05:00",
    "2026-12-13T01:54:42-05:00"
  ],
  "rev": 12,
  "waiting": null,
  "waits": [],
  "log": [
    {
      "t": "2026-12-13T01:52:38-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-13T01:52:56-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:54:05-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:54:06-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 6
    },
    {
      "t": "2026-12-13T01:54:06-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:54:28-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:54:28-05:00",
      "k": "tickets",
      "n": 1
    },
    {
      "t": "2026-12-13T01:54:29-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    },
    {
      "t": "2026-12-13T01:54:41-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 4,
      "fixed": 4,
      "deferred": 0
    },
    {
      "t": "2026-12-13T01:54:42-05:00",
      "k": "stage",
      "id": "build",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:54:42-05:00",
      "k": "ticket",
      "ids": [
        "01"
      ],
      "act": "start"
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«режим на диктовке без галочки, который сразу вставляет расшифрованный текст … Перед текстом пишется слово \"сообщение\"» — баг убрать",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«чтобы она была не круглой, а квадратной со сглаженными углами, как у Whisper»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«в настройках можно было включить настройку включения вибрации при нажатии на кнопку»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«тестируй»",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "«сразу заливай на GitHub со следующей версией Android Tega»",
      "status": "in-ticket"
    },
    {
      "id": "R06i",
      "text": "(подразумевается) по умолчанию вибрация выключена — «можно было включить»",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-13T01:54:06-05:00",
      "open": 0,
      "total": 6
    },
    "G3": {
      "ok": true,
      "at": "2026-12-13T01:54:29-05:00",
      "problems": 0
    },
    "G2": {
      "ok": true,
      "at": "2026-12-13T01:54:41-05:00",
      "found": 4,
      "fixed": 4,
      "deferred": 0
    }
  },
  "result": null
}

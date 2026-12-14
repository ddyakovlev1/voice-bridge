window.STATE =
{
  "version": 2,
  "slug": "android-polish",
  "dir": "2026-12-13-android-polish",
  "title": "Android: слово «сообщение», квадратная кнопка, вибрация",
  "mode": "semi",
  "depth": "normal",
  "tier": null,
  "briefFile": "2026-12-13-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": "a567e09",
  "startedAt": "2026-12-13T01:52:38-05:00",
  "updatedAt": "2026-12-13T02:30:41-05:00",
  "finishedAt": "2026-12-13T02:30:41-05:00",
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
      "status": "done",
      "startedAt": "2026-12-13T01:54:42-05:00",
      "finishedAt": "2026-12-13T01:58:02-05:00"
    },
    {
      "id": "review",
      "status": "done",
      "startedAt": "2026-12-13T01:58:02-05:00",
      "finishedAt": "2026-12-13T02:27:22-05:00"
    },
    {
      "id": "final",
      "status": "done",
      "startedAt": "2026-12-13T02:27:22-05:00",
      "finishedAt": "2026-12-13T02:30:41-05:00"
    }
  ],
  "requirements": {
    "total": 6,
    "done": 6,
    "inTicket": 0,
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
      "status": "done",
      "startedAt": "2026-12-13T01:54:42-05:00",
      "finishedAt": "2026-12-13T02:30:40-05:00",
      "retries": 0,
      "repairs": 0,
      "tests": {
        "passed": 218,
        "failed": 0
      },
      "commit": "1bb9364"
    },
    {
      "id": "F1",
      "title": "Поправки по код-ревью ветки",
      "requirements": [
        "R01",
        "R02",
        "R03"
      ],
      "blockedBy": [],
      "wave": 2,
      "zone": [
        "android/app/src/main/java/**/service/",
        "android/app/src/main/java/**/ui/",
        "android/app/src/test/",
        "README.md",
        "README.en.md"
      ],
      "review": "да — ремонт ветки",
      "model": "сильная",
      "status": "done",
      "retries": 0,
      "repairs": 0,
      "startedAt": "2026-12-13T02:02:28-05:00",
      "finishedAt": "2026-12-13T02:04:05-05:00",
      "tests": {
        "passed": 220,
        "failed": 0
      },
      "commit": "7ae8951"
    }
  ],
  "tests": {
    "passed": 218,
    "failed": 0
  },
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
  "blind": {
    "checked": 5,
    "matched": 5,
    "mismatches": []
  },
  "beats": [
    "2026-12-13T01:52:38-05:00",
    "2026-12-13T01:52:56-05:00",
    "2026-12-13T01:54:05-05:00",
    "2026-12-13T01:54:06-05:00",
    "2026-12-13T01:54:28-05:00",
    "2026-12-13T01:54:29-05:00",
    "2026-12-13T01:54:41-05:00",
    "2026-12-13T01:54:42-05:00",
    "2026-12-13T01:54:43-05:00",
    "2026-12-13T01:57:50-05:00",
    "2026-12-13T01:57:51-05:00",
    "2026-12-13T01:58:02-05:00",
    "2026-12-13T01:59:21-05:00",
    "2026-12-13T01:59:22-05:00",
    "2026-12-13T02:02:28-05:00",
    "2026-12-13T02:04:05-05:00",
    "2026-12-13T02:27:20-05:00",
    "2026-12-13T02:27:22-05:00",
    "2026-12-13T02:29:54-05:00",
    "2026-12-13T02:29:55-05:00",
    "2026-12-13T02:30:31-05:00",
    "2026-12-13T02:30:40-05:00",
    "2026-12-13T02:30:41-05:00"
  ],
  "rev": 27,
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
    },
    {
      "t": "2026-12-13T01:57:50-05:00",
      "k": "ticket",
      "ids": [
        "01"
      ],
      "act": "done",
      "tests": {
        "passed": 218,
        "failed": 0
      }
    },
    {
      "t": "2026-12-13T01:57:51-05:00",
      "k": "ticket",
      "ids": [
        "01"
      ],
      "act": "review"
    },
    {
      "t": "2026-12-13T01:58:02-05:00",
      "k": "stage",
      "id": "review",
      "act": "start"
    },
    {
      "t": "2026-12-13T01:59:21-05:00",
      "k": "tickets",
      "n": 2
    },
    {
      "t": "2026-12-13T01:59:22-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    },
    {
      "t": "2026-12-13T02:02:28-05:00",
      "k": "ticket",
      "ids": [
        "F1"
      ],
      "act": "start"
    },
    {
      "t": "2026-12-13T02:04:05-05:00",
      "k": "ticket",
      "ids": [
        "F1"
      ],
      "act": "done",
      "tests": {
        "passed": 220,
        "failed": 0
      }
    },
    {
      "t": "2026-12-13T02:27:20-05:00",
      "k": "add",
      "key": "report",
      "n": 1
    },
    {
      "t": "2026-12-13T02:27:22-05:00",
      "k": "stage",
      "id": "final",
      "act": "start"
    },
    {
      "t": "2026-12-13T02:29:54-05:00",
      "k": "gate",
      "g": "G4",
      "ok": true,
      "checked": 5,
      "matched": 5
    },
    {
      "t": "2026-12-13T02:29:55-05:00",
      "k": "add",
      "key": "report",
      "n": 2
    },
    {
      "t": "2026-12-13T02:30:31-05:00",
      "k": "tests",
      "passed": 220,
      "failed": 0
    },
    {
      "t": "2026-12-13T02:30:40-05:00",
      "k": "ticket",
      "ids": [
        "01"
      ],
      "act": "done",
      "tests": {
        "passed": 218,
        "failed": 0
      }
    },
    {
      "t": "2026-12-13T02:30:41-05:00",
      "k": "finish",
      "result": "Android 1.0.1: без подсказки «Сообщение» в тексте, кнопка-квадрат, вибрация в настройках",
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«режим на диктовке без галочки, который сразу вставляет расшифрованный текст … Перед текстом пишется слово \"сообщение\"» — баг убрать",
      "status": "done"
    },
    {
      "id": "R02",
      "text": "«чтобы она была не круглой, а квадратной со сглаженными углами, как у Whisper»",
      "status": "done"
    },
    {
      "id": "R03",
      "text": "«в настройках можно было включить настройку включения вибрации при нажатии на кнопку»",
      "status": "done"
    },
    {
      "id": "R04",
      "text": "«тестируй»",
      "status": "done"
    },
    {
      "id": "R05",
      "text": "«сразу заливай на GitHub со следующей версией Android Tega»",
      "status": "done"
    },
    {
      "id": "R06i",
      "text": "(подразумевается) по умолчанию вибрация выключена — «можно было включить»",
      "status": "done"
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
      "at": "2026-12-13T01:59:22-05:00",
      "problems": 0
    },
    "G2": {
      "ok": true,
      "at": "2026-12-13T01:54:41-05:00",
      "found": 4,
      "fixed": 4,
      "deferred": 0
    },
    "G4": {
      "ok": true,
      "at": "2026-12-13T02:29:54-05:00",
      "checked": 5,
      "matched": 5
    }
  },
  "result": "Android 1.0.1: без подсказки «Сообщение» в тексте, кнопка-квадрат, вибрация в настройках",
  "report": [
    "Инструментальные тесты на эмуляторе: 27 тестов, в полном прогоне 1–3 падают на ожидании кнопки в openField (так же падают и до правок — нестабильность набора); по отдельности ButtonStatesTest 5/5 дважды",
    "Вибрация не проверена вживую — у эмулятора нет вибромотора; проверка на телефоне",
    "Слово «Сообщение» проверено на поле с подсказкой в самом приложении; в Telegram — на телефоне"
  ],
  "blindRounds": 1
}

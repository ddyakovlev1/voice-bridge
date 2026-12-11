window.STATE =
{
  "version": 2,
  "slug": "voice-bridge-polish",
  "dir": "2026-12-11-voice-bridge-polish--wip",
  "title": "Компактная плашка записи и мгновенное наведение в меню",
  "mode": "full",
  "depth": "deep",
  "tier": "T0",
  "briefFile": "2026-12-11-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.agents/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-11T14:55:35-05:00",
  "updatedAt": "2026-12-11T15:05:20-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-11T14:55:35-05:00",
      "finishedAt": "2026-12-11T14:56:01-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-11T14:56:01-05:00",
      "finishedAt": "2026-12-11T14:56:26-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-11T14:56:26-05:00",
      "finishedAt": "2026-12-11T14:57:34-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-11T14:57:34-05:00",
      "finishedAt": "2026-12-11T15:04:44-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-11T15:04:44-05:00"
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
    "total": 4,
    "done": 0,
    "inTicket": 4,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Компактная плашка записи и мгновенное наведение",
      "requirements": [
        "R01",
        "R02",
        "R03",
        "R04"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "src/overlay/render.rs",
        "src/tray/menu.rs",
        "src/tray/window.rs",
        "tests/screens.rs"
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
    "assumptions": [
      "R03 — уменьшение только по ширине: высота 44 px и значок 20 px сохраняются",
      "R03 — история громкости сокращается примерно с 1,4 с до 0,6 с; принято ради ширины",
      "R04 — анимация наведения убирается полностью, а не укорачивается",
      "Старые хвосты из carried.md в эту сборку не берутся — полный автомат ничего не добавляет"
    ],
    "emptyEnv": []
  },
  "additions": [],
  "coverage": {
    "found": 6,
    "fixed": 2,
    "deferred": 4,
    "items": [
      "R03 — сокращение истории громкости с ~1,4 с до ~0,4 с: следствие восьми столбиков, отдельным требованием не является",
      "R03 — минимальная ширина 220 px у сообщений и захвата сохранена как проверка не-регрессии",
      "Старые недоделки и баги из PROGRESS.md не взяты: решение полного автомата, остаются в прогрессе",
      "Имя ветки fix/compact-overlay-instant-menu — процесс; бриф просил только новую ветку"
    ]
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-11T14:55:35-05:00",
    "2026-12-11T14:56:01-05:00",
    "2026-12-11T14:56:26-05:00",
    "2026-12-11T14:56:44-05:00",
    "2026-12-11T14:56:52-05:00",
    "2026-12-11T14:56:53-05:00",
    "2026-12-11T14:57:29-05:00",
    "2026-12-11T14:57:34-05:00",
    "2026-12-11T15:02:23-05:00",
    "2026-12-11T15:04:44-05:00",
    "2026-12-11T15:05:15-05:00",
    "2026-12-11T15:05:20-05:00"
  ],
  "rev": 15,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-11T14:56:44-05:00",
      "to": "2026-12-11T14:56:53-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-11T14:55:35-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-11T14:56:01-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-11T14:56:26-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-11T14:56:44-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "два вопроса — что значит «в 2 раза меньше» у плашки записи и брать ли старые хвосты"
    },
    {
      "t": "2026-12-11T14:56:53-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-11T14:57:29-05:00",
      "k": "add",
      "key": "debt.assumptions",
      "n": 4
    },
    {
      "t": "2026-12-11T14:57:34-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 4
    },
    {
      "t": "2026-12-11T14:57:34-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-11T15:02:23-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 6,
      "fixed": 2,
      "deferred": 4
    },
    {
      "t": "2026-12-11T15:04:44-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-11T15:05:15-05:00",
      "k": "tier",
      "v": "T0"
    },
    {
      "t": "2026-12-11T15:05:20-05:00",
      "k": "tickets",
      "n": 1
    },
    {
      "t": "2026-12-11T15:05:20-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«Делай изменения в новой ветке»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«всё локально. GitHub не трогай.»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«Сейчас плашка записи, которая появляется при активации записи голоса, она слишком длинная, сделай её в 2 раза меньше.»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«При наведении курсора мыши в меню и подменю есть какие-то микрозадержки. Сделай отзывчивость максимально быстрой.»",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-11T14:57:34-05:00",
      "open": 0,
      "total": 4
    },
    "G2": {
      "ok": true,
      "at": "2026-12-11T15:02:23-05:00",
      "found": 6,
      "fixed": 2,
      "deferred": 4
    },
    "G3": {
      "ok": true,
      "at": "2026-12-11T15:05:20-05:00",
      "problems": 0
    }
  },
  "result": null
}

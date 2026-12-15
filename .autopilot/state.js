window.STATE =
{
  "version": 2,
  "slug": "tray-menu-marks",
  "dir": "2026-12-15-tray-menu-marks--wip",
  "title": "Меню трея: стрелки слева, галочки справа",
  "mode": "semi",
  "depth": "normal",
  "tier": "T1",
  "briefFile": "2026-12-15-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-15T11:52:50-05:00",
  "updatedAt": "2026-12-15T12:03:06-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-15T11:52:50-05:00",
      "finishedAt": "2026-12-15T11:53:08-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-15T11:53:08-05:00",
      "finishedAt": "2026-12-15T11:53:14-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-15T11:53:14-05:00",
      "finishedAt": "2026-12-15T11:55:31-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-15T11:55:31-05:00",
      "finishedAt": "2026-12-15T12:02:53-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-15T12:02:53-05:00"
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
    "total": 11,
    "done": 0,
    "inTicket": 11,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Меню: стрелки слева и влево, галочки справа, подменю слева",
      "requirements": [
        "R01",
        "R02",
        "R03",
        "R04",
        "R05",
        "G01",
        "G02",
        "R09",
        "A01",
        "R06",
        "R07",
        "R08"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "src/tray/",
        "src/icons/",
        "src/theme/",
        "tests/windows.rs",
        "tests/screens.rs",
        "tests/icons.rs",
        "tests/theme.rs",
        "Cargo.toml",
        "Cargo.lock"
      ],
      "review": "нет",
      "model": "сильная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "02",
      "title": "Клавиши, хук, приложение, звук: найденные баги",
      "requirements": [
        "G02",
        "R09",
        "R07"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "src/hook/",
        "src/hotkey/",
        "src/app/",
        "src/audio/",
        "src/overlay/",
        "tests/hotkey.rs",
        "tests/focus.rs"
      ],
      "review": "нет",
      "model": "сильная",
      "status": "pending",
      "retries": 0,
      "repairs": 0
    },
    {
      "id": "03",
      "title": "Очистка текста, вставка, настройки: найденные баги",
      "requirements": [
        "G02",
        "R09",
        "R07"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "src/cleanup.rs",
        "src/inject/",
        "src/config.rs",
        "tests/cleanup.rs",
        "tests/config.rs"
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
    "found": 4,
    "fixed": 3,
    "deferred": 1,
    "items": [
      "место стрелки: «левее цифр» против «после цифр» — спрошено у пользователя"
    ]
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-15T11:52:50-05:00",
    "2026-12-15T11:53:08-05:00",
    "2026-12-15T11:53:09-05:00",
    "2026-12-15T11:53:14-05:00",
    "2026-12-15T11:53:40-05:00",
    "2026-12-15T11:55:22-05:00",
    "2026-12-15T11:55:31-05:00",
    "2026-12-15T12:02:52-05:00",
    "2026-12-15T12:02:53-05:00",
    "2026-12-15T12:02:54-05:00",
    "2026-12-15T12:02:55-05:00",
    "2026-12-15T12:03:05-05:00",
    "2026-12-15T12:03:06-05:00"
  ],
  "rev": 15,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-15T11:53:40-05:00",
      "to": "2026-12-15T11:55:22-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-15T11:52:50-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-15T11:53:08-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-15T11:53:14-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-15T11:53:40-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "два вопроса — куда смотрит стрелка и с какой стороны подменю; что взять с прошлой сборки"
    },
    {
      "t": "2026-12-15T11:55:22-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-15T11:55:31-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 11
    },
    {
      "t": "2026-12-15T11:55:31-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-15T12:02:52-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 4,
      "fixed": 3,
      "deferred": 1
    },
    {
      "t": "2026-12-15T12:02:53-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-15T12:02:53-05:00",
      "k": "tier",
      "v": "T1"
    },
    {
      "t": "2026-12-15T12:02:54-05:00",
      "k": "tickets",
      "n": 3
    },
    {
      "t": "2026-12-15T12:02:55-05:00",
      "k": "gate",
      "g": "G3",
      "ok": false,
      "problems": 3
    },
    {
      "t": "2026-12-15T12:03:05-05:00",
      "k": "tickets",
      "n": 3
    },
    {
      "t": "2026-12-15T12:03:06-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«Работаем с текущей версией Voice Bridge для ПК, с крайней версией»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«стрелки в меню … Перемести их в левую сторону левее цифр»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«расположены справа и показывают в правую сторону»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«Галочку с выбором пункта, как, например, в пункте \"Запуск вместе с Windows\". Наоборот, перемести галочки вправо»",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "«То же самое касается и галочек в подменю»",
      "status": "in-ticket"
    },
    {
      "id": "R06",
      "text": "«Протестируй итоговую сборку»",
      "status": "in-ticket"
    },
    {
      "id": "R07",
      "text": "«не грузи сначала на Git»",
      "status": "in-ticket"
    },
    {
      "id": "R08",
      "text": "«переустанови локально и протестируй новую сборку приложения»",
      "status": "in-ticket"
    },
    {
      "id": "G01",
      "text": "«подменю открывались слева»",
      "status": "in-ticket"
    },
    {
      "id": "G02",
      "text": "«провёл полный ресерч и выявил все возможные баги»",
      "status": "in-ticket"
    },
    {
      "id": "R09",
      "text": "«если найдёшь какие-то баги, исправляй баги»",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-15T11:55:31-05:00",
      "open": 0,
      "total": 11
    },
    "G2": {
      "ok": true,
      "at": "2026-12-15T12:02:52-05:00",
      "found": 4,
      "fixed": 3,
      "deferred": 1
    },
    "G3": {
      "ok": true,
      "at": "2026-12-15T12:03:06-05:00",
      "problems": 0
    }
  },
  "result": null
}

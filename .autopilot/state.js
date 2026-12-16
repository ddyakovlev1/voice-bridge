window.STATE =
{
  "version": 2,
  "slug": "tray-menu-repeat-digit",
  "dir": "2026-12-16-tray-menu-repeat-digit--wip",
  "title": "Меню трея: повторная цифра как Enter",
  "mode": "semi",
  "depth": "normal",
  "tier": "T0",
  "briefFile": "2026-12-16-brief.md",
  "memoryFile": "AGENTS.md",
  "memoryOwner": "autopilot",
  "skillDir": "C:/Users/Danil/.claude/skills/autopilot",
  "baseCommit": null,
  "startedAt": "2026-12-16T10:40:31-05:00",
  "updatedAt": "2026-12-16T10:47:04-05:00",
  "finishedAt": null,
  "stages": [
    {
      "id": "preflight",
      "status": "done",
      "startedAt": "2026-12-16T10:40:31-05:00",
      "finishedAt": "2026-12-16T10:41:02-05:00"
    },
    {
      "id": "manifest",
      "status": "done",
      "startedAt": "2026-12-16T10:41:02-05:00",
      "finishedAt": "2026-12-16T10:41:02-05:00"
    },
    {
      "id": "briefing",
      "status": "done",
      "startedAt": "2026-12-16T10:41:02-05:00",
      "finishedAt": "2026-12-16T10:42:55-05:00"
    },
    {
      "id": "spec",
      "status": "done",
      "startedAt": "2026-12-16T10:42:55-05:00",
      "finishedAt": "2026-12-16T10:47:03-05:00"
    },
    {
      "id": "plan",
      "status": "active",
      "startedAt": "2026-12-16T10:47:03-05:00"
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
    "total": 9,
    "done": 0,
    "inTicket": 9,
    "inSpec": 0,
    "placeholder": 0,
    "deferred": 0,
    "dropped": 0
  },
  "tickets": [
    {
      "id": "01",
      "title": "Повторная цифра как Enter и баги меню; версия 1.1.2",
      "requirements": [
        "R01",
        "R02",
        "R03",
        "R04",
        "R05",
        "R06",
        "G01",
        "G02",
        "G03"
      ],
      "blockedBy": [],
      "wave": 1,
      "zone": [
        "src/tray/",
        "src/theme/",
        "tests/windows.rs",
        "tests/theme.rs",
        "tests/screens.rs",
        "Cargo.toml",
        "Cargo.lock",
        "docs/architecture.md",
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
    "found": 1,
    "fixed": 1,
    "deferred": 0,
    "items": []
  },
  "concerns": [],
  "blind": null,
  "beats": [
    "2026-12-16T10:40:31-05:00",
    "2026-12-16T10:41:01-05:00",
    "2026-12-16T10:41:02-05:00",
    "2026-12-16T10:41:32-05:00",
    "2026-12-16T10:42:54-05:00",
    "2026-12-16T10:42:55-05:00",
    "2026-12-16T10:46:28-05:00",
    "2026-12-16T10:46:54-05:00",
    "2026-12-16T10:47:02-05:00",
    "2026-12-16T10:47:03-05:00",
    "2026-12-16T10:47:04-05:00"
  ],
  "rev": 14,
  "waiting": null,
  "waits": [
    {
      "kind": "briefing",
      "from": "2026-12-16T10:41:32-05:00",
      "to": "2026-12-16T10:42:54-05:00"
    }
  ],
  "log": [
    {
      "t": "2026-12-16T10:40:31-05:00",
      "k": "init"
    },
    {
      "t": "2026-12-16T10:41:02-05:00",
      "k": "stage",
      "id": "manifest",
      "act": "start"
    },
    {
      "t": "2026-12-16T10:41:02-05:00",
      "k": "stage",
      "id": "briefing",
      "act": "start"
    },
    {
      "t": "2026-12-16T10:41:32-05:00",
      "k": "ask",
      "kind": "briefing",
      "note": "взять ли что-то из оставшегося с прошлой сборки"
    },
    {
      "t": "2026-12-16T10:42:54-05:00",
      "k": "answered",
      "kind": "briefing"
    },
    {
      "t": "2026-12-16T10:42:55-05:00",
      "k": "gate",
      "g": "G1",
      "ok": false,
      "open": 9,
      "total": 9
    },
    {
      "t": "2026-12-16T10:42:55-05:00",
      "k": "stage",
      "id": "spec",
      "act": "start"
    },
    {
      "t": "2026-12-16T10:46:28-05:00",
      "k": "tier",
      "v": "T1"
    },
    {
      "t": "2026-12-16T10:46:28-05:00",
      "k": "gate",
      "g": "G1",
      "ok": true,
      "open": 0,
      "total": 9
    },
    {
      "t": "2026-12-16T10:46:54-05:00",
      "k": "tier",
      "v": "T0"
    },
    {
      "t": "2026-12-16T10:47:02-05:00",
      "k": "gate",
      "g": "G2",
      "ok": true,
      "found": 1,
      "fixed": 1,
      "deferred": 0
    },
    {
      "t": "2026-12-16T10:47:03-05:00",
      "k": "stage",
      "id": "plan",
      "act": "start"
    },
    {
      "t": "2026-12-16T10:47:04-05:00",
      "k": "tickets",
      "n": 1
    },
    {
      "t": "2026-12-16T10:47:04-05:00",
      "k": "gate",
      "g": "G3",
      "ok": true,
      "problems": 0
    }
  ],
  "reqList": [
    {
      "id": "R01",
      "text": "«я там нажал 2. И у меня выбрался пункт 2 меню. Если я повторно нажал на 2, он работает как Enter»",
      "status": "in-ticket"
    },
    {
      "id": "R02",
      "text": "«если в пункте меню есть \"Подменю\" открывается \"Подменю\"»",
      "status": "in-ticket"
    },
    {
      "id": "R03",
      "text": "«если это уже пункт в подменю или пункт \"Обычная настройка\", где Энтером включается или выключается галочка»",
      "status": "in-ticket"
    },
    {
      "id": "R04",
      "text": "«При переходе в подменю как бы по умолчанию активное окно. Если я нажимаю 2 раза кнопку соответствующую подменю, оно именно работает в подменю»",
      "status": "in-ticket"
    },
    {
      "id": "R05",
      "text": "«Если я захочу вернуться на шаг назад, я нажму Escape»",
      "status": "in-ticket"
    },
    {
      "id": "R06",
      "text": "«Давай выпустим небольшое обновление»",
      "status": "in-ticket"
    },
    {
      "id": "G01",
      "text": "«Баги, да, можешь исправить» — раскладка колонок меню держит числа в src/tray/menu.rs, MENU_ARROW_COLUMN не используется",
      "status": "in-ticket"
    },
    {
      "id": "G02",
      "text": "«Баги, да, можешь исправить» — в окне меню возможна гонка try_borrow_mut при перестройке",
      "status": "in-ticket"
    },
    {
      "id": "G03",
      "text": "«Баги, да, можешь исправить» — живые тесты меню (tests/windows.rs) нестабильны при занятом рабочем столе",
      "status": "in-ticket"
    }
  ],
  "gates": {
    "G1": {
      "ok": true,
      "at": "2026-12-16T10:46:28-05:00",
      "open": 0,
      "total": 9
    },
    "G2": {
      "ok": true,
      "at": "2026-12-16T10:47:02-05:00",
      "found": 1,
      "fixed": 1,
      "deferred": 0
    },
    "G3": {
      "ok": true,
      "at": "2026-12-16T10:47:04-05:00",
      "problems": 0
    }
  },
  "result": null
}

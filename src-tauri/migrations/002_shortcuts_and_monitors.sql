-- 002_shortcuts_and_monitors.sql: Keyboard shortcuts and monitor placement metadata

CREATE TABLE IF NOT EXISTS shortcut_configs (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    accelerator TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS monitor_history (
    name TEXT PRIMARY KEY,
    friendly_name TEXT NOT NULL,
    last_x INTEGER NOT NULL,
    last_y INTEGER NOT NULL,
    last_width INTEGER NOT NULL,
    last_height INTEGER NOT NULL,
    last_seen_at TEXT NOT NULL
);

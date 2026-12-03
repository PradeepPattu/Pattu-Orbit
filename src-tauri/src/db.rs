use crate::error::{OrbitError, OrbitLogger, OrbitResult};
use crate::models::{
    AppSettings, BrowserState, FileRecord, FloatingWindowState, FullscreenMode, SavedLayout,
    SavedRect, ShortcutConfig, WindowContentKind, Workspace,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

const MIGRATION_001: &str = include_str!("../migrations/001_initial.sql");
const MIGRATION_002: &str = include_str!("../migrations/002_shortcuts_and_monitors.sql");

pub struct OrbitDb {
    conn: Mutex<Connection>,
    db_path: PathBuf,
    data_root: PathBuf,
}

impl OrbitDb {
    pub fn open(data_root: &Path, logger: &OrbitLogger) -> OrbitResult<Self> {
        fs::create_dir_all(data_root)?;
        let db_path = data_root.join("pattu-orbit.db");

        let conn = Self::open_with_recovery(&db_path, logger)?;
        let db = Self {
            conn: Mutex::new(conn),
            db_path,
            data_root: data_root.to_path_buf(),
        };
        db.run_migrations()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn open_with_recovery(db_path: &Path, logger: &OrbitLogger) -> OrbitResult<Connection> {
        let mut needs_backup = false;
        if db_path.exists() {
            match Connection::open(db_path) {
                Ok(test_conn) => {
                    let check: Result<String, _> =
                        test_conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0));
                    match check {
                        Ok(res) if res.eq_ignore_ascii_case("ok") => {
                            Self::configure_pragmas(&test_conn)?;
                            return Ok(test_conn);
                        }
                        _ => {
                            needs_backup = true;
                        }
                    }
                }
                Err(_) => {
                    needs_backup = true;
                }
            }
        }

        if needs_backup {
            let stamp = Utc::now().format("%Y%m%d%H%M%S");
            let backup_path = db_path.with_extension(format!("db.corrupt-{stamp}"));
            let _ = fs::rename(db_path, &backup_path);
            logger.warn(
                "db",
                &format!(
                    "Detected corrupted SQLite database; backed up to {}",
                    backup_path.display()
                ),
            );
        }

        let conn = Connection::open(db_path)?;
        Self::configure_pragmas(&conn)?;
        Ok(conn)
    }

    fn configure_pragmas(conn: &Connection) -> OrbitResult<()> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(())
    }

    fn run_migrations(&self) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )?;

        let migrations: &[(i64, &str, &str)] = &[
            (1, "001_initial", MIGRATION_001),
            (2, "002_shortcuts_and_monitors", MIGRATION_002),
        ];

        for (version, name, sql) in migrations {
            let already: Option<i64> = conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |r| r.get(0),
                )
                .optional()?;
            if already.is_none() {
                conn.execute_batch(sql)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![version, name, Utc::now().to_rfc3339()],
                )?;
            }
        }
        Ok(())
    }

    fn seed_defaults(&self) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let now = Utc::now().to_rfc3339();

        // Seed settings if absent
        let has_settings: Option<i64> = conn
            .query_row("SELECT id FROM app_settings WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        if has_settings.is_none() {
            let defaults = AppSettings::default_with_root(&self.data_root);
            let json = serde_json::to_string(&defaults)
                .map_err(|e| OrbitError::Database(e.to_string()))?;
            conn.execute(
                "INSERT INTO app_settings (id, json_payload, updated_at) VALUES (1, ?1, ?2)",
                params![json, now],
            )?;
        }

        // Seed default workspace if none exists
        let ws_count: i64 = conn.query_row("SELECT COUNT(*) FROM workspaces", [], |r| r.get(0))?;
        if ws_count == 0 {
            conn.execute(
                "INSERT INTO workspaces (id, name, description, is_active, window_group_label, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6)",
                params![
                    Uuid::new_v4().to_string(),
                    "Default Orbit",
                    "Primary floating workspace",
                    Some("Primary"),
                    now,
                    now
                ],
            )?;
        } else {
            let active_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM workspaces WHERE is_active = 1",
                [],
                |r| r.get(0),
            )?;
            if active_count == 0 {
                conn.execute(
                    "UPDATE workspaces SET is_active = 1 WHERE id = (SELECT id FROM workspaces ORDER BY created_at ASC LIMIT 1)",
                    [],
                )?;
            }
        }

        // Seed default keyboard shortcuts
        let default_shortcuts = [
            (
                "sc-toggle-hub",
                "toggle_hub",
                "Show / Hide Main Workspace",
                "Ctrl+Shift+Space",
            ),
            (
                "sc-add-window",
                "add_window",
                "Add New Floating Window",
                "Ctrl+Shift+N",
            ),
            (
                "sc-toggle-pin",
                "toggle_pin_focused",
                "Pin / Unpin Focused Window",
                "Ctrl+Shift+P",
            ),
            (
                "sc-exit-fullscreen",
                "exit_fullscreen",
                "Exit Fullscreen (Active Orbit Window)",
                "Escape",
            ),
        ];

        for (id, action, label, accel) in default_shortcuts {
            conn.execute(
                "INSERT OR IGNORE INTO shortcut_configs (id, action, label, accelerator, enabled, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![id, action, label, accel, now],
            )?;
        }

        Ok(())
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn get_settings(&self) -> OrbitResult<AppSettings> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let payload: Option<String> = conn
            .query_row(
                "SELECT json_payload FROM app_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match payload {
            Some(json) => {
                let parsed: AppSettings = serde_json::from_str(&json)
                    .unwrap_or_else(|_| AppSettings::default_with_root(&self.data_root));
                Ok(parsed)
            }
            None => Ok(AppSettings::default_with_root(&self.data_root)),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> OrbitResult<AppSettings> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let json =
            serde_json::to_string(settings).map_err(|e| OrbitError::Database(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO app_settings (id, json_payload, updated_at) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET json_payload = excluded.json_payload, updated_at = excluded.updated_at",
            params![json, now],
        )?;
        Ok(settings.clone())
    }

    pub fn list_workspaces(&self) -> OrbitResult<Vec<Workspace>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_active, window_group_label, created_at, updated_at
             FROM workspaces ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Workspace {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                is_active: row.get::<_, i64>(3)? != 0,
                window_group_label: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_active_workspace(&self) -> OrbitResult<Workspace> {
        let workspaces = self.list_workspaces()?;
        workspaces
            .iter()
            .find(|w| w.is_active)
            .cloned()
            .or_else(|| workspaces.into_iter().next())
            .ok_or_else(|| OrbitError::NotFound("No workspaces available".into()))
    }

    pub fn create_workspace(
        &self,
        name: &str,
        description: &str,
        group_label: Option<&str>,
    ) -> OrbitResult<Workspace> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OrbitError::Validation(
                "Workspace name cannot be empty".into(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        let ws = Workspace {
            id: Uuid::new_v4().to_string(),
            name: trimmed.to_string(),
            description: description.trim().to_string(),
            is_active: false,
            window_group_label: group_label
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            created_at: now.clone(),
            updated_at: now,
        };
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.execute(
            "INSERT INTO workspaces (id, name, description, is_active, window_group_label, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6)",
            params![
                ws.id,
                ws.name,
                ws.description,
                ws.window_group_label,
                ws.created_at,
                ws.updated_at
            ],
        )?;
        Ok(ws)
    }

    pub fn set_active_workspace(&self, id: &str) -> OrbitResult<Workspace> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM workspaces WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(OrbitError::NotFound(format!("Workspace {id} not found")));
        }

        let tx = conn.transaction()?;
        tx.execute("UPDATE workspaces SET is_active = 0", [])?;
        tx.execute(
            "UPDATE workspaces SET is_active = 1, updated_at = ?2 WHERE id = ?1",
            params![id, Utc::now().to_rfc3339()],
        )?;
        tx.commit()?;
        drop(conn);
        self.list_workspaces()?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or_else(|| OrbitError::NotFound(format!("Workspace {id} not found")))
    }

    pub fn rename_workspace(
        &self,
        id: &str,
        name: &str,
        group_label: Option<&str>,
    ) -> OrbitResult<Workspace> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OrbitError::Validation(
                "Workspace name cannot be empty".into(),
            ));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let changed = conn.execute(
            "UPDATE workspaces SET name = ?2, window_group_label = ?3, updated_at = ?4 WHERE id = ?1",
            params![
                id,
                trimmed,
                group_label.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                Utc::now().to_rfc3339()
            ],
        )?;
        if changed == 0 {
            return Err(OrbitError::NotFound(format!("Workspace {id} not found")));
        }
        drop(conn);
        self.list_workspaces()?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or_else(|| OrbitError::NotFound(format!("Workspace {id} not found")))
    }

    pub fn delete_workspace(&self, id: &str) -> OrbitResult<()> {
        let workspaces = self.list_workspaces()?;
        if workspaces.len() <= 1 {
            return Err(OrbitError::Validation(
                "Cannot delete the last remaining workspace".into(),
            ));
        }
        let was_active = workspaces.iter().any(|w| w.id == id && w.is_active);
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let deleted = conn.execute("DELETE FROM workspaces WHERE id = ?1", params![id])?;
        if deleted == 0 {
            return Err(OrbitError::NotFound(format!("Workspace {id} not found")));
        }
        drop(conn);
        if was_active {
            if let Some(first) = self.list_workspaces()?.first() {
                let _ = self.set_active_workspace(&first.id);
            }
        }
        Ok(())
    }

    pub fn upsert_window(&self, win: &FloatingWindowState) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let pre_rect_json = win
            .pre_fullscreen_rect
            .as_ref()
            .and_then(|r| serde_json::to_string(r).ok());
        let yt_embed = win
            .browser
            .as_ref()
            .map(|b| b.youtube_embed_mode)
            .unwrap_or(false);
        conn.execute(
            "INSERT INTO floating_windows (
                id, workspace_id, title, kind, x, y, width, height, pinned, opacity,
                fullscreen_mode, pre_fullscreen_rect_json, minimized, locked, monitor_name,
                url, file_path, managed_record_id, text_content, youtube_embed_mode, created_at, updated_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19, ?20, ?21, ?22
             )
             ON CONFLICT(id) DO UPDATE SET
                workspace_id = excluded.workspace_id,
                title = excluded.title,
                kind = excluded.kind,
                x = excluded.x,
                y = excluded.y,
                width = excluded.width,
                height = excluded.height,
                pinned = excluded.pinned,
                opacity = excluded.opacity,
                fullscreen_mode = excluded.fullscreen_mode,
                pre_fullscreen_rect_json = excluded.pre_fullscreen_rect_json,
                minimized = excluded.minimized,
                locked = excluded.locked,
                monitor_name = excluded.monitor_name,
                url = excluded.url,
                file_path = excluded.file_path,
                managed_record_id = excluded.managed_record_id,
                text_content = excluded.text_content,
                youtube_embed_mode = excluded.youtube_embed_mode,
                updated_at = excluded.updated_at",
            params![
                win.id,
                win.workspace_id,
                win.title,
                win.kind.as_str(),
                win.x,
                win.y,
                win.width as i64,
                win.height as i64,
                win.pinned as i64,
                win.opacity,
                win.fullscreen_mode.as_str(),
                pre_rect_json,
                win.minimized as i64,
                win.locked as i64,
                win.monitor_name,
                win.url,
                win.file_path,
                win.managed_record_id,
                win.text_content,
                yt_embed as i64,
                win.created_at,
                win.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_window(&self, id: &str) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.execute("DELETE FROM floating_windows WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_windows(
        &self,
        workspace_id: Option<&str>,
    ) -> OrbitResult<Vec<FloatingWindowState>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let mut results = Vec::new();
        let query = if workspace_id.is_some() {
            "SELECT id, workspace_id, title, kind, x, y, width, height, pinned, opacity,
                    fullscreen_mode, pre_fullscreen_rect_json, minimized, locked, monitor_name,
                    url, file_path, managed_record_id, text_content, youtube_embed_mode, created_at, updated_at
             FROM floating_windows WHERE workspace_id = ?1 ORDER BY created_at ASC"
        } else {
            "SELECT id, workspace_id, title, kind, x, y, width, height, pinned, opacity,
                    fullscreen_mode, pre_fullscreen_rect_json, minimized, locked, monitor_name,
                    url, file_path, managed_record_id, text_content, youtube_embed_mode, created_at, updated_at
             FROM floating_windows ORDER BY created_at ASC"
        };

        let mut stmt = conn.prepare(query)?;
        let row_mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<FloatingWindowState> {
            let kind_str: String = row.get(3)?;
            let kind = WindowContentKind::from_db(&kind_str);
            let fs_str: String = row.get(10)?;
            let pre_rect_json: Option<String> = row.get(11)?;
            let pre_fullscreen_rect: Option<SavedRect> =
                pre_rect_json.and_then(|j| serde_json::from_str(&j).ok());
            let url: Option<String> = row.get(15)?;
            let yt_embed: bool = row.get::<_, i64>(19)? != 0;
            let title: String = row.get(2)?;

            let browser = if kind == WindowContentKind::Browser {
                let u = url.clone().unwrap_or_default();
                let is_yt = crate::browser::is_youtube_url(&u);
                Some(BrowserState {
                    url: u,
                    title: title.clone(),
                    loading: false,
                    can_go_back: false,
                    can_go_forward: false,
                    is_youtube: is_yt,
                    youtube_embed_mode: yt_embed,
                    error_message: None,
                    suspended: false,
                })
            } else {
                None
            };

            Ok(FloatingWindowState {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                title,
                kind,
                x: row.get(4)?,
                y: row.get(5)?,
                width: row.get::<_, i64>(6)?.max(240) as u32,
                height: row.get::<_, i64>(7)?.max(180) as u32,
                pinned: row.get::<_, i64>(8)? != 0,
                opacity: row.get::<_, f64>(9)?.clamp(0.35, 1.0),
                fullscreen_mode: FullscreenMode::from_db(&fs_str),
                pre_fullscreen_rect,
                minimized: row.get::<_, i64>(12)? != 0,
                locked: row.get::<_, i64>(13)? != 0,
                monitor_name: row.get(14)?,
                url,
                file_path: row.get(16)?,
                managed_record_id: row.get(17)?,
                text_content: row.get(18)?,
                browser,
                created_at: row.get(20)?,
                updated_at: row.get(21)?,
            })
        };

        if let Some(ws) = workspace_id {
            for item in stmt.query_map(params![ws], row_mapper)? {
                results.push(item?);
            }
        } else {
            for item in stmt.query_map([], row_mapper)? {
                results.push(item?);
            }
        }
        Ok(results)
    }

    pub fn save_layout(
        &self,
        workspace_id: &str,
        name: &str,
        windows: &[FloatingWindowState],
    ) -> OrbitResult<SavedLayout> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OrbitError::Validation("Layout name cannot be empty".into()));
        }
        let snapshot_json =
            serde_json::to_string(windows).map_err(|e| OrbitError::Database(e.to_string()))?;
        let layout = SavedLayout {
            id: Uuid::new_v4().to_string(),
            workspace_id: workspace_id.to_string(),
            name: trimmed.to_string(),
            snapshot_json,
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.execute(
            "INSERT INTO saved_layouts (id, workspace_id, name, snapshot_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                layout.id,
                layout.workspace_id,
                layout.name,
                layout.snapshot_json,
                layout.created_at
            ],
        )?;
        Ok(layout)
    }

    pub fn list_layouts(&self, workspace_id: Option<&str>) -> OrbitResult<Vec<SavedLayout>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let mut layouts = Vec::new();
        if let Some(ws) = workspace_id {
            let mut stmt = conn.prepare(
                "SELECT id, workspace_id, name, snapshot_json, created_at
                 FROM saved_layouts WHERE workspace_id = ?1 ORDER BY created_at DESC",
            )?;
            for item in stmt.query_map(params![ws], |r| {
                Ok(SavedLayout {
                    id: r.get(0)?,
                    workspace_id: r.get(1)?,
                    name: r.get(2)?,
                    snapshot_json: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })? {
                layouts.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, workspace_id, name, snapshot_json, created_at
                 FROM saved_layouts ORDER BY created_at DESC",
            )?;
            for item in stmt.query_map([], |r| {
                Ok(SavedLayout {
                    id: r.get(0)?,
                    workspace_id: r.get(1)?,
                    name: r.get(2)?,
                    snapshot_json: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })? {
                layouts.push(item?);
            }
        }
        Ok(layouts)
    }

    pub fn get_layout(&self, id: &str) -> OrbitResult<SavedLayout> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.query_row(
            "SELECT id, workspace_id, name, snapshot_json, created_at FROM saved_layouts WHERE id = ?1",
            params![id],
            |r| {
                Ok(SavedLayout {
                    id: r.get(0)?,
                    workspace_id: r.get(1)?,
                    name: r.get(2)?,
                    snapshot_json: r.get(3)?,
                    created_at: r.get(4)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| OrbitError::NotFound(format!("Layout {id} not found")))
    }

    pub fn delete_layout(&self, id: &str) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.execute("DELETE FROM saved_layouts WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn insert_file_record(&self, rec: &FileRecord) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        conn.execute(
            "INSERT INTO file_records (id, mode, original_path, stored_path, display_name, is_dir, size_bytes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rec.id,
                rec.mode,
                rec.original_path,
                rec.stored_path,
                rec.display_name,
                rec.is_dir as i64,
                rec.size_bytes as i64,
                rec.created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_file_records(&self) -> OrbitResult<Vec<FileRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, mode, original_path, stored_path, display_name, is_dir, size_bytes, created_at
             FROM file_records ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(FileRecord {
                id: r.get(0)?,
                mode: r.get(1)?,
                original_path: r.get(2)?,
                stored_path: r.get(3)?,
                display_name: r.get(4)?,
                is_dir: r.get::<_, i64>(5)? != 0,
                size_bytes: r.get::<_, i64>(6)?.max(0) as u64,
                created_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_shortcuts(&self) -> OrbitResult<Vec<ShortcutConfig>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, action, label, accelerator, enabled FROM shortcut_configs ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ShortcutConfig {
                id: r.get(0)?,
                action: r.get(1)?,
                label: r.get(2)?,
                accelerator: r.get(3)?,
                enabled: r.get::<_, i64>(4)? != 0,
                conflict: None,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn update_shortcut(&self, id: &str, accelerator: &str, enabled: bool) -> OrbitResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| OrbitError::Database("DB mutex poisoned".into()))?;
        let changed = conn.execute(
            "UPDATE shortcut_configs SET accelerator = ?2, enabled = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, accelerator.trim(), enabled as i64, Utc::now().to_rfc3339()],
        )?;
        if changed == 0 {
            return Err(OrbitError::NotFound(format!("Shortcut {id} not found")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pattu-orbit-db-test-{tag}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migrations_and_defaults_persist_across_reopen() {
        let root = temp_root("persist");
        let logger = OrbitLogger::new(&root.join("logs"));
        {
            let db = OrbitDb::open(&root, &logger).unwrap();
            let workspaces = db.list_workspaces().unwrap();
            assert_eq!(workspaces.len(), 1);
            assert!(workspaces[0].is_active);
            let mut settings = db.get_settings().unwrap();
            settings.performance_mode = true;
            settings.default_opacity = 0.82;
            db.save_settings(&settings).unwrap();

            let ws2 = db
                .create_workspace("Work", "Coding orbit", Some("Dev"))
                .unwrap();
            db.set_active_workspace(&ws2.id).unwrap();

            let win = FloatingWindowState {
                id: "win-1".into(),
                workspace_id: ws2.id.clone(),
                title: "YouTube".into(),
                kind: WindowContentKind::Browser,
                x: 100,
                y: 120,
                width: 640,
                height: 480,
                pinned: true,
                opacity: 0.9,
                fullscreen_mode: FullscreenMode::None,
                pre_fullscreen_rect: None,
                minimized: false,
                locked: false,
                monitor_name: Some("DISPLAY1".into()),
                url: Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".into()),
                file_path: None,
                managed_record_id: None,
                text_content: None,
                browser: None,
                created_at: Utc::now().to_rfc3339(),
                updated_at: Utc::now().to_rfc3339(),
            };
            db.upsert_window(&win).unwrap();
        }

        // Reopen DB and verify everything survived
        let db2 = OrbitDb::open(&root, &logger).unwrap();
        let settings2 = db2.get_settings().unwrap();
        assert!(settings2.performance_mode);
        assert!((settings2.default_opacity - 0.82).abs() < 1e-6);

        let active = db2.get_active_workspace().unwrap();
        assert_eq!(active.name, "Work");
        let windows = db2.list_windows(Some(&active.id)).unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].id, "win-1");
        assert!(windows[0].pinned);
        assert!(windows[0].browser.as_ref().unwrap().is_youtube);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupted_database_recovers_with_backup() {
        let root = temp_root("corrupt");
        let logger = OrbitLogger::new(&root.join("logs"));
        let db_file = root.join("pattu-orbit.db");
        fs::write(&db_file, b"NOT A SQLITE FILE CORRUPT DATA 123456").unwrap();

        let db = OrbitDb::open(&root, &logger).unwrap();
        let workspaces = db.list_workspaces().unwrap();
        assert_eq!(workspaces.len(), 1);

        let backups: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("corrupt-"))
            .collect();
        assert_eq!(backups.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn saved_layout_and_file_records_roundtrip() {
        let root = temp_root("layouts");
        let logger = OrbitLogger::new(&root.join("logs"));
        let db = OrbitDb::open(&root, &logger).unwrap();
        let ws = db.get_active_workspace().unwrap();

        let rec = FileRecord {
            id: "rec-1".into(),
            mode: "copy".into(),
            original_path: "C:\\Users\\Demo\\doc.pdf".into(),
            stored_path: root
                .join("ManagedStorage\\rec-1\\doc.pdf")
                .to_string_lossy()
                .into(),
            display_name: "doc.pdf".into(),
            is_dir: false,
            size_bytes: 2048,
            created_at: Utc::now().to_rfc3339(),
        };
        db.insert_file_record(&rec).unwrap();
        assert_eq!(db.list_file_records().unwrap().len(), 1);

        let layout = db.save_layout(&ws.id, "Focus Grid", &[]).unwrap();
        assert_eq!(db.get_layout(&layout.id).unwrap().name, "Focus Grid");
        db.delete_layout(&layout.id).unwrap();
        assert!(db.list_layouts(Some(&ws.id)).unwrap().is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn window_states_and_workspaces_isolate_and_cleanup() {
        let root = temp_root("win-isolation");
        let logger = OrbitLogger::new(&root.join("logs"));
        let db = OrbitDb::open(&root, &logger).unwrap();
        let ws1 = db.get_active_workspace().unwrap();
        let ws2 = db.create_workspace("Study", "", Some("School")).unwrap();

        let w1 = FloatingWindowState {
            id: "w-1".into(),
            workspace_id: ws1.id.clone(),
            title: "Docs".into(),
            kind: WindowContentKind::FileViewer,
            x: 20,
            y: 40,
            width: 500,
            height: 400,
            pinned: true,
            opacity: 0.85,
            fullscreen_mode: FullscreenMode::Content,
            pre_fullscreen_rect: Some(SavedRect {
                x: 20,
                y: 40,
                width: 500,
                height: 400,
            }),
            minimized: false,
            locked: true,
            monitor_name: Some("\\\\.\\DISPLAY1".into()),
            url: None,
            file_path: Some("C:\\Users\\Demo\\notes.pdf".into()),
            managed_record_id: None,
            text_content: None,
            browser: None,
            created_at: Utc::now().to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        };
        let mut w2 = w1.clone();
        w2.id = "w-2".into();
        w2.workspace_id = ws2.id.clone();
        w2.fullscreen_mode = FullscreenMode::Window;

        db.upsert_window(&w1).unwrap();
        db.upsert_window(&w2).unwrap();

        assert_eq!(db.list_windows(Some(&ws1.id)).unwrap().len(), 1);
        assert_eq!(db.list_windows(Some(&ws2.id)).unwrap().len(), 1);

        // Closing one window leaves others intact
        db.delete_window("w-1").unwrap();
        assert!(db.list_windows(Some(&ws1.id)).unwrap().is_empty());
        assert_eq!(db.list_windows(Some(&ws2.id)).unwrap().len(), 1);

        // Deleting workspace cascades cleanly
        db.delete_workspace(&ws2.id).unwrap();
        assert!(db.list_windows(Some(&ws2.id)).unwrap().is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}

import React, { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArrowLeft,
  FolderOpen,
  Keyboard,
  RefreshCw,
  Save,
  ShieldCheck,
} from "lucide-react";
import type {
  AppSettings,
  MonitorInfo,
  ShortcutConfig,
  SystemStats,
  Workspace,
} from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { BrandFooter } from "./BrandFooter";

interface SettingsViewProps {
  settings: AppSettings;
  shortcuts: ShortcutConfig[];
  monitors: MonitorInfo[];
  workspaces: Workspace[];
  stats: SystemStats | null;
  onBack: () => void;
  onRefresh: () => void;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  settings,
  shortcuts,
  monitors,
  workspaces,
  stats,
  onBack,
  onRefresh,
}) => {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [shortcutDrafts, setShortcutDrafts] = useState<Record<string, string>>({});
  const [logs, setLogs] = useState<string[]>([]);
  const [savedBanner, setSavedBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  useEffect(() => {
    const map: Record<string, string> = {};
    for (const s of shortcuts) {
      map[s.id] = s.accelerator;
    }
    setShortcutDrafts(map);
  }, [shortcuts]);

  const loadLogs = async () => {
    const tail = await orbitApi.getLogsTail(40);
    setLogs(tail);
  };

  useEffect(() => {
    void loadLogs();
  }, []);

  const handleSave = async () => {
    setError(null);
    setSavedBanner(null);
    try {
      await orbitApi.updateSettings(draft);
      setSavedBanner("Settings saved locally.");
      onRefresh();
      setTimeout(() => setSavedBanner(null), 2000);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleUpdateShortcut = async (sc: ShortcutConfig, enabled: boolean) => {
    setError(null);
    try {
      const accel = shortcutDrafts[sc.id] ?? sc.accelerator;
      await orbitApi.updateShortcut(sc.id, accel, enabled);
      onRefresh();
    } catch (err) {
      setError(String(err));
    }
  };

  const pickStorageFolder = async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Select Pattu-Orbit Managed File Storage Folder",
    });
    if (typeof selected === "string" && selected) {
      setDraft({ ...draft, managed_storage_dir: selected });
    }
  };

  return (
    <div className="orbit-shell">
      <div className="orbit-header orbit-hub-header">
        <div className="orbit-row">
          <button type="button" className="orbit-btn" onClick={onBack}>
            <ArrowLeft size={14} /> Back to Workspace
          </button>
          <div>
            <div className="orbit-title">Settings — Pattu-Orbit</div>
            <div className="orbit-tagline">
              Pattu orbit: Everything floating, everything yours.
            </div>
          </div>
        </div>
        <button
          type="button"
          className="orbit-btn orbit-btn-primary"
          onClick={() => void handleSave()}
        >
          <Save size={14} /> Save Preferences
        </button>
      </div>

      <div className="orbit-scroll" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        {savedBanner && (
          <div className="orbit-card" style={{ borderColor: "var(--success)", color: "var(--success)" }}>
            {savedBanner}
          </div>
        )}
        {error && (
          <div className="orbit-card" style={{ borderColor: "var(--danger)", color: "var(--danger)" }}>
            {error}
          </div>
        )}

        <div className="orbit-grid-2">
          {/* 1. Appearance & 2. Transparency & 3. Performance Mode */}
          <div className="orbit-card">
            <strong>1–3. Appearance, Transparency &amp; Performance</strong>
            <label className="orbit-row-between">
              <span>Theme Surface</span>
              <select
                className="orbit-select"
                style={{ width: 170 }}
                value={draft.theme}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    theme: e.target.value as AppSettings["theme"],
                  })
                }
              >
                <option value="glass_dark">Translucent Glass (Dark)</option>
                <option value="glass_light">Translucent Glass (Light)</option>
                <option value="opaque_dark">Opaque Fallback (Dark)</option>
              </select>
            </label>

            <label className="orbit-row-between">
              <span>Default Transparency ({Math.round(draft.default_opacity * 100)}%)</span>
              <input
                type="range"
                min={35}
                max={100}
                value={Math.round(draft.default_opacity * 100)}
                onChange={(e) =>
                  setDraft({ ...draft, default_opacity: Number(e.target.value) / 100 })
                }
              />
            </label>

            <label className="orbit-row-between">
              <span>Opaque / Performance Mode (Disables Blur)</span>
              <input
                type="checkbox"
                checked={draft.performance_mode}
                onChange={(e) =>
                  setDraft({ ...draft, performance_mode: e.target.checked })
                }
              />
            </label>
          </div>

          {/* 4. Startup & 5. System Tray */}
          <div className="orbit-card">
            <strong>4–5. Startup &amp; System Tray Behaviour</strong>
            <label className="orbit-row-between">
              <span>Launch Pattu-Orbit on Windows Sign-in</span>
              <input
                type="checkbox"
                checked={draft.launch_at_startup}
                onChange={(e) =>
                  setDraft({ ...draft, launch_at_startup: e.target.checked })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Hide Main Workspace to Tray on Close</span>
              <input
                type="checkbox"
                checked={draft.close_hub_to_tray}
                onChange={(e) =>
                  setDraft({ ...draft, close_hub_to_tray: e.target.checked })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Minimize Hub to System Tray</span>
              <input
                type="checkbox"
                checked={draft.minimize_to_tray}
                onChange={(e) =>
                  setDraft({ ...draft, minimize_to_tray: e.target.checked })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Restore Last Active Workspace on Launch</span>
              <input
                type="checkbox"
                checked={draft.restore_last_workspace}
                onChange={(e) =>
                  setDraft({ ...draft, restore_last_workspace: e.target.checked })
                }
              />
            </label>
          </div>

          {/* 6. Keyboard Shortcuts */}
          <div className="orbit-card" style={{ gridColumn: "1 / -1" }}>
            <div className="orbit-row-between">
              <strong>
                <Keyboard size={14} style={{ verticalAlign: "middle" }} /> 6. Keyboard Shortcuts &amp; Conflict Detection
              </strong>
              <label className="orbit-row">
                <span>Enable Shortcuts</span>
                <input
                  type="checkbox"
                  checked={draft.shortcuts_enabled}
                  onChange={(e) =>
                    setDraft({ ...draft, shortcuts_enabled: e.target.checked })
                  }
                />
              </label>
            </div>
            {shortcuts.map((sc) => (
              <div
                key={sc.id}
                className="orbit-row-between"
                style={{
                  gap: 8,
                  padding: "6px 0",
                  borderBottom: "1px solid var(--border-subtle)",
                  flexWrap: "wrap",
                }}
              >
                <div style={{ minWidth: 210 }}>
                  <div style={{ fontWeight: 500 }}>{sc.label}</div>
                  {sc.conflict && (
                    <div style={{ color: "var(--warning)", fontSize: 11 }}>
                      <AlertTriangle size={11} /> {sc.conflict}
                    </div>
                  )}
                </div>
                <div className="orbit-row">
                  <input
                    className="orbit-input"
                    style={{ width: 170 }}
                    value={shortcutDrafts[sc.id] ?? sc.accelerator}
                    onChange={(e) =>
                      setShortcutDrafts({ ...shortcutDrafts, [sc.id]: e.target.value })
                    }
                  />
                  <input
                    type="checkbox"
                    checked={sc.enabled}
                    onChange={(e) => void handleUpdateShortcut(sc, e.target.checked)}
                    title="Enable or disable this shortcut"
                  />
                  <button
                    type="button"
                    className="orbit-btn"
                    onClick={() => void handleUpdateShortcut(sc, sc.enabled)}
                  >
                    Apply
                  </button>
                </div>
              </div>
            ))}
          </div>

          {/* 7. Window Defaults & 12. Multi-Monitor */}
          <div className="orbit-card">
            <strong>7 &amp; 12. Window Defaults &amp; Multi-Monitor</strong>
            <label className="orbit-row-between">
              <span>Pin New Floating Windows Always-on-Top</span>
              <input
                type="checkbox"
                checked={draft.default_pin_new_windows}
                onChange={(e) =>
                  setDraft({ ...draft, default_pin_new_windows: e.target.checked })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Default Width (px)</span>
              <input
                type="number"
                className="orbit-input"
                style={{ width: 100 }}
                min={320}
                max={3840}
                value={draft.default_window_width}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    default_window_width: Number(e.target.value) || 620,
                  })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Default Height (px)</span>
              <input
                type="number"
                className="orbit-input"
                style={{ width: 100 }}
                min={220}
                max={2160}
                value={draft.default_window_height}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    default_window_height: Number(e.target.value) || 440,
                  })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Preferred Monitor</span>
              <select
                className="orbit-select"
                style={{ width: 185 }}
                value={draft.preferred_monitor ?? ""}
                onChange={(e) =>
                  setDraft({ ...draft, preferred_monitor: e.target.value || null })
                }
              >
                <option value="">Auto (Primary / Active)</option>
                {monitors.map((m) => (
                  <option key={m.name} value={m.name}>
                    {m.friendly_name}
                  </option>
                ))}
              </select>
            </label>
          </div>

          {/* 8. Drag & Drop + 9. File Storage + 10. Browser Settings */}
          <div className="orbit-card">
            <strong>8–10. Drag-and-Drop, Storage &amp; Browser</strong>
            <label className="orbit-row-between">
              <span>Default File Drop Mode</span>
              <select
                className="orbit-select"
                style={{ width: 170 }}
                value={draft.default_drop_mode}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    default_drop_mode: e.target.value as AppSettings["default_drop_mode"],
                  })
                }
              >
                <option value="ask">Ask Every Time</option>
                <option value="shortcut">Shortcut Mode (Reference Only)</option>
                <option value="copy">Copy Mode (Managed Storage)</option>
              </select>
            </label>
            <div>
              <div style={{ marginBottom: 4 }}>Managed Storage Location</div>
              <div className="orbit-row">
                <input
                  className="orbit-input"
                  value={draft.managed_storage_dir}
                  onChange={(e) =>
                    setDraft({ ...draft, managed_storage_dir: e.target.value })
                  }
                />
                <button type="button" className="orbit-btn" onClick={pickStorageFolder}>
                  <FolderOpen size={13} />
                </button>
              </div>
            </div>
            <label className="orbit-row-between">
              <span>Prefer YouTube Embed Player by Default</span>
              <input
                type="checkbox"
                checked={draft.youtube_prefer_embed}
                onChange={(e) =>
                  setDraft({ ...draft, youtube_prefer_embed: e.target.checked })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Suspend Inactive / Minimized WebView2 Views</span>
              <input
                type="checkbox"
                checked={draft.suspend_inactive_webviews}
                onChange={(e) =>
                  setDraft({ ...draft, suspend_inactive_webviews: e.target.checked })
                }
              />
            </label>
          </div>

          {/* 11. Workspace Management Summary & 13. Resource Warnings */}
          <div className="orbit-card">
            <strong>11 &amp; 13. Workspaces &amp; Resource Warnings</strong>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              Configured Workspaces: {workspaces.length} • Active Windows:{" "}
              {stats?.active_window_count ?? 0} • Process RAM:{" "}
              {stats?.process_memory_mb ?? 0} MB
            </div>
            <label className="orbit-row-between">
              <span>CPU Warning Threshold (%)</span>
              <input
                type="number"
                className="orbit-input"
                style={{ width: 95 }}
                min={20}
                max={100}
                value={draft.cpu_warning_threshold}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    cpu_warning_threshold: Number(e.target.value) || 80,
                  })
                }
              />
            </label>
            <label className="orbit-row-between">
              <span>Memory Warning Threshold (MB)</span>
              <input
                type="number"
                className="orbit-input"
                style={{ width: 95 }}
                min={256}
                max={16384}
                value={draft.ram_warning_mb}
                onChange={(e) =>
                  setDraft({ ...draft, ram_warning_mb: Number(e.target.value) || 1536 })
                }
              />
            </label>
          </div>

          {/* 14. About Pattu-Orbit & Local Diagnostics */}
          <div className="orbit-card">
            <div className="orbit-row-between">
              <strong>14. About Pattu-Orbit &amp; Local Logs</strong>
              <span className="orbit-badge">
                <ShieldCheck size={12} /> Local-First
              </span>
            </div>
            <div style={{ lineHeight: 1.5 }}>
              <div>
                <strong>Pattu-Orbit v1.0.0</strong>
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                Pattu orbit: Everything floating, everything yours.
              </div>
              <div style={{ color: "var(--accent)", marginTop: 4 }}>
                Created by Pattu
              </div>
            </div>
            <div className="orbit-row">
              <button type="button" className="orbit-btn" onClick={() => void loadLogs()}>
                <RefreshCw size={13} /> Refresh Logs
              </button>
              <button
                type="button"
                className="orbit-btn"
                onClick={() => void orbitApi.openLogsFolder()}
              >
                <FolderOpen size={13} /> Open Logs Folder
              </button>
            </div>
            <pre
              className="orbit-selectable"
              style={{
                margin: 0,
                padding: 8,
                maxHeight: 110,
                overflow: "auto",
                fontSize: 10.5,
                background: "rgba(2,6,23,0.45)",
                borderRadius: "var(--radius-sm)",
              }}
            >
              {logs.length > 0 ? logs.join("\n") : "No log entries yet."}
            </pre>
          </div>
        </div>
      </div>

      <BrandFooter leftText="Settings • Local SQLite Persistence" />
    </div>
  );
};

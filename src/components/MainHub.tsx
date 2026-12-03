import React, { useState } from "react";
import {
  AlertTriangle,
  Copy,
  Edit3,
  EyeOff,
  FolderOpen,
  Globe,
  LayoutGrid,
  Monitor,
  Pin,
  PinOff,
  Plus,
  RotateCcw,
  Save,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import type {
  AppSettings,
  FileRecord,
  FloatingWindowState,
  MonitorInfo,
  SavedLayout,
  SystemStats,
  Workspace,
} from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { extractUrlFromDropData, validateAndParseUrl } from "../utils/url";
import { BrandFooter } from "./BrandFooter";
import { ConfirmDialog } from "./ConfirmDialog";

interface MainHubProps {
  settings: AppSettings;
  workspaces: Workspace[];
  windows: FloatingWindowState[];
  monitors: MonitorInfo[];
  layouts: SavedLayout[];
  fileRecords: FileRecord[];
  stats: SystemStats | null;
  onOpenAddWindow: () => void;
  onOpenSettings: () => void;
  onRequestDropMode: (paths: string[]) => void;
  onRefresh: () => void;
}

export const MainHub: React.FC<MainHubProps> = ({
  settings,
  workspaces,
  windows,
  monitors,
  layouts,
  fileRecords,
  stats,
  onOpenAddWindow,
  onOpenSettings,
  onRequestDropMode,
  onRefresh,
}) => {
  const activeWorkspace = workspaces.find((w) => w.is_active) ?? workspaces[0] ?? null;
  const [selectedMonitor, setSelectedMonitor] = useState<string>(
    monitors.find((m) => m.is_primary)?.name ?? monitors[0]?.name ?? ""
  );
  const [quickUrl, setQuickUrl] = useState("");
  const [dragging, setDragging] = useState(false);

  const [newWsName, setNewWsName] = useState("");
  const [newWsGroup, setNewWsGroup] = useState("");
  const [editingWsId, setEditingWsId] = useState<string | null>(null);
  const [editingWsName, setEditingWsName] = useState("");
  const [deleteWsTarget, setDeleteWsTarget] = useState<Workspace | null>(null);
  const [layoutName, setLayoutName] = useState("");
  const [errorBanner, setErrorBanner] = useState<string | null>(null);

  const activeLayouts = layouts.filter(
    (l) => !activeWorkspace || l.workspace_id === activeWorkspace.id
  );

  const handleQuickLaunch = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = quickUrl.trim();
    if (!trimmed) return;
    setErrorBanner(null);
    const parsed = validateAndParseUrl(trimmed);
    if (parsed.valid && parsed.normalizedUrl) {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "browser",
        url: parsed.normalizedUrl,
        monitor_name: selectedMonitor || undefined,
      });
    } else {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "text_note",
        title: trimmed.split(/\r?\n/)[0].slice(0, 32) || "Quick Note",
        text_content: trimmed,
        monitor_name: selectedMonitor || undefined,
      });
    }
    setQuickUrl("");
    onRefresh();
  };

  const handleHubHtmlDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragging(false);
    setErrorBanner(null);

    const orbitPath = e.dataTransfer.getData("application/x-pattu-orbit-path");
    if (orbitPath) {
      if (settings.default_drop_mode === "ask") {
        onRequestDropMode([orbitPath]);
      } else {
        await orbitApi.ingestDroppedPaths(
          [orbitPath],
          settings.default_drop_mode,
          null
        );
        onRefresh();
      }
      return;
    }

    const url = extractUrlFromDropData(
      e.dataTransfer.getData("text/uri-list"),
      e.dataTransfer.getData("text/plain")
    );
    if (url) {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "browser",
        url,
        monitor_name: selectedMonitor || undefined,
      });
      onRefresh();
      return;
    }

    const text = e.dataTransfer.getData("text/plain");
    if (text && text.trim()) {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "text_note",
        title: text.trim().split(/\r?\n/)[0].slice(0, 32) || "Dropped Text",
        text_content: text.trim(),
        monitor_name: selectedMonitor || undefined,
      });
      onRefresh();
      return;
    }

    setErrorBanner(
      "Source application did not expose a supported path, URL, or text payload."
    );
  };

  return (
    <div className="orbit-shell">
      {/* Header */}
      <div className="orbit-header orbit-hub-header">
        <div className="orbit-brand">
          <div className="orbit-logo-dot">O</div>
          <div>
            <div className="orbit-title">Pattu-Orbit</div>
            <div className="orbit-tagline">
              Pattu orbit: Everything floating, everything yours.
            </div>
          </div>
        </div>

        <div className="orbit-row" style={{ flexWrap: "wrap" }}>
          <button
            type="button"
            className="orbit-btn orbit-btn-primary"
            onClick={onOpenAddWindow}
          >
            <Plus size={14} /> Add Window (+)
          </button>
          <button type="button" className="orbit-btn" onClick={onOpenSettings}>
            <Settings size={14} /> Settings
          </button>
          <button
            type="button"
            className="orbit-btn"
            onClick={() => void orbitApi.hideMainHub()}
            title="Hide workspace hub to Windows System Tray"
          >
            <EyeOff size={14} /> Hide to Tray
          </button>
        </div>
      </div>

      {/* Resource Telemetry & Warning Strip */}
      <div
        className="orbit-row-between"
        style={{
          padding: "6px 16px",
          borderBottom: "1px solid var(--border-subtle)",
          background: "var(--bg-card)",
          fontSize: 11.5,
          flexWrap: "wrap",
        }}
      >
        <div className="orbit-row" style={{ gap: 14, flexWrap: "wrap" }}>
          <span>
            Workspace: <strong>{activeWorkspace?.name ?? "Default"}</strong>
          </span>
          <span>Floating Windows: {windows.length}</span>
          <span>
            WebView2 Active: {stats?.active_webview_count ?? 0} (Suspended:{" "}
            {stats?.suspended_webview_count ?? 0})
          </span>
          <span>
            CPU: {(stats?.process_cpu_percent ?? 0).toFixed(1)}% • RAM:{" "}
            {stats?.process_memory_mb ?? 0} MB
          </span>
          {settings.performance_mode && (
            <span className="orbit-badge">Performance Mode</span>
          )}
        </div>

        {stats?.high_resource_warning && (
          <span className="orbit-badge orbit-badge-warn">
            <AlertTriangle size={12} /> {stats.high_resource_warning}
          </span>
        )}
      </div>

      <div className="orbit-scroll" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        {errorBanner && (
          <div
            className="orbit-card"
            style={{ borderColor: "var(--warning)", color: "var(--warning)" }}
          >
            {errorBanner}
          </div>
        )}

        {/* Quick Drop / URL Launch Bar */}
        <div
          className={`orbit-drop-target ${dragging ? "dragging" : ""}`}
          style={{ padding: 12, textAlign: "left" }}
          onDragOver={(e) => {
            e.preventDefault();
            setDragging(true);
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={handleHubHtmlDrop}
        >
          <form onSubmit={handleQuickLaunch} className="orbit-row" style={{ flexWrap: "wrap" }}>
            <input
              className="orbit-input"
              style={{ flex: 1, minWidth: 240 }}
              value={quickUrl}
              onChange={(e) => setQuickUrl(e.target.value)}
              placeholder="Drop files, folders, YouTube links, or paste any URL/text here to float..."
            />
            <button type="submit" className="orbit-btn orbit-btn-primary">
              <Globe size={13} /> Float Now
            </button>
          </form>
        </div>

        <div className="orbit-grid-2">
          {/* Active Floating Window Manager */}
          <div className="orbit-card">
            <div className="orbit-row-between">
              <strong>Active Floating Windows ({windows.length})</strong>
              <button
                type="button"
                className="orbit-btn"
                disabled={windows.length === 0 || !activeWorkspace}
                onClick={async () => {
                  if (!activeWorkspace) return;
                  await orbitApi.arrangeAllGrid(
                    activeWorkspace.id,
                    selectedMonitor || undefined
                  );
                  onRefresh();
                }}
              >
                <LayoutGrid size={13} /> Grid Arrange All
              </button>
            </div>

            {windows.length === 0 ? (
              <div style={{ color: "var(--text-secondary)", padding: "12px 0" }}>
                No floating windows in this workspace. Click <strong>Add Window (+)</strong> or
                drop a file or YouTube URL above.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {windows.map((w) => (
                  <div
                    key={w.id}
                    className="orbit-row-between"
                    style={{
                      padding: "7px 9px",
                      borderRadius: "var(--radius-sm)",
                      background: "var(--bg-elevated)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    <div
                      style={{ minWidth: 0, flex: 1, cursor: "pointer" }}
                      onClick={() => void orbitApi.focusFloatingWindow(w.id)}
                      title="Click to focus & restore this floating window"
                    >
                      <div
                        style={{
                          fontWeight: 600,
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {w.title}
                      </div>
                      <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                        {w.kind} • {w.width}×{w.height}
                        {w.minimized ? " • Minimized" : ""}
                        {w.fullscreen_mode !== "none"
                          ? ` • Fullscreen (${w.fullscreen_mode})`
                          : ""}
                      </div>
                    </div>

                    <div className="orbit-row" style={{ gap: 4 }}>
                      <button
                        type="button"
                        className={`orbit-btn orbit-btn-icon ${
                          w.pinned ? "orbit-btn-active" : ""
                        }`}
                        title="Pin / Unpin"
                        onClick={async () => {
                          await orbitApi.setWindowPin(w.id, !w.pinned);
                          onRefresh();
                        }}
                      >
                        {w.pinned ? <Pin size={12} /> : <PinOff size={12} />}
                      </button>
                      <button
                        type="button"
                        className="orbit-btn orbit-btn-icon"
                        title="Duplicate"
                        onClick={async () => {
                          await orbitApi.duplicateFloatingWindow(w.id);
                          onRefresh();
                        }}
                      >
                        <Copy size={12} />
                      </button>
                      <button
                        type="button"
                        className="orbit-btn orbit-btn-icon"
                        title="Focus / Restore"
                        onClick={() => void orbitApi.focusFloatingWindow(w.id)}
                      >
                        <RotateCcw size={12} />
                      </button>
                      <button
                        type="button"
                        className="orbit-btn orbit-btn-icon orbit-btn-danger"
                        title="Close"
                        onClick={() => void orbitApi.closeFloatingWindow(w.id)}
                      >
                        <X size={12} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Workspaces & Saved Layouts */}
          <div className="orbit-card">
            <strong>Workspaces, Grouping &amp; Saved Layouts</strong>

            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {workspaces.map((ws) => (
                <div
                  key={ws.id}
                  className="orbit-row-between"
                  style={{
                    padding: "6px 8px",
                    borderRadius: "var(--radius-sm)",
                    background: ws.is_active
                      ? "rgba(56, 189, 248, 0.14)"
                      : "var(--bg-elevated)",
                    border: `1px solid ${
                      ws.is_active ? "var(--accent)" : "var(--border-subtle)"
                    }`,
                  }}
                >
                  {editingWsId === ws.id ? (
                    <form
                      className="orbit-row"
                      style={{ flex: 1 }}
                      onSubmit={async (e) => {
                        e.preventDefault();
                        await orbitApi.renameWorkspace(
                          ws.id,
                          editingWsName,
                          ws.window_group_label
                        );
                        setEditingWsId(null);
                        onRefresh();
                      }}
                    >
                      <input
                        className="orbit-input"
                        value={editingWsName}
                        onChange={(e) => setEditingWsName(e.target.value)}
                        autoFocus
                      />
                      <button type="submit" className="orbit-btn orbit-btn-primary">
                        Save
                      </button>
                    </form>
                  ) : (
                    <>
                      <div
                        style={{ flex: 1, cursor: "pointer" }}
                        onClick={async () => {
                          if (!ws.is_active) {
                            await orbitApi.switchWorkspace(ws.id);
                            onRefresh();
                          }
                        }}
                      >
                        <div className="orbit-row">
                          <strong>{ws.name}</strong>
                          {ws.window_group_label && (
                            <span className="orbit-badge">{ws.window_group_label}</span>
                          )}
                        </div>
                      </div>
                      <div className="orbit-row" style={{ gap: 4 }}>
                        <button
                          type="button"
                          className="orbit-btn orbit-btn-icon"
                          title="Rename Workspace"
                          onClick={() => {
                            setEditingWsId(ws.id);
                            setEditingWsName(ws.name);
                          }}
                        >
                          <Edit3 size={12} />
                        </button>
                        {workspaces.length > 1 && (
                          <button
                            type="button"
                            className="orbit-btn orbit-btn-icon orbit-btn-danger"
                            title="Delete Workspace"
                            onClick={() => setDeleteWsTarget(ws)}
                          >
                            <Trash2 size={12} />
                          </button>
                        )}
                      </div>
                    </>
                  )}
                </div>
              ))}
            </div>

            <form
              className="orbit-row"
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newWsName.trim()) return;
                const ws = await orbitApi.createWorkspace(
                  newWsName.trim(),
                  "",
                  newWsGroup.trim() || undefined
                );
                await orbitApi.switchWorkspace(ws.id);
                setNewWsName("");
                setNewWsGroup("");
                onRefresh();
              }}
            >
              <input
                className="orbit-input"
                value={newWsName}
                onChange={(e) => setNewWsName(e.target.value)}
                placeholder="New workspace..."
              />
              <input
                className="orbit-input"
                style={{ maxWidth: 110 }}
                value={newWsGroup}
                onChange={(e) => setNewWsGroup(e.target.value)}
                placeholder="Group"
              />
              <button type="submit" className="orbit-btn orbit-btn-primary">
                Create
              </button>
            </form>

            {/* Saved Layouts */}
            <div style={{ borderTop: "1px solid var(--border-subtle)", paddingTop: 8 }}>
              <form
                className="orbit-row"
                onSubmit={async (e) => {
                  e.preventDefault();
                  if (!activeWorkspace || !layoutName.trim()) return;
                  await orbitApi.saveWorkspaceLayout(
                    activeWorkspace.id,
                    layoutName.trim()
                  );
                  setLayoutName("");
                  onRefresh();
                }}
              >
                <input
                  className="orbit-input"
                  value={layoutName}
                  onChange={(e) => setLayoutName(e.target.value)}
                  placeholder="Save current window layout as..."
                />
                <button type="submit" className="orbit-btn">
                  <Save size={12} /> Save Layout
                </button>
              </form>

              {activeLayouts.length > 0 && (
                <div style={{ marginTop: 8, display: "flex", flexDirection: "column", gap: 4 }}>
                  {activeLayouts.map((l) => (
                    <div key={l.id} className="orbit-row-between" style={{ fontSize: 12 }}>
                      <span>{l.name}</span>
                      <div className="orbit-row">
                        <button
                          type="button"
                          className="orbit-btn"
                          onClick={async () => {
                            await orbitApi.restoreWorkspaceLayout(l.id);
                            onRefresh();
                          }}
                        >
                          Restore
                        </button>
                        <button
                          type="button"
                          className="orbit-btn orbit-btn-icon orbit-btn-danger"
                          onClick={async () => {
                            await orbitApi.deleteSavedLayout(l.id);
                            onRefresh();
                          }}
                        >
                          <Trash2 size={12} />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>

          {/* Multi-Monitor Placement & Recent Managed Files */}
          <div className="orbit-card">
            <strong>
              <Monitor size={14} style={{ verticalAlign: "middle" }} /> Multi-Monitor Displays ({monitors.length})
            </strong>
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {monitors.map((m) => (
                <div
                  key={m.name}
                  className="orbit-row-between"
                  style={{
                    padding: "6px 8px",
                    borderRadius: "var(--radius-sm)",
                    background:
                      selectedMonitor === m.name
                        ? "rgba(56, 189, 248, 0.14)"
                        : "var(--bg-elevated)",
                    cursor: "pointer",
                  }}
                  onClick={() => setSelectedMonitor(m.name)}
                >
                  <div>
                    <strong>{m.friendly_name}</strong>
                    <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                      {m.width}×{m.height} • Work: {m.work_width}×{m.work_height} • Scale{" "}
                      {Math.round(m.scale_factor * 100)}%
                    </div>
                  </div>
                  {m.is_primary && <span className="orbit-badge">Primary</span>}
                </div>
              ))}
            </div>
          </div>

          <div className="orbit-card">
            <strong>
              <FolderOpen size={14} style={{ verticalAlign: "middle" }} /> File Shortcuts &amp; Managed Copies ({fileRecords.length})
            </strong>
            {fileRecords.length === 0 ? (
              <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                Drop files or folders into any Orbit window to create Shortcut references or
                Managed Storage copies.
              </span>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 4, maxHeight: 150, overflow: "auto" }}>
                {fileRecords.slice(0, 12).map((rec) => (
                  <div
                    key={rec.id}
                    className="orbit-row-between"
                    style={{ fontSize: 12, padding: "3px 0" }}
                  >
                    <span
                      style={{
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                        maxWidth: 230,
                      }}
                      title={rec.stored_path}
                    >
                      {rec.display_name}
                    </span>
                    <div className="orbit-row">
                      <span className="orbit-badge">{rec.mode}</span>
                      <button
                        type="button"
                        className="orbit-btn"
                        onClick={async () => {
                          await orbitApi.createFloatingWindow({
                            workspace_id: activeWorkspace?.id,
                            kind: rec.is_dir ? "folder_viewer" : "file_viewer",
                            title: rec.display_name,
                            file_path: rec.stored_path,
                            managed_record_id: rec.id,
                          });
                          onRefresh();
                        }}
                      >
                        Open
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>

      <ConfirmDialog
        open={Boolean(deleteWsTarget)}
        title="Delete Workspace"
        message={`Delete workspace "${deleteWsTarget?.name ?? ""}" and its saved window list? Original files on disk will not be deleted.`}
        confirmLabel="Delete Workspace"
        danger
        onConfirm={async () => {
          if (deleteWsTarget) {
            await orbitApi.deleteWorkspace(deleteWsTarget.id);
            setDeleteWsTarget(null);
            onRefresh();
          }
        }}
        onCancel={() => setDeleteWsTarget(null)}
      />

      <BrandFooter leftText="Pattu orbit: Everything floating, everything yours." />
    </div>
  );
};

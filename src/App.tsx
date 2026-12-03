import React, { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Clipboard, Link2, X } from "lucide-react";
import type {
  AppSettings,
  FileRecord,
  FloatingWindowState,
  MonitorInfo,
  PendingFileDrop,
  SavedLayout,
  ShortcutConfig,
  SystemStats,
  Workspace,
} from "./types/orbit";
import { orbitApi } from "./services/ipc";
import { AddWindowModal } from "./components/AddWindowModal";
import { BrandFooter } from "./components/BrandFooter";
import { FloatingWindowShell } from "./components/FloatingWindowShell";
import { MainHub } from "./components/MainHub";
import { SettingsView } from "./components/SettingsView";

export const App: React.FC = () => {
  const params = useMemo(() => new URLSearchParams(window.location.search), []);
  const mode = params.get("mode") === "window" ? "window" : "hub";
  const windowId = params.get("id");

  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
  const [windows, setWindows] = useState<FloatingWindowState[]>([]);
  const [floatingWin, setFloatingWin] = useState<FloatingWindowState | null>(null);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [shortcuts, setShortcuts] = useState<ShortcutConfig[]>([]);
  const [layouts, setLayouts] = useState<SavedLayout[]>([]);
  const [fileRecords, setFileRecords] = useState<FileRecord[]>([]);
  const [stats, setStats] = useState<SystemStats | null>(null);

  const [view, setView] = useState<"hub" | "settings">("hub");
  const [addOpen, setAddOpen] = useState(false);
  const [pendingDrop, setPendingDrop] = useState<PendingFileDrop | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const refreshAll = useCallback(async () => {
    try {
      const snap = await orbitApi.getAppStateSnapshot();
      setSettings(snap.settings);
      setWorkspaces(snap.workspaces);
      setWindows(snap.windows);
      setMonitors(snap.monitors);
      setShortcuts(snap.shortcuts);
      setLayouts(snap.layouts);
      setFileRecords(snap.file_records);

      if (mode === "window" && windowId) {
        const current = snap.windows.find((w) => w.id === windowId) ?? null;
        if (current) {
          setFloatingWin(current);
        } else {
          const single = await orbitApi.getFloatingWindow(windowId);
          setFloatingWin(single);
        }
      } else {
        const sysStats = await orbitApi.getSystemStats();
        setStats(sysStats);
      }
      setLoadError(null);
    } catch (err) {
      setLoadError(String(err));
    }
  }, [mode, windowId]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  // Apply theme & performance mode attributes to root document
  useEffect(() => {
    if (!settings) return;
    document.documentElement.setAttribute("data-theme", settings.theme);
    document.documentElement.setAttribute(
      "data-performance",
      settings.performance_mode ? "true" : "false"
    );
  }, [settings]);

  // Event-driven listeners (no polling loops!)
  useEffect(() => {
    const unlisteners: Array<() => void> = [];

    void listen("orbit://state-changed", () => {
      void refreshAll();
    }).then((u) => unlisteners.push(u));

    void listen<FloatingWindowState>("orbit://window-updated", (event) => {
      if (mode === "window" && event.payload?.id === windowId) {
        setFloatingWin(event.payload);
      } else {
        void refreshAll();
      }
    }).then((u) => unlisteners.push(u));

    void listen<{
      id: string;
      url: string;
      loading: boolean;
      error_message?: string | null;
    }>(
      "orbit://browser-navigated",
      (event) => {
        if (mode === "window" && event.payload?.id === windowId) {
          setFloatingWin((prev) => {
            if (!prev || !prev.browser) return prev;
            return {
              ...prev,
              url: event.payload.url,
              browser: {
                ...prev.browser,
                url: event.payload.url,
                loading: event.payload.loading,
                error_message:
                  event.payload.error_message !== undefined
                    ? event.payload.error_message
                    : event.payload.loading
                      ? null
                      : prev.browser.error_message,
              },
            };
          });
        }
      }
    ).then((u) => unlisteners.push(u));

    void listen("orbit://open-add-window", () => {
      if (mode === "hub") {
        setAddOpen(true);
      }
    }).then((u) => unlisteners.push(u));

    void listen<PendingFileDrop>("orbit://native-drop", async (event) => {
      const payload = event.payload;
      if (!payload || !payload.paths || payload.paths.length === 0) return;
      const isThisTarget =
        (mode === "hub" && payload.window_id === null) ||
        (mode === "window" && payload.window_id === windowId);
      if (!isThisTarget) return;

      const currentSettings = await orbitApi.getSettings();
      if (currentSettings.default_drop_mode === "ask") {
        // Check if every dropped file is a .url shortcut (URLs open directly without Shortcut/Copy dialog)
        let allUrls = true;
        for (const p of payload.paths) {
          if (!p.toLowerCase().endsWith(".url")) {
            allUrls = false;
            break;
          }
        }
        if (allUrls) {
          await orbitApi.ingestDroppedPaths(
            payload.paths,
            "shortcut",
            payload.window_id
          );
          void refreshAll();
        } else {
          setPendingDrop(payload);
        }
      } else {
        await orbitApi.ingestDroppedPaths(
          payload.paths,
          currentSettings.default_drop_mode,
          payload.window_id
        );
        void refreshAll();
      }
    }).then((u) => unlisteners.push(u));

    return () => {
      for (const u of unlisteners) {
        u();
      }
    };
  }, [mode, windowId, refreshAll]);

  // Low-frequency telemetry refresh ONLY while Main Hub is visible & in hub view
  useEffect(() => {
    if (mode !== "hub" || view !== "hub") return;
    const intervalMs = settings?.performance_mode ? 8000 : 4000;
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") {
        void orbitApi.getSystemStats().then(setStats).catch(() => {});
      }
    }, intervalMs);
    return () => window.clearInterval(timer);
  }, [mode, view, settings?.performance_mode]);

  const handleConfirmPendingDrop = async (chosenMode: "shortcut" | "copy") => {
    if (!pendingDrop) return;
    const drop = pendingDrop;
    setPendingDrop(null);
    await orbitApi.ingestDroppedPaths(drop.paths, chosenMode, drop.window_id);
    void refreshAll();
  };

  if (loadError) {
    return (
      <div className="orbit-shell" style={{ padding: 20 }}>
        <h3>Pattu-Orbit Initialization Error</h3>
        <p style={{ color: "var(--danger)" }}>{loadError}</p>
        <button type="button" className="orbit-btn" onClick={() => void refreshAll()}>
          Retry
        </button>
        <BrandFooter />
      </div>
    );
  }

  if (!settings) {
    return (
      <div className="orbit-shell" style={{ justifyContent: "center", alignItems: "center" }}>
        <div>Loading Pattu-Orbit...</div>
      </div>
    );
  }

  return (
    <>
      {mode === "window" && floatingWin ? (
        <FloatingWindowShell
          win={floatingWin}
          settings={settings}
          monitors={monitors}
          onRefresh={() => void refreshAll()}
          onRequestDropMode={(paths, targetWinId) =>
            setPendingDrop({ paths, window_id: targetWinId })
          }
        />
      ) : view === "settings" ? (
        <SettingsView
          settings={settings}
          shortcuts={shortcuts}
          monitors={monitors}
          workspaces={workspaces}
          stats={stats}
          onBack={() => setView("hub")}
          onRefresh={() => void refreshAll()}
        />
      ) : (
        <MainHub
          settings={settings}
          workspaces={workspaces}
          windows={windows}
          monitors={monitors}
          layouts={layouts}
          fileRecords={fileRecords}
          stats={stats}
          onOpenAddWindow={() => setAddOpen(true)}
          onOpenSettings={() => setView("settings")}
          onRequestDropMode={(paths) => setPendingDrop({ paths, window_id: null })}
          onRefresh={() => void refreshAll()}
        />
      )}

      <AddWindowModal
        open={addOpen}
        windows={windows}
        monitors={monitors}
        activeWorkspace={workspaces.find((w) => w.is_active) ?? null}
        defaultDropMode={settings.default_drop_mode}
        onClose={() => setAddOpen(false)}
        onRequestDropMode={(paths) => setPendingDrop({ paths, window_id: null })}
        onRefresh={() => void refreshAll()}
      />

      {pendingDrop && (
        <div className="orbit-modal-backdrop" role="dialog" aria-modal="true">
          <div className="orbit-modal" style={{ maxWidth: 460 }}>
            <div className="orbit-header">
              <strong>Choose File Handling Mode</strong>
              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                onClick={() => setPendingDrop(null)}
              >
                <X size={13} />
              </button>
            </div>
            <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 10 }}>
              <div style={{ color: "var(--text-secondary)" }}>
                Dropped {pendingDrop.paths.length} item(s). Choose how Pattu-Orbit should
                store them:
              </div>
              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => void handleConfirmPendingDrop("shortcut")}
              >
                <div className="orbit-row">
                  <Link2 size={15} color="var(--accent)" />
                  <strong>Shortcut Mode (Recommended)</strong>
                </div>
                <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                  Stores original file path only. Never duplicates or modifies originals.
                </span>
              </button>
              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => void handleConfirmPendingDrop("copy")}
              >
                <div className="orbit-row">
                  <Clipboard size={15} color="var(--accent)" />
                  <strong>Copy Mode (Managed Storage)</strong>
                </div>
                <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                  Copies files/folders into Pattu-Orbit storage preserving structure. Originals
                  stay untouched.
                </span>
              </button>
            </div>
            <BrandFooter compact leftText="Safe file drop ingestion" />
          </div>
        </div>
      )}
    </>
  );
};

export default App;

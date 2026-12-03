import React, { useEffect, useState } from "react";
import {
  Copy,
  Expand,
  LayoutGrid,
  Lock,
  Maximize2,
  Minimize2,
  Monitor,
  Pin,
  PinOff,
  SlidersHorizontal,
  Unlock,
  X,
} from "lucide-react";
import type {
  AppSettings,
  FloatingWindowState,
  MonitorInfo,
  SnapPreset,
} from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { BrandFooter } from "./BrandFooter";
import { BrowserChrome } from "./BrowserChrome";
import { DropZoneContent } from "./DropZoneContent";
import { FileManagerView } from "./FileManagerView";
import { TextNoteView } from "./TextNoteView";

interface FloatingWindowShellProps {
  win: FloatingWindowState;
  settings: AppSettings;
  monitors: MonitorInfo[];
  onRefresh: () => void;
  onRequestDropMode: (paths: string[], targetWindowId: string) => void;
}

export const FloatingWindowShell: React.FC<FloatingWindowShellProps> = ({
  win,
  settings,
  monitors,
  onRefresh,
  onRequestDropMode,
}) => {
  const [showArrangePanel, setShowArrangePanel] = useState(false);
  const [browserErrorVisible, setBrowserErrorVisible] = useState(false);
  const [opacityDraft, setOpacityDraft] = useState(Math.round(win.opacity * 100));

  useEffect(() => {
    setOpacityDraft(Math.round(win.opacity * 100));
  }, [win.opacity]);

  useEffect(() => {
    if (win.kind === "browser") {
      void orbitApi.setBrowserOverlayVisible(
        win.id,
        showArrangePanel || browserErrorVisible
      );
    }
  }, [showArrangePanel, browserErrorVisible, win.id, win.kind]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && win.fullscreen_mode !== "none") {
        e.preventDefault();
        void orbitApi.setWindowFullscreen(win.id, "none").then(onRefresh);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [win.fullscreen_mode, win.id, onRefresh]);

  const isFullscreen = win.fullscreen_mode !== "none";

  const handleSnap = async (preset: SnapPreset) => {
    setShowArrangePanel(false);
    await orbitApi.snapWindow(win.id, preset);
    onRefresh();
  };

  return (
    <div
      className={`orbit-shell orbit-floating-shell ${isFullscreen ? "fullscreen" : ""}`}
      style={{
        opacity: settings.performance_mode ? 1 : win.opacity,
      }}
    >
      {isFullscreen ? (
        <div
          className="orbit-header"
          style={{ height: 32, minHeight: 32, maxHeight: 32, padding: "2px 10px" }}
        >
          <div className="orbit-row">
            <span className="orbit-badge">
              {win.fullscreen_mode === "content"
                ? "Mode A: Content Fullscreen"
                : "Mode B: Window Fullscreen"}
            </span>
            <strong style={{ fontSize: 12 }}>{win.title}</strong>
          </div>
          <div className="orbit-row">
            <span style={{ fontSize: 11, color: "var(--text-secondary)" }}>
              Created by Pattu
            </span>
            <button
              type="button"
              className="orbit-btn orbit-btn-primary"
              onClick={async () => {
                await orbitApi.setWindowFullscreen(win.id, "none");
                onRefresh();
              }}
            >
              <Minimize2 size={12} /> Exit Fullscreen (Esc)
            </button>
          </div>
        </div>
      ) : (
        <>
          {/* Title + 10 Floating Window Controls */}
          <div className="orbit-header">
            <div
              className="orbit-row"
              data-tauri-drag-region={!win.locked ? "" : undefined}
              style={{
                flex: 1,
                minWidth: 0,
                cursor: win.locked ? "default" : "grab",
                padding: "2px 0",
              }}
              title={
                win.locked
                  ? "Window locked (unlock to move or resize)"
                  : "Drag to move floating window"
              }
            >
              <span
                className="orbit-logo-dot"
                style={{ width: 20, height: 20, fontSize: 11 }}
              >
                O
              </span>
              <strong
                style={{
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                  fontSize: 12.5,
                }}
              >
                {win.title}
              </strong>
              {win.pinned && <span className="orbit-badge">Pinned</span>}
              {win.locked && (
                <span className="orbit-badge orbit-badge-warn">Locked</span>
              )}
            </div>

            <div className="orbit-row" style={{ gap: 4, flexShrink: 0 }}>
              <button
                type="button"
                className={`orbit-btn orbit-btn-icon ${win.pinned ? "orbit-btn-active" : ""}`}
                title={win.pinned ? "Unpin (always on top off)" : "Pin (always on top)"}
                onClick={async () => {
                  await orbitApi.setWindowPin(win.id, !win.pinned);
                  onRefresh();
                }}
              >
                {win.pinned ? <Pin size={13} /> : <PinOff size={13} />}
              </button>

              <button
                type="button"
                className={`orbit-btn orbit-btn-icon ${win.locked ? "orbit-btn-active" : ""}`}
                title={win.locked ? "Unlock move & resize" : "Lock position & size"}
                onClick={async () => {
                  await orbitApi.setWindowLock(win.id, !win.locked);
                  onRefresh();
                }}
              >
                {win.locked ? <Lock size={13} /> : <Unlock size={13} />}
              </button>

              <button
                type="button"
                className={`orbit-btn orbit-btn-icon ${showArrangePanel ? "orbit-btn-active" : ""}`}
                title="Transparency, Snap & Multi-Monitor Controls"
                onClick={() => setShowArrangePanel((v) => !v)}
              >
                <SlidersHorizontal size={13} />
              </button>

              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Mode A: Content Fullscreen (keep window size)"
                onClick={async () => {
                  await orbitApi.setWindowFullscreen(win.id, "content");
                  onRefresh();
                }}
              >
                <Expand size={13} />
              </button>

              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Mode B: Window Fullscreen (expand to monitor)"
                onClick={async () => {
                  await orbitApi.setWindowFullscreen(win.id, "window");
                  onRefresh();
                }}
              >
                <Maximize2 size={13} />
              </button>

              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Duplicate Window"
                onClick={async () => {
                  await orbitApi.duplicateFloatingWindow(win.id);
                  onRefresh();
                }}
              >
                <Copy size={13} />
              </button>

              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Minimize Window"
                onClick={async () => {
                  await orbitApi.setWindowMinimized(win.id, true);
                  onRefresh();
                }}
              >
                <Minimize2 size={13} />
              </button>

              <button
                type="button"
                className="orbit-btn orbit-btn-icon orbit-btn-danger"
                title="Close Window"
                onClick={() => void orbitApi.closeFloatingWindow(win.id)}
              >
                <X size={13} />
              </button>
            </div>
          </div>

          {win.kind === "browser" && (
            <BrowserChrome
              win={win}
              onUpdated={onRefresh}
              onErrorVisibleChange={setBrowserErrorVisible}
            />
          )}
        </>
      )}

      {/* Control Drawer: Transparency + Snap + Multi-Monitor */}
      {showArrangePanel && !isFullscreen && (
        <div
          className="orbit-card"
          style={{
            margin: 10,
            zIndex: 30,
          }}
        >
          <div className="orbit-row-between">
            <strong>Window Controls &amp; Arrangement</strong>
            <button
              type="button"
              className="orbit-btn orbit-btn-icon"
              onClick={() => setShowArrangePanel(false)}
            >
              <X size={13} />
            </button>
          </div>

          <div className="orbit-row-between">
            <span style={{ color: "var(--text-secondary)" }}>
              Transparency: {opacityDraft}%
              {settings.performance_mode ? " (Opaque in Performance Mode)" : ""}
            </span>
            <input
              type="range"
              min={35}
              max={100}
              disabled={settings.performance_mode}
              value={opacityDraft}
              onChange={(e) => {
                const v = Number(e.target.value);
                setOpacityDraft(v);
                void orbitApi.setWindowOpacity(win.id, v / 100);
              }}
              style={{ width: 170 }}
            />
          </div>

          <div>
            <div style={{ color: "var(--text-secondary)", marginBottom: 6 }}>
              <LayoutGrid size={12} style={{ verticalAlign: "middle" }} /> Snap Position
            </div>
            <div className="orbit-row" style={{ flexWrap: "wrap", gap: 6 }}>
              {(
                [
                  ["left", "Snap Left"],
                  ["right", "Snap Right"],
                  ["top", "Snap Top"],
                  ["bottom", "Snap Bottom"],
                  ["top_left", "Top-Left"],
                  ["top_right", "Top-Right"],
                  ["bottom_left", "Bottom-Left"],
                  ["bottom_right", "Bottom-Right"],
                  ["center", "Center"],
                ] as [SnapPreset, string][]
              ).map(([preset, label]) => (
                <button
                  key={preset}
                  type="button"
                  className="orbit-btn"
                  disabled={win.locked}
                  onClick={() => void handleSnap(preset)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {monitors.length > 1 && (
            <div>
              <div style={{ color: "var(--text-secondary)", marginBottom: 6 }}>
                <Monitor size={12} style={{ verticalAlign: "middle" }} /> Move to Monitor
              </div>
              <div className="orbit-row" style={{ flexWrap: "wrap" }}>
                {monitors.map((m) => (
                  <button
                    key={m.name}
                    type="button"
                    className={`orbit-btn ${
                      win.monitor_name === m.name ? "orbit-btn-active" : ""
                    }`}
                    disabled={win.locked}
                    onClick={async () => {
                      setShowArrangePanel(false);
                      await orbitApi.moveWindowToMonitor(win.id, m.name);
                      onRefresh();
                    }}
                  >
                    {m.friendly_name}
                  </button>
                ))}
              </div>
            </div>
          )}

          <BrandFooter compact leftText="Floating controls" />
        </div>
      )}

      {/* Body Content */}
      {!showArrangePanel && win.kind === "drop_zone" && (
        <DropZoneContent
          windowId={win.id}
          defaultDropMode={settings.default_drop_mode}
          onRequestDropMode={onRequestDropMode}
          onUpdated={onRefresh}
        />
      )}

      {!showArrangePanel &&
        (win.kind === "file_viewer" || win.kind === "folder_viewer") && (
          <FileManagerView win={win} onUpdated={onRefresh} />
        )}

      {!showArrangePanel && win.kind === "text_note" && (
        <TextNoteView win={win} onUpdated={onRefresh} />
      )}

      {win.kind === "browser" && !showArrangePanel && (
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            color: "var(--text-muted)",
            fontSize: 12,
          }}
        >
          {/* Native WebView2 child view overlays this region */}
          Embedded WebView2 Browser Active
        </div>
      )}

      {!isFullscreen && (
        <BrandFooter
          compact
          leftText={`${win.width}×${win.height} • ${
            win.monitor_name?.replace("\\\\.\\", "") ?? "Primary"
          }`}
        />
      )}
    </div>
  );
};

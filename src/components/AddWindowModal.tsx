import React, { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Copy,
  FileText,
  FolderOpen,
  Globe,
  Layers,
  PlusSquare,
  X,
} from "lucide-react";
import type {
  FileDropMode,
  FloatingWindowState,
  MonitorInfo,
  Workspace,
} from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { validateAndParseUrl } from "../utils/url";
import { BrandFooter } from "./BrandFooter";

interface AddWindowModalProps {
  open: boolean;
  windows: FloatingWindowState[];
  monitors: MonitorInfo[];
  activeWorkspace: Workspace | null;
  defaultDropMode: FileDropMode;
  onClose: () => void;
  onRequestDropMode: (paths: string[]) => void;
  onRefresh: () => void;
}

type AddTab =
  | "menu"
  | "website"
  | "duplicate"
  | "workspace";

export const AddWindowModal: React.FC<AddWindowModalProps> = ({
  open,
  windows,
  monitors,
  activeWorkspace,
  defaultDropMode,
  onClose,
  onRequestDropMode,
  onRefresh,
}) => {
  const [tab, setTab] = useState<AddTab>("menu");
  const [urlInput, setUrlInput] = useState("https://www.youtube.com");
  const [titleInput, setTitleInput] = useState("");
  const [selectedMonitor, setSelectedMonitor] = useState<string>(
    monitors.find((m) => m.is_primary)?.name ?? monitors[0]?.name ?? ""
  );
  const [wsName, setWsName] = useState("");
  const [wsGroup, setWsGroup] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  if (!open) return null;

  const handleClose = () => {
    setTab("menu");
    setError(null);
    onClose();
  };

  const handleNewDropZone = async () => {
    setBusy(true);
    setError(null);
    try {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "drop_zone",
        monitor_name: selectedMonitor || undefined,
      });
      onRefresh();
      handleClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleOpenWebsite = async (e: React.FormEvent) => {
    e.preventDefault();
    const parsed = validateAndParseUrl(urlInput);
    if (!parsed.valid || !parsed.normalizedUrl) {
      setError(parsed.error ?? "Invalid URL");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await orbitApi.createFloatingWindow({
        workspace_id: activeWorkspace?.id,
        kind: "browser",
        title: titleInput.trim() || undefined,
        url: parsed.normalizedUrl,
        monitor_name: selectedMonitor || undefined,
      });
      onRefresh();
      handleClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handlePickFileOrFolder = async (directory: boolean) => {
    setError(null);
    try {
      const picked = await openDialog({
        directory,
        multiple: !directory,
        title: directory ? "Select Folder for Pattu-Orbit" : "Select File for Pattu-Orbit",
      });
      if (!picked) return;
      const paths = Array.isArray(picked) ? picked : [picked];
      if (paths.length === 0) return;

      if (defaultDropMode === "ask") {
        handleClose();
        onRequestDropMode(paths);
      } else {
        await orbitApi.ingestDroppedPaths(paths, defaultDropMode, null);
        onRefresh();
        handleClose();
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const handleDuplicate = async (winId: string) => {
    setBusy(true);
    setError(null);
    try {
      await orbitApi.duplicateFloatingWindow(winId);
      onRefresh();
      handleClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCreateWorkspace = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wsName.trim()) {
      setError("Please enter a workspace name.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const ws = await orbitApi.createWorkspace(
        wsName.trim(),
        "",
        wsGroup.trim() || undefined
      );
      await orbitApi.switchWorkspace(ws.id);
      setWsName("");
      setWsGroup("");
      onRefresh();
      handleClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="orbit-modal-backdrop" role="dialog" aria-modal="true">
      <div className="orbit-modal">
        <div className="orbit-header">
          <div className="orbit-row">
            <PlusSquare size={16} color="var(--accent)" />
            <strong>Add Window (+)</strong>
          </div>
          <button
            type="button"
            className="orbit-btn orbit-btn-icon"
            onClick={handleClose}
            aria-label="Close Add Window modal"
          >
            <X size={14} />
          </button>
        </div>

        <div className="orbit-scroll" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          {monitors.length > 0 && (
            <div className="orbit-row">
              <span style={{ color: "var(--text-secondary)", minWidth: 105 }}>
                Target Monitor
              </span>
              <select
                className="orbit-select"
                value={selectedMonitor}
                onChange={(e) => setSelectedMonitor(e.target.value)}
              >
                {monitors.map((m) => (
                  <option key={m.name} value={m.name}>
                    {m.friendly_name} ({m.width}×{m.height})
                  </option>
                ))}
              </select>
            </div>
          )}

          {error && (
            <div
              className="orbit-card"
              style={{ borderColor: "var(--danger)", color: "var(--danger)" }}
            >
              {error}
            </div>
          )}

          {tab === "menu" && (
            <div className="orbit-grid-2" style={{ gridTemplateColumns: "1fr 1fr" }}>
              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                disabled={busy}
                onClick={handleNewDropZone}
              >
                <div className="orbit-row">
                  <PlusSquare size={16} color="var(--accent)" />
                  <strong>1. New Drop Zone</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Floating target ready for files, folders, URLs, or text.
                </span>
              </button>

              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => setTab("website")}
              >
                <div className="orbit-row">
                  <Globe size={16} color="var(--accent)" />
                  <strong>2. Open Website</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Launch an embedded WebView2 browser or YouTube viewer.
                </span>
              </button>

              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => handlePickFileOrFolder(false)}
              >
                <div className="orbit-row">
                  <FileText size={16} color="var(--accent)" />
                  <strong>3. Open File</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Preview PDFs, images, videos, or text documents.
                </span>
              </button>

              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => handlePickFileOrFolder(true)}
              >
                <div className="orbit-row">
                  <FolderOpen size={16} color="var(--accent)" />
                  <strong>4. Open Folder</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Open a floating local file & folder explorer.
                </span>
              </button>

              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => setTab("duplicate")}
              >
                <div className="orbit-row">
                  <Copy size={16} color="var(--accent)" />
                  <strong>5. Duplicate Existing</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Clone an active floating window independently.
                </span>
              </button>

              <button
                type="button"
                className="orbit-card"
                style={{ cursor: "pointer", textAlign: "left" }}
                onClick={() => setTab("workspace")}
              >
                <div className="orbit-row">
                  <Layers size={16} color="var(--accent)" />
                  <strong>6. New Workspace</strong>
                </div>
                <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                  Create and switch to a fresh workspace profile.
                </span>
              </button>
            </div>
          )}

          {tab === "website" && (
            <form onSubmit={handleOpenWebsite} className="orbit-card">
              <strong>Open Website or YouTube URL</strong>
              <input
                className="orbit-input"
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                placeholder="https://www.youtube.com/watch?v=..."
                autoFocus
              />
              <input
                className="orbit-input"
                value={titleInput}
                onChange={(e) => setTitleInput(e.target.value)}
                placeholder="Optional custom window title"
              />
              <div className="orbit-row-between">
                <button type="button" className="orbit-btn" onClick={() => setTab("menu")}>
                  Back
                </button>
                <button type="submit" className="orbit-btn orbit-btn-primary" disabled={busy}>
                  Launch Floating Browser
                </button>
              </div>
            </form>
          )}

          {tab === "duplicate" && (
            <div className="orbit-card">
              <div className="orbit-row-between">
                <strong>Duplicate Existing Floating Window</strong>
                <button type="button" className="orbit-btn" onClick={() => setTab("menu")}>
                  Back
                </button>
              </div>
              {windows.length === 0 ? (
                <span style={{ color: "var(--text-secondary)" }}>
                  No floating windows exist in this workspace yet.
                </span>
              ) : (
                windows.map((w) => (
                  <div key={w.id} className="orbit-row-between" style={{ padding: "4px 0" }}>
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                      {w.title} ({w.kind})
                    </span>
                    <button
                      type="button"
                      className="orbit-btn orbit-btn-primary"
                      disabled={busy}
                      onClick={() => handleDuplicate(w.id)}
                    >
                      Duplicate
                    </button>
                  </div>
                ))
              )}
            </div>
          )}

          {tab === "workspace" && (
            <form onSubmit={handleCreateWorkspace} className="orbit-card">
              <strong>Create New Workspace</strong>
              <input
                className="orbit-input"
                value={wsName}
                onChange={(e) => setWsName(e.target.value)}
                placeholder="Workspace name (e.g. Coding + Docs)"
                autoFocus
              />
              <input
                className="orbit-input"
                value={wsGroup}
                onChange={(e) => setWsGroup(e.target.value)}
                placeholder="Optional group label (e.g. Work, Study)"
              />
              <div className="orbit-row-between">
                <button type="button" className="orbit-btn" onClick={() => setTab("menu")}>
                  Back
                </button>
                <button type="submit" className="orbit-btn orbit-btn-primary" disabled={busy}>
                  Create &amp; Switch
                </button>
              </div>
            </form>
          )}
        </div>

        <BrandFooter compact leftText="Add floating window or workspace" />
      </div>
    </div>
  );
};

import React, { useCallback, useEffect, useMemo, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  ArrowLeft,
  ArrowUp,
  Check,
  Copy,
  Edit3,
  ExternalLink,
  File as FileIcon,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Music,
  RefreshCw,
  Search,
  Video,
} from "lucide-react";
import type { DirectoryListing, FileEntry, FloatingWindowState } from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { formatBytes, formatTimestamp } from "../utils/format";
import { ConfirmDialog } from "./ConfirmDialog";

interface FileManagerViewProps {
  win: FloatingWindowState;
  onUpdated: () => void;
}

export const FileManagerView: React.FC<FileManagerViewProps> = ({ win, onUpdated }) => {
  const [listing, setListing] = useState<DirectoryListing | null>(null);
  const [selectedEntry, setSelectedEntry] = useState<FileEntry | null>(null);
  const [textPreview, setTextPreview] = useState<{
    content: string;
    truncated: boolean;
  } | null>(null);
  const [mediaUrl, setMediaUrl] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copiedPath, setCopiedPath] = useState(false);

  const [renameTarget, setRenameTarget] = useState<FileEntry | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [confirmRenameOpen, setConfirmRenameOpen] = useState(false);
  const [history, setHistory] = useState<string[]>([]);

  const loadFolder = useCallback(async (folderPath: string, pushHistory = true) => {
    setError(null);
    try {
      const data = await orbitApi.listDirectory(folderPath);
      setListing(data);
      setSelectedEntry(null);
      setMediaUrl(null);
      setTextPreview(null);
      if (pushHistory) {
        setHistory((prev) =>
          prev[prev.length - 1] === folderPath ? prev : [...prev, folderPath]
        );
      }
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const loadFilePreview = useCallback(async (filePath: string) => {
    setError(null);
    setTextPreview(null);
    setMediaUrl(null);
    try {
      const entry = await orbitApi.getFileDetails(filePath);
      setSelectedEntry(entry);
      if (entry.is_dir) {
        await loadFolder(entry.path);
        return;
      }
      const allowed = await orbitApi.allowPreviewPath(entry.path);
      if (["pdf", "image", "video", "audio"].includes(entry.preview_kind)) {
        setMediaUrl(convertFileSrc(allowed));
      } else if (entry.preview_kind === "text") {
        const txt = await orbitApi.readTextPreview(entry.path);
        setTextPreview({ content: txt.content, truncated: txt.truncated });
      }
    } catch (err) {
      setError(String(err));
    }
  }, [loadFolder]);

  useEffect(() => {
    if (!win.file_path) return;
    if (win.kind === "folder_viewer") {
      void loadFolder(win.file_path, true);
    } else {
      void loadFilePreview(win.file_path);
    }
  }, [win.file_path, win.kind, loadFolder, loadFilePreview]);

  const filteredEntries = useMemo(() => {
    if (!listing) return [];
    const q = search.trim().toLowerCase();
    if (!q) return listing.entries;
    return listing.entries.filter((e) => e.name.toLowerCase().includes(q));
  }, [listing, search]);

  const handleCopyPath = async (p: string) => {
    await navigator.clipboard.writeText(p);
    setCopiedPath(true);
    setTimeout(() => setCopiedPath(false), 1200);
  };

  const executeRename = async () => {
    if (!renameTarget) return;
    setConfirmRenameOpen(false);
    setError(null);
    try {
      const updated = await orbitApi.renameFsEntry(renameTarget.path, renameDraft);
      setRenameTarget(null);
      if (win.kind === "file_viewer" && win.file_path === renameTarget.path) {
        await orbitApi.updateWindowContent(win.id, {
          file_path: updated.path,
          title: updated.name,
        });
        onUpdated();
      } else if (listing) {
        await loadFolder(listing.current_path, false);
        setSelectedEntry(updated);
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const renderPreviewIcon = (entry: FileEntry) => {
    if (entry.is_dir) return <Folder size={14} color="var(--accent)" />;
    switch (entry.preview_kind) {
      case "image":
        return <ImageIcon size={14} color="var(--success)" />;
      case "video":
        return <Video size={14} color="var(--warning)" />;
      case "audio":
        return <Music size={14} color="var(--accent)" />;
      default:
        return <FileIcon size={14} color="var(--text-secondary)" />;
    }
  };

  const isContentFullscreen = win.fullscreen_mode !== "none";

  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        minHeight: 0,
        overflow: "hidden",
      }}
    >
      {/* Navigation & Filter Bar (collapsed slightly in Content Fullscreen) */}
      {!isContentFullscreen && (
        <div
          className="orbit-row"
          style={{
            padding: "6px 10px",
            borderBottom: "1px solid var(--border-subtle)",
            background: "var(--bg-elevated)",
            flexWrap: "wrap",
          }}
        >
          {win.kind === "folder_viewer" && (
            <>
              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Back"
                disabled={history.length <= 1}
                onClick={() => {
                  const next = history.slice(0, -1);
                  const prev = next[next.length - 1];
                  if (prev) {
                    setHistory(next);
                    void loadFolder(prev, false);
                  }
                }}
              >
                <ArrowLeft size={13} />
              </button>
              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Parent Folder"
                disabled={!listing?.parent_path}
                onClick={() => listing?.parent_path && void loadFolder(listing.parent_path)}
              >
                <ArrowUp size={13} />
              </button>
              <button
                type="button"
                className="orbit-btn orbit-btn-icon"
                title="Refresh Folder"
                onClick={() => listing && void loadFolder(listing.current_path, false)}
              >
                <RefreshCw size={13} />
              </button>
            </>
          )}

          <span
            className="orbit-selectable"
            style={{
              flex: 1,
              fontSize: 11,
              color: "var(--text-secondary)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={listing?.current_path ?? selectedEntry?.path ?? ""}
          >
            {listing?.current_path ?? selectedEntry?.path ?? "No item selected"}
          </span>

          {win.kind === "folder_viewer" && (
            <div className="orbit-row" style={{ width: 165 }}>
              <Search size={13} color="var(--text-muted)" />
              <input
                className="orbit-input"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Filter files..."
                style={{ padding: "3px 7px" }}
              />
            </div>
          )}
        </div>
      )}

      {error && (
        <div
          style={{
            padding: "6px 10px",
            background: "rgba(248, 113, 113, 0.14)",
            color: "var(--danger)",
            fontSize: 12,
          }}
        >
          {error}
        </div>
      )}

      <div style={{ flex: 1, display: "flex", minHeight: 0, overflow: "hidden" }}>
        {/* Folder Entry List */}
        {win.kind === "folder_viewer" && !isContentFullscreen && (
          <div
            className="orbit-scroll"
            style={{
              width: selectedEntry ? "46%" : "100%",
              borderRight: selectedEntry ? "1px solid var(--border-subtle)" : "none",
              padding: 8,
              display: "flex",
              flexDirection: "column",
              gap: 3,
            }}
          >
            {filteredEntries.map((entry) => (
              <div
                key={entry.path}
                draggable
                onDragStart={(e) => {
                  e.dataTransfer.setData("application/x-pattu-orbit-path", entry.path);
                  e.dataTransfer.setData("text/plain", entry.path);
                }}
                onClick={() => {
                  if (entry.is_dir) {
                    setSelectedEntry(entry);
                  } else {
                    void loadFilePreview(entry.path);
                  }
                }}
                onDoubleClick={() => {
                  if (entry.is_dir) {
                    void loadFolder(entry.path);
                  } else {
                    void orbitApi.openPathWithOs(entry.path);
                  }
                }}
                className="orbit-row-between"
                style={{
                  padding: "5px 8px",
                  borderRadius: "var(--radius-sm)",
                  cursor: "pointer",
                  background:
                    selectedEntry?.path === entry.path ? "var(--bg-hover)" : "transparent",
                }}
              >
                <div className="orbit-row" style={{ minWidth: 0, flex: 1 }}>
                  {renderPreviewIcon(entry)}
                  <span
                    style={{
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {entry.name}
                  </span>
                </div>
                <span style={{ color: "var(--text-muted)", fontSize: 11, flexShrink: 0 }}>
                  {entry.is_dir ? "Folder" : formatBytes(entry.size)}
                </span>
              </div>
            ))}
            {filteredEntries.length === 0 && (
              <div style={{ padding: 16, color: "var(--text-muted)", textAlign: "center" }}>
                Empty folder or no matching files.
              </div>
            )}
          </div>
        )}

        {/* Preview + File Details Pane */}
        {selectedEntry && (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              minWidth: 0,
              minHeight: 0,
              padding: isContentFullscreen ? 0 : 10,
              gap: 8,
              overflow: "hidden",
            }}
          >
            {!isContentFullscreen && (
              <div className="orbit-card" style={{ padding: 9, gap: 6 }}>
                <div className="orbit-row-between" style={{ flexWrap: "wrap" }}>
                  <div className="orbit-row" style={{ minWidth: 0 }}>
                    {renderPreviewIcon(selectedEntry)}
                    <strong style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                      {selectedEntry.name}
                    </strong>
                    {selectedEntry.extension && (
                      <span className="orbit-badge">
                        .{selectedEntry.extension.toUpperCase()}
                      </span>
                    )}
                  </div>
                  <div className="orbit-row">
                    {selectedEntry.is_dir && (
                      <button
                        type="button"
                        className="orbit-btn orbit-btn-primary"
                        onClick={() => void loadFolder(selectedEntry.path)}
                      >
                        <FolderOpen size={13} /> Open Folder
                      </button>
                    )}
                    <button
                      type="button"
                      className="orbit-btn"
                      onClick={() => void handleCopyPath(selectedEntry.path)}
                    >
                      {copiedPath ? <Check size={13} /> : <Copy size={13} />}
                      {copiedPath ? "Copied" : "Copy Path"}
                    </button>
                    <button
                      type="button"
                      className="orbit-btn"
                      onClick={() => {
                        setRenameTarget(selectedEntry);
                        setRenameDraft(selectedEntry.name);
                      }}
                    >
                      <Edit3 size={13} /> Rename
                    </button>
                    <button
                      type="button"
                      className="orbit-btn"
                      onClick={() => void orbitApi.openPathWithOs(selectedEntry.path)}
                      title="Open in default Windows app"
                    >
                      <ExternalLink size={13} />
                    </button>
                    <button
                      type="button"
                      className="orbit-btn"
                      onClick={() => void orbitApi.revealInExplorer(selectedEntry.path)}
                      title="Reveal in File Explorer"
                    >
                      Explorer
                    </button>
                  </div>
                </div>

                <div
                  style={{
                    fontSize: 11,
                    color: "var(--text-secondary)",
                    display: "flex",
                    gap: 12,
                    flexWrap: "wrap",
                  }}
                >
                  <span>
                    Size: {selectedEntry.is_dir ? "Folder" : formatBytes(selectedEntry.size)}
                  </span>
                  <span>Modified: {formatTimestamp(selectedEntry.modified_ms)}</span>
                  <span className="orbit-selectable">Path: {selectedEntry.path}</span>
                </div>

                {renameTarget?.path === selectedEntry.path && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      setConfirmRenameOpen(true);
                    }}
                    className="orbit-row"
                    style={{ marginTop: 4 }}
                  >
                    <input
                      className="orbit-input"
                      value={renameDraft}
                      onChange={(e) => setRenameDraft(e.target.value)}
                      autoFocus
                    />
                    <button type="submit" className="orbit-btn orbit-btn-primary">
                      Apply
                    </button>
                    <button
                      type="button"
                      className="orbit-btn"
                      onClick={() => setRenameTarget(null)}
                    >
                      Cancel
                    </button>
                  </form>
                )}
              </div>
            )}

            {/* Embedded Preview Surface */}
            <div
              style={{
                flex: 1,
                minHeight: 0,
                borderRadius: isContentFullscreen ? 0 : "var(--radius-md)",
                border: isContentFullscreen ? "none" : "1px solid var(--border-subtle)",
                background: "rgba(2, 6, 23, 0.38)",
                overflow: "auto",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              {selectedEntry.preview_kind === "pdf" && mediaUrl && (
                <iframe
                  title={selectedEntry.name}
                  src={mediaUrl}
                  style={{ width: "100%", height: "100%", border: "none" }}
                />
              )}
              {selectedEntry.preview_kind === "image" && mediaUrl && (
                <img
                  src={mediaUrl}
                  alt={selectedEntry.name}
                  style={{
                    maxWidth: "100%",
                    maxHeight: "100%",
                    objectFit: "contain",
                  }}
                />
              )}
              {selectedEntry.preview_kind === "video" && mediaUrl && (
                <video
                  src={mediaUrl}
                  controls
                  style={{ width: "100%", height: "100%", background: "#000" }}
                />
              )}
              {selectedEntry.preview_kind === "audio" && mediaUrl && (
                <div style={{ padding: 24, width: "100%", maxWidth: 420 }}>
                  <audio src={mediaUrl} controls style={{ width: "100%" }} />
                </div>
              )}
              {selectedEntry.preview_kind === "text" && textPreview && (
                <pre
                  className="orbit-selectable"
                  style={{
                    width: "100%",
                    height: "100%",
                    margin: 0,
                    padding: 12,
                    fontSize: 12,
                    fontFamily: "Consolas, monospace",
                    whiteSpace: "pre-wrap",
                    overflow: "auto",
                    alignSelf: "flex-start",
                  }}
                >
                  {textPreview.content}
                  {textPreview.truncated
                    ? "\n\n--- Preview truncated at 2 MB ---"
                    : ""}
                </pre>
              )}
              {selectedEntry.preview_kind === "other" && (
                <div style={{ padding: 20, textAlign: "center" }}>
                  <p style={{ color: "var(--text-secondary)" }}>
                    In-window preview is not supported for .{selectedEntry.extension || "binary"} files.
                  </p>
                  <button
                    type="button"
                    className="orbit-btn orbit-btn-primary"
                    onClick={() => void orbitApi.openPathWithOs(selectedEntry.path)}
                  >
                    <ExternalLink size={13} /> Open with Windows Default App
                  </button>
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      <ConfirmDialog
        open={confirmRenameOpen}
        title="Confirm Rename"
        message={`Rename "${renameTarget?.name ?? ""}" to "${renameDraft}" on disk?`}
        confirmLabel="Rename"
        onConfirm={() => void executeRename()}
        onCancel={() => setConfirmRenameOpen(false)}
      />
    </div>
  );
};

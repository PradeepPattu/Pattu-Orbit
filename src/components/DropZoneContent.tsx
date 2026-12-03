import React, { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Clipboard, FileUp, FolderOpen, Globe, Link2 } from "lucide-react";
import type { FileDropMode } from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { extractUrlFromDropData, validateAndParseUrl } from "../utils/url";

interface DropZoneContentProps {
  windowId: string;
  defaultDropMode: FileDropMode;
  onRequestDropMode: (paths: string[], targetWindowId: string) => void;
  onUpdated: () => void;
}

export const DropZoneContent: React.FC<DropZoneContentProps> = ({
  windowId,
  defaultDropMode,
  onRequestDropMode,
  onUpdated,
}) => {
  const [dragging, setDragging] = useState(false);
  const [quickInput, setQuickInput] = useState("");
  const [dropModeChoice, setDropModeChoice] = useState<Exclude<FileDropMode, "ask">>(
    defaultDropMode === "copy" ? "copy" : "shortcut"
  );
  const [statusError, setStatusError] = useState<string | null>(null);

  const handleOpenTextOrUrl = async (rawValue: string) => {
    const trimmed = rawValue.trim();
    if (!trimmed) {
      setStatusError("Paste or drop a URL, file, folder, or text snippet.");
      return;
    }
    setStatusError(null);
    const parsed = validateAndParseUrl(trimmed);
    if (parsed.valid && parsed.normalizedUrl) {
      await orbitApi.browserNavigate(windowId, parsed.normalizedUrl);
      onUpdated();
      return;
    }

    await orbitApi.updateWindowContent(windowId, {
      kind: "text_note",
      title: trimmed.split(/\r?\n/)[0].slice(0, 32) || "Floating Note",
      text_content: trimmed,
    });
    onUpdated();
  };

  const handlePick = async (isDir: boolean) => {
    setStatusError(null);
    const picked = await openDialog({
      directory: isDir,
      multiple: false,
      title: isDir ? "Choose Folder" : "Choose File",
    });
    if (!picked) return;
    const p = Array.isArray(picked) ? picked[0] : picked;
    if (!p) return;

    if (defaultDropMode === "ask") {
      onRequestDropMode([p], windowId);
    } else {
      await orbitApi.ingestDroppedPaths([p], defaultDropMode, windowId);
      onUpdated();
    }
  };

  const onHtmlDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragging(false);
    setStatusError(null);

    // 1. Internal drag from an Orbit FileManager window
    const orbitPath = e.dataTransfer.getData("application/x-pattu-orbit-path");
    if (orbitPath) {
      await orbitApi.ingestDroppedPaths([orbitPath], dropModeChoice, windowId);
      onUpdated();
      return;
    }

    // 2. Web link / browser tab URL drop
    const uriList = e.dataTransfer.getData("text/uri-list");
    const plain = e.dataTransfer.getData("text/plain");
    const foundUrl = extractUrlFromDropData(uriList, plain);
    if (foundUrl) {
      await orbitApi.browserNavigate(windowId, foundUrl);
      onUpdated();
      return;
    }

    // 3. Dropped text snippet
    if (plain && plain.trim().length > 0) {
      await handleOpenTextOrUrl(plain);
      return;
    }

    setStatusError(
      "Could not extract protected drag data from the source app. Try dropping a file/folder from Explorer, or paste the URL/text below."
    );
  };

  const onPaste = async (e: React.ClipboardEvent<HTMLDivElement>) => {
    const text = e.clipboardData.getData("text/plain");
    if (text && document.activeElement?.tagName !== "INPUT") {
      e.preventDefault();
      await handleOpenTextOrUrl(text);
    }
  };

  return (
    <div
      className="orbit-scroll"
      onPaste={onPaste}
      style={{ display: "flex", flexDirection: "column", gap: 12 }}
    >
      <div
        className={`orbit-drop-target ${dragging ? "dragging" : ""}`}
        onDragOver={(e) => {
          e.preventDefault();
          setDragging(true);
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={onHtmlDrop}
      >
        <FileUp size={26} color="var(--accent)" />
        <div style={{ fontWeight: 600, marginTop: 6 }}>
          Drop anything into this floating Orbit
        </div>
        <div style={{ color: "var(--text-secondary)", fontSize: 12, marginTop: 4 }}>
          Files, folders, PDFs, images, videos, YouTube links, websites, or text snippets.
        </div>

        <div
          className="orbit-row"
          style={{ justifyContent: "center", marginTop: 12, flexWrap: "wrap" }}
        >
          <button
            type="button"
            className={`orbit-btn ${dropModeChoice === "shortcut" ? "orbit-btn-active" : ""}`}
            onClick={() => setDropModeChoice("shortcut")}
            title="Store original path without copying files"
          >
            <Link2 size={13} /> Shortcut Mode
          </button>
          <button
            type="button"
            className={`orbit-btn ${dropModeChoice === "copy" ? "orbit-btn-active" : ""}`}
            onClick={() => setDropModeChoice("copy")}
            title="Copy files into Pattu-Orbit managed storage"
          >
            <Clipboard size={13} /> Copy Mode
          </button>
        </div>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          void handleOpenTextOrUrl(quickInput);
        }}
        className="orbit-row"
      >
        <input
          className="orbit-input"
          value={quickInput}
          onChange={(e) => setQuickInput(e.target.value)}
          placeholder="Paste YouTube URL, website link, or note text and press Enter..."
        />
        <button type="submit" className="orbit-btn orbit-btn-primary">
          <Globe size={13} /> Open
        </button>
      </form>

      <div className="orbit-row" style={{ justifyContent: "center" }}>
        <button type="button" className="orbit-btn" onClick={() => handlePick(false)}>
          <FileUp size={13} /> Browse File
        </button>
        <button type="button" className="orbit-btn" onClick={() => handlePick(true)}>
          <FolderOpen size={13} /> Browse Folder
        </button>
      </div>

      {statusError && (
        <div style={{ color: "var(--warning)", fontSize: 12, textAlign: "center" }}>
          {statusError}
        </div>
      )}
    </div>
  );
};

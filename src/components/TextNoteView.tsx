import React, { useState } from "react";
import { Check, Copy, Save } from "lucide-react";
import type { FloatingWindowState } from "../types/orbit";
import { orbitApi } from "../services/ipc";

interface TextNoteViewProps {
  win: FloatingWindowState;
  onUpdated: () => void;
}

export const TextNoteView: React.FC<TextNoteViewProps> = ({ win, onUpdated }) => {
  const [text, setText] = useState(win.text_content ?? "");
  const [saved, setSaved] = useState(false);
  const [copied, setCopied] = useState(false);

  const handleSave = async () => {
    await orbitApi.updateWindowContent(win.id, {
      text_content: text,
      title: text.trim().split(/\r?\n/)[0].slice(0, 32) || win.title,
    });
    setSaved(true);
    setTimeout(() => setSaved(false), 1400);
    onUpdated();
  };

  const handleCopy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1200);
  };

  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        padding: 10,
        gap: 8,
        minHeight: 0,
      }}
    >
      <div className="orbit-row-between">
        <span style={{ color: "var(--text-secondary)", fontSize: 12 }}>
          Floating Text / Note
        </span>
        <div className="orbit-row">
          <button type="button" className="orbit-btn" onClick={handleCopy}>
            {copied ? <Check size={13} /> : <Copy size={13} />}
            {copied ? "Copied" : "Copy"}
          </button>
          <button
            type="button"
            className="orbit-btn orbit-btn-primary"
            onClick={handleSave}
          >
            <Save size={13} />
            {saved ? "Saved" : "Save"}
          </button>
        </div>
      </div>
      <textarea
        className="orbit-textarea orbit-selectable"
        style={{ flex: 1, resize: "none", lineHeight: 1.5 }}
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="Type or paste text here..."
      />
    </div>
  );
};

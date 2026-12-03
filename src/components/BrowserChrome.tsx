import React, { useEffect, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  ExternalLink,
  RefreshCw,
  Youtube,
} from "lucide-react";
import type { FloatingWindowState } from "../types/orbit";
import { orbitApi } from "../services/ipc";
import { validateAndParseUrl } from "../utils/url";

interface BrowserChromeProps {
  win: FloatingWindowState;
  onUpdated: () => void;
  onErrorVisibleChange?: (hasError: boolean) => void;
}

export const BrowserChrome: React.FC<BrowserChromeProps> = ({
  win,
  onUpdated,
  onErrorVisibleChange,
}) => {
  const browser = win.browser;
  const [address, setAddress] = useState(browser?.url ?? win.url ?? "");
  const [urlError, setUrlError] = useState<string | null>(null);

  useEffect(() => {
    setAddress(browser?.url ?? win.url ?? "");
  }, [browser?.url, win.url]);

  const activeError = urlError ?? browser?.error_message ?? null;

  useEffect(() => {
    onErrorVisibleChange?.(Boolean(activeError));
  }, [activeError, onErrorVisibleChange]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const parsed = validateAndParseUrl(address);
    if (!parsed.valid || !parsed.normalizedUrl) {
      setUrlError(parsed.error ?? "Invalid URL");
      return;
    }
    setUrlError(null);
    try {
      await orbitApi.browserNavigate(win.id, parsed.normalizedUrl);
      onUpdated();
    } catch (err) {
      setUrlError(String(err));
    }
  };

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        background: "var(--bg-elevated)",
        borderBottom: "1px solid var(--border-subtle)",
        padding: "4px 8px",
        gap: 4,
        minHeight: 36,
      }}
    >
      <form onSubmit={handleSubmit} className="orbit-row" style={{ gap: 5 }}>
        <button
          type="button"
          className="orbit-btn orbit-btn-icon"
          title="Back"
          onClick={() => orbitApi.browserBack(win.id)}
        >
          <ArrowLeft size={13} />
        </button>
        <button
          type="button"
          className="orbit-btn orbit-btn-icon"
          title="Forward"
          onClick={() => orbitApi.browserForward(win.id)}
        >
          <ArrowRight size={13} />
        </button>
        <button
          type="button"
          className="orbit-btn orbit-btn-icon"
          title="Refresh"
          onClick={() => orbitApi.browserRefresh(win.id)}
        >
          <RefreshCw size={13} />
        </button>
        <input
          className="orbit-input"
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          placeholder="https://..."
          style={{ padding: "4px 8px" }}
        />
        {browser?.loading && (
          <span className="orbit-badge" title="Loading page">
            Loading
          </span>
        )}
        {browser?.is_youtube && (
          <button
            type="button"
            className={`orbit-btn ${browser.youtube_embed_mode ? "orbit-btn-active" : ""}`}
            title="Switch between YouTube Embed Player and Full YouTube Page"
            onClick={async () => {
              await orbitApi.browserToggleYoutubeMode(win.id);
              onUpdated();
            }}
          >
            <Youtube size={13} />
            {browser.youtube_embed_mode ? "Embed" : "Watch"}
          </button>
        )}
        <button
          type="button"
          className="orbit-btn orbit-btn-icon"
          title="Fallback: Open this page in your default browser"
          onClick={() => {
            if (browser?.url || win.url) {
              void orbitApi.openExternalUrl(browser?.url ?? win.url ?? "");
            }
          }}
        >
          <ExternalLink size={13} />
        </button>
      </form>

      {activeError && (
        <div
          className="orbit-row-between"
          style={{
            padding: "8px 10px",
            borderRadius: "var(--radius-sm)",
            background: "rgba(248, 113, 113, 0.14)",
            color: "var(--danger)",
            fontSize: 11.5,
            gap: 8,
            flexWrap: "wrap",
          }}
        >
          <span className="orbit-row">
            <AlertCircle size={13} />
            {activeError}
          </span>
          <div className="orbit-row">
            <button
              type="button"
              className="orbit-btn"
              onClick={() => {
                setUrlError(null);
                void orbitApi.browserRefresh(win.id);
              }}
            >
              Retry
            </button>
            {(browser?.url || win.url) && (
              <button
                type="button"
                className="orbit-btn orbit-btn-primary"
                onClick={() =>
                  orbitApi.openExternalUrl(browser?.url ?? win.url ?? "")
                }
              >
                Open External Browser
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
};

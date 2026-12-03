import { describe, expect, it } from "vitest";
import {
  extractUrlFromDropData,
  extractYouTubeId,
  validateAndParseUrl,
} from "../utils/url";

describe("URL validation & YouTube parser", () => {
  it("normalizes valid domains and keeps http/https", () => {
    const res = validateAndParseUrl("example.com/docs");
    expect(res.valid).toBe(true);
    expect(res.normalizedUrl).toBe("https://example.com/docs");
    expect(res.isYouTube).toBe(false);
  });

  it("blocks dangerous non-http protocols", () => {
    for (const bad of [
      "javascript:alert(1)",
      "data:text/html,<script>1</script>",
      "file:///C:/Windows/System32",
      "vbscript:msgbox(1)",
      "",
    ]) {
      expect(validateAndParseUrl(bad).valid).toBe(false);
    }
  });

  it("extracts YouTube video IDs from watch, youtu.be, shorts, live, and embed URLs", () => {
    expect(
      extractYouTubeId(new URL("https://www.youtube.com/watch?v=dQw4w9WgXcQ"))
    ).toBe("dQw4w9WgXcQ");
    expect(extractYouTubeId(new URL("https://youtu.be/dQw4w9WgXcQ?t=42"))).toBe(
      "dQw4w9WgXcQ"
    );
    expect(
      extractYouTubeId(new URL("https://www.youtube.com/shorts/abcdefghijk"))
    ).toBe("abcdefghijk");
    expect(
      extractYouTubeId(new URL("https://www.youtube.com/live/xyz12345678"))
    ).toBe("xyz12345678");
    expect(
      validateAndParseUrl("https://youtu.be/dQw4w9WgXcQ").youtubeEmbedUrl
    ).toContain("https://www.youtube.com/embed/dQw4w9WgXcQ");
  });

  it("extracts dropped URLs from uri-list ignoring comments", () => {
    const found = extractUrlFromDropData(
      "# comment\r\nhttps://github.com/tauri-apps/tauri\r\n",
      undefined
    );
    expect(found).toBe("https://github.com/tauri-apps/tauri");
  });
});

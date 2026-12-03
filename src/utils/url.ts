export interface ParsedUrlResult {
  valid: boolean;
  normalizedUrl: string | null;
  isYouTube: boolean;
  youtubeId: string | null;
  youtubeEmbedUrl: string | null;
  youtubeWatchUrl: string | null;
  error?: string;
}

const BLOCKED_PROTOCOLS = new Set([
  "javascript:",
  "data:",
  "vbscript:",
  "file:",
  "blob:",
  "about:",
]);

export function validateAndParseUrl(rawInput: string): ParsedUrlResult {
  const trimmed = rawInput.trim();
  if (!trimmed) {
    return {
      valid: false,
      normalizedUrl: null,
      isYouTube: false,
      youtubeId: null,
      youtubeEmbedUrl: null,
      youtubeWatchUrl: null,
      error: "Please enter a website URL.",
    };
  }

  let candidate = trimmed;
  if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(candidate)) {
    // Support localhost or domain-like inputs without scheme
    if (
      candidate.startsWith("localhost") ||
      candidate.startsWith("127.0.0.1") ||
      candidate.includes(".")
    ) {
      candidate = `https://${candidate}`;
    } else {
      return {
        valid: false,
        normalizedUrl: null,
        isYouTube: false,
        youtubeId: null,
        youtubeEmbedUrl: null,
        youtubeWatchUrl: null,
        error: "Invalid URL. Enter a domain like https://example.com or youtube.com.",
      };
    }
  }

  let parsed: URL;
  try {
    parsed = new URL(candidate);
  } catch {
    return {
      valid: false,
      normalizedUrl: null,
      isYouTube: false,
      youtubeId: null,
      youtubeEmbedUrl: null,
      youtubeWatchUrl: null,
      error: "Malformed URL format.",
    };
  }

  const protocol = parsed.protocol.toLowerCase();
  if (BLOCKED_PROTOCOLS.has(protocol) || (protocol !== "http:" && protocol !== "https:")) {
    return {
      valid: false,
      normalizedUrl: null,
      isYouTube: false,
      youtubeId: null,
      youtubeEmbedUrl: null,
      youtubeWatchUrl: null,
      error: `Unsupported URL protocol "${protocol}". Only http:// and https:// are permitted.`,
    };
  }

  if (!parsed.hostname) {
    return {
      valid: false,
      normalizedUrl: null,
      isYouTube: false,
      youtubeId: null,
      youtubeEmbedUrl: null,
      youtubeWatchUrl: null,
      error: "URL is missing a host name.",
    };
  }

  const ytId = extractYouTubeId(parsed);
  const isYouTube = ytId !== null || isYouTubeHost(parsed.hostname);

  return {
    valid: true,
    normalizedUrl: parsed.toString(),
    isYouTube,
    youtubeId: ytId,
    youtubeEmbedUrl: ytId
      ? `https://www.youtube.com/embed/${ytId}?autoplay=0&rel=0&modestbranding=1`
      : null,
    youtubeWatchUrl: ytId ? `https://www.youtube.com/watch?v=${ytId}` : null,
  };
}

function isYouTubeHost(hostname: string): boolean {
  const host = hostname.toLowerCase();
  return (
    host === "youtube.com" ||
    host === "www.youtube.com" ||
    host === "m.youtube.com" ||
    host === "music.youtube.com" ||
    host === "youtu.be" ||
    host === "www.youtube-nocookie.com"
  );
}

export function extractYouTubeId(url: URL): string | null {
  const host = url.hostname.toLowerCase();
  if (!isYouTubeHost(host)) return null;

  if (host === "youtu.be") {
    const seg = url.pathname.split("/").filter(Boolean)[0];
    return isValidYouTubeId(seg) ? seg : null;
  }

  const vParam = url.searchParams.get("v");
  if (vParam && isValidYouTubeId(vParam)) {
    return vParam;
  }

  const parts = url.pathname.split("/").filter(Boolean);
  if (parts.length >= 2 && ["embed", "shorts", "live", "v"].includes(parts[0])) {
    return isValidYouTubeId(parts[1]) ? parts[1] : null;
  }

  return null;
}

function isValidYouTubeId(id: string | undefined): id is string {
  return Boolean(id && /^[a-zA-Z0-9_-]{6,20}$/.test(id));
}

export function extractUrlFromDropData(
  uriList: string | undefined,
  plainText: string | undefined
): string | null {
  if (uriList) {
    const lines = uriList
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l && !l.startsWith("#"));
    for (const line of lines) {
      const res = validateAndParseUrl(line);
      if (res.valid && res.normalizedUrl) return res.normalizedUrl;
    }
  }

  if (plainText) {
    const trimmed = plainText.trim();
    if (/^https?:\/\//i.test(trimmed)) {
      const res = validateAndParseUrl(trimmed);
      if (res.valid && res.normalizedUrl) return res.normalizedUrl;
    }
  }

  return null;
}

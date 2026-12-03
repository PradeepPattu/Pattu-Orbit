import { describe, expect, it } from "vitest";
import { basenameFromPath, formatBytes, formatTimestamp } from "../utils/format";

describe("Formatting helpers", () => {
  it("formats byte sizes across units", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
  });

  it("extracts Windows and POSIX basenames", () => {
    expect(basenameFromPath("C:\\Users\\Pattu\\Documents\\report.pdf")).toBe(
      "report.pdf"
    );
    expect(basenameFromPath("C:\\Projects\\orbit\\")).toBe("orbit");
  });

  it("handles empty or zero timestamps safely", () => {
    expect(formatTimestamp(0)).toBe("—");
    expect(formatTimestamp(1700000000000)).not.toBe("—");
  });
});

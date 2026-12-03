import { describe, expect, it } from "vitest";
import { orbitApi } from "../services/ipc";

describe("IPC API surface", () => {
  it("exposes all required window, browser, file, workspace, monitor, shortcut, and settings commands", () => {
    const requiredMethods: Array<keyof typeof orbitApi> = [
      "getAppStateSnapshot",
      "createFloatingWindow",
      "focusFloatingWindow",
      "closeFloatingWindow",
      "duplicateFloatingWindow",
      "setWindowPin",
      "setWindowLock",
      "setWindowOpacity",
      "setWindowMinimized",
      "setWindowFullscreen",
      "exitAllFullscreen",
      "moveResizeWindow",
      "snapWindow",
      "arrangeAllGrid",
      "moveWindowToMonitor",
      "browserNavigate",
      "browserBack",
      "browserForward",
      "browserRefresh",
      "browserToggleYoutubeMode",
      "openExternalUrl",
      "ingestDroppedPaths",
      "listDirectory",
      "getFileDetails",
      "readTextPreview",
      "renameFsEntry",
      "createWorkspace",
      "switchWorkspace",
      "renameWorkspace",
      "deleteWorkspace",
      "saveWorkspaceLayout",
      "restoreWorkspaceLayout",
      "listMonitors",
      "getSettings",
      "updateSettings",
      "listShortcuts",
      "updateShortcut",
      "getSystemStats",
    ];
    for (const key of requiredMethods) {
      expect(typeof orbitApi[key]).toBe("function");
    }
  });
});

import { describe, expect, it } from "vitest";
import { presetOf } from "../components/remote/DeviceCard";
import { logText } from "../components/remote/RemoteLog";
import { fitInto } from "../lib/mirrorRecorder";
import { speeds } from "../lib/remoteLinks";
import { REMOTE_PERMISSIONS, type RemoteLink } from "../types/api";
import { translate } from "../i18n";

const link = (sent: number, received: number): RemoteLink => ({ deviceId: "a", route: "wlan", delayMs: 3, sent, received, seconds: 1 });

describe("remote page", () => {
  it("makes speeds out of two measurements", () => {
    expect(speeds(undefined, link(5, 5), 2000)).toEqual({ down: 0, up: 0 });
    expect(speeds(link(1000, 0), link(3000, 5000), 2000)).toEqual({ down: 1000, up: 2500 });
    // The phone connected again: the counters start over.
    expect(speeds(link(1000, 9000), link(10, 10), 2000)).toEqual({ down: 0, up: 0 });
  });

  it("recognises the preset", () => {
    expect(presetOf({ permissions: ["view"] })).toBe("view");
    expect(presetOf({ permissions: [...REMOTE_PERMISSIONS] })).toBe("all");
    expect(presetOf({ permissions: ["view", "launch"], guestUntil: 1 })).toBe("guest");
    expect(presetOf({ permissions: ["view", "launch"] })).toBeNull();
  });

  it("has words for every entry of the log", () => {
    for (const action of ["connect", "guestOver", "launchGame", "launchProgram", "closeGame", "power", "lockPc", "downloadAdd", "downloadCancel", "clipboardGet", "clipboardSet", "mirrorStart", "screenStart", "fileOpen", "uploadFinish", "settingsSet", "ruleRun", "saveBackup", "guardianScan", "somethingNew"]) {
      const { key } = logText({ action, detail: null });
      expect(translate("de", key), action).not.toBe(key);
      expect(translate("en", key), action).not.toBe(key);
    }
    expect(logText({ action: "somethingNew", detail: null }).what).toBe("somethingNew");
  });

  it("keeps the whole picture when the phone is turned while recording", () => {
    expect(fitInto(1080, 2340, 1080, 2340)).toEqual({ x: 0, y: 0, w: 1080, h: 2340 });
    const r = fitInto(2340, 1080, 1080, 2340);
    expect(r.w).toBe(1080);
    expect(r.x).toBe(0);
    expect(r.y * 2 + r.h).toBeGreaterThanOrEqual(2339);
  });
});

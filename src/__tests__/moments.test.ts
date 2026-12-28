import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.stubGlobal("document", { documentElement: { dataset: {} } });
vi.mock("../lib/data", () => ({ isDemo: () => false, data: { getGame: (id: number) => Promise.resolve({ id, coverPath: "c" }) } }));

const { beginCredits, beginLaunch, endLaunch, launchGone, launchPhase, showsLaunch, useMoments } = await import("../stores/moments");
const { useSettings, DEFAULT_SETTINGS } = await import("../stores/settings");

const launch = () => useMoments.getState().launch;

describe("start animation", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useSettings.setState({ values: { ...DEFAULT_SETTINGS } });
    useMoments.setState({ launch: null, credits: null, milestones: [] });
  });
  afterEach(() => vi.useRealTimers());

  it("stays at least a moment, even if the game is there at once", async () => {
    let gone = false;
    expect(beginLaunch({ id: 1, title: "A" })).toBe(true);
    launchPhase(1, "running");
    void launchGone().then(() => (gone = true));
    await vi.advanceTimersByTimeAsync(2300);
    expect(launch()?.game?.id).toBe(1);
    expect(launch()?.leaving).toBe(false);
    await vi.advanceTimersByTimeAsync(700);
    expect(launch()).toBeNull();
    expect(gone).toBe(true);
  });
  it("does not wait forever for a launcher", async () => {
    beginLaunch({ id: 2, title: "B" });
    launchPhase(2, "waiting");
    await vi.advanceTimersByTimeAsync(11_000);
    expect(showsLaunch(2)).toBe(true);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(launch()).toBeNull();
  });
  it("goes at once after an error, and only for its own game", async () => {
    beginLaunch({ id: 3, title: "C" });
    endLaunch(9, true);
    expect(showsLaunch(3)).toBe(true);
    endLaunch(3, true);
    expect(launch()).toBeNull();
    await launchGone();
  });
  it("can be switched off", () => {
    useSettings.setState({ values: { ...DEFAULT_SETTINGS, launchAnimation: false } });
    expect(beginLaunch({ id: 4, title: "D" })).toBe(false);
    expect(launch()).toBeNull();
  });
  it("shows the credits only after a real round", () => {
    expect(beginCredits(7, 1, "A", 60)).toBe(false);
    expect(beginCredits(7, 1, "A", 3600)).toBe(true);
    expect(useMoments.getState().credits?.sessionId).toBe(7);
    // The next start clears them away.
    beginLaunch({ id: 5, title: "E" });
    expect(useMoments.getState().credits).toBeNull();
    useSettings.setState({ values: { ...DEFAULT_SETTINGS, sessionCredits: false } });
    expect(beginCredits(8, 1, "A", 3600)).toBe(false);
  });
});

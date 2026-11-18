// Tests for the window shell with the api module mocked: layout, version, selection, clock.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appVersion } from "./lib/api";
import { makeSession } from "./testing/session";

vi.mock("./lib/api", () => ({ appVersion: vi.fn() }));
// jsdom cannot run xterm.js: the terminal pane gets fakes.
vi.mock("./lib/terminal/defaults", async () => {
  const { fakeDeps } = await import("./testing/terminal");
  return { defaultDeps: fakeDeps().deps };
});
const mocked = vi.mocked(appVersion);

// Block body on purpose: a function returned from beforeEach is run as a teardown hook.
beforeEach(() => {
  mocked.mockReset();
});

afterEach(() => {
  vi.useRealTimers();
});

const title = () => screen.getByRole("heading", { level: 1 }).textContent;

describe("App", () => {
  it("renders both columns and drag regions, with a loading version", async () => {
    const pending = Promise.withResolvers<string>();
    mocked.mockReturnValue(pending.promise);
    const { container } = render(App);
    expect(screen.getByRole("complementary", { name: "Sessions" })).toBeTruthy();
    expect(screen.getByRole("main")).toBeTruthy();
    expect(container.querySelectorAll("[data-tauri-drag-region]")).toHaveLength(2);
    expect(screen.getByTestId("version").textContent).toBe("…");
    pending.resolve("0.1.0");
    await waitFor(() => expect(screen.getByTestId("version").textContent).toBe("v0.1.0"));
    expect(mocked).toHaveBeenCalledOnce();
  });

  it("says so when the version cannot be loaded", async () => {
    mocked.mockRejectedValue(new Error("no backend"));
    render(App);
    await waitFor(() =>
      expect(screen.getByTestId("version").textContent).toBe("Version unavailable"),
    );
  });

  it("opens on the longest waiting session and switches on click", async () => {
    mocked.mockResolvedValue("0.1.0");
    render(App);
    expect(title()).toBe("Raise the rate limit to 120");
    await fireEvent.click(screen.getByRole("button", { name: /Fix the flaky login test/ }));
    expect(title()).toBe("Fix the flaky login test");
  });

  it("opens on the empty state when nobody waits", () => {
    mocked.mockResolvedValue("0.1.0");
    render(App, { sessions: [makeSession({ status: "idle" })] });
    expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
    expect(screen.getByRole("main").textContent).toContain("Select a session on the left.");
  });

  it("explains how to start when there are no sessions", () => {
    mocked.mockResolvedValue("0.1.0");
    render(App, { sessions: [] });
    expect(screen.getByRole("main").textContent).toContain("No sessions yet.");
  });

  it("advances relative times every second", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    mocked.mockResolvedValue("0.1.0");
    const { unmount } = render(App);
    const state = () => document.querySelector(".state")!.textContent;
    expect(state()).toBe("Needs you · 4 min");
    await vi.advanceTimersByTimeAsync(60_000);
    expect(state()).toBe("Needs you · 5 min");
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
});

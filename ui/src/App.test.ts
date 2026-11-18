// Tests for the window shell with the backend mocked: layout, version, live list, selection, clock.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appVersion } from "./lib/api";
import { watchSessions } from "./lib/sessions/backend";
import { NOW, fakeWatch, makeSession, stoppedSession } from "./testing/session";

vi.mock("./lib/api", () => ({ appVersion: vi.fn() }));
vi.mock("./lib/sessions/backend", () => ({ watchSessions: vi.fn() }));
// jsdom cannot run xterm.js: the terminal pane gets fakes.
vi.mock("./lib/terminal/defaults", async () => {
  const { fakeDeps } = await import("./testing/terminal");
  return { defaultDeps: fakeDeps().deps };
});
const mocked = vi.mocked(appVersion);
let backend: ReturnType<typeof fakeWatch>;

const MIN = 60_000;
/** A synthetic list: two waiting sessions, one done, one stopped. */
const list = (now: number) => [
  makeSession({
    id: "rate",
    title: "Raise the rate limit to 120",
    status: "needs_you",
    since: now - 4 * MIN,
  }),
  makeSession({
    id: "style",
    title: "Review the style guide",
    project: "docs-site",
    status: "needs_you",
    since: now - MIN,
  }),
  makeSession({
    id: "flaky",
    title: "Fix the flaky login test",
    status: "done",
    since: now - 2 * MIN,
  }),
  stoppedSession({ id: "audit", title: "Audit the logging setup", since: now - 26 * 60 * MIN }),
];

// Block body on purpose: a function returned from beforeEach is run as a teardown hook.
beforeEach(() => {
  mocked.mockReset();
  mocked.mockResolvedValue("0.1.0");
  backend = fakeWatch();
  vi.mocked(watchSessions).mockImplementation(backend.watch);
});

afterEach(() => {
  vi.useRealTimers();
});

const title = () => screen.getByRole("heading", { level: 1 }).textContent;
const sidebarStatus = () =>
  screen.getByRole("navigation", { name: "Session list" }).textContent?.trim();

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

  it("subscribes once and loads quietly until the first list", () => {
    render(App);
    expect(watchSessions).toHaveBeenCalledOnce();
    expect(sidebarStatus()).toBe("Loading sessions…");
    expect(screen.getByRole("main").textContent?.trim()).toBe("");
  });

  it("opens on the longest waiting session and switches on click", async () => {
    render(App);
    backend.push(list(Date.now()));
    backend.ready();
    await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
    await fireEvent.click(screen.getByRole("button", { name: /Fix the flaky login test/ }));
    expect(title()).toBe("Fix the flaky login test");
  });

  it("keeps the selection by id when the list refreshes", async () => {
    render(App);
    backend.push(list(NOW));
    await fireEvent.click(await screen.findByRole("button", { name: /Fix the flaky login test/ }));
    const refreshed = list(NOW).map((s) => (s.id === "flaky" ? { ...s, title: "Renamed" } : s));
    backend.push(refreshed.reverse());
    await waitFor(() => expect(title()).toBe("Renamed"));
  });

  it("falls back to the longest waiting session when the selected one disappears", async () => {
    render(App);
    backend.push(list(NOW));
    await fireEvent.click(await screen.findByRole("button", { name: /Fix the flaky login test/ }));
    backend.push(list(NOW).filter((s) => s.id !== "flaky"));
    await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
  });

  it("opens on the empty state when nobody waits", async () => {
    render(App);
    backend.push([makeSession({ status: "idle" })]);
    await waitFor(() =>
      expect(screen.getByRole("main").textContent).toContain("Select a session on the left."),
    );
    expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
  });

  it("explains how to start when there are no sessions", async () => {
    render(App);
    backend.push([]);
    await waitFor(() => expect(screen.getByRole("main").textContent).toContain("No sessions yet."));
  });

  it("says so, without crashing, when there is no backend", async () => {
    render(App);
    backend.fail(new Error("window.__TAURI_INTERNALS__ is undefined"));
    await waitFor(() => expect(sidebarStatus()).toBe("Session list unavailable."));
    expect(screen.getByRole("status").title).toContain("__TAURI_INTERNALS__");
    expect(screen.getByRole("main").textContent).toContain("not available here");
  });

  it("advances relative times every second", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    const { unmount } = render(App);
    backend.push(list(Date.now()));
    await vi.advanceTimersByTimeAsync(0);
    const state = () => document.querySelector(".state")!.textContent;
    expect(state()).toBe("Needs you · 4 min");
    await vi.advanceTimersByTimeAsync(60_000);
    expect(state()).toBe("Needs you · 5 min");
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
});

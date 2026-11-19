// Tests for the window shell with the backend mocked: layout, version, live list, selection, opening and starting sessions, Open in VS Code, clock.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appVersion } from "./lib/backend/app";
import { openInEditor } from "./lib/backend/editor";
import { notify } from "./lib/backend/notify";
import {
  markSeen,
  newSession,
  openSession,
  watchSessions,
  type Opened,
} from "./lib/backend/sessions";
import { NOW, fakeWatch, makeSession, stoppedSession } from "./testing/session";
import type { fakeDeps } from "./testing/terminal";

vi.mock("./lib/backend/app", () => ({ appVersion: vi.fn() }));
vi.mock("./lib/backend/sessions", () => ({
  watchSessions: vi.fn(),
  openSession: vi.fn(),
  newSession: vi.fn(),
  markSeen: vi.fn(),
}));
vi.mock("./lib/backend/editor", () => ({ openInEditor: vi.fn() }));
vi.mock("./lib/backend/folder", () => ({ pickFolder: vi.fn() }));
vi.mock("./lib/backend/notify", () => ({ notify: vi.fn() }));
// jsdom cannot run xterm.js: the terminal pane gets fakes, reachable from the tests.
const terminals = vi.hoisted(() => ({ fake: null as ReturnType<typeof fakeDeps> | null }));
vi.mock("./lib/terminal/defaults", async () => {
  const { fakeDeps } = await import("./testing/terminal");
  terminals.fake = fakeDeps();
  return { defaultDeps: terminals.fake.deps };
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
  vi.mocked(openSession).mockReset();
  vi.mocked(openSession).mockImplementation((id) =>
    Promise.resolve({ result: "attach", tmuxSession: `pult-${id}`, started: false }),
  );
  vi.mocked(newSession).mockReset();
  vi.mocked(newSession).mockResolvedValue({
    result: "attach",
    tmuxSession: "pult-new",
    started: true,
  });
  vi.mocked(markSeen).mockReset();
  vi.mocked(markSeen).mockResolvedValue();
  vi.mocked(notify).mockReset();
  vi.mocked(notify).mockResolvedValue();
  vi.mocked(openInEditor).mockReset();
  vi.mocked(openInEditor).mockResolvedValue({ copied: "pult attach 3" });
});

afterEach(() => {
  vi.useRealTimers();
});

const title = () => screen.getByRole("heading", { level: 1 }).textContent;
const pane = () => screen.getByRole("region", { name: "Terminal" });
const row = (name: RegExp) => screen.getByRole("button", { name });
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

  it("opens the automatic first selection when it runs in tmux, and each clicked row once", async () => {
    render(App);
    backend.push(list(NOW));
    await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-rate"));
    expect(openSession).toHaveBeenCalledExactlyOnceWith("rate");
    backend.push(list(NOW)); // a refresh does not open it again
    await fireEvent.click(row(/Audit the logging setup/));
    await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-audit"));
    await fireEvent.click(row(/Audit the logging setup/));
    expect(vi.mocked(openSession).mock.calls).toEqual([["rate"], ["audit"]]);
  });

  it("does not start a session that the first selection picked but is not in tmux", async () => {
    render(App);
    backend.push([
      makeSession({
        id: "away",
        title: "Runs in a plain terminal",
        status: "needs_you",
        place: "terminal",
        tmuxSession: null,
      }),
    ]);
    await waitFor(() => expect(title()).toBe("Runs in a plain terminal"));
    expect(openSession).not.toHaveBeenCalled();
    expect(pane().textContent).toContain("Open in another terminal.");
    vi.mocked(openSession).mockResolvedValueOnce({
      result: "elsewhere",
      message: "It runs in Terminal.",
    });
    await fireEvent.click(screen.getByRole("button", { name: "Open session" }));
    await waitFor(() => expect(pane().textContent).toContain("It runs in Terminal."));
    expect(openSession).toHaveBeenCalledExactlyOnceWith("away");
  });

  it("ignores an answer for a row that is no longer selected", async () => {
    const slow = Promise.withResolvers<Opened>();
    vi.mocked(openSession).mockReturnValueOnce(slow.promise);
    render(App);
    backend.push(list(NOW));
    await waitFor(() => expect(screen.getByRole("status").textContent?.trim()).toBe("Opening…"));
    await fireEvent.click(row(/Fix the flaky login test/));
    await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-flaky"));
    slow.resolve({ result: "attach", tmuxSession: "pult-rate", started: false });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(pane().dataset.tmuxSession).toBe("pult-flaky");
    expect(screen.getAllByRole("region", { name: "Terminal" })).toHaveLength(1);
  });

  it("shows a failure to open and tries again", async () => {
    vi.mocked(openSession).mockRejectedValueOnce("session index failed");
    render(App);
    backend.push(list(NOW));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not open the session: session index failed");
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-rate"));
  });

  it("reopens a detached terminal through the backend", async () => {
    render(App);
    backend.push(list(NOW));
    await waitFor(() => expect(pane().dataset.state).toBe("ready"));
    await fireEvent.click(row(/Fix the flaky login test/));
    await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-flaky"));
    await waitFor(() => expect(pane().dataset.state).toBe("ready"));
    terminals.fake!.handlers.at(-1)!.onExit();
    await fireEvent.click(await screen.findByRole("button", { name: "Reconnect" }));
    await waitFor(() => expect(pane().dataset.state).toBe("ready"));
    expect(vi.mocked(openSession).mock.calls).toEqual([["rate"], ["flaky"], ["flaky"]]);
  });

  it("reports a viewed finished turn and notifies when a session starts waiting", async () => {
    render(App);
    backend.push(list(NOW));
    await fireEvent.click(await screen.findByRole("button", { name: /Fix the flaky login test/ }));
    expect(markSeen).toHaveBeenCalledExactlyOnceWith("flaky");
    expect(notify).not.toHaveBeenCalled();
    const asking = makeSession({ id: "new", title: "Pick a name", status: "needs_you" });
    backend.push([...list(NOW), asking]);
    await waitFor(() =>
      expect(notify).toHaveBeenCalledExactlyOnceWith("Pick a name", "Needs you · acme-api"),
    );
  });

  it("opens the selected session in VS Code and drops the notice on another selection", async () => {
    render(App);
    backend.push(list(Date.now()));
    backend.ready();
    await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
    await fireEvent.click(screen.getByRole("button", { name: "Open in VS Code" }));
    expect(openInEditor).toHaveBeenCalledExactlyOnceWith("rate");
    const notice = await screen.findByText(/^Opened in VS Code\. Copied: pult attach 3/);
    expect(notice.getAttribute("role")).toBe("status");
    await fireEvent.click(screen.getByRole("button", { name: /Fix the flaky login test/ }));
    expect(screen.queryByText(/^Opened in VS Code/)).toBeNull();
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

  describe("New session", () => {
    const dialog = () => screen.queryByRole("dialog", { name: "New session" });
    // jsdom has no `inert` attribute; Svelte sets the property, which a browser reflects.
    const inert = () => document.querySelector<HTMLElement>(".shell")!.inert;

    it("opens the dialog with the recent folders on click and ⌘N, and closes it", async () => {
      render(App);
      backend.push(list(NOW));
      const button = await screen.findByRole("button", { name: "New session" });
      await fireEvent.click(button);
      expect(dialog()).toBeTruthy();
      expect(inert()).toBe(true);
      // Every synthetic session shares one folder: it is listed once.
      expect(screen.getAllByRole("option").map((o) => o.title)).toEqual(["/work/acme-api"]);
      await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      expect(dialog()).toBeNull();
      expect(inert()).toBe(false);
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "n", metaKey: true }));
      await waitFor(() => expect(dialog()).toBeTruthy());
    });

    it("starts a session, shows its terminal with nothing selected, then selects its row", async () => {
      render(App);
      backend.push(list(NOW));
      await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
      await fireEvent.click(screen.getByRole("button", { name: "New session" }));
      await fireEvent.click(screen.getByRole("option", { name: /acme-api/ }));
      await fireEvent.input(screen.getByRole("textbox", { name: "Launch options" }), {
        target: { value: "--model opus" },
      });
      await fireEvent.click(screen.getByRole("button", { name: "Start" }));
      await waitFor(() => expect(dialog()).toBeNull());
      expect(newSession).toHaveBeenCalledExactlyOnceWith("/work/acme-api", ["--model", "opus"]);
      expect(pane().dataset.tmuxSession).toBe("pult-new");
      expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
      backend.push(list(NOW)); // not in the list yet: still nothing selected
      expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
      const started = makeSession({ id: "fresh", title: "New conversation", tmuxSession: "pult-new" });
      vi.mocked(openSession).mockResolvedValueOnce({
        result: "attach",
        tmuxSession: "pult-new",
        started: false,
      });
      backend.push([started, ...list(NOW)]);
      await waitFor(() => expect(title()).toBe("New conversation"));
      expect(pane().dataset.tmuxSession).toBe("pult-new");
      expect(vi.mocked(openSession).mock.calls).toEqual([["rate"], ["fresh"]]);
      expect(terminals.fake!.open.mock.calls.filter(([t]) => t === "pult-new")).toHaveLength(1);
    });

    it("keeps the dialog open with the backend's answer when nothing was started", async () => {
      vi.mocked(newSession).mockResolvedValueOnce({
        result: "unknown",
        message: "claude was not found.",
      });
      render(App);
      backend.push(list(NOW));
      await fireEvent.click(await screen.findByRole("button", { name: "New session" }));
      await fireEvent.click(screen.getByRole("option", { name: /acme-api/ }));
      await fireEvent.click(screen.getByRole("button", { name: "Start" }));
      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toBe("claude was not found.");
      expect(dialog()).toBeTruthy();
      expect(newSession).toHaveBeenCalledExactlyOnceWith("/work/acme-api", []);
    });
  });
});

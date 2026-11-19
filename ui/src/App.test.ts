// Tests for the window shell with the backend mocked: layout, version, live list, selection, opening and starting sessions, Open in VS Code, rename, archive from the header and from a row, remove of a background job, shortcuts and their hints, clock, settings.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { appVersion } from "./lib/backend/app";
import { openInEditor } from "./lib/backend/editor";
import { notify } from "./lib/backend/notify";
import { DEFAULT_PREFS, getPrefs, setPrefs } from "./lib/backend/prefs";
import {
  archiveSession,
  markSeen,
  newSession,
  openSession,
  removeSession,
  renameSession,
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
  renameSession: vi.fn(),
  archiveSession: vi.fn(),
  removeSession: vi.fn(),
}));
vi.mock("./lib/backend/editor", () => ({ openInEditor: vi.fn() }));
vi.mock("./lib/backend/folder", () => ({ pickFolder: vi.fn() }));
vi.mock("./lib/backend/notify", () => ({ notify: vi.fn() }));
vi.mock("./lib/backend/prefs", async (original) => ({
  ...(await original<typeof import("./lib/backend/prefs")>()),
  getPrefs: vi.fn(),
  setPrefs: vi.fn(),
}));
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
/** A synthetic list: two waiting sessions, one done, one stopped (history, behind "History (1)"). */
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
  vi.mocked(renameSession).mockReset();
  vi.mocked(renameSession).mockResolvedValue();
  vi.mocked(archiveSession).mockReset();
  vi.mocked(archiveSession).mockResolvedValue();
  vi.mocked(removeSession).mockReset();
  vi.mocked(removeSession).mockResolvedValue("Session removed");
  vi.mocked(openInEditor).mockReset();
  vi.mocked(openInEditor).mockResolvedValue({ copied: "pult attach 3" });
  vi.mocked(getPrefs).mockReset();
  vi.mocked(getPrefs).mockResolvedValue({ ...DEFAULT_PREFS });
  vi.mocked(setPrefs).mockReset();
  vi.mocked(setPrefs).mockImplementation((prefs) => Promise.resolve(prefs));
});

afterEach(() => {
  vi.useRealTimers();
});

const title = () => screen.getByRole("heading", { level: 1 }).textContent;
/** The pane, whose header holds the selected session's actions (the rows have their own). */
const header = () => within(screen.getByRole("main"));
const pane = () => screen.getByRole("region", { name: "Terminal" });
const row = (name: RegExp) => screen.getByRole("button", { name });
/** Shows the history sessions too ("History (N)" below the list). */
const showHistory = async () =>
  fireEvent.click(await screen.findByRole("button", { name: /^History \(\d+\)$/ }));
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
    await showHistory();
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

  it("renames the selected session in place, and shows why it failed", async () => {
    render(App);
    backend.push(list(NOW));
    await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
    await fireEvent.dblClick(screen.getByRole("heading", { level: 1 }));
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Session title" });
    field.value = "  Raise it to 200 ";
    await fireEvent.keyDown(field, { key: "Enter" });
    expect(renameSession).toHaveBeenCalledExactlyOnceWith("rate", "Raise it to 200");
    vi.mocked(renameSession).mockRejectedValueOnce("Cannot rename the session: disk full");
    await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    await fireEvent.keyDown(screen.getByRole("textbox", { name: "Session title" }), { key: "Enter" });
    expect(renameSession).toHaveBeenCalledTimes(1); // unchanged: nothing sent
    await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    const again = screen.getByRole<HTMLInputElement>("textbox", { name: "Session title" });
    again.value = "";
    await fireEvent.keyDown(again, { key: "Enter" });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Cannot rename the session: disk full");
    expect(vi.mocked(renameSession).mock.calls.at(-1)).toEqual(["rate", ""]);
  });

  it("archives a stopped session, empties the pane, and shows it again on request", async () => {
    render(App);
    backend.push(list(NOW));
    await showHistory();
    await fireEvent.click(await screen.findByRole("button", { name: /Audit the logging setup/ }));
    await fireEvent.click(header().getByRole("button", { name: "Archive" }));
    expect(archiveSession).toHaveBeenCalledExactlyOnceWith("audit", true);
    const archived = list(NOW).map((s) => (s.id === "audit" ? { ...s, archived: true } : s));
    backend.push(archived);
    await waitFor(() => expect(screen.queryByRole("heading", { level: 1 })).toBeNull());
    expect(screen.queryByRole("button", { name: /Audit the logging setup/ })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Archived (1)" }));
    await fireEvent.click(screen.getByRole("button", { name: /Audit the logging setup/ }));
    await fireEvent.click(header().getByRole("button", { name: "Unarchive" }));
    expect(archiveSession).toHaveBeenLastCalledWith("audit", false);
  });

  it("removes a stopped background job from the header after a confirming click", async () => {
    render(App);
    const job = { id: "0c3f563e", state: "done", summary: null } as const;
    backend.push([...list(NOW), stoppedSession({ id: "bg", title: "Nightly report", job })]);
    await fireEvent.click(await screen.findByRole("button", { name: /Nightly report/ }));
    await fireEvent.click(header().getByRole("button", { name: "Remove" }));
    expect(removeSession).not.toHaveBeenCalled();
    await fireEvent.click(header().getByRole("button", { name: "Confirm remove" }));
    expect(removeSession).toHaveBeenCalledExactlyOnceWith("bg");
    expect((await header().findByRole("status")).textContent).toBe("Session removed");
    expect(header().getByRole("button", { name: "Remove" })).toBeTruthy();
  });

  it("archives a stopped session from its row without opening it", async () => {
    render(App);
    backend.push(list(NOW));
    const rows = within(await screen.findByRole("navigation", { name: "Session list" }));
    await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
    await showHistory();
    // Only the stopped row has the button; the others are running.
    await fireEvent.click(rows.getByRole("button", { name: "Archive" }));
    expect(archiveSession).toHaveBeenCalledExactlyOnceWith("audit", true);
    expect(title()).toBe("Raise the rate limit to 120");
    expect(vi.mocked(openSession).mock.calls).toEqual([["rate"]]);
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

  describe("shortcuts", () => {
    const press = (key: string, init: KeyboardEventInit = {}, target: EventTarget = window) => {
      const event = new KeyboardEvent("keydown", {
        key,
        metaKey: true,
        bubbles: true,
        cancelable: true,
        ...init,
      });
      target.dispatchEvent(event);
      return event;
    };
    const ready = async () => {
      render(App);
      backend.push(list(NOW));
      await waitFor(() => expect(pane().dataset.state).toBe("ready"));
    };

    it("opens the n-th row of the sidebar's order on ⌘n, from the terminal too, without typing it", async () => {
      await ready();
      // The order on screen: rate, style (Needs you), then flaky (acme-api); audit is history.
      const term = terminals.fake!.terms.at(-1)!;
      const event = press("3", {}, pane());
      expect(term.keyHandler!(event)).toBe(false); // xterm.js leaves it alone
      expect(event.defaultPrevented).toBe(true);
      await waitFor(() => expect(title()).toBe("Fix the flaky login test"));
      press("2");
      await waitFor(() => expect(title()).toBe("Review the style guide"));
      expect(press("7").defaultPrevented).toBe(true); // no seventh row: nothing happens
      expect(title()).toBe("Review the style guide");
      expect(terminals.fake!.connection.write).not.toHaveBeenCalled();
    });

    it("follows the search, and ignores ⌘ with another modifier", async () => {
      await ready();
      await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "audit" } });
      expect(press("1", { shiftKey: true }).defaultPrevented).toBe(false);
      expect(press("1", { altKey: true }).defaultPrevented).toBe(false);
      expect(title()).toBe("Raise the rate limit to 120");
      press("1");
      await waitFor(() => expect(title()).toBe("Audit the logging setup"));
    });

    it("jumps to the longest waiting session on ⌘0", async () => {
      await ready();
      await fireEvent.click(row(/Fix the flaky login test/));
      press("0");
      await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
    });

    it("focuses the search with ⌘K, and Esc clears it", async () => {
      await ready();
      const box = screen.getByRole<HTMLInputElement>("searchbox");
      await fireEvent.input(box, { target: { value: "style" } });
      expect(screen.getAllByRole("listitem")).toHaveLength(1);
      expect(press("k").defaultPrevented).toBe(true);
      expect(document.activeElement).toBe(box);
      expect([box.selectionStart, box.selectionEnd]).toEqual([0, 5]);
      await fireEvent.keyDown(box, { key: "Escape" });
      await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(3)); // history hidden
      expect(document.activeElement).not.toBe(box);
    });

    it("shows the row digits while ⌘ is held", async () => {
      await ready();
      press("Meta");
      await waitFor(() => expect(document.querySelectorAll(".when.hint")).toHaveLength(3));
      window.dispatchEvent(new KeyboardEvent("keyup", { key: "Meta" }));
      await waitFor(() => expect(document.querySelectorAll(".when.hint")).toHaveLength(0));
    });

    it("do nothing while a title is being edited", async () => {
      await ready();
      await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
      const field = screen.getByRole("textbox", { name: "Session title" });
      for (const key of ["1", "0", "k", "n", ","]) {
        expect(press(key, {}, field).defaultPrevented, key).toBe(false);
      }
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(document.activeElement).toBe(field);
    });

    it("do nothing while the dialog is open, and show no hints", async () => {
      await ready();
      await fireEvent.click(screen.getByRole("button", { name: "New session" }));
      for (const key of ["1", "0", "k", "n"]) {
        expect(press(key).defaultPrevented, key).toBe(false);
      }
      press("Meta");
      await new Promise((resolve) => setTimeout(resolve, 450));
      expect(document.querySelectorAll(".when.hint")).toHaveLength(0);
      expect(title()).toBe("Raise the rate limit to 120");
      expect(document.activeElement).not.toBe(screen.getByRole("searchbox"));
      expect(screen.getByRole("dialog", { name: "New session" })).toBeTruthy();
    });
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

  describe("settings", () => {
    const dialog = () => screen.queryByRole("dialog", { name: "Settings" });
    const many = (now: number) =>
      Array.from({ length: 4 }, (_, i) =>
        stoppedSession({ id: `old${i}`, title: `Old task ${i}`, since: now - i * MIN }),
      );
    const history = () =>
      screen.getByRole<HTMLInputElement>("spinbutton", { name: "History sessions shown per project" });

    it("loads the preferences once, and the history limit follows them", async () => {
      vi.mocked(getPrefs).mockResolvedValueOnce({ ...DEFAULT_PREFS, historyPerProject: 2 });
      render(App);
      backend.push(many(NOW));
      await showHistory();
      await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(2));
      expect(getPrefs).toHaveBeenCalledOnce();
      expect(screen.getByRole("button", { name: /Show all/ })).toBeTruthy();
    });

    it("opens with ⌘, and the Settings button, pausing the shortcuts, and cancels with Esc", async () => {
      render(App);
      backend.push(list(NOW));
      await waitFor(() => expect(title()).toBe("Raise the rate limit to 120"));
      window.dispatchEvent(new KeyboardEvent("keydown", { key: ",", metaKey: true }));
      await waitFor(() => expect(dialog()).toBeTruthy());
      expect(document.querySelector<HTMLElement>(".shell")!.inert).toBe(true);
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "2", metaKey: true }));
      expect(title()).toBe("Raise the rate limit to 120");
      await fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() => expect(dialog()).toBeNull());
      await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
      expect(dialog()).toBeTruthy();
      expect(setPrefs).not.toHaveBeenCalled();
    });

    it("saves: the history limit and notifications at once, the terminal's Option key too", async () => {
      render(App);
      backend.push([...many(NOW), makeSession({ id: "live", title: "Live one", status: "idle" })]);
      await showHistory();
      await fireEvent.click(await screen.findByRole("button", { name: /Live one/ }));
      await waitFor(() => expect(pane().dataset.tmuxSession).toBe("pult-live"));
      await waitFor(() => expect(pane().dataset.state).toBe("ready"));
      const term = terminals.fake!.terms.at(-1)!;
      expect(term.options.macOptionIsMeta).toBe(true);
      await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
      await fireEvent.click(screen.getByRole("checkbox", { name: "Option key is Meta in the terminal" }));
      await fireEvent.click(screen.getByRole("checkbox", { name: "Notify when a session needs you" }));
      await fireEvent.click(screen.getByRole("radio", { name: "DOM" }));
      await fireEvent.input(history(), { target: { value: "1" } });
      await fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await waitFor(() => expect(dialog()).toBeNull());
      expect(setPrefs).toHaveBeenCalledExactlyOnceWith({
        optionIsMeta: false,
        renderer: "dom",
        notifications: false,
        historyPerProject: 1,
      });
      expect(term.options.macOptionIsMeta).toBe(false);
      expect(screen.getAllByRole("listitem")).toHaveLength(2); // the live one and the latest stopped one
      backend.push([...many(NOW), makeSession({ id: "ask", title: "Asks", status: "needs_you" })]);
      await waitFor(() => expect(screen.getByRole("region", { name: "Needs you" })).toBeTruthy());
      expect(notify).not.toHaveBeenCalled();
    });

    it("keeps the dialog open with the reason when saving fails, and forgets it on reopening", async () => {
      vi.mocked(setPrefs).mockRejectedValueOnce("Cannot save the settings: disk full");
      render(App);
      backend.push(list(NOW));
      await fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
      await fireEvent.click(screen.getByRole("button", { name: "Save" }));
      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toBe("Cannot save the settings: disk full");
      expect(dialog()).toBeTruthy();
      await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
      expect(screen.queryByRole("alert")).toBeNull();
    });
  });
});

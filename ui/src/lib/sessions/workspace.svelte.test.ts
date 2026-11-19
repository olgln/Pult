// Tests for the window's sessions: automatic and explicit opens, "Open in VS Code", rename and archive for the selection or any row, remove with its confirming click, the session shortcuts, starting a new session and selecting its row once listed, seen turns, notifications, the preferences and the settings dialog.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Opened } from "../backend/sessions";
import { SessionList } from "./list/list.svelte";
import type { Archive } from "./labels/archive";
import type { Rename } from "./labels/rename.svelte";
import type { Remove } from "./labels/remover.svelte";
import type { OpenInEditor } from "./open/editor";
import { SessionOpener } from "./open/opener.svelte";
import { Workspace, type MarkSeen, type NewSession } from "./workspace.svelte";
import type { Notify } from "../backend/notify";
import { DEFAULT_PREFS, type Prefs } from "../backend/prefs";
import { Preferences } from "../ui/prefs.svelte";
import { NOW, fakeWatch, makeSession, stoppedSession } from "../../testing/session";

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup() {
  const backend = fakeWatch();
  const open = vi.fn((id: string) =>
    Promise.resolve<Opened>({ result: "attach", tmuxSession: `pult-${id}`, started: false }),
  );
  const create = vi.fn<NewSession>(() =>
    Promise.resolve({ result: "attach", tmuxSession: "pult-new", started: true }),
  );
  const markSeen = vi.fn<MarkSeen>(() => Promise.resolve());
  const notify = vi.fn<Notify>(() => Promise.resolve());
  const openInEditor = vi.fn<OpenInEditor>(() => Promise.resolve({ copied: null }));
  const rename = vi.fn<Rename>(() => Promise.resolve());
  const archive = vi.fn<Archive>(() => Promise.resolve());
  const remove = vi.fn<Remove>(() => Promise.resolve("Session removed"));
  const getPrefs = vi.fn(() => Promise.resolve<Prefs>({ ...DEFAULT_PREFS, historyPerProject: 2 }));
  const setPrefs = vi.fn((next: Prefs) => Promise.resolve(next));
  const prefs = new Preferences({ get: getPrefs, set: setPrefs });
  let workspace: Workspace;
  const stop = $effect.root(() => {
    workspace = new Workspace({
      list: new SessionList(backend.watch),
      opener: new SessionOpener(open),
      create,
      seen: markSeen,
      alert: notify,
      openInEditor,
      rename,
      archive,
      remove,
      prefs,
    });
  });
  flushSync(); // the effects, the focus listeners among them, are set up
  workspace!.list.start();
  const mocks = { open, create, markSeen, notify, openInEditor, rename, archive, remove, getPrefs, setPrefs };
  return { backend, ...mocks, workspace: workspace!, stop };
}

const focus = (event: "focus" | "blur") => {
  window.dispatchEvent(new Event(event));
  flushSync();
};

describe("Workspace", () => {
  it("opens an automatic selection only when it runs in tmux, and a clicked row always", async () => {
    const { backend, open, workspace, stop } = setup();
    const waiting = makeSession({ id: "w", status: "needs_you" });
    const stopped = stoppedSession({ id: "s" });
    backend.push([waiting, stopped]);
    flushSync();
    expect(open).toHaveBeenCalledExactlyOnceWith("w");
    workspace.choose("s");
    expect(workspace.list.selectedId).toBe("s");
    expect(open.mock.calls).toEqual([["w"], ["s"]]);
    await settle();
    expect(workspace.opener.pane).toEqual({ kind: "terminal", id: "s", tmuxSession: "pult-s" });
    stop();
  });

  it("offers the recent folders of the list", () => {
    const { backend, workspace, stop } = setup();
    backend.push([makeSession()]);
    expect(workspace.folders).toEqual([{ cwd: "/work/acme-api", project: "acme-api" }]);
    stop();
  });

  it("closes the dialog on a start, shows the new terminal, then selects its row", async () => {
    const { backend, create, workspace, stop } = setup();
    backend.push([makeSession({ status: "needs_you" })]);
    flushSync();
    workspace.creating = true;
    expect(await workspace.start("/work/acme-api", ["--model", "opus"])).toBeNull();
    expect(create).toHaveBeenCalledExactlyOnceWith("/work/acme-api", ["--model", "opus"]);
    expect(workspace.creating).toBe(false);
    expect(workspace.list.selectedId).toBeNull();
    expect(workspace.opener.pane).toEqual({ kind: "new", tmuxSession: "pult-new" });
    backend.push([makeSession({ id: "fresh", tmuxSession: "pult-new" })]);
    flushSync();
    expect(workspace.list.selectedId).toBe("fresh");
    stop();
  });

  it("keeps the dialog open with the backend's answer when nothing started", async () => {
    const { create, workspace, stop } = setup();
    create.mockResolvedValueOnce({ result: "unknown", message: "claude was not found." });
    workspace.creating = true;
    expect(await workspace.start("/work/acme-api", [])).toBe("claude was not found.");
    expect(workspace.creating).toBe(true);
    stop();
  });

  it("opens the selected session in VS Code and drops its notice once another is selected", async () => {
    const { backend, openInEditor, workspace, stop } = setup();
    workspace.openInEditor();
    expect(openInEditor).not.toHaveBeenCalled();
    backend.push([makeSession({ id: "a", status: "needs_you" }), makeSession({ id: "b" })]);
    flushSync();
    workspace.openInEditor();
    await settle();
    expect(openInEditor).toHaveBeenCalledExactlyOnceWith("a");
    expect(workspace.notice.shown).toEqual({ id: "a", text: "Opened in VS Code.", error: false });
    workspace.choose("b");
    flushSync();
    expect(workspace.notice.shown).toBeNull();
    stop();
  });

  describe("rename", () => {
    it("edits the selected title, closes the field with another selection, and pauses shortcuts", async () => {
      const { backend, rename, workspace, stop } = setup();
      backend.push([makeSession({ id: "a", title: "Alpha", status: "needs_you" }), makeSession({ id: "b" })]);
      flushSync();
      expect(workspace.shortcutsPaused).toBe(false);
      workspace.renamer.start("a");
      expect(workspace.shortcutsPaused).toBe(true);
      workspace.choose("b");
      flushSync();
      expect(workspace.renamer.editing).toBeNull();
      workspace.choose("a");
      flushSync();
      workspace.renamer.start("a");
      await workspace.renamer.save(workspace.list.selected!, "Beta");
      expect(rename).toHaveBeenCalledExactlyOnceWith("a", "Beta");
      workspace.creating = true;
      expect(workspace.shortcutsPaused).toBe(true);
      stop();
    });

    it("shows a failure in the header notice of that session", async () => {
      const { backend, rename, workspace, stop } = setup();
      rename.mockRejectedValueOnce("Cannot rename the session: disk full");
      backend.push([makeSession({ id: "a", status: "needs_you" })]);
      flushSync();
      workspace.renamer.start("a");
      await workspace.renamer.save(workspace.list.selected!, "Beta");
      expect(workspace.notice.shown).toEqual({
        id: "a",
        text: "Cannot rename the session: disk full",
        error: true,
      });
      stop();
    });
  });

  describe("remove", () => {
    const job = { id: "0c3f563e", state: "done", summary: null } as const;
    const bg = stoppedSession({ id: "bg", job });

    it("removes the selected job session on the second click and shows the message", async () => {
      const { backend, remove, workspace, stop } = setup();
      backend.push([bg, stoppedSession({ id: "other", job })]);
      workspace.choose("bg");
      flushSync();
      await workspace.remover.click(workspace.list.selected);
      expect(workspace.remover.armed).toBe("bg");
      await workspace.remover.click(workspace.list.selected);
      expect(remove).toHaveBeenCalledExactlyOnceWith("bg");
      expect(workspace.notice.shown).toEqual({ id: "bg", text: "Session removed", error: false });
      stop();
    });

    it("asks again after the selection changed", async () => {
      const { backend, remove, workspace, stop } = setup();
      backend.push([bg, stoppedSession({ id: "other", job })]);
      workspace.choose("bg");
      flushSync();
      await workspace.remover.click(workspace.list.selected);
      workspace.choose("other");
      flushSync();
      expect(workspace.remover.armed).toBeNull();
      workspace.choose("bg");
      flushSync();
      await workspace.remover.click(workspace.list.selected);
      expect(remove).not.toHaveBeenCalled();
      stop();
    });
  });

  describe("archive", () => {
    const old = stoppedSession({ id: "old", title: "Old" });

    it("archives the selected stopped session and then selects nothing", async () => {
      const { backend, archive, workspace, stop } = setup();
      await workspace.toggleArchive();
      backend.push([old, makeSession({ id: "live" })]);
      workspace.choose("old");
      flushSync();
      await workspace.toggleArchive();
      expect(archive).toHaveBeenCalledExactlyOnceWith("old", true);
      backend.push([{ ...old, archived: true }, makeSession({ id: "live" })]);
      flushSync();
      expect(workspace.list.selectedId).toBeNull();
      expect(workspace.opener.pane).toEqual({ kind: "none" });
      stop();
    });

    it("keeps an archived session selected while it runs again, and lets go once it stops", () => {
      const { backend, workspace, stop } = setup();
      const back = makeSession({ id: "back", status: "working", archived: true });
      backend.push([back]);
      workspace.choose("back");
      flushSync();
      expect(workspace.view.order.map((s) => s.id)).toEqual(["back"]);
      backend.push([stoppedSession({ id: "back", archived: true })]);
      flushSync();
      expect(workspace.list.selectedId).toBeNull();
      stop();
    });

    it("keeps a history session selected when the history is hidden again", () => {
      const { backend, workspace, stop } = setup();
      backend.push([old, makeSession({ id: "live" })]);
      workspace.view.toggleHistory();
      workspace.choose("old");
      flushSync();
      workspace.view.toggleHistory();
      flushSync();
      expect(workspace.view.order.map((s) => s.id)).toEqual(["live"]);
      expect(workspace.list.selectedId).toBe("old");
      stop();
    });

    it("keeps an archived session selected while archived sessions are shown, and unarchives it", async () => {
      const { backend, archive, workspace, stop } = setup();
      workspace.view.toggleArchived();
      backend.push([{ ...old, archived: true }]);
      workspace.choose("old");
      flushSync();
      expect(workspace.list.selectedId).toBe("old");
      await workspace.toggleArchive();
      expect(archive).toHaveBeenCalledExactlyOnceWith("old", false);
      workspace.view.toggleArchived(); // hiding them lets go of the selection
      flushSync();
      expect(workspace.list.selectedId).toBeNull();
      stop();
    });

    it("does not archive a live session, and shows a failure", async () => {
      const { backend, archive, workspace, stop } = setup();
      backend.push([makeSession({ id: "live", status: "needs_you" }), old]);
      flushSync();
      await workspace.toggleArchive();
      expect(archive).not.toHaveBeenCalled();
      archive.mockRejectedValueOnce("Cannot archive the session: disk full");
      workspace.choose("old");
      flushSync();
      await workspace.toggleArchive();
      const text = "Cannot archive the session: disk full";
      expect(workspace.notice.shown).toEqual({ id: "old", text, error: true });
      stop();
    });

    it("archives a row that is not selected without selecting or opening it", async () => {
      const { backend, archive, open, workspace, stop } = setup();
      backend.push([makeSession({ id: "live", status: "needs_you" }), old]);
      flushSync();
      expect(workspace.list.selectedId).toBe("live");
      await workspace.toggleArchiveOf("old");
      expect(archive).toHaveBeenCalledExactlyOnceWith("old", true);
      expect(workspace.list.selectedId).toBe("live");
      expect(open).toHaveBeenCalledExactlyOnceWith("live");
      stop();
    });

    it("ignores a row that may not be archived or is not in the list", async () => {
      const { backend, archive, workspace, stop } = setup();
      backend.push([makeSession({ id: "live", status: "working" })]);
      flushSync();
      await workspace.toggleArchiveOf("live");
      await workspace.toggleArchiveOf("gone");
      expect(archive).not.toHaveBeenCalled();
      stop();
    });

    it("shows a row's failure only while that row is selected", async () => {
      const { backend, archive, workspace, stop } = setup();
      backend.push([makeSession({ id: "live", status: "needs_you" }), old]);
      flushSync();
      archive.mockRejectedValueOnce("Cannot archive the session: disk full");
      await workspace.toggleArchiveOf("old");
      expect(workspace.notice.shown).toBeNull();
      stop();
    });
  });

  describe("shortcuts", () => {
    const MIN = 60_000;
    const list = [
      makeSession({ id: "late", project: "docs-site", status: "needs_you", since: NOW - MIN }),
      makeSession({ id: "early", project: "zeta", status: "needs_you", since: NOW - 3 * MIN }),
      makeSession({ id: "busy", title: "Busy", project: "acme-api", status: "working" }),
      stoppedSession({ id: "old", title: "Old", project: "acme-api" }),
    ];

    it("opens the dialog on ⌘N", () => {
      const { workspace, stop } = setup();
      workspace.shortcut({ kind: "new" });
      expect(workspace.creating).toBe(true);
      expect(workspace.dialogOpen).toBe(true);
      expect(workspace.shortcutsPaused).toBe(true);
      stop();
    });

    it("opens the settings on ⌘, without the last save's failure, and pauses the shortcuts", async () => {
      const { setPrefs, workspace, stop } = setup();
      setPrefs.mockRejectedValueOnce("Cannot save the settings: disk full");
      await workspace.prefs.save(DEFAULT_PREFS);
      expect(workspace.prefs.error).not.toBeNull();
      expect(workspace.dialogOpen).toBe(false);
      workspace.shortcut({ kind: "settings" });
      expect(workspace.settings).toBe(true);
      expect(workspace.prefs.error).toBeNull();
      expect(workspace.dialogOpen).toBe(true);
      expect(workspace.shortcutsPaused).toBe(true);
      stop();
    });

    it("opens the row at that place of the visible order, also under a search", () => {
      const { backend, open, workspace, stop } = setup();
      backend.push(list);
      flushSync();
      expect(workspace.view.order.map((s) => s.id)).toEqual(["early", "late", "busy"]);
      workspace.view.toggleHistory();
      expect(workspace.view.order.map((s) => s.id)).toEqual(["early", "late", "busy", "old"]);
      workspace.shortcut({ kind: "row", index: 2 });
      expect(workspace.list.selectedId).toBe("busy");
      workspace.view.query = "old";
      workspace.shortcut({ kind: "row", index: 0 });
      expect(workspace.list.selectedId).toBe("old");
      expect(open.mock.calls).toEqual([["early"], ["busy"], ["old"]]);
      stop();
    });

    it("does nothing for a row past the end", () => {
      const { backend, open, workspace, stop } = setup();
      backend.push(list);
      flushSync();
      workspace.shortcut({ kind: "row", index: 4 });
      expect(workspace.list.selectedId).toBe("early");
      expect(open).toHaveBeenCalledExactlyOnceWith("early");
      stop();
    });

    it("jumps to the longest waiting on ⌘0, and does nothing when nobody waits", () => {
      const { backend, open, workspace, stop } = setup();
      backend.push(list);
      flushSync();
      workspace.choose("old");
      workspace.view.query = "busy"; // ⌘0 looks past the search
      workspace.shortcut({ kind: "waiting" });
      expect(workspace.list.selectedId).toBe("early");
      backend.push(list.slice(2));
      flushSync();
      workspace.choose("old");
      workspace.shortcut({ kind: "waiting" });
      expect(workspace.list.selectedId).toBe("old");
      backend.push([{ ...list[1]!, archived: true }, ...list.slice(2)]); // waiting again: listed
      flushSync();
      workspace.shortcut({ kind: "waiting" });
      expect(workspace.list.selectedId).toBe("early");
      expect(open.mock.calls).toEqual([["early"], ["old"], ["early"], ["old"], ["early"]]);
      stop();
    });
  });

  describe("seen turns", () => {
    const done = makeSession({ id: "d", status: "done", since: NOW });

    it("reports the selected done session once per turn while the window has focus", () => {
      const { backend, markSeen, workspace, stop } = setup();
      expect(workspace.focused).toBe(true);
      backend.push([done, makeSession({ id: "i" })]);
      workspace.choose("d");
      flushSync();
      backend.push([{ ...done, title: "Refreshed" }, makeSession({ id: "i" })]);
      flushSync();
      expect(markSeen).toHaveBeenCalledExactlyOnceWith("d");
      backend.push([{ ...done, since: NOW + 1 }]);
      flushSync();
      expect(markSeen.mock.calls).toEqual([["d"], ["d"]]);
      workspace.choose("d");
      flushSync();
      expect(markSeen).toHaveBeenCalledTimes(2);
      stop();
    });

    it("waits for the window to gain focus, and ignores other statuses", () => {
      const { backend, markSeen, workspace, stop } = setup();
      focus("blur");
      expect(workspace.focused).toBe(false);
      backend.push([done, makeSession({ id: "w", status: "needs_you" })]);
      workspace.choose("d");
      flushSync();
      expect(markSeen).not.toHaveBeenCalled();
      focus("focus");
      expect(markSeen).toHaveBeenCalledExactlyOnceWith("d");
      workspace.choose("w");
      flushSync();
      expect(markSeen).toHaveBeenCalledOnce();
      stop();
    });

    it("ignores a failed report and retries it on the next change", async () => {
      const { backend, markSeen, workspace, stop } = setup();
      markSeen.mockRejectedValueOnce("state store failed");
      backend.push([done]);
      workspace.choose("d");
      flushSync();
      await settle();
      backend.push([{ ...done, title: "Refreshed" }]);
      flushSync();
      expect(markSeen.mock.calls).toEqual([["d"], ["d"]]);
      stop();
    });

    it("keeps a newer turn's report when an older one fails late", async () => {
      const { backend, markSeen, workspace, stop } = setup();
      const late = Promise.withResolvers<void>();
      markSeen.mockReturnValueOnce(late.promise);
      backend.push([done]);
      workspace.choose("d");
      flushSync();
      backend.push([{ ...done, since: NOW + 1 }]);
      flushSync();
      late.reject("state store failed");
      await settle();
      backend.push([{ ...done, since: NOW + 1, title: "Refreshed" }]);
      flushSync();
      expect(markSeen).toHaveBeenCalledTimes(2);
      stop();
    });

    it("stops following the window focus once stopped", () => {
      const { workspace, stop } = setup();
      stop();
      focus("blur");
      expect(workspace.focused).toBe(true);
    });
  });

  describe("notifications", () => {
    const rate = makeSession({ id: "rate", title: "Raise the limit", status: "working" });
    const docs = makeSession({ id: "docs", title: "Fix the docs", project: "docs-site" });

    it("stays quiet for the first list and alerts sessions that start waiting", () => {
      const { backend, notify, stop } = setup();
      backend.push([{ ...rate, status: "needs_you" }, docs]);
      flushSync();
      expect(notify).not.toHaveBeenCalled();
      backend.push([
        { ...rate, status: "needs_you" },
        { ...docs, status: "needs_you", doing: { tool: "Bash", detail: "make docs" } },
      ]);
      flushSync();
      expect(notify).toHaveBeenCalledExactlyOnceWith(
        "Fix the docs",
        "Needs you · docs-site · Bash: make docs",
      );
      stop();
    });

    it("skips the selected session while the window has focus, not otherwise", () => {
      const { backend, notify, workspace, stop } = setup();
      backend.push([rate, docs]);
      workspace.choose("rate");
      flushSync();
      backend.push([{ ...rate, status: "needs_you" }, docs]);
      flushSync();
      expect(notify).not.toHaveBeenCalled();
      backend.push([rate, docs]);
      focus("blur");
      backend.push([{ ...rate, status: "needs_you" }, docs]);
      flushSync();
      expect(notify).toHaveBeenCalledExactlyOnceWith("Raise the limit", "Needs you · acme-api");
      stop();
    });

    it("sends none while they are turned off, and again once they are back on", async () => {
      const { backend, notify, workspace, stop } = setup();
      backend.push([rate, docs]);
      flushSync();
      await workspace.prefs.save({ ...DEFAULT_PREFS, notifications: false });
      backend.push([rate, { ...docs, status: "needs_you" }]);
      flushSync();
      expect(notify).not.toHaveBeenCalled();
      await workspace.prefs.save(DEFAULT_PREFS);
      backend.push([{ ...rate, status: "needs_you" }, { ...docs, status: "needs_you" }]);
      flushSync();
      expect(notify).toHaveBeenCalledExactlyOnceWith("Raise the limit", "Needs you · acme-api");
      stop();
    });

    it("does nothing while the list is unavailable", async () => {
      const { backend, notify, stop } = setup();
      backend.fail(new Error("no backend"));
      await settle();
      flushSync();
      expect(notify).not.toHaveBeenCalled();
      stop();
    });
  });

  describe("preferences", () => {
    it("are loaded when connecting, and the history limit follows them at once", async () => {
      const { backend, getPrefs, workspace, stop } = setup();
      const old = Array.from({ length: 4 }, (_, i) => stoppedSession({ id: `old${i}`, since: NOW - i }));
      backend.push(old);
      flushSync();
      workspace.view.toggleHistory();
      expect(workspace.view.order).toHaveLength(4); // the default limit, 5
      const list = new SessionList(fakeWatch().watch);
      const watch = vi.spyOn(list, "start");
      const fresh = $effect.root(() => {
        const other = new Workspace({ list, prefs: workspace.prefs, opener: workspace.opener });
        other.connect();
      });
      expect(watch).toHaveBeenCalledOnce();
      expect(getPrefs).toHaveBeenCalledOnce();
      await settle();
      expect(workspace.view.order.map((s) => s.id)).toEqual(["old0", "old1"]);
      await workspace.prefs.save({ ...DEFAULT_PREFS, historyPerProject: 3 });
      expect(workspace.view.order).toHaveLength(3);
      fresh();
      stop();
    });
  });
});

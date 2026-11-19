// Tests for the window's sessions: automatic and explicit opens, "Open in VS Code" for the selection, starting a new session and selecting its row once listed, seen turns, notifications.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Opened } from "../backend/sessions";
import { SessionList } from "./list/list.svelte";
import { EditorOpener, type OpenInEditor } from "./open/editor.svelte";
import { SessionOpener } from "./open/opener.svelte";
import { Workspace, type MarkSeen, type NewSession } from "./workspace.svelte";
import type { Notify } from "../backend/notify";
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
  let workspace: Workspace;
  const stop = $effect.root(() => {
    workspace = new Workspace(
      new SessionList(backend.watch),
      new SessionOpener(open),
      create,
      markSeen,
      notify,
      new EditorOpener(openInEditor),
    );
  });
  flushSync(); // the effects, the focus listeners among them, are set up
  workspace!.list.start();
  return { backend, open, create, markSeen, notify, openInEditor, workspace: workspace!, stop };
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
    expect(workspace.editor.notice).toEqual({ id: "a", text: "Opened in VS Code.", error: false });
    workspace.choose("b");
    flushSync();
    expect(workspace.editor.notice).toBeNull();
    stop();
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

    it("does nothing while the list is unavailable", async () => {
      const { backend, notify, stop } = setup();
      backend.fail(new Error("no backend"));
      await settle();
      flushSync();
      expect(notify).not.toHaveBeenCalled();
      stop();
    });
  });
});

// Tests for the window's sessions: automatic and explicit opens, starting a new session, and selecting its row once listed.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Opened } from "../backend/sessions";
import { SessionList } from "./list/list.svelte";
import { SessionOpener } from "./open/opener.svelte";
import { Workspace, type NewSession } from "./workspace.svelte";
import { fakeWatch, makeSession, stoppedSession } from "../../testing/session";

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup() {
  const backend = fakeWatch();
  const open = vi.fn((id: string) =>
    Promise.resolve<Opened>({ result: "attach", tmuxSession: `pult-${id}`, started: false }),
  );
  const create = vi.fn<NewSession>(() =>
    Promise.resolve({ result: "attach", tmuxSession: "pult-new", started: true }),
  );
  let workspace: Workspace;
  const stop = $effect.root(() => {
    workspace = new Workspace(new SessionList(backend.watch), new SessionOpener(open), create);
  });
  workspace!.list.start();
  return { backend, open, create, workspace: workspace!, stop };
}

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
});

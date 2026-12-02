// Tests for the main pane: header with its actions and their notice, the shown pooled terminal (others hidden but attached), notes in its place, empty state.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionPane from "./SessionPane.svelte";
import { TitleRenamer } from "../../lib/sessions/labels/rename.svelte";
import { HeaderNotice } from "../../lib/ui/notice.svelte";
import { EMPTY_POOL, hidePool, showInPool } from "../../lib/terminal/pool";
import { NOW, makeSession, stoppedSession } from "../../testing/session";
import { fakeDeps } from "../../testing/terminal";

// The real xterm.js is never loaded here (jsdom has no canvas); tests pass fakes.
vi.mock("../../lib/terminal/defaults", () => ({ defaultDeps: () => { throw new Error("pass deps in tests"); } }));

const twoPooled = showInPool(showInPool(EMPTY_POOL, "pult-a"), "pult-b");

function setup(props: Record<string, unknown> = {}) {
  const fake = fakeDeps();
  const onopen = vi.fn();
  const onended = vi.fn();
  const renamer = new TitleRenamer(new HeaderNotice(), vi.fn(() => Promise.resolve()));
  const base = { now: NOW, hasSessions: true, renamer, onopen, onended, terminalDeps: fake.deps };
  const view = render(SessionPane, { ...base, session: makeSession({ title: "Picked" }), ...props });
  return { fake, onopen, onended, base, ...view };
}

const terminal = () => screen.getByRole("region", { name: "Terminal" });

describe("SessionPane", () => {
  it("shows the header and the shown session's live terminal", async () => {
    const { fake } = setup({
      pane: { kind: "terminal", id: "s1", tmuxSession: "pult-a" },
      pool: showInPool(EMPTY_POOL, "pult-a"),
    });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Picked");
    await waitFor(() => expect(terminal().dataset.state).toBe("ready"));
    expect(fake.open).toHaveBeenCalledWith("pult-a", 80, 24, expect.anything());
  });

  it("keeps hidden pooled terminals attached and shows one again without reopening", async () => {
    const { fake, rerender } = setup({
      pane: { kind: "terminal", id: "b", tmuxSession: "pult-b" },
      pool: twoPooled,
    });
    await waitFor(() => expect(fake.open).toHaveBeenCalledTimes(2));
    expect(terminal().dataset.tmuxSession).toBe("pult-b");
    await rerender({
      pane: { kind: "terminal", id: "a", tmuxSession: "pult-a" },
      pool: showInPool(twoPooled, "pult-a"),
    });
    expect(terminal().dataset.tmuxSession).toBe("pult-a");
    expect(fake.open).toHaveBeenCalledTimes(2);
    expect(fake.terms.some((t) => t.disposed)).toBe(false);
  });

  it("shows a quiet note while opening, with no terminal on screen", () => {
    setup({ pane: { kind: "opening", id: "s1" }, pool: hidePool(twoPooled) });
    expect(screen.getByRole("status").textContent?.trim()).toBe("Opening…");
    expect(screen.getAllByRole("region")).toHaveLength(1);
  });

  it("wires the header actions and shows the notice only for the session it was made for", async () => {
    const onopenineditor = vi.fn();
    const onarchive = vi.fn();
    const notice = { id: "s1", text: "Opened in VS Code.", error: false };
    const { rerender } = setup({ session: stoppedSession(), onopenineditor, onarchive, notice });
    await fireEvent.click(screen.getByRole("button", { name: "Open in VS Code" }));
    await fireEvent.click(screen.getByRole("button", { name: "Archive" }));
    await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    expect(onopenineditor).toHaveBeenCalledOnce();
    expect(onarchive).toHaveBeenCalledOnce();
    expect(screen.getByRole("textbox", { name: "Session title" })).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe("Opened in VS Code.");
    await rerender({ notice: { ...notice, id: "other" } });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("wires Remove and shows Confirm remove only for the armed session", async () => {
    const onremove = vi.fn();
    const job = { id: "0c3f563e", state: "done", summary: null } as const;
    const { rerender } = setup({ session: stoppedSession({ job }), onremove });
    await fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(onremove).toHaveBeenCalledOnce();
    await rerender({ removeArmed: "other" });
    expect(screen.queryByRole("button", { name: "Confirm remove" })).toBeNull();
    await rerender({ removeArmed: "s1" });
    expect(screen.getByRole("button", { name: "Confirm remove" })).toBeTruthy();
  });

  it("offers to open a session that was not opened automatically", async () => {
    const { onopen } = setup({ session: stoppedSession(), pane: { kind: "idle", id: "s1" } });
    expect(terminal().textContent).toContain("Not running.");
    await fireEvent.click(screen.getByRole("button", { name: "Open session" }));
    expect(onopen).toHaveBeenCalledOnce();
  });

  it("shows the backend's message in place of a terminal", () => {
    const { fake } = setup({ pane: { kind: "message", id: "s1", text: "Runs elsewhere." } });
    expect(terminal().textContent).toContain("Runs elsewhere.");
    expect(fake.open).not.toHaveBeenCalled();
  });

  it("reports an ended terminal by key and reconnects through the owner", async () => {
    const { fake, onended, onopen } = setup({
      pane: { kind: "terminal", id: "s1", tmuxSession: "pult-a" },
      pool: showInPool(EMPTY_POOL, "pult-a"),
    });
    await waitFor(() => expect(terminal().dataset.state).toBe("ready"));
    fake.handlers[0]!.onExit();
    expect(onended).toHaveBeenCalledWith(1);
    await fireEvent.click(await screen.findByRole("button", { name: "Reconnect" }));
    expect(onopen).toHaveBeenCalledOnce();
  });

  it("shows the empty state when nothing is selected, keeping pooled terminals attached", async () => {
    const { fake } = setup({ session: null, pool: hidePool(twoPooled) });
    expect(screen.getByRole("main").textContent).toContain("Select a session on the left.");
    expect(screen.queryByRole("heading")).toBeNull();
    await waitFor(() => expect(fake.open).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("region")).toBeNull();
  });

  it("shows a new session's terminal alone, before its row is in the list", async () => {
    const { fake } = setup({
      session: null,
      pane: { kind: "new", tmuxSession: "pult-new" },
      pool: showInPool(EMPTY_POOL, "pult-new"),
    });
    await waitFor(() => expect(terminal().dataset.state).toBe("ready"));
    expect(terminal().dataset.tmuxSession).toBe("pult-new");
    expect(fake.open).toHaveBeenCalledWith("pult-new", 80, 24, expect.anything());
    expect(screen.getByRole("main").textContent).not.toContain("Select a session");
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("passes the list state to the empty state", () => {
    setup({ session: null, hasSessions: false, listState: "unavailable" });
    expect(screen.getByRole("main").textContent).toContain("not available here");
  });
});

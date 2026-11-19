// Tests for opening a session in VS Code: the notice texts, its owner session, its timeout, one call at a time.
import { afterEach, describe, expect, it, vi } from "vitest";
import type { EditorHandoff } from "../../backend/editor";
import { EditorOpener, NOTICE_MS, handoffText, type OpenInEditor } from "./editor.svelte";

afterEach(() => {
  vi.useRealTimers();
});

const COPIED = "Opened in VS Code. Copied: pult attach 3 — paste it in the VS Code terminal.";

const attach3 = () => Promise.resolve<EditorHandoff>({ copied: "pult attach 3" });

function setup(answer: () => Promise<EditorHandoff> = attach3) {
  const open = vi.fn<OpenInEditor>(answer);
  const editor = new EditorOpener(open);
  editor.select("s1");
  return { open, editor };
}

describe("handoffText", () => {
  it("names the copied command, or only says VS Code was opened", () => {
    expect(handoffText({ copied: "pult attach 3" })).toBe(COPIED);
    expect(handoffText({ copied: null })).toBe("Opened in VS Code.");
  });
});

describe("EditorOpener", () => {
  it("shows what was copied, then clears it after a while", async () => {
    vi.useFakeTimers();
    const { open, editor } = setup();
    expect(editor.notice).toBeNull();
    await editor.run("s1");
    expect(open).toHaveBeenCalledExactlyOnceWith("s1");
    expect(editor.notice).toEqual({ id: "s1", text: COPIED, error: false });
    vi.advanceTimersByTime(NOTICE_MS - 1);
    expect(editor.notice).not.toBeNull();
    vi.advanceTimersByTime(1);
    expect(editor.notice).toBeNull();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("shows the backend's refusal as an error", async () => {
    const { editor } = setup(() => Promise.reject("The project folder is not known."));
    await editor.run("s1");
    const text = "The project folder is not known.";
    expect(editor.notice).toEqual({ id: "s1", text, error: true });
  });

  it("ignores a second click while a call is running, and takes the next one after", async () => {
    const slow = Promise.withResolvers<EditorHandoff>();
    const { open, editor } = setup(() => slow.promise);
    const first = editor.run("s1");
    await editor.run("s1");
    expect(open).toHaveBeenCalledOnce();
    slow.resolve({ copied: null });
    await first;
    expect(editor.notice?.text).toBe("Opened in VS Code.");
    await editor.run("s1");
    expect(open).toHaveBeenCalledTimes(2);
  });

  it("drops the notice when another session is selected, and keeps it for the same one", async () => {
    const { editor } = setup();
    editor.select(null);
    await editor.run("s1");
    expect(editor.notice).toBeNull();
    editor.select("s1");
    await editor.run("s1");
    editor.select("s1");
    expect(editor.notice?.id).toBe("s1");
    editor.select("s2");
    expect(editor.notice).toBeNull();
  });

  it("does not show a late answer after the selection moved on", async () => {
    const slow = Promise.withResolvers<EditorHandoff>();
    const { editor } = setup(() => slow.promise);
    const pending = editor.run("s1");
    editor.select("s2");
    slow.resolve({ copied: null });
    await pending;
    expect(editor.notice).toBeNull();
  });

  it("restarts the timeout for a newer notice", async () => {
    const cancel = vi.fn();
    const schedule = vi.fn(() => cancel);
    const editor = new EditorOpener(() => Promise.resolve({ copied: null }), schedule);
    editor.select("s1");
    await editor.run("s1");
    await editor.run("s1");
    expect(schedule).toHaveBeenCalledTimes(2);
    expect(schedule).toHaveBeenCalledWith(expect.any(Function), NOTICE_MS);
    expect(cancel).toHaveBeenCalledOnce();
  });
});

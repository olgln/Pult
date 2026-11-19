// Tests for opening a session in VS Code: the notice texts, the notice it leaves, one call at a time.
import { describe, expect, it, vi } from "vitest";
import type { EditorHandoff } from "../../backend/editor";
import { HeaderNotice } from "../../ui/notice.svelte";
import { EditorOpener, handoffText, type OpenInEditor } from "./editor";

const COPIED = "Opened in VS Code. Copied: pult attach 3 — paste it in the VS Code terminal.";

const attach3 = () => Promise.resolve<EditorHandoff>({ copied: "pult attach 3" });

function setup(answer: () => Promise<EditorHandoff> = attach3) {
  const open = vi.fn<OpenInEditor>(answer);
  const notice = new HeaderNotice();
  notice.select("s1");
  return { open, notice, editor: new EditorOpener(notice, open) };
}

describe("handoffText", () => {
  it("names the copied command, or only says VS Code was opened", () => {
    expect(handoffText({ copied: "pult attach 3" })).toBe(COPIED);
    expect(handoffText({ copied: null })).toBe("Opened in VS Code.");
  });
});

describe("EditorOpener", () => {
  it("shows what was copied", async () => {
    const { open, notice, editor } = setup();
    await editor.run("s1");
    expect(open).toHaveBeenCalledExactlyOnceWith("s1");
    expect(notice.shown).toEqual({ id: "s1", text: COPIED, error: false });
  });

  it("shows the backend's refusal as an error", async () => {
    const { notice, editor } = setup(() => Promise.reject("The project folder is not known."));
    await editor.run("s1");
    const text = "The project folder is not known.";
    expect(notice.shown).toEqual({ id: "s1", text, error: true });
  });

  it("ignores a second click while a call is running, and takes the next one after", async () => {
    const slow = Promise.withResolvers<EditorHandoff>();
    const { open, notice, editor } = setup(() => slow.promise);
    const first = editor.run("s1");
    await editor.run("s1");
    expect(open).toHaveBeenCalledOnce();
    slow.resolve({ copied: null });
    await first;
    expect(notice.shown?.text).toBe("Opened in VS Code.");
    await editor.run("s1");
    expect(open).toHaveBeenCalledTimes(2);
  });

  it("does not show a late answer after the selection moved on", async () => {
    const slow = Promise.withResolvers<EditorHandoff>();
    const { notice, editor } = setup(() => slow.promise);
    const pending = editor.run("s1");
    notice.select("s2");
    slow.resolve({ copied: null });
    await pending;
    expect(notice.shown).toBeNull();
  });
});

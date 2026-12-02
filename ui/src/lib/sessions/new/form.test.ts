// Tests for the "New session" form state: folders with a picked one, choosing, options and their warnings, starting, the picker.
import { describe, expect, it, vi } from "vitest";
import { NewSessionForm } from "./form.svelte";
import type { Folder } from "./folders";
import { CHANNELS_WARNING, RESUME_WARNING } from "./warnings";

const FOLDERS: Folder[] = [
  { cwd: "/work/acme-api", project: "acme-api" },
  { cwd: "/work/docs-site", project: "docs-site" },
];

function setup(pick: () => Promise<string | null> = () => Promise.resolve(null)) {
  const start = vi.fn<(cwd: string, extra: string[]) => Promise<string | null>>(() =>
    Promise.resolve(null),
  );
  const form = new NewSessionForm({ folders: () => FOLDERS, start, pick });
  return { form, start };
}

describe("NewSessionForm", () => {
  it("has nothing chosen and no request at first", () => {
    const { form } = setup();
    expect(form.shown).toEqual(FOLDERS);
    expect(form.index).toBe(-1);
    expect(form.request).toBeNull();
  });

  it("requests the chosen folder with the split options", () => {
    const { form } = setup();
    form.choose("/work/docs-site");
    form.options = `--model opus --name "two words"`;
    expect(form.index).toBe(1);
    expect(form.request).toEqual({
      cwd: "/work/docs-site",
      extra: ["--model", "opus", "--name", "two words"],
    });
  });

  it("allows a warning, and has no request with a blocking one or unsplittable options", () => {
    const { form } = setup();
    form.choose("/work/acme-api");
    form.options = "--channels plugin:chat";
    expect(form.warnings).toEqual([CHANNELS_WARNING]);
    expect(form.request).not.toBeNull();
    form.options = "--resume abc";
    expect(form.warnings).toEqual([RESUME_WARNING]);
    expect(form.request).toBeNull();
    form.options = "--name 'oops";
    expect(form.split).toEqual({ ok: false, error: "A single quote is not closed." });
    expect(form.warnings).toEqual([]);
    expect(form.request).toBeNull();
  });

  it("starts once at a time and keeps the answer until an edit or a new choice", async () => {
    const { form, start } = setup();
    await form.start(); // nothing chosen: nothing starts
    expect(start).not.toHaveBeenCalled();
    form.choose("/work/acme-api");
    const answer = Promise.withResolvers<string | null>();
    start.mockReturnValueOnce(answer.promise);
    const running = form.start();
    expect(form.busy).toBe(true);
    await form.start();
    expect(start).toHaveBeenCalledExactlyOnceWith("/work/acme-api", []);
    answer.resolve("The folder does not exist.");
    await running;
    expect(form.busy).toBe(false);
    expect(form.message).toBe("The folder does not exist.");
    form.edited();
    expect(form.message).toBeNull();
    start.mockRejectedValueOnce("tmux failed");
    await form.start();
    expect(form.message).toBe("Could not start the session: tmux failed");
    form.choose("/work/docs-site");
    expect(form.message).toBeNull();
  });

  it("lists a picked folder first and chooses it; a cancel or a failure changes no choice", async () => {
    const pick = vi
      .fn<() => Promise<string | null>>()
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce("/work/new-tool")
      .mockRejectedValueOnce(new Error("dialog unavailable"));
    const { form } = setup(pick);
    await form.pickFolder();
    expect(form.shown).toHaveLength(2);
    await form.pickFolder();
    expect(form.shown[0]).toEqual({ cwd: "/work/new-tool", project: "new-tool" });
    expect(form.index).toBe(0);
    await form.pickFolder();
    expect(form.message).toBe("Could not open the folder picker: dialog unavailable");
    expect(form.chosen).toBe("/work/new-tool");
  });
});

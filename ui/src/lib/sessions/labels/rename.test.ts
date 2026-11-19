// Tests for renaming a session: what is sent, when nothing is, the field state, a failure in the header notice.
import { describe, expect, it, vi } from "vitest";
import { HeaderNotice } from "../../ui/notice.svelte";
import { MAX_TITLE_CHARS, TitleRenamer, titleToSave, type Rename } from "./rename.svelte";

const session = { id: "s1", title: "Fix the login" };

function setup(answer: () => Promise<void> = () => Promise.resolve()) {
  const rename = vi.fn<Rename>(answer);
  const notice = new HeaderNotice();
  notice.select("s1");
  return { rename, notice, renamer: new TitleRenamer(notice, rename) };
}

describe("titleToSave", () => {
  it("trims the title, keeps an empty one, and sends nothing for the same title", () => {
    expect(MAX_TITLE_CHARS).toBe(120);
    expect(titleToSave("  Fix the logout  ", "Fix the login")).toBe("Fix the logout");
    expect(titleToSave("   ", "Fix the login")).toBe("");
    expect(titleToSave(" Fix the login ", "Fix the login")).toBeNull();
  });
});

describe("TitleRenamer", () => {
  it("edits one title at a time and cancels", () => {
    const { renamer } = setup();
    expect(renamer.editing).toBeNull();
    renamer.start("s1");
    expect(renamer.editing).toBe("s1");
    renamer.cancel();
    expect(renamer.editing).toBeNull();
  });

  it("closes the field and sends a changed title", async () => {
    const { rename, notice, renamer } = setup();
    renamer.start("s1");
    const saving = renamer.save(session, " Fix the logout ");
    expect(renamer.editing).toBeNull();
    await saving;
    expect(rename).toHaveBeenCalledExactlyOnceWith("s1", "Fix the logout");
    expect(notice.shown).toBeNull();
  });

  it("sends nothing for an unchanged title, or when that title is not being edited", async () => {
    const { rename, renamer } = setup();
    renamer.start("s1");
    await renamer.save(session, "Fix the login");
    expect(renamer.editing).toBeNull();
    await renamer.save(session, "Other");
    renamer.start("s2");
    await renamer.save(session, "Other");
    expect(renamer.editing).toBe("s2");
    expect(rename).not.toHaveBeenCalled();
  });

  it("shows why the title could not be saved", async () => {
    const { notice, renamer } = setup(() => Promise.reject("Cannot rename the session: disk full"));
    renamer.start("s1");
    await renamer.save(session, "");
    expect(notice.shown).toEqual({
      id: "s1",
      text: "Cannot rename the session: disk full",
      error: true,
    });
  });
});

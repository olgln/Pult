// Tests for the folder listbox: labelled options, the chosen one, click and arrow keys choose, Enter submits, the empty note.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import FolderList from "./FolderList.svelte";
import type { Folder } from "../../lib/sessions/new/folders";

const FOLDERS: Folder[] = [
  { cwd: "/work/acme-api", project: "acme-api" },
  { cwd: "/work/docs-site", project: "docs-site" },
];

function setup(index = -1, folders = FOLDERS) {
  const onchoose = vi.fn();
  const onsubmit = vi.fn();
  render(FolderList, { folders, index, onchoose, onsubmit });
  return { onchoose, onsubmit };
}

const list = () => screen.getByRole("listbox", { name: "Folder" });

describe("FolderList", () => {
  it("marks the chosen folder as selected and active", () => {
    setup(1);
    const chosen = screen.getByRole("option", { name: /docs-site/ });
    expect(chosen.getAttribute("aria-selected")).toBe("true");
    expect(list().getAttribute("aria-activedescendant")).toBe(chosen.id);
  });

  it("chooses on click and with the arrow keys, and submits on Enter", async () => {
    const { onchoose, onsubmit } = setup(0);
    await fireEvent.click(screen.getByRole("option", { name: /docs-site/ }));
    expect(onchoose).toHaveBeenLastCalledWith("/work/docs-site");
    await fireEvent.keyDown(list(), { key: "ArrowDown" });
    expect(onchoose).toHaveBeenLastCalledWith("/work/docs-site");
    await fireEvent.keyDown(list(), { key: "x" });
    expect(onchoose).toHaveBeenCalledTimes(2);
    await fireEvent.keyDown(list(), { key: "Enter" });
    expect(onsubmit).toHaveBeenCalledOnce();
  });

  it("says when there are no folders", () => {
    setup(-1, []);
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(screen.getByText("No recent folders.")).toBeTruthy();
  });
});

// Tests for the header title and its field: double click, the field selected, Enter, Esc, leaving it, IME input, the drag region, the length limit.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import TitleEditor from "./TitleEditor.svelte";

function setup(editing: boolean) {
  const handlers = { onstart: vi.fn(), onsave: vi.fn(), oncancel: vi.fn() };
  const result = render(TitleEditor, { title: "Fix the login", editing, ...handlers });
  return { ...handlers, ...result };
}

const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Session title" });

describe("TitleEditor", () => {
  it("shows the title, outside the drag region, and starts editing on a double click", async () => {
    const { onstart, container } = setup(false);
    const title = screen.getByRole("heading", { level: 1 });
    expect(title.textContent).toBe("Fix the login");
    expect(container.querySelector('[data-tauri-drag-region="false"]')!.contains(title)).toBe(true);
    await fireEvent.dblClick(title);
    expect(onstart).toHaveBeenCalledOnce();
  });

  it("holds the title in a field that has the keyboard, all selected, up to 120 characters", () => {
    setup(true);
    const input = field();
    expect(input.value).toBe("Fix the login");
    expect(input.maxLength).toBe(120);
    expect(document.activeElement).toBe(input);
    expect([input.selectionStart, input.selectionEnd]).toEqual([0, 13]);
    expect(input.closest('[data-tauri-drag-region="false"]')).not.toBeNull();
  });

  it("saves what the field holds on Enter, and cancels on Esc", async () => {
    const { onsave, oncancel } = setup(true);
    field().value = "Fix the logout";
    const enter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
    field().dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);
    expect(onsave).toHaveBeenCalledExactlyOnceWith("Fix the logout");
    await fireEvent.keyDown(field(), { key: "Escape" });
    expect(oncancel).toHaveBeenCalledOnce();
  });

  it("ignores other keys and keys of an unfinished IME input", async () => {
    const { onsave, oncancel } = setup(true);
    await fireEvent.keyDown(field(), { key: "a" });
    await fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    expect(onsave).not.toHaveBeenCalled();
    expect(oncancel).not.toHaveBeenCalled();
  });

  it("cancels when the field loses the keyboard", async () => {
    const { oncancel } = setup(true);
    await fireEvent.blur(field());
    expect(oncancel).toHaveBeenCalledOnce();
  });
});

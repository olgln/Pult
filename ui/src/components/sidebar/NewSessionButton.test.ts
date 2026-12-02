// Tests for the "New session" button: disabled without a handler, a click with one, the ⌘N hint.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import NewSessionButton from "./NewSessionButton.svelte";

describe("NewSessionButton", () => {
  it("is disabled and explains why when no handler is given", async () => {
    render(NewSessionButton);
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "New session" });
    expect(button.disabled).toBe(true);
    expect(button.title).toBe("Starting sessions is not available yet");
    await fireEvent.click(button);
  });

  it("calls the handler on click and shows ⌘N (the shortcut itself is the window's)", async () => {
    const onnew = vi.fn();
    render(NewSessionButton, { onnew });
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "New session" });
    expect(button.disabled).toBe(false);
    expect(button.title).toBe("");
    await fireEvent.click(button);
    expect(onnew).toHaveBeenCalledTimes(1);
    expect(button.querySelector("kbd")!.textContent).toBe("⌘N");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "n", metaKey: true }));
    expect(onnew).toHaveBeenCalledTimes(1);
  });
});

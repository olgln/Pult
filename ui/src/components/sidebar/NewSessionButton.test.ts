// Tests for the "New session" button: disabled without a handler, click and ⌘N with one.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import NewSessionButton from "./NewSessionButton.svelte";

describe("NewSessionButton", () => {
  it("is disabled and explains why when no handler is given", async () => {
    render(NewSessionButton);
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "New session" });
    expect(button.disabled).toBe(true);
    expect(button.title).toBe("Starting sessions is not available yet");
    const event = new KeyboardEvent("keydown", { key: "n", metaKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    await fireEvent.click(button);
  });

  it("calls the handler on click and on ⌘N, not on other keys", async () => {
    const onnew = vi.fn();
    render(NewSessionButton, { onnew });
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "New session" });
    expect(button.disabled).toBe(false);
    expect(button.title).toBe("");
    await fireEvent.click(button);
    expect(onnew).toHaveBeenCalledTimes(1);
    await fireEvent.keyDown(window, { key: "n" });
    expect(onnew).toHaveBeenCalledTimes(1);
    const event = new KeyboardEvent("keydown", { key: "n", metaKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(onnew).toHaveBeenCalledTimes(2);
    expect(event.defaultPrevented).toBe(true);
  });
});

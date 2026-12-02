// Tests for the "Settings" button: a click calls the handler, the ⌘, hint stays out of its name.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SettingsButton from "./SettingsButton.svelte";

describe("SettingsButton", () => {
  it("calls the handler on click and shows ⌘, (the shortcut itself is the window's)", async () => {
    const onsettings = vi.fn();
    render(SettingsButton, { onsettings });
    const button = screen.getByRole("button", { name: "Settings" });
    await fireEvent.click(button);
    expect(onsettings).toHaveBeenCalledOnce();
    expect(button.querySelector("kbd")!.textContent).toBe("⌘,");
  });
});

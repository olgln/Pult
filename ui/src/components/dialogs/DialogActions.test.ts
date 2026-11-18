// Tests for the dialog buttons: Cancel calls back, Start is the submit button, disabled until ready and while busy.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import DialogActions from "./DialogActions.svelte";

const start = () => screen.getByRole<HTMLButtonElement>("button", { name: /Start/ });

describe("DialogActions", () => {
  it("cancels, and offers Start as the submit button once ready", async () => {
    const oncancel = vi.fn();
    render(DialogActions, { ready: true, busy: false, oncancel });
    expect(start().type).toBe("submit");
    expect(start().disabled).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(oncancel).toHaveBeenCalledOnce();
  });

  it("disables Start until ready, and shows it busy while starting", async () => {
    const { rerender } = render(DialogActions, { ready: false, busy: false, oncancel: vi.fn() });
    expect(start().disabled).toBe(true);
    await rerender({ ready: true, busy: true });
    expect(start().disabled).toBe(true);
    expect(start().getAttribute("aria-busy")).toBe("true");
    expect(start().textContent?.trim()).toBe("Starting…");
  });
});

// Tests for the launch options field: its label and placeholder, the bound value, edits reported.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import LaunchOptions from "./LaunchOptions.svelte";

describe("LaunchOptions", () => {
  it("is a labelled text field that reports edits", async () => {
    let value = "--verbose";
    const oninput = vi.fn();
    render(LaunchOptions, {
      get value() {
        return value;
      },
      set value(next: string) {
        value = next;
      },
      oninput,
    });
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Launch options" });
    expect(field.value).toBe("--verbose");
    expect(field.placeholder).toBe("e.g. --model opus");
    await fireEvent.input(field, { target: { value: "--model opus" } });
    expect(value).toBe("--model opus");
    expect(oninput).toHaveBeenCalledOnce();
  });
});

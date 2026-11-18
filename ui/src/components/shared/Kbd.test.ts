// Tests for the shortcut hint: the keys it shows, hidden from assistive technology.
import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Kbd from "./Kbd.svelte";

describe("Kbd", () => {
  it("shows the keys and is hidden from assistive technology", () => {
    const { container } = render(Kbd, { keys: "⌘K" });
    const kbd = container.querySelector("kbd")!;
    expect(kbd.textContent).toBe("⌘K");
    expect(kbd.getAttribute("aria-hidden")).toBe("true");
  });
});

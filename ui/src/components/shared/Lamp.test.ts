// Tests for the status lamp: glyph class, accessible label, tooltip and glow.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Lamp from "./Lamp.svelte";
import { STATUSES, statusLabel } from "../../lib/sessions/model/status";
import { lampVariant } from "../../lib/sessions/model/lamp";

describe("Lamp", () => {
  it.each(STATUSES)("renders %s with its glyph and its state in words", (status) => {
    render(Lamp, { status });
    const lamp = screen.getByRole("img", { name: statusLabel(status) });
    expect(lamp.classList.contains(`lamp--${lampVariant(status)}`)).toBe(true);
    expect(lamp.getAttribute("title")).toBe(statusLabel(status));
    expect(lamp.style.getPropertyValue("--glow")).toBe("0");
  });

  it("passes the glow to CSS and the detail to the tooltip", () => {
    render(Lamp, { status: "error", glow: 0.4, detail: "server_error" });
    const lamp = screen.getByRole("img", { name: "Error" });
    expect(lamp.getAttribute("title")).toBe("Error: server_error");
    expect(lamp.style.getPropertyValue("--glow")).toBe("0.4");
  });

  it("shows a dashed circle when Pult cannot tell whether the session runs", () => {
    render(Lamp, { status: "idle", unknown: true });
    const lamp = screen.getByRole("img", { name: "Status unknown" });
    expect(lamp.classList.contains("lamp--unknown")).toBe(true);
  });
});

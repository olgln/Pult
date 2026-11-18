// Tests for the pane note: the note in place of a terminal, its detail line, its role and its button.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import PaneNote from "./PaneNote.svelte";
import type { PaneNote as Note } from "../../lib/sessions/open/pane";

const base: Note = { text: "Not running.", detail: null, role: null, tone: "quiet", action: null };

describe("PaneNote", () => {
  it("shows plain text, without a button or a role", () => {
    render(PaneNote, { note: base, onaction: vi.fn() });
    const region = screen.getByRole("region", { name: "Terminal" });
    expect(region.textContent?.trim()).toBe("Not running.");
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("shows the detail line and a button that acts", async () => {
    const onaction = vi.fn();
    render(PaneNote, {
      note: { ...base, detail: "/work/acme-api", action: "Open session" },
      onaction,
    });
    expect(screen.getByRole("region").textContent).toContain("/work/acme-api");
    await fireEvent.click(screen.getByRole("button", { name: "Open session" }));
    expect(onaction).toHaveBeenCalledOnce();
  });

  it("announces a warning with its role", () => {
    render(PaneNote, {
      note: { ...base, text: "Could not open the session: boom", role: "alert", tone: "warn" },
      onaction: vi.fn(),
    });
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("boom");
    expect(alert.classList.contains("warn")).toBe(true);
  });
});

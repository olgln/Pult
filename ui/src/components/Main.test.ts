// Tests for the main pane: header and terminal for a session, empty state without one.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Main from "./Main.svelte";
import { NOW, makeSession } from "../testing/session";

describe("Main", () => {
  it("shows the header and the terminal of the selected session", () => {
    render(Main, { session: makeSession({ title: "Picked" }), now: NOW, hasSessions: true });
    const main = screen.getByRole("main");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Picked");
    expect(main.querySelector("section[aria-label='Terminal']")).not.toBeNull();
  });

  it("shows the empty state when nothing is selected", () => {
    render(Main, { session: null, now: NOW, hasSessions: true });
    expect(screen.getByRole("main").textContent).toContain("Select a session on the left.");
    expect(screen.queryByRole("heading")).toBeNull();
  });
});

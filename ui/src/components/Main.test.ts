// Tests for the main pane: header and live terminal for a session, a note for sessions elsewhere, empty state without one.
import { render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Main from "./Main.svelte";
import { NOW, makeSession } from "../testing/session";
import { fakeDeps } from "../testing/terminal";

// The real xterm.js is never loaded here (jsdom has no canvas); tests pass fakes.
vi.mock("../lib/terminal/defaults", () => ({ defaultDeps: () => { throw new Error("pass deps in tests"); } }));

describe("Main", () => {
  it("shows the header and the live terminal of a session in tmux", async () => {
    const fake = fakeDeps();
    render(Main, {
      session: makeSession({ title: "Picked" }),
      now: NOW,
      hasSessions: true,
      terminalDeps: fake.deps,
    });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Picked");
    const region = screen.getByRole("region", { name: "Terminal" });
    await waitFor(() => expect(region.dataset.state).toBe("ready"));
  });

  it("keeps the same terminal while the selection moves between sessions in tmux", async () => {
    const fake = fakeDeps();
    const props = { now: NOW, hasSessions: true, terminalDeps: fake.deps };
    const { rerender } = render(Main, { ...props, session: makeSession({ id: "a", title: "A" }) });
    await waitFor(() => expect(fake.open).toHaveBeenCalledOnce());
    await rerender({ ...props, now: NOW + 1000 });
    await rerender({ ...props, session: makeSession({ id: "b", title: "B", place: "external" }) });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("B");
    expect(fake.open).toHaveBeenCalledOnce();
    expect(fake.terms[0]!.disposed).toBe(false);
  });

  it("shows a note instead of a terminal for a session elsewhere", () => {
    const fake = fakeDeps();
    render(Main, {
      session: makeSession({ place: "background" }),
      now: NOW,
      hasSessions: true,
      terminalDeps: fake.deps,
    });
    expect(screen.getByRole("region", { name: "Terminal" }).textContent).toContain("Background job.");
    expect(fake.open).not.toHaveBeenCalled();
  });

  it("shows the empty state when nothing is selected", () => {
    render(Main, { session: null, now: NOW, hasSessions: true });
    expect(screen.getByRole("main").textContent).toContain("Select a session on the left.");
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("passes the list state to the empty state", () => {
    render(Main, { session: null, now: NOW, hasSessions: false, listState: "unavailable" });
    expect(screen.getByRole("main").textContent).toContain("not available here");
  });
});

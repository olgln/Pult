// Tests for the terminal view with fake xterm.js and backend: mounts in its host, shows connect, failure and detach notes, reconnects.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Terminal from "./Terminal.svelte";
import { fakeDeps } from "../testing/terminal";

// The real xterm.js is never loaded here (jsdom has no canvas); tests pass fakes.
vi.mock("../lib/terminal/defaults", () => ({ defaultDeps: () => { throw new Error("pass deps in tests"); } }));

describe("Terminal", () => {
  it("connects and hides the note when ready", async () => {
    const fake = fakeDeps();
    const { container } = render(Terminal, { deps: fake.deps });
    const region = screen.getByRole("region", { name: "Terminal" });
    expect(region.dataset.state).toBe("connecting");
    expect(screen.getByRole("status").textContent!.trim()).toBe("Connecting…");
    await waitFor(() => expect(region.dataset.state).toBe("ready"));
    expect(screen.queryByRole("status")).toBeNull();
    expect(fake.terms[0]!.host).toBe(container.querySelector(".host"));
  });

  it("shows a failure and tries again", async () => {
    const fake = fakeDeps();
    fake.open.mockRejectedValueOnce("could not run tmux: not found");
    render(Terminal, { deps: fake.deps });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not open the terminal: could not run tmux: not found");
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    expect(fake.terms).toHaveLength(2);
    expect(fake.terms[0]!.disposed).toBe(true);
  });

  it("shows a detach and reconnects", async () => {
    const fake = fakeDeps();
    render(Terminal, { deps: fake.deps });
    await waitFor(() => expect(fake.handlers).toHaveLength(1));
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    fake.handlers[0]!.onExit();
    const note = await screen.findByRole("status");
    expect(note.textContent).toContain("Detached. The session keeps running in tmux.");
    await fireEvent.click(screen.getByRole("button", { name: "Reconnect" }));
    await waitFor(() => expect(fake.open).toHaveBeenCalledTimes(2));
  });

  it("detaches when it is removed", async () => {
    const fake = fakeDeps();
    const { unmount } = render(Terminal, { deps: fake.deps });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    unmount();
    expect(fake.connection.close).toHaveBeenCalledOnce();
    expect(fake.terms[0]!.disposed).toBe(true);
  });
});

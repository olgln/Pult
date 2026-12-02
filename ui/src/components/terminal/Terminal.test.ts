// Tests for the terminal view with fake xterm.js and backend: attaches to its tmux session, notes, reconnects, hides and shows, follows the settings.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Terminal from "./Terminal.svelte";
import { fakeDeps } from "../../testing/terminal";

// The real xterm.js is never loaded here (jsdom has no canvas); tests pass fakes.
vi.mock("../../lib/terminal/defaults", () => ({ defaultDeps: () => { throw new Error("pass deps in tests"); } }));

const TMUX = "pult-sample";

describe("Terminal", () => {
  it("attaches to its tmux session and hides the note when ready", async () => {
    const fake = fakeDeps();
    const { container } = render(Terminal, { tmuxSession: TMUX, deps: fake.deps });
    const region = screen.getByRole("region", { name: "Terminal" });
    expect(region.dataset.state).toBe("connecting");
    expect(screen.getByRole("status").textContent!.trim()).toBe("Connecting…");
    await waitFor(() => expect(region.dataset.state).toBe("ready"));
    expect(screen.queryByRole("status")).toBeNull();
    expect(fake.terms[0]!.host).toBe(container.querySelector(".host"));
    expect(fake.open).toHaveBeenCalledWith(TMUX, 80, 24, expect.anything());
  });

  it("shows a failure and tries again by itself", async () => {
    const fake = fakeDeps();
    fake.open.mockRejectedValueOnce("could not run tmux: not found");
    const onended = vi.fn();
    render(Terminal, { tmuxSession: TMUX, deps: fake.deps, onended });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not open the terminal: could not run tmux: not found");
    expect(onended).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    expect(fake.terms).toHaveLength(2);
    expect(fake.terms[0]!.disposed).toBe(true);
  });

  it("shows a detach, reports it, and leaves reconnecting to the owner when asked", async () => {
    const fake = fakeDeps();
    const onended = vi.fn();
    const onreconnect = vi.fn();
    render(Terminal, { tmuxSession: TMUX, deps: fake.deps, onended, onreconnect });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    fake.handlers[0]!.onExit();
    const note = await screen.findByRole("status");
    expect(note.textContent).toContain("Detached. The session keeps running in tmux.");
    expect(onended).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByRole("button", { name: "Reconnect" }));
    expect(onreconnect).toHaveBeenCalledOnce();
    expect(fake.open).toHaveBeenCalledOnce();
  });

  it("stays attached while hidden, then refits and takes focus when shown", async () => {
    const fake = fakeDeps();
    const { rerender } = render(Terminal, { tmuxSession: TMUX, deps: fake.deps });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    const term = fake.terms[0]!;
    expect(screen.getByRole("region").hasAttribute("data-terminal-shown")).toBe(true);
    await rerender({ active: false });
    expect(screen.queryByRole("region")).toBeNull(); // display: none
    expect(document.querySelector("[data-terminal-shown]")).toBeNull();
    term.focused = false;
    await rerender({ active: true });
    expect(screen.getByRole("region").hasAttribute("data-terminal-shown")).toBe(true);
    expect(term.focused).toBe(true);
    expect(fake.fits[0]!.fit).toHaveBeenCalledTimes(2);
    expect(fake.connection.close).not.toHaveBeenCalled();
  });

  it("opens with the settings, and follows Option as Meta while open", async () => {
    const fake = fakeDeps();
    const { rerender } = render(Terminal, {
      tmuxSession: TMUX,
      deps: fake.deps,
      prefs: { optionIsMeta: false, renderer: "dom" },
    });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    const term = fake.terms[0]!;
    expect(term.options.macOptionIsMeta).toBe(false);
    expect(fake.states).toEqual([{ kind: "ready", renderer: "dom" }]);
    await rerender({ prefs: { optionIsMeta: true, renderer: "webgl" } });
    expect(term.options.macOptionIsMeta).toBe(true);
    expect(fake.terms).toHaveLength(1); // the renderer waits for the next terminal
    expect(fake.open).toHaveBeenCalledOnce();
  });

  it("detaches when it is removed", async () => {
    const fake = fakeDeps();
    const { unmount } = render(Terminal, { tmuxSession: TMUX, deps: fake.deps });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    unmount();
    expect(fake.connection.close).toHaveBeenCalledOnce();
    expect(fake.terms[0]!.disposed).toBe(true);
  });
});

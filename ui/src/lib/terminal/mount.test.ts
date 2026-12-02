// Tests for mounting the terminal with fake xterm.js and backend: open, stream, type, resize, links, keys, settings, show, detach, teardown.
import { afterEach, describe, expect, it, vi } from "vitest";
import { RESIZE_DEBOUNCE_MS, mountTerminal } from "./mount";
import type { TerminalPrefs } from "./deps";
import { fakeConnection, fakeDeps } from "../../testing/terminal";

afterEach(() => {
  vi.useRealTimers();
});

/** A synthetic tmux session name. */
const TMUX = "pult-sample";

/** Lets pending promise callbacks run. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup() {
  const fake = fakeDeps();
  const host = document.createElement("div");
  const mounted = mountTerminal(host, TMUX, fake.deps(() => {}));
  return { fake, host, mounted, dispose: mounted.dispose };
}

describe("mountTerminal", () => {
  it("opens the terminal in the host and connects at its fitted size", async () => {
    const { fake, host } = setup();
    expect(fake.terms).toHaveLength(0); // waits for the fonts first
    await settle();
    const term = fake.terms[0]!;
    expect(term.host).toBe(host);
    expect(term.options.macOptionIsMeta).toBe(true);
    expect(term.options.theme?.background).toBe("#151a23");
    expect(term.options.linkHandler?.allowNonHttpProtocols).toBe(false);
    expect(term.addons).toHaveLength(3); // fit, links, webgl
    expect(fake.fits[0]!.fit).toHaveBeenCalledOnce();
    expect(fake.open).toHaveBeenCalledWith(TMUX, 80, 24, expect.anything());
    expect(fake.states).toEqual([{ kind: "ready", renderer: "webgl" }]);
    expect(term.focused).toBe(true);
  });

  it("writes output bytes and sends typed input", async () => {
    const { fake } = setup();
    await settle();
    const term = fake.terms[0]!;
    fake.handlers[0]!.onData(new TextEncoder().encode("hello"));
    expect(term.text()).toBe("hello");
    term.input("ls\r");
    expect(fake.connection.write).toHaveBeenCalledWith("ls\r");
  });

  it("drops input typed before the PTY is open", async () => {
    const fake = fakeDeps();
    const pending = Promise.withResolvers<ReturnType<typeof fakeConnection>>();
    fake.open.mockReturnValue(pending.promise);
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    fake.terms[0]!.input("early");
    fake.terms[0]!.resize(80, 30);
    pending.resolve(fake.connection);
    await settle();
    expect(fake.connection.write).not.toHaveBeenCalled();
    // The size changed while opening: it is sent once the PTY is open.
    expect(fake.connection.resize).toHaveBeenCalledWith(80, 30);
  });

  it("sends a width that changed while opening", async () => {
    const fake = fakeDeps();
    const pending = Promise.withResolvers<ReturnType<typeof fakeConnection>>();
    fake.open.mockReturnValue(pending.promise);
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    fake.terms[0]!.resize(100, 24);
    pending.resolve(fake.connection);
    await settle();
    expect(fake.connection.resize).toHaveBeenCalledWith(100, 24);
  });

  it("refits after resizes pause and sends the new size", async () => {
    vi.useFakeTimers();
    const { fake } = setup();
    await vi.runAllTimersAsync();
    const fit = fake.fits[0]!;
    fake.resizeHost();
    fake.resizeHost();
    expect(fit.fit).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(RESIZE_DEBOUNCE_MS);
    expect(fit.fit).toHaveBeenCalledTimes(2);
    fake.terms[0]!.resize(120, 40);
    expect(fake.connection.resize).toHaveBeenCalledWith(120, 40);
  });

  it("ignores failed writes and resizes", async () => {
    const { fake } = setup();
    await settle();
    fake.connection.write.mockRejectedValueOnce("the terminal is closed");
    fake.connection.resize.mockRejectedValueOnce("the terminal is closed");
    fake.terms[0]!.input("x");
    fake.terms[0]!.resize(10, 10);
    await settle();
    expect(fake.states).toEqual([{ kind: "ready", renderer: "webgl" }]);
  });

  it("opens links only on ⌘-click, for links and OSC 8 alike", async () => {
    const { fake } = setup();
    await settle();
    const activate = fake.terms[0]!.options.linkHandler!.activate;
    activate(new MouseEvent("click"), "https://example.com", undefined as never);
    expect(fake.openLink).not.toHaveBeenCalled();
    activate(new MouseEvent("click", { metaKey: true }), "https://example.com", undefined as never);
    expect(fake.openLink).toHaveBeenCalledWith("https://example.com");
  });

  it("installs the macOS key handler", async () => {
    const { fake } = setup();
    await settle();
    const term = fake.terms[0]!;
    expect(term.keyHandler!(new KeyboardEvent("keydown", { key: "Enter", shiftKey: true }))).toBe(false);
    expect(fake.connection.write).toHaveBeenCalledWith("\x1b\r");
  });

  it("falls back to the DOM renderer", async () => {
    const fake = fakeDeps();
    fake.webglFails = true;
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    expect(fake.states).toEqual([{ kind: "ready", renderer: "dom" }]);
  });

  it("follows the settings: read when xterm.js is created, Option as Meta also later", async () => {
    const fake = fakeDeps();
    const prefs: TerminalPrefs = { optionIsMeta: true, renderer: "webgl" };
    const read = vi.fn(() => prefs);
    const mounted = mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}), read);
    mounted.setOptionIsMeta(false); // not created yet: nothing to change
    expect(read).not.toHaveBeenCalled();
    prefs.optionIsMeta = false;
    prefs.renderer = "dom";
    await settle();
    const term = fake.terms[0]!;
    expect(read).toHaveBeenCalledOnce();
    expect(term.options.macOptionIsMeta).toBe(false);
    expect(term.addons).toHaveLength(2); // fit, links: no WebGL
    expect(fake.states).toEqual([{ kind: "ready", renderer: "dom" }]);
    mounted.setOptionIsMeta(true);
    expect(term.options.macOptionIsMeta).toBe(true);
    mounted.dispose();
    mounted.setOptionIsMeta(false);
    expect(term.options.macOptionIsMeta).toBe(true);
  });

  it("goes on when the fonts fail to load", async () => {
    const fake = fakeDeps();
    fake.fontsReady.mockRejectedValue(new Error("font"));
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    expect(fake.terms).toHaveLength(1);
  });

  it("reports an open failure", async () => {
    const fake = fakeDeps();
    fake.open.mockRejectedValue("could not run tmux: not found");
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    expect(fake.states).toEqual([{ kind: "failed", message: "could not run tmux: not found" }]);
  });

  it("reports a detach and closes the connection", async () => {
    const { fake } = setup();
    await settle();
    fake.handlers[0]!.onExit();
    expect(fake.states.at(-1)).toEqual({ kind: "detached" });
    expect(fake.connection.close).toHaveBeenCalledOnce();
  });

  it("closes a connection whose stream ended while it was opening", async () => {
    const fake = fakeDeps();
    const pending = Promise.withResolvers<ReturnType<typeof fakeConnection>>();
    fake.open.mockReturnValue(pending.promise);
    mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    fake.handlers[0]!.onExit();
    pending.resolve(fake.connection);
    await settle();
    expect(fake.connection.close).toHaveBeenCalledOnce();
    expect(fake.states).toEqual([{ kind: "detached" }]);
  });

  it("refits and takes focus when shown again, once xterm.js is open", async () => {
    const { fake, mounted } = setup();
    mounted.show(); // still loading the fonts: nothing to show yet
    await settle();
    const term = fake.terms[0]!;
    term.focused = false;
    mounted.show();
    expect(fake.fits[0]!.fit).toHaveBeenCalledTimes(2);
    expect(term.focused).toBe(true);
    mounted.dispose();
    term.focused = false;
    mounted.show();
    expect(term.focused).toBe(false);
  });

  it("tears down: stops observing, detaches and disposes", async () => {
    const { fake, dispose } = setup();
    await settle();
    fake.connection.close.mockRejectedValueOnce("gone");
    dispose();
    expect(fake.unobserve).toHaveBeenCalledOnce();
    expect(fake.connection.close).toHaveBeenCalledOnce();
    expect(fake.terms[0]!.disposed).toBe(true);
    // Late output and a late exit are ignored.
    fake.handlers[0]!.onData(new Uint8Array([65]));
    fake.handlers[0]!.onExit();
    expect(fake.terms[0]!.written).toHaveLength(0);
    expect(fake.states).toEqual([{ kind: "ready", renderer: "webgl" }]);
  });

  it("does nothing when disposed before the fonts are ready", async () => {
    const { fake, dispose } = setup();
    dispose();
    await settle();
    expect(fake.terms).toHaveLength(0);
    expect(fake.open).not.toHaveBeenCalled();
  });

  it("closes a connection that opens after disposal, and stays quiet on failures", async () => {
    const fake = fakeDeps();
    const pending = Promise.withResolvers<ReturnType<typeof fakeConnection>>();
    fake.open.mockReturnValue(pending.promise);
    const { dispose } = mountTerminal(document.createElement("div"), TMUX, fake.deps(() => {}));
    await settle();
    dispose();
    pending.resolve(fake.connection);
    await settle();
    expect(fake.connection.close).toHaveBeenCalledOnce();
    expect(fake.states).toEqual([]);

    const failing = fakeDeps();
    const refused = Promise.withResolvers<ReturnType<typeof fakeConnection>>();
    failing.open.mockReturnValue(refused.promise);
    const { dispose: disposeFailing } = mountTerminal(document.createElement("div"), TMUX, failing.deps(() => {}));
    await settle();
    disposeFailing();
    refused.reject("late failure");
    await settle();
    expect(failing.open).toHaveBeenCalledOnce();
    expect(failing.states).toEqual([]);
  });
});

// Tests for terminal links: only http(s), only on ⌘-click, failures swallowed.
import { describe, expect, it, vi } from "vitest";
import { isWebLink, linkActivator } from "./links";

describe("isWebLink", () => {
  it("accepts http and https links with a host", () => {
    expect(isWebLink("https://example.com/a?b#c")).toBe(true);
    expect(isWebLink("http://localhost:1420/")).toBe(true);
  });

  it("refuses other schemes and broken URLs", () => {
    for (const uri of ["file:///etc/hosts", "javascript:alert(1)", "mailto:a@b.c", "example.com", "", "http://"]) {
      expect(isWebLink(uri), uri).toBe(false);
    }
  });
});

describe("linkActivator", () => {
  const click = (metaKey: boolean) => new MouseEvent("click", { metaKey, cancelable: true });

  it("opens a web link on ⌘-click", () => {
    const open = vi.fn(() => Promise.resolve());
    const event = click(true);
    linkActivator(open)(event, "https://example.com");
    expect(open).toHaveBeenCalledWith("https://example.com");
    expect(event.defaultPrevented).toBe(true);
  });

  it("ignores plain clicks and non-web links", () => {
    const open = vi.fn(() => Promise.resolve());
    const activate = linkActivator(open);
    activate(click(false), "https://example.com");
    activate(click(true), "file:///etc/hosts");
    expect(open).not.toHaveBeenCalled();
  });

  it("swallows a refused link", async () => {
    const open = vi.fn(() => Promise.reject(new Error("refused")));
    linkActivator(open)(click(true), "https://example.com");
    await Promise.resolve();
    expect(open).toHaveBeenCalledOnce();
  });
});

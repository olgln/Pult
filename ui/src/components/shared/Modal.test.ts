// Tests for the modal shell: labelled by its title, first stop focused, Tab kept inside, Escape closes, focus returned.
import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Modal from "./Modal.svelte";

const body = (html: string) => createRawSnippet(() => ({ render: () => html }));
const key = (target: EventTarget, k: string, init: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event;
};

afterEach(() => {
  document.body.innerHTML = "";
});

describe("Modal", () => {
  it("is a modal dialog named by its heading, focused on its first stop", () => {
    render(Modal, {
      title: "Sample dialog",
      onclose: vi.fn(),
      children: body("<div><p>Text</p><button>First</button><button>Last</button></div>"),
    });
    const dialog = screen.getByRole("dialog", { name: "Sample dialog" });
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Sample dialog");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "First" }));
  });

  it("wraps Tab at both ends and closes on Escape", () => {
    const onclose = vi.fn();
    render(Modal, {
      title: "Sample dialog",
      onclose,
      children: body("<div><button>First</button><button>Last</button></div>"),
    });
    const first = screen.getByRole("button", { name: "First" });
    const last = screen.getByRole("button", { name: "Last" });
    expect(key(first, "Tab", { shiftKey: true }).defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(last);
    expect(key(last, "Tab").defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(first);
    expect(key(window, "Escape").defaultPrevented).toBe(true);
    expect(onclose).toHaveBeenCalledOnce();
  });

  it("keeps focus where it was when nothing inside can take it, and gives it back on close", () => {
    const opener = document.createElement("button");
    document.body.append(opener);
    opener.focus();
    const { unmount } = render(Modal, {
      title: "Sample dialog",
      onclose: vi.fn(),
      children: body("<p>Only text</p>"),
    });
    expect(document.activeElement).toBe(opener);
    unmount();
    expect(document.activeElement).toBe(opener);
  });
});

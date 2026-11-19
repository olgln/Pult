// Tests for the session header: title, state line, subagents, project and branch, tag, actions and their notice, drag region.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Header from "./Header.svelte";
import { NOW, makeSession } from "../../testing/session";

const waiting = makeSession({
  title: "Raise the limit",
  status: "needs_you",
  since: NOW - 4 * 60_000,
  project: "acme-api",
  branch: "main",
});

describe("Header", () => {
  it("shows the title, the state with its time, project and branch", () => {
    const { container } = render(Header, { session: waiting, now: NOW });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Raise the limit");
    const state = container.querySelector(".state")!;
    expect(state.textContent).toBe("Needs you · 4 min");
    expect(state.classList.contains("state--wait")).toBe(true);
    expect(container.querySelector(".meta")!.textContent).toContain("acme-api, branch main");
    expect(container.querySelector(".tag")).toBeNull();
    expect(container.querySelector(".subagents")).toBeNull();
    expect(container.querySelector('header[data-tauri-drag-region="deep"]')).not.toBeNull();
  });

  it("shows how many subagents are working next to the state", () => {
    const session = makeSession({ status: "working", subagents: 3, since: NOW });
    const { container } = render(Header, { session, now: NOW });
    expect(container.querySelector(".state")!.textContent).toBe("Working · 0 s");
    expect(container.querySelector(".subagents")!.textContent).toBe("3 subagents working");
  });

  it("shows only the project without a branch, and the tag of a foreign session", () => {
    const session = makeSession({ branch: null, place: "terminal", project: "docs-site" });
    const { container } = render(Header, { session, now: NOW });
    expect(container.querySelector(".meta")!.textContent).toContain("docs-site");
    expect(container.querySelector(".meta")!.textContent).not.toContain("branch");
    expect(container.querySelector(".tag")!.textContent).toBe("Elsewhere");
  });

  it("hides a detached HEAD", () => {
    const { container } = render(Header, { session: makeSession({ branch: "HEAD" }), now: NOW });
    expect(container.querySelector(".meta")!.textContent).not.toContain("branch");
  });

  it("says Unknown, in grey, when Pult cannot tell whether the session runs", () => {
    const session = makeSession({ liveness: "unknown", place: null, since: NOW - 60_000 });
    const { container } = render(Header, { session, now: NOW });
    const state = container.querySelector(".state")!;
    expect(state.textContent).toBe("Unknown · 1 min");
    expect(state.classList.contains("state--unknown")).toBe(true);
    expect(container.querySelector(".tag")!.textContent).toBe("Unknown");
  });

  it("puts the error text of a failed session in the state's tooltip", () => {
    const failed = makeSession({ status: "error", error: "server_error" });
    const { container, unmount } = render(Header, { session: failed, now: NOW });
    expect(container.querySelector<HTMLElement>(".state")!.title).toBe("server_error");
    unmount();
    const ok = render(Header, { session: waiting, now: NOW });
    expect(ok.container.querySelector(".state")!.hasAttribute("title")).toBe(false);
  });

  it("disables the actions while they have no handler", () => {
    render(Header, { session: waiting, now: NOW });
    for (const name of ["Open in VS Code", "Rename"]) {
      const button = screen.getByRole<HTMLButtonElement>("button", { name });
      expect(button.disabled).toBe(true);
      expect(button.title).toBe("Not available yet");
    }
  });

  it("calls the action handlers", async () => {
    const onopenineditor = vi.fn();
    const onrename = vi.fn();
    render(Header, { session: waiting, now: NOW, onopenineditor, onrename });
    const open = screen.getByRole<HTMLButtonElement>("button", { name: "Open in VS Code" });
    const rename = screen.getByRole<HTMLButtonElement>("button", { name: "Rename" });
    expect(open.disabled || rename.disabled).toBe(false);
    expect(open.title + rename.title).toBe("");
    await fireEvent.click(open);
    await fireEvent.click(rename);
    expect(onopenineditor).toHaveBeenCalledOnce();
    expect(onrename).toHaveBeenCalledOnce();
  });

  it("shows a notice beside the actions, as an alert when it is an error", async () => {
    const text = "Opened in VS Code. Copied: pult attach 3 — paste it in the VS Code terminal.";
    const { container, rerender } = render(Header, { session: waiting, now: NOW });
    expect(container.querySelector(".notice")).toBeNull();
    await rerender({ notice: { text, error: false } });
    const status = screen.getByRole("status");
    expect(status.textContent).toBe(text);
    expect(status.title).toBe(text);
    expect(status.closest(".actions")).not.toBeNull();
    expect(status.classList.contains("notice--error")).toBe(false);
    await rerender({ notice: { text: "The project folder is not known.", error: true } });
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toBe("The project folder is not known.");
    expect(alert.classList.contains("notice--error")).toBe(true);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("ignores clicks on disabled actions", async () => {
    render(Header, { session: waiting, now: NOW });
    await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    await fireEvent.click(screen.getByRole("button", { name: "Open in VS Code" }));
  });
});

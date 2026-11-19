// Tests for the session header: title and its field, state line, subagents, project and branch, tag, actions (rename, archive) and their notice, drag region.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Header from "./Header.svelte";
import { TitleRenamer, type Rename } from "../../lib/sessions/labels/rename.svelte";
import type { Session } from "../../lib/sessions/model/session";
import { HeaderNotice } from "../../lib/ui/notice.svelte";
import { NOW, makeSession, stoppedSession } from "../../testing/session";

/** Renders the header with a renamer whose backend call is `rename`. */
function renderHeader(props: { session: Session } & Record<string, unknown>) {
  const rename = vi.fn<Rename>(() => Promise.resolve());
  const renamer = new TitleRenamer(new HeaderNotice(), rename);
  return { rename, renamer, ...render(Header, { now: NOW, renamer, ...props }) };
}

const waiting = makeSession({
  title: "Raise the limit",
  status: "needs_you",
  since: NOW - 4 * 60_000,
  project: "acme-api",
  branch: "main",
});

describe("Header", () => {
  it("shows the title, the state with its time, project and branch", () => {
    const { container } = renderHeader({ session: waiting });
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
    const { container } = renderHeader({ session });
    expect(container.querySelector(".state")!.textContent).toBe("Working · 0 s");
    expect(container.querySelector(".subagents")!.textContent).toBe("3 subagents working");
  });

  it("shows only the project without a branch, and the tag of a foreign session", () => {
    const session = makeSession({ branch: null, place: "terminal", project: "docs-site" });
    const { container } = renderHeader({ session });
    expect(container.querySelector(".meta")!.textContent).toContain("docs-site");
    expect(container.querySelector(".meta")!.textContent).not.toContain("branch");
    expect(container.querySelector(".tag")!.textContent).toBe("Elsewhere");
  });

  it("hides a detached HEAD", () => {
    const { container } = renderHeader({ session: makeSession({ branch: "HEAD" }) });
    expect(container.querySelector(".meta")!.textContent).not.toContain("branch");
  });

  it("says Unknown, in grey, when Pult cannot tell whether the session runs", () => {
    const session = makeSession({ liveness: "unknown", place: null, since: NOW - 60_000 });
    const { container } = renderHeader({ session });
    const state = container.querySelector(".state")!;
    expect(state.textContent).toBe("Unknown · 1 min");
    expect(state.classList.contains("state--unknown")).toBe(true);
    expect(container.querySelector(".tag")!.textContent).toBe("Unknown");
  });

  it("puts the error text of a failed session in the state's tooltip", () => {
    const failed = makeSession({ status: "error", error: "server_error" });
    const { container, unmount } = renderHeader({ session: failed });
    expect(container.querySelector<HTMLElement>(".state")!.title).toBe("server_error");
    unmount();
    const ok = renderHeader({ session: waiting });
    expect(ok.container.querySelector(".state")!.hasAttribute("title")).toBe(false);
  });

  it("disables the actions while they have no handler", () => {
    renderHeader({ session: stoppedSession() });
    for (const name of ["Open in VS Code", "Archive"]) {
      const button = screen.getByRole<HTMLButtonElement>("button", { name });
      expect(button.disabled).toBe(true);
      expect(button.title).toBe("Not available yet");
    }
  });

  it("calls the action handlers", async () => {
    const onopenineditor = vi.fn();
    const onarchive = vi.fn();
    renderHeader({ session: stoppedSession(), onopenineditor, onarchive });
    const open = screen.getByRole<HTMLButtonElement>("button", { name: "Open in VS Code" });
    const archive = screen.getByRole<HTMLButtonElement>("button", { name: "Archive" });
    expect(open.disabled || archive.disabled).toBe(false);
    expect(open.title + archive.title).toBe("");
    await fireEvent.click(open);
    await fireEvent.click(archive);
    expect(onopenineditor).toHaveBeenCalledOnce();
    expect(onarchive).toHaveBeenCalledOnce();
  });

  it("offers Archive only for a session that is not running, and Unarchive for an archived one", async () => {
    const onarchive = vi.fn();
    const { rerender } = renderHeader({ session: waiting, onarchive });
    const archive = screen.getByRole<HTMLButtonElement>("button", { name: "Archive" });
    expect(archive.disabled).toBe(true);
    expect(archive.title).toBe("Stop the session to archive it");
    await rerender({ session: stoppedSession({ archived: true }) });
    const unarchive = screen.getByRole<HTMLButtonElement>("button", { name: "Unarchive" });
    expect(unarchive.disabled).toBe(false);
    expect(screen.getByText("Archived").classList.contains("tag")).toBe(true);
  });

  it("turns the title into a field on Rename or a double click, and saves through the renamer", async () => {
    const { rename, renamer } = renderHeader({ session: waiting });
    const title = screen.getByRole("heading", { level: 1 });
    expect(title.closest('[data-tauri-drag-region="false"]')).not.toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    expect(renamer.editing).toBe("s1");
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Session title" });
    expect(screen.queryByRole("heading")).toBeNull();
    await fireEvent.keyDown(field, { key: "Escape" });
    expect(renamer.editing).toBeNull();
    await fireEvent.dblClick(screen.getByRole("heading", { level: 1 }));
    const again = screen.getByRole<HTMLInputElement>("textbox", { name: "Session title" });
    again.value = "Lower the limit";
    await fireEvent.keyDown(again, { key: "Enter" });
    expect(rename).toHaveBeenCalledExactlyOnceWith("s1", "Lower the limit");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Raise the limit");
  });

  it("shows a notice beside the actions, as an alert when it is an error", async () => {
    const text = "Opened in VS Code. Copied: pult attach 3 — paste it in the VS Code terminal.";
    const { container, rerender } = renderHeader({ session: waiting });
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
    renderHeader({ session: stoppedSession() });
    await fireEvent.click(screen.getByRole("button", { name: "Archive" }));
    await fireEvent.click(screen.getByRole("button", { name: "Open in VS Code" }));
  });
});

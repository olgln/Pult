// Tests for the sidebar: drag strip, version, "Needs you" on top, project groups, history limit, search, the history and archive toggles and the empty note, the rows' archive buttons, the detail lines of same-titled sessions, ⌘-digits and hints, ⌘K focus, list states, the Settings button.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Sidebar from "./Sidebar.svelte";
import { ListView } from "../../lib/sessions/list/view.svelte";
import type { Session } from "../../lib/sessions/model/session";
import { NOW, makeSession, stoppedSession } from "../../testing/session";

const sessions = [
  makeSession({ id: "w", title: "Waiting one", project: "acme-api", status: "needs_you" }),
  makeSession({ id: "a", title: "Busy one", project: "acme-api", status: "working" }),
  // Stopped, but with a background-job record: current, so listed without the history.
  stoppedSession({ id: "d", title: "Docs one", project: "docs-site", job: { id: "0c3f563e", state: "done", summary: null } }),
];

function renderSidebar(list: Session[] = sessions, extra = {}) {
  const onselect = vi.fn();
  const view = new ListView({ sessions: list, selectedId: "a" });
  const result = render(Sidebar, {
    view,
    now: NOW,
    onselect,
    version: { kind: "ready", version: "0.1.0" },
    ...extra,
  });
  return { ...result, onselect, view };
}

const groupNames = () =>
  screen.getAllByRole("region").map((r) => within(r).getByRole("heading").firstChild?.textContent);

describe("Sidebar", () => {
  it("is a labelled region with a drag strip and the version", () => {
    const { container } = renderSidebar();
    expect(screen.getByRole("complementary", { name: "Sessions" })).toBeTruthy();
    expect(container.querySelector('[data-tauri-drag-region="deep"]')).not.toBeNull();
    expect(screen.getByTestId("version").textContent).toBe("v0.1.0");
  });

  it("puts the waiting block above the project groups", () => {
    renderSidebar();
    expect(groupNames()).toEqual(["Needs you", "acme-api", "docs-site"]);
    const waiting = screen.getByRole("region", { name: "Needs you" });
    expect(within(waiting).getByRole("button").textContent).toContain("Waiting one");
  });

  it("leaves out the waiting block when nobody waits", () => {
    renderSidebar(sessions.slice(1));
    expect(groupNames()).toEqual(["acme-api", "docs-site"]);
  });

  it("selects a session on click", async () => {
    const { onselect } = renderSidebar();
    await fireEvent.click(screen.getByRole("button", { name: /Docs one/ }));
    expect(onselect).toHaveBeenCalledExactlyOnceWith("d");
  });

  it("filters by the search text and says when nothing matches", async () => {
    renderSidebar();
    const box = screen.getByRole("searchbox");
    await fireEvent.input(box, { target: { value: "docs" } });
    expect(groupNames()).toEqual(["docs-site"]);
    await fireEvent.input(box, { target: { value: "nothing like this" } });
    expect(screen.queryAllByRole("region")).toHaveLength(0);
    expect(screen.getByText("No sessions match the search.")).toBeTruthy();
  });

  it("says when there are no sessions at all", () => {
    renderSidebar([]);
    expect(screen.getByText("No sessions yet.")).toBeTruthy();
  });

  it("limits the history of a project, except while searching", async () => {
    const old = Array.from({ length: 6 }, (_, i) =>
      stoppedSession({ id: `o${i}`, title: `Old ${i}`, since: NOW - i * 60_000 }),
    );
    const { view } = renderSidebar(old);
    await fireEvent.click(screen.getByRole("button", { name: "History (6)" }));
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
    const more = screen.getByRole("button", { name: "Show all (6)" });
    await fireEvent.click(more);
    expect(screen.getAllByRole("listitem")).toHaveLength(6);
    expect(more.textContent).toBe("Show fewer");
    await fireEvent.click(more);
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
    await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "old" } });
    expect(view.query).toBe("old");
    expect(screen.getAllByRole("listitem")).toHaveLength(6);
    expect(screen.queryByRole("button", { name: /Show all/ })).toBeNull();
  });

  it("numbers the rows in the view's order across the groups, and hints only when asked", async () => {
    const { view, rerender } = renderSidebar();
    const rows = screen.getAllByRole("listitem").map((li) => within(li).getByRole("button"));
    expect(rows.map((b) => b.getAttribute("aria-keyshortcuts"))).toEqual([
      "Meta+1",
      "Meta+2",
      "Meta+3",
    ]);
    expect(rows.map((b) => b.textContent)).toEqual(
      view.order.map((s) => expect.stringContaining(s.title)),
    );
    expect(document.querySelectorAll(".when.hint")).toHaveLength(0);
    await rerender({ hints: true });
    expect(document.querySelectorAll(".when.hint")).toHaveLength(3);
  });

  it("focuses the search with its text selected through focusSearch", async () => {
    const { component } = renderSidebar();
    const box = screen.getByRole<HTMLInputElement>("searchbox");
    await fireEvent.input(box, { target: { value: "docs" } });
    component.focusSearch();
    expect(document.activeElement).toBe(box);
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, 4]);
  });

  it("shows a quiet placeholder while the list loads", () => {
    renderSidebar([], { listState: "loading" });
    expect(screen.getByRole("status").textContent).toBe("Loading sessions…");
    expect(screen.queryByText("No sessions yet.")).toBeNull();
  });

  it("says when the list is unavailable, with the reason as a tooltip", async () => {
    const { rerender } = renderSidebar([], { listState: "unavailable", error: "no backend" });
    const status = screen.getByRole("status");
    expect(status.textContent).toBe("Session list unavailable.");
    expect(status.title).toBe("no backend");
    await rerender({ error: null });
    expect(screen.getByRole("status").hasAttribute("title")).toBe(false);
  });

  it("hides archived sessions behind a quiet toggle below the list", async () => {
    const archived = stoppedSession({ id: "x", title: "Shelved one", project: "docs-site", archived: true });
    const { view } = renderSidebar([...sessions, archived]);
    expect(screen.queryByRole("button", { name: /Shelved one/ })).toBeNull();
    const toggle = screen.getByRole("button", { name: "Archived (1)" });
    expect(toggle.closest("nav")).not.toBeNull();
    await fireEvent.click(toggle);
    expect(view.showArchived).toBe(true);
    expect(screen.getByRole("button", { name: /Shelved one/ }).classList.contains("archived")).toBe(true);
    expect(toggle.textContent).toBe("Hide archived");
    await fireEvent.click(toggle);
    expect(screen.queryByRole("button", { name: /Shelved one/ })).toBeNull();
  });

  it("keeps history behind a quiet toggle below the list, and searches it anyway", async () => {
    const past = stoppedSession({ id: "p", title: "Past one", project: "zeta" });
    const { view } = renderSidebar([...sessions, past]);
    expect(groupNames()).toEqual(["Needs you", "acme-api", "docs-site"]);
    const toggle = screen.getByRole("button", { name: "History (1)" });
    expect(toggle.closest("nav")).not.toBeNull();
    await fireEvent.click(toggle);
    expect(view.showHistory).toBe(true);
    expect(groupNames()).toEqual(["Needs you", "acme-api", "docs-site", "zeta"]);
    expect(toggle.textContent).toBe("Hide history");
    await fireEvent.click(toggle);
    expect(screen.queryByRole("button", { name: /Past one/ })).toBeNull();
    await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "past" } });
    expect(groupNames()).toEqual(["zeta"]);
  });

  it("says when no session is current, above the history toggle", () => {
    renderSidebar([stoppedSession({ id: "p", title: "Past one" })]);
    expect(screen.queryAllByRole("region")).toHaveLength(0);
    const note = screen.getByText("No current sessions.");
    const toggle = screen.getByRole("button", { name: "History (1)" });
    expect(note.compareDocumentPosition(toggle) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("has no toggles without history or archived sessions, and says when every session is archived", () => {
    const { unmount } = renderSidebar();
    expect(screen.queryByRole("button", { name: /Archived/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /History/ })).toBeNull();
    unmount();
    renderSidebar([stoppedSession({ archived: true })]);
    expect(screen.getByText("Every session is archived.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Archived (1)" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /History/ })).toBeNull();
  });

  it("has a New session button, and a Settings button once it has a handler", () => {
    renderSidebar();
    expect(screen.getByRole("button", { name: "New session" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
  });

  it("opens the settings from its button", async () => {
    const onsettings = vi.fn();
    renderSidebar(sessions, { onsettings });
    await fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(onsettings).toHaveBeenCalledOnce();
  });

  it("archives a stopped row from its own button without selecting it", async () => {
    const onarchive = vi.fn();
    const { onselect } = renderSidebar(sessions, { onarchive });
    const docs = screen.getByRole("region", { name: "docs-site" });
    await fireEvent.click(within(docs).getByRole("button", { name: "Archive" }));
    expect(onarchive).toHaveBeenCalledExactlyOnceWith("d");
    expect(onselect).not.toHaveBeenCalled();
    // The running rows have none.
    expect(screen.getAllByRole("button", { name: "Archive" })).toHaveLength(1);
  });

  it("shows the detail line of sessions that share a title in a project, archived ones counted", () => {
    renderSidebar([
      makeSession({ id: "a", title: "Same", detail: "First prompt" }),
      stoppedSession({ id: "b", title: "Same", detail: "Second prompt", archived: true }),
      stoppedSession({ id: "c", title: "Same", project: "docs-site", detail: "Elsewhere" }),
    ]);
    const details = [...document.querySelectorAll(".detail")].map((e) => e.textContent);
    expect(details).toEqual(["First prompt"]);
  });
});

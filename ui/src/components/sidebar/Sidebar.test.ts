// Tests for the sidebar: drag strip, version, "Needs you" on top, project folders that fold (and projects with nothing current left out), their History buttons, search, the archive toggle and the empty note, the rows' archive buttons, the detail lines of same-titled sessions, ⌘-digits and hints, ⌘K focus, list states, the Settings button.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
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

/** The regions' names, top to bottom (the title each one is labelled by). */
const groupNames = () =>
  screen
    .getAllByRole("region")
    .map((r) => document.getElementById(r.getAttribute("aria-labelledby")!)!.textContent);

const digits = () =>
  screen.getAllByRole("listitem").map((li) => within(li).getAllByRole("button")[0]!.getAttribute("aria-keyshortcuts"));

describe("Sidebar", () => {
  beforeEach(() => localStorage.clear());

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

  it("shows a project's history under its button, each project on its own, except while searching", async () => {
    const old = (project: string, n: number) =>
      Array.from({ length: n }, (_, i) =>
        stoppedSession({ id: `${project}${i}`, title: `Old ${i}`, project, since: NOW - i * 60_000 }),
      );
    const zetaOne = makeSession({ id: "z", title: "Zeta one", project: "zeta" });
    const { view } = renderSidebar([...sessions, zetaOne, ...old("acme-api", 2), ...old("zeta", 3)]);
    expect(groupNames()).toEqual(["Needs you", "acme-api", "docs-site", "zeta"]);
    const acme = screen.getByRole("region", { name: "acme-api" });
    const zeta = screen.getByRole("region", { name: "zeta" });
    expect(within(acme).getByRole("heading").textContent).toContain("(1)");
    expect(within(zeta).getAllByRole("listitem")).toHaveLength(1);
    const more = within(zeta).getByRole("button", { name: "History (3)" });
    expect(within(acme).getByRole("button", { name: "History (2)" })).toBeTruthy();
    expect(screen.queryByRole("region", { name: "docs-site" })!.textContent).not.toContain("History");
    await fireEvent.click(more);
    expect(within(zeta).getAllByRole("listitem")).toHaveLength(4);
    expect(within(acme).getAllByRole("listitem")).toHaveLength(1);
    expect(more.textContent).toBe("Hide history");
    await fireEvent.click(more);
    expect(within(zeta).getAllByRole("listitem")).toHaveLength(1);
    await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "old" } });
    expect(view.query).toBe("old");
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
    expect(screen.queryByRole("button", { name: /History/ })).toBeNull();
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

  it("leaves out a project with nothing current, saying so, until a search finds it", async () => {
    renderSidebar([stoppedSession({ id: "p", title: "Past one", project: "zeta" })]);
    expect(screen.queryAllByRole("region")).toHaveLength(0);
    expect(screen.queryByRole("button", { name: /History/ })).toBeNull();
    expect(screen.getByText("No current sessions.")).toBeTruthy();
    await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "past" } });
    expect(groupNames()).toEqual(["zeta"]);
    expect(screen.getByRole("button", { name: /Past one/ })).toBeTruthy();
    expect(document.querySelector(".empty")).toBeNull();
  });

  it("shows the selected session of a project with nothing current, alone under its heading", () => {
    renderSidebar([...sessions, stoppedSession({ id: "a", title: "Past one", project: "zeta" })].slice(2));
    expect(groupNames()).toEqual(["docs-site", "zeta"]);
    const zeta = screen.getByRole("region", { name: "zeta" });
    expect(within(zeta).getAllByRole("listitem")).toHaveLength(1);
    expect(within(zeta).queryByRole("button", { name: /History/ })).toBeNull();
  });

  it("folds a project folder by its heading, remembered, keeping the selected row and the ⌘-digits on screen", async () => {
    const { view, unmount } = renderSidebar([...sessions, makeSession({ id: "z", title: "Zeta one", project: "zeta" })]);
    const waiting = within(screen.getByRole("region", { name: "Needs you" })).getAllByRole("button");
    expect(waiting.some((b) => b.hasAttribute("aria-expanded"))).toBe(false);
    const docs = within(screen.getByRole("region", { name: "docs-site" }));
    const fold = docs.getByRole("button", { name: "docs-site (1)" });
    expect(fold.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(fold);
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    expect(docs.queryAllByRole("listitem")).toHaveLength(0);
    expect(digits()).toEqual(["Meta+1", "Meta+2", "Meta+3"]);
    expect(view.collapsed).toEqual(new Set(["docs-site"]));
    const acme = within(screen.getByRole("region", { name: "acme-api" }));
    await fireEvent.click(acme.getByRole("button", { name: "acme-api (1)" }));
    // "a" is selected: it stays under its folded heading.
    expect(acme.getAllByRole("listitem")).toHaveLength(1);
    await fireEvent.input(screen.getByRole("searchbox"), { target: { value: "one" } });
    expect(docs.getAllByRole("listitem")).toHaveLength(1);
    expect(fold.getAttribute("aria-expanded")).toBe("true");
    unmount();
    renderSidebar();
    const again = screen.getByRole("region", { name: "docs-site" });
    expect(within(again).queryAllByRole("listitem")).toHaveLength(0);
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

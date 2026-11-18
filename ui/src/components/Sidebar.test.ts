// Tests for the sidebar: drag strip, version, "Needs you" on top, project groups, search, empty states.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import Sidebar from "./Sidebar.svelte";
import { NOW, makeSession } from "../testing/session";

const sessions = [
  makeSession({ id: "w", title: "Waiting one", project: "acme-api", status: "needs_you" }),
  makeSession({ id: "a", title: "Busy one", project: "acme-api", status: "working" }),
  makeSession({ id: "d", title: "Docs one", project: "docs-site", status: "not_running" }),
];

function renderSidebar(list = sessions) {
  const onselect = vi.fn();
  const result = render(Sidebar, {
    sessions: list,
    now: NOW,
    selectedId: "a",
    onselect,
    version: { kind: "ready", version: "0.1.0" },
  });
  return { ...result, onselect };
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

  it("has a New session button", () => {
    renderSidebar();
    expect(screen.getByRole("button", { name: "New session" })).toBeTruthy();
  });
});

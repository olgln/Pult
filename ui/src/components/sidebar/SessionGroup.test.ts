// Tests for a titled group of sessions: heading, count, list semantics, selection, the history limit.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionGroup from "./SessionGroup.svelte";
import { NOW, makeSession, stoppedSession } from "../../testing/session";

const sessions = [
  makeSession({ id: "a", title: "First" }),
  makeSession({ id: "b", title: "Second" }),
];

describe("SessionGroup", () => {
  it("is a region named by its title, with a count and a list of rows", () => {
    render(SessionGroup, {
      title: "acme-api",
      sessions,
      now: NOW,
      selectedId: "b",
      onselect: vi.fn(),
    });
    const region = screen.getByRole("region", { name: "acme-api" });
    expect(within(region).getByRole("heading", { level: 2 }).textContent).toContain("2");
    const items = within(region).getAllByRole("listitem");
    expect(items).toHaveLength(2);
    const current = within(region).getAllByRole("button").map((b) => b.ariaCurrent);
    expect(current).toEqual([null, "true"]);
    expect(region.classList.contains("waiting")).toBe(false);
  });

  it("can be styled as the waiting block", () => {
    render(SessionGroup, {
      title: "Needs you",
      waiting: true,
      sessions,
      now: NOW,
      selectedId: null,
      onselect: vi.fn(),
    });
    expect(screen.getByRole("region", { name: "Needs you" }).classList.contains("waiting")).toBe(
      true,
    );
  });
});

describe("SessionGroup history limit", () => {
  const history = [
    makeSession({ id: "live", title: "Live one" }),
    ...Array.from({ length: 7 }, (_, i) =>
      stoppedSession({ id: `old${i}`, title: `Old ${i}`, since: NOW - i * 60_000 }),
    ),
  ];
  const rowCount = () => screen.getAllByRole("listitem").length;

  function renderGroup(limited: boolean) {
    render(SessionGroup, {
      title: "acme-api",
      sessions: history,
      now: NOW,
      selectedId: null,
      onselect: vi.fn(),
      limited,
    });
  }

  it("shows the live sessions and the latest five others, then expands and collapses", async () => {
    renderGroup(true);
    expect(rowCount()).toBe(6);
    expect(screen.getByRole("heading", { level: 2 }).textContent).toContain("8");
    const more = screen.getByRole("button", { name: "Show all (8)" });
    expect(more.getAttribute("aria-expanded")).toBe("false");
    expect(more.getAttribute("aria-controls")).toBe(screen.getByRole("list").id);
    await fireEvent.click(more);
    expect(rowCount()).toBe(8);
    expect(more.textContent).toBe("Show fewer");
    expect(more.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(more);
    expect(rowCount()).toBe(6);
  });

  it("shows everything without a button when not limited", () => {
    renderGroup(false);
    expect(rowCount()).toBe(8);
    expect(screen.queryByRole("button", { name: /Show/ })).toBeNull();
  });

  it("has no button when the limit hides nothing", () => {
    render(SessionGroup, {
      title: "docs-site",
      sessions: history.slice(0, 3),
      now: NOW,
      selectedId: null,
      onselect: vi.fn(),
      limited: true,
    });
    expect(rowCount()).toBe(3);
    expect(screen.queryByRole("button", { name: /Show/ })).toBeNull();
  });
});

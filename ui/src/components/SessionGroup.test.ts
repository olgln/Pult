// Tests for a titled group of sessions: heading, count, list semantics, selection.
import { render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionGroup from "./SessionGroup.svelte";
import { NOW, makeSession } from "../testing/session";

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

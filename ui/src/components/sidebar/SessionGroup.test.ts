// Tests for a titled group of sessions: heading, count, list semantics, selection, the "History" button, a project folder's disclosure heading, ⌘-digits, the rows' archive buttons and detail lines.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionGroup from "./SessionGroup.svelte";
import { NOW, makeSession, stoppedSession } from "../../testing/session";

const sessions = [
  makeSession({ id: "a", title: "First" }),
  makeSession({ id: "b", title: "Second" }),
];

const base = { now: NOW, selectedId: null, onselect: vi.fn() };
const shortcuts = () => screen.getAllByRole("button").map((b) => b.getAttribute("aria-keyshortcuts"));

describe("SessionGroup", () => {
  it("is a region named by its title, with a count and a list of rows", () => {
    render(SessionGroup, { ...base, title: "acme-api", rows: sessions, count: 2, selectedId: "b" });
    const region = screen.getByRole("region", { name: "acme-api" });
    expect(within(region).getByRole("heading", { level: 2 }).textContent).toContain("(2)");
    const items = within(region).getAllByRole("listitem");
    expect(items).toHaveLength(2);
    const current = within(region).getAllByRole("button").map((b) => b.ariaCurrent);
    expect(current).toEqual([null, "true"]);
    expect(region.classList.contains("waiting")).toBe(false);
    expect(screen.queryByRole("button", { name: /History/ })).toBeNull();
    expect(region.querySelector("svg")).toBeNull();
    expect(region.classList.contains("folder")).toBe(false);
  });

  it("as a folder, has a heading button that folds and opens it, named and counted as before", async () => {
    const oncollapse = vi.fn();
    const { rerender } = render(SessionGroup, {
      ...base,
      title: "acme-api",
      rows: sessions,
      count: 2,
      history: 3,
      collapsible: true,
      oncollapse,
    });
    const region = screen.getByRole("region", { name: "acme-api" });
    expect(region.classList.contains("folder")).toBe(true);
    const heading = within(region).getByRole("heading", { level: 2 });
    const fold = within(heading).getByRole("button", { name: "acme-api (2)" });
    expect(fold.getAttribute("aria-expanded")).toBe("true");
    expect(fold.getAttribute("aria-controls")).toBe(within(region).getByRole("list").id);
    const icons = [...fold.querySelectorAll("svg")];
    expect(icons).toHaveLength(2);
    expect(icons.every((svg) => svg.getAttribute("aria-hidden") === "true")).toBe(true);
    expect(within(region).getByRole("button", { name: "History (3)" })).toBeTruthy();
    await fireEvent.click(fold);
    expect(oncollapse).toHaveBeenCalledOnce();
    await rerender({ collapsed: true, rows: [sessions[1]!] });
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    expect(within(region).getAllByRole("listitem")).toHaveLength(1);
    expect(within(region).queryByRole("button", { name: /History/ })).toBeNull();
    expect(screen.getByRole("region", { name: "acme-api" })).toBe(region);
  });

  it("as a folder without a count or handler, shows just the name and ignores clicks", async () => {
    render(SessionGroup, { ...base, title: "zeta", rows: [], count: 0, collapsible: true, collapsed: true });
    const fold = screen.getByRole("button", { name: "zeta" });
    await fireEvent.click(fold);
    expect(fold.getAttribute("aria-expanded")).toBe("false");
  });

  it("can be styled as the waiting block", () => {
    render(SessionGroup, { ...base, title: "Needs you", waiting: true, rows: sessions, count: 2 });
    expect(screen.getByRole("region", { name: "Needs you" }).classList.contains("waiting")).toBe(
      true,
    );
  });

  it("numbers its rows from 1 without hints by default", () => {
    render(SessionGroup, { ...base, title: "acme-api", rows: sessions, count: 2 });
    expect(shortcuts()).toEqual(["Meta+1", "Meta+2"]);
    expect(document.querySelectorAll(".when.hint")).toHaveLength(0);
  });

  it("numbers its rows from its start up to the ninth, and passes the hint flag on", async () => {
    const { rerender } = render(SessionGroup, {
      ...base,
      title: "acme-api",
      rows: sessions,
      count: 2,
      start: 8,
      hints: true,
    });
    expect(shortcuts()).toEqual(["Meta+9", null]);
    expect(document.querySelectorAll(".when.hint")).toHaveLength(1);
    await rerender({ start: 9 });
    expect(shortcuts()).toEqual([null, null]);
  });

  it("offers History (N) while its history is hidden, and Hide history once shown", async () => {
    const ontoggle = vi.fn();
    const { rerender } = render(SessionGroup, {
      ...base,
      title: "acme-api",
      rows: sessions,
      count: 2,
      history: 6,
      ontoggle,
    });
    expect(screen.getByRole("heading", { level: 2 }).textContent).toContain("(2)");
    const more = screen.getByRole("button", { name: "History (6)" });
    expect(more.classList.contains("more")).toBe(true);
    expect(more.getAttribute("aria-expanded")).toBe("false");
    expect(more.getAttribute("aria-controls")).toBe(screen.getByRole("list").id);
    await fireEvent.click(more);
    expect(ontoggle).toHaveBeenCalledOnce();
    await rerender({ expanded: true });
    expect(more.textContent).toBe("Hide history");
    expect(more.getAttribute("aria-expanded")).toBe("true");
  });

  it("shows only its heading and the History button while it has no rows on screen", () => {
    render(SessionGroup, { ...base, title: "zeta", rows: [], count: 0, history: 3 });
    expect(screen.getByRole("heading", { level: 2 }).textContent?.trim()).toBe("zeta");
    expect(screen.queryAllByRole("listitem")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "History (3)" })).toBeTruthy();
  });

  it("does nothing on History without a handler", async () => {
    render(SessionGroup, { ...base, title: "acme-api", rows: sessions, count: 8, history: 6 });
    await fireEvent.click(screen.getByRole("button", { name: "History (6)" }));
    expect(screen.getByRole("button", { name: "History (6)" })).toBeTruthy();
  });

  it("gives its rows the archive handler and their detail lines by id", async () => {
    const onarchive = vi.fn();
    const rows = [
      stoppedSession({ id: "a", title: "Same", detail: "First prompt" }),
      stoppedSession({ id: "b", title: "Other", detail: "Not shown" }),
    ];
    const ambiguous = new Set(["a"]);
    render(SessionGroup, { ...base, title: "acme-api", rows, count: 2, onarchive, ambiguous });
    const details = [...document.querySelectorAll(".detail")].map((e) => e.textContent);
    expect(details).toEqual(["First prompt"]);
    const [first] = screen.getAllByRole("button", { name: "Archive" });
    await fireEvent.click(first!);
    expect(onarchive).toHaveBeenCalledExactlyOnceWith("a");
  });
});

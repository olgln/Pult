// Tests for the list as the sidebar shows it: each project's current sessions and its history behind a button, folded folders, projects with nothing current, the archive, order, search, the selected row, ⌘-digits.
import { describe, expect, it } from "vitest";
import { NOW, makeSession, stoppedSession } from "../../../testing/session";
import {
  ROW_SHORTCUTS,
  isListed,
  listedSessions,
  rowDigit,
  visibleList,
  visibleOrder,
  type ViewOptions,
} from "./visible";

const ids = (list: { id: string }[]) => list.map((s) => s.id);
const MIN = 60_000;

const options = (extra: Partial<ViewOptions> = {}): ViewOptions => ({
  query: "",
  selectedId: null,
  expanded: new Set(),
  collapsed: new Set(),
  showArchived: false,
  ...extra,
});

const job = { id: "0c3f563e", state: "working", summary: "Nightly report" } as const;

/** Three projects: "acme-api" with current sessions and history, "docs-site" with only history (its other session waits), "zeta" with only a current one. */
const sessions = [
  makeSession({ id: "busy", title: "Busy", project: "acme-api", status: "working" }),
  makeSession({ id: "late", title: "Late", project: "docs-site", status: "needs_you", since: NOW }),
  makeSession({ id: "early", title: "Early", project: "acme-api", status: "needs_you", since: NOW - MIN }),
  ...Array.from({ length: 3 }, (_, i) =>
    stoppedSession({ id: `old${i}`, title: `Old ${i}`, project: "acme-api", since: NOW - i * MIN }),
  ),
  stoppedSession({ id: "bg", title: "Background", project: "acme-api", since: NOW - 30 * MIN, job }),
  stoppedSession({ id: "docs", title: "Docs", project: "docs-site" }),
  makeSession({ id: "maybe", title: "Maybe", project: "zeta", liveness: "unknown" }),
];

describe("visibleList and visibleOrder", () => {
  it("shows and counts each project's current sessions, its history hidden behind a counted button", () => {
    const list = visibleList(sessions, options());
    expect(ids(list.needsYou)).toEqual(["early", "late"]);
    expect(list.projects).toHaveLength(2);
    const [acme, zeta] = list.projects;
    expect(acme).toMatchObject({ project: "acme-api", count: 2, history: 3, expanded: false, collapsed: false, start: 2 });
    expect(ids(acme!.rows)).toEqual(["busy", "bg"]);
    expect(zeta).toMatchObject({ project: "zeta", count: 1, history: 0, start: 4 });
    expect(ids(visibleOrder(list))).toEqual(["early", "late", "busy", "bg", "maybe"]);
  });

  it("shows the history of an expanded project only, under its current sessions, in the order", () => {
    const list = visibleList(sessions, options({ expanded: new Set(["acme-api"]) }));
    const [acme, zeta] = list.projects;
    expect(acme).toMatchObject({ count: 2, history: 3, expanded: true });
    expect(ids(acme!.rows)).toEqual(["busy", "old0", "old1", "old2", "bg"]);
    expect(zeta!.start).toBe(7);
    expect(ids(visibleOrder(list))).toEqual(["early", "late", "busy", "old0", "old1", "old2", "bg", "maybe"]);
  });

  it("keeps the selected history session on screen while its project is collapsed", () => {
    const list = visibleList(sessions, options({ selectedId: "old1" }));
    expect(ids(list.projects[0]!.rows)).toEqual(["busy", "old1", "bg"]);
    expect(list.projects[0]!.history).toBe(3);
    expect(list.projects[1]!.start).toBe(5);
  });

  it("follows the search: every match, history included, and no History buttons", () => {
    const list = visibleList(sessions, options({ query: "old" }));
    expect(list.needsYou).toEqual([]);
    expect(list.projects).toHaveLength(1);
    expect(list.projects[0]).toMatchObject({ count: 0, history: 0, start: 0 });
    expect(ids(visibleOrder(list))).toEqual(["old0", "old1", "old2"]);
    const docs = visibleList(sessions, options({ query: "docs" }));
    expect(docs.projects).toMatchObject([{ project: "docs-site", count: 0, history: 0 }]);
    expect(ids(visibleOrder(docs))).toEqual(["late", "docs"]);
  });

  it("ignores a query of only spaces", () => {
    expect(visibleList(sessions, options({ query: "  " })).projects[0]!.history).toBe(3);
  });

  it("is empty without sessions", () => {
    const list = visibleList([], options());
    expect(list).toEqual({ needsYou: [], projects: [] });
    expect(visibleOrder(list)).toEqual([]);
  });
});

describe("projects with nothing current", () => {
  it("leaves them out, even with their History button pressed", () => {
    const list = visibleList(sessions, options({ expanded: new Set(["docs-site"]) }));
    expect(list.projects.map((g) => g.project)).toEqual(["acme-api", "zeta"]);
    expect(ids(visibleOrder(list))).toEqual(["early", "late", "busy", "bg", "maybe"]);
  });

  it("shows one for its selected session alone, without a History button", () => {
    const list = visibleList(sessions, options({ selectedId: "docs", expanded: new Set(["docs-site"]) }));
    expect(list.projects.map((g) => g.project)).toEqual(["acme-api", "docs-site", "zeta"]);
    expect(list.projects[1]).toMatchObject({ count: 0, history: 0, collapsed: false, start: 4 });
    expect(ids(list.projects[1]!.rows)).toEqual(["docs"]);
    expect(list.projects[2]!.start).toBe(5);
  });

  it("shows them while searching, with every match", () => {
    const list = visibleList(sessions, options({ query: "docs" }));
    expect(list.projects).toMatchObject([{ project: "docs-site", count: 0, history: 0 }]);
    expect(ids(list.projects[0]!.rows)).toEqual(["docs"]);
  });
});

describe("folded project folders", () => {
  const folded = (extra: Partial<ViewOptions> = {}) =>
    options({ collapsed: new Set(["acme-api", "docs-site"]), ...extra });

  it("show only their heading: no rows, no History button, no ⌘-digits", () => {
    const list = visibleList(sessions, folded({ expanded: new Set(["acme-api"]) }));
    const [acme, zeta] = list.projects;
    expect(acme).toMatchObject({ project: "acme-api", count: 2, history: 0, collapsed: true, rows: [], start: 2 });
    expect(zeta).toMatchObject({ project: "zeta", collapsed: false, start: 2 });
    expect(ids(visibleOrder(list))).toEqual(["early", "late", "maybe"]);
  });

  it("keep their selected session on screen, current or history", () => {
    for (const selectedId of ["busy", "old2"]) {
      const list = visibleList(sessions, folded({ selectedId }));
      expect(ids(list.projects[0]!.rows)).toEqual([selectedId]);
      expect(list.projects[0]!.collapsed).toBe(true);
      expect(list.projects[1]!.start).toBe(3);
    }
    const docs = visibleList(sessions, folded({ selectedId: "docs" }));
    expect(docs.projects[1]).toMatchObject({ project: "docs-site", collapsed: true, history: 0 });
    expect(ids(docs.projects[1]!.rows)).toEqual(["docs"]);
  });

  it("open while searching, the set left as it is", () => {
    const collapsed = new Set(["acme-api"]);
    const list = visibleList(sessions, options({ collapsed, query: "old" }));
    expect(list.projects[0]).toMatchObject({ project: "acme-api", collapsed: false });
    expect(ids(list.projects[0]!.rows)).toEqual(["old0", "old1", "old2"]);
    expect([...collapsed]).toEqual(["acme-api"]);
  });
});

describe("the archive", () => {
  const archived = [
    stoppedSession({ id: "gone", title: "Old login", project: "zeta", archived: true }),
    stoppedSession({ id: "kept", title: "Login", project: "zeta" }),
    // Archived while stopped, then resumed elsewhere: listed again, so it is never invisible.
    makeSession({ id: "back", title: "Login again", project: "zeta", status: "needs_you", archived: true }),
  ];

  it("leaves stopped archived sessions out of the list, the counts and the search", () => {
    expect(ids(listedSessions(archived, false))).toEqual(["kept", "back"]);
    // Its only current session waits, so the project has nothing current of its own.
    expect(visibleList(archived, options()).projects).toEqual([]);
    const list = visibleList(archived, options({ selectedId: "kept" }));
    expect(list.projects).toMatchObject([{ project: "zeta", count: 0, history: 0 }]);
    expect(ids(list.projects[0]!.rows)).toEqual(["kept"]);
    expect(ids(visibleOrder(visibleList(archived, options({ query: "login" }))))).toEqual([
      "back",
      "kept",
    ]);
  });

  it("lists an archived session that runs again like any other, waiting block included", () => {
    expect(ids(visibleList(archived, options()).needsYou)).toEqual(["back"]);
    const working = makeSession({ id: "busy", status: "working", archived: true });
    const unknown = makeSession({ id: "maybe", liveness: "unknown", archived: true });
    expect(isListed(working, false)).toBe(true);
    expect(isListed(unknown, false)).toBe(true);
    expect(isListed(archived[0]!, false)).toBe(false);
    expect(isListed(archived[0]!, true)).toBe(true);
  });

  it("lists and searches them when they are shown", () => {
    expect(ids(listedSessions(archived, true))).toEqual(["gone", "kept", "back"]);
    const list = visibleList(archived, options({ showArchived: true, expanded: new Set(["zeta"]) }));
    expect(ids(list.needsYou)).toEqual(["back"]);
    expect(list.projects[0]).toMatchObject({ count: 0, history: 1 });
    expect(ids(list.projects[0]!.rows)).toEqual(["gone", "kept"]);
    const found = visibleList(archived, options({ showArchived: true, query: "login" }));
    expect(ids(visibleOrder(found))).toEqual(["back", "gone", "kept"]);
  });

  it("shows them in a collapsed project, leaving them out of its History count; the other history stays hidden", () => {
    const shelf = stoppedSession({ id: "shelf", project: "zeta", since: NOW - MIN, archived: true });
    const list = visibleList([...archived, shelf], options({ showArchived: true }));
    expect(list.projects[0]).toMatchObject({ project: "zeta", count: 0, history: 1 });
    expect(ids(list.projects[0]!.rows)).toEqual(["gone", "shelf"]);
  });

  it("shows every row of a project whose history is all archived, without a History button", () => {
    const list = visibleList([archived[0]!], options({ showArchived: true }));
    expect(list.projects[0]).toMatchObject({ project: "zeta", count: 0, history: 0, expanded: false });
    expect(ids(list.projects[0]!.rows)).toEqual(["gone"]);
  });
});

describe("rowDigit", () => {
  it("numbers the first nine positions 1 … 9, and no others", () => {
    expect(ROW_SHORTCUTS).toBe(9);
    expect(rowDigit(0)).toBe(1);
    expect(rowDigit(8)).toBe(9);
    expect(rowDigit(9)).toBeNull();
  });
});

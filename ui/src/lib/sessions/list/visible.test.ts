// Tests for the list as the sidebar shows it: the archive, order, search, history limit, expanded groups, ⌘-digits.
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
  showArchived: false,
  ...extra,
});

/** Two projects; "acme-api" has more history than the limit shows. */
const sessions = [
  makeSession({ id: "busy", title: "Busy", project: "acme-api", status: "working" }),
  makeSession({ id: "late", title: "Late", project: "docs-site", status: "needs_you", since: NOW }),
  makeSession({ id: "early", title: "Early", project: "acme-api", status: "needs_you", since: NOW - MIN }),
  ...Array.from({ length: 7 }, (_, i) =>
    stoppedSession({ id: `old${i}`, title: `Old ${i}`, project: "acme-api", since: NOW - i * MIN }),
  ),
  stoppedSession({ id: "docs", title: "Docs", project: "docs-site" }),
];

describe("visibleList and visibleOrder", () => {
  it("puts the waiting block first, then the groups with the history limit", () => {
    const list = visibleList(sessions, options());
    expect(ids(list.needsYou)).toEqual(["early", "late"]);
    const [acme, docs] = list.projects;
    expect(acme).toMatchObject({ project: "acme-api", count: 8, limitHides: 2, expanded: false });
    expect(ids(acme!.rows)).toEqual(["busy", "old0", "old1", "old2", "old3", "old4"]);
    expect(acme!.start).toBe(2);
    expect(docs).toMatchObject({ project: "docs-site", count: 1, limitHides: 0, start: 8 });
    expect(ids(visibleOrder(list))).toEqual([
      "early",
      "late",
      "busy",
      "old0",
      "old1",
      "old2",
      "old3",
      "old4",
      "docs",
    ]);
  });

  it("shows every row of an expanded group, and keeps the selected row when collapsed", () => {
    const expanded = visibleList(sessions, options({ expanded: new Set(["acme-api"]) }));
    expect(expanded.projects[0]).toMatchObject({ count: 8, limitHides: 2, expanded: true });
    expect(ids(expanded.projects[0]!.rows)).toHaveLength(8);
    expect(expanded.projects[1]!.start).toBe(10);

    const selected = visibleList(sessions, options({ selectedId: "old6" }));
    expect(ids(selected.projects[0]!.rows)).toEqual(["busy", "old0", "old1", "old2", "old3", "old4", "old6"]);
    expect(selected.projects[0]!.limitHides).toBe(1);
  });

  it("follows the search: only matches, every match, no limit", () => {
    const list = visibleList(sessions, options({ query: "old" }));
    expect(list.needsYou).toEqual([]);
    expect(list.projects).toHaveLength(1);
    expect(list.projects[0]).toMatchObject({ count: 7, limitHides: 0, start: 0 });
    expect(ids(visibleOrder(list))).toEqual(["old0", "old1", "old2", "old3", "old4", "old5", "old6"]);
    expect(ids(visibleOrder(visibleList(sessions, options({ query: "late" }))))).toEqual(["late"]);
  });

  it("follows the given history limit", () => {
    const one = visibleList(sessions, options({ historyLimit: 1 }));
    expect(ids(one.projects[0]!.rows)).toEqual(["busy", "old0"]);
    expect(one.projects[0]!.limitHides).toBe(6);
    expect(one.projects[1]!.start).toBe(4);
    const all = visibleList(sessions, options({ historyLimit: 50 }));
    expect(all.projects[0]!.limitHides).toBe(0);
  });

  it("ignores a query of only spaces", () => {
    expect(visibleList(sessions, options({ query: "  " })).projects[0]!.limitHides).toBe(2);
  });

  it("is empty without sessions", () => {
    const list = visibleList([], options());
    expect(list).toEqual({ needsYou: [], projects: [] });
    expect(visibleOrder(list)).toEqual([]);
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
    const list = visibleList(archived, options());
    expect(list.projects).toMatchObject([{ project: "zeta", count: 1 }]);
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
    const list = visibleList(archived, options({ showArchived: true }));
    expect(ids(list.needsYou)).toEqual(["back"]);
    expect(list.projects[0]!.count).toBe(2);
    const found = visibleList(archived, options({ showArchived: true, query: "login" }));
    expect(ids(visibleOrder(found))).toEqual(["back", "gone", "kept"]);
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

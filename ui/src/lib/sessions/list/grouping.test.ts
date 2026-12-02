// Tests for the "Needs you" block, project grouping, the order inside a project and where ⌘0 jumps.
import { describe, expect, it } from "vitest";
import { NOW, makeSession, stoppedSession } from "../../../testing/session";
import {
  compareInProject,
  longestWaiting,
  needsYou,
  nextForYou,
  projectGroups,
  sidebarSections,
} from "./grouping";

const ids = (list: { id: string }[]) => list.map((s) => s.id);

describe("needsYou", () => {
  it("keeps only waiting sessions, the longest waiting first", () => {
    const sessions = [
      makeSession({ id: "short", status: "needs_you", since: NOW - 40_000 }),
      makeSession({ id: "busy", status: "working" }),
      makeSession({ id: "long", status: "needs_you", since: NOW - 240_000 }),
    ];
    expect(ids(needsYou(sessions))).toEqual(["long", "short"]);
  });

  it("leaves out a session whose liveness is unknown", () => {
    const unsure = makeSession({ status: "needs_you", liveness: "unknown" });
    expect(needsYou([unsure])).toEqual([]);
    expect(ids(projectGroups([unsure])[0]!.sessions)).toEqual([unsure.id]);
  });

  it("does not reorder its input", () => {
    const sessions = [
      makeSession({ id: "b", status: "needs_you", since: 2 }),
      makeSession({ id: "a", status: "needs_you", since: 1 }),
    ];
    needsYou(sessions);
    expect(ids(sessions)).toEqual(["b", "a"]);
  });
});

describe("compareInProject", () => {
  it("puts live sessions before sessions that are not running", () => {
    const live = makeSession({ status: "idle" });
    const off = makeSession({ status: "not_running" });
    expect(compareInProject(live, off)).toBeLessThan(0);
    expect(compareInProject(off, live)).toBeGreaterThan(0);
  });

  it("puts sessions with unknown liveness between live and stopped ones, by title", () => {
    const live = makeSession({ id: "l", title: "z" });
    const unsure = makeSession({ id: "u", title: "b", liveness: "unknown" });
    const unsure2 = makeSession({ id: "u2", title: "a", liveness: "unknown" });
    const off = stoppedSession({ id: "o", title: "a" });
    expect([off, unsure, live, unsure2].sort(compareInProject).map((s) => s.id)).toEqual([
      "l",
      "u2",
      "u",
      "o",
    ]);
  });

  it("orders live sessions by title, ignoring case and with numbers in order", () => {
    const a = makeSession({ id: "1", title: "build 9", status: "working" });
    const b = makeSession({ id: "2", title: "Build 10", status: "done" });
    expect(compareInProject(a, b)).toBeLessThan(0);
  });

  it("breaks title ties by id", () => {
    const a = makeSession({ id: "a", title: "Same" });
    const b = makeSession({ id: "b", title: "Same" });
    expect(compareInProject(a, b)).toBeLessThan(0);
    expect(compareInProject(b, a)).toBeGreaterThan(0);
  });

  it("orders sessions that are not running by last activity, newest first, then by id", () => {
    const older = makeSession({ id: "a", status: "not_running", since: NOW - 2000 });
    const newer = makeSession({ id: "b", status: "not_running", since: NOW - 1000 });
    expect(compareInProject(newer, older)).toBeLessThan(0);
    const twin = makeSession({ id: "c", status: "not_running", since: NOW - 1000 });
    expect(compareInProject(newer, twin)).toBeLessThan(0);
  });
});

describe("projectGroups", () => {
  it("groups by project, projects by name, without the waiting sessions", () => {
    const sessions = [
      makeSession({ id: "w", project: "zeta", status: "needs_you" }),
      makeSession({ id: "z1", project: "zeta", status: "not_running" }),
      makeSession({ id: "a2", project: "Alpha", title: "b" }),
      makeSession({ id: "a1", project: "Alpha", title: "a" }),
      makeSession({ id: "only-waiting", project: "mid", status: "needs_you" }),
    ];
    const groups = projectGroups(sessions);
    expect(groups.map((g) => g.project)).toEqual(["Alpha", "zeta"]);
    expect(groups.map((g) => ids(g.sessions))).toEqual([["a1", "a2"], ["z1"]]);
  });

  it("returns no groups for an empty list", () => {
    expect(projectGroups([])).toEqual([]);
  });
});

describe("sidebarSections", () => {
  it("combines the waiting block and the project groups", () => {
    const sessions = [
      makeSession({ id: "w", status: "needs_you" }),
      makeSession({ id: "i", status: "idle" }),
    ];
    const sections = sidebarSections(sessions);
    expect(ids(sections.needsYou)).toEqual(["w"]);
    expect(sections.projects).toHaveLength(1);
    expect(ids(sections.projects[0]!.sessions)).toEqual(["i"]);
  });
});

describe("longestWaiting", () => {
  it("is the session that has waited longest", () => {
    const sessions = [
      makeSession({ id: "new", status: "needs_you", since: NOW }),
      makeSession({ id: "old", status: "needs_you", since: NOW - 60_000 }),
    ];
    expect(longestWaiting(sessions)?.id).toBe("old");
  });

  it("is null when nobody waits", () => {
    expect(longestWaiting([makeSession()])).toBeNull();
  });
});

describe("nextForYou", () => {
  const MIN = 60_000;
  const done = (id: string, since: number, extra = {}) =>
    makeSession({ id, status: "done", since, ...extra });

  it("is the longest waiting of several waiting sessions, before any finished turn", () => {
    const sessions = [
      done("finished", NOW - 60 * MIN),
      makeSession({ id: "second", status: "needs_you", since: NOW - 2 * MIN }),
      makeSession({ id: "first", status: "needs_you", since: NOW - 5 * MIN }),
      makeSession({ id: "third", status: "needs_you", since: NOW - MIN }),
    ];
    expect(nextForYou(sessions)?.id).toBe("first");
  });

  it("falls back to the oldest unseen finished turn of a live session", () => {
    const sessions = [
      done("recent", NOW - MIN),
      done("oldest", NOW - 9 * MIN),
      done("unsure", NOW - 20 * MIN, { liveness: "unknown" }),
      makeSession({ id: "busy", status: "working", since: NOW - 30 * MIN }),
      makeSession({ id: "unsure-wait", status: "needs_you", liveness: "unknown" }),
    ];
    expect(nextForYou(sessions)?.id).toBe("oldest");
  });

  it("is null when nobody waits and no turn is unseen", () => {
    expect(nextForYou([makeSession({ status: "idle" }), stoppedSession()])).toBeNull();
    expect(nextForYou([])).toBeNull();
  });
});

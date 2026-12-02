// Tests for filtering sessions by the search text.
import { describe, expect, it } from "vitest";
import { makeSession } from "../../../testing/session";
import { filterSessions } from "./search";

const sessions = [
  makeSession({ id: "1", title: "Fix login test", project: "acme-api", branch: "main" }),
  makeSession({ id: "2", title: "Style guide", project: "docs-site", branch: null }),
  makeSession({ id: "3", title: "Cache tests", project: "infra", branch: "feature/cache" }),
  makeSession({ id: "4", title: "Detached", project: "docs-site", branch: "HEAD" }),
];
const ids = (query: string) => filterSessions(sessions, query).map((s) => s.id);

describe("filterSessions", () => {
  it("keeps everything for an empty or blank query, as a copy", () => {
    expect(ids("")).toEqual(["1", "2", "3", "4"]);
    expect(ids("   ")).toEqual(["1", "2", "3", "4"]);
    expect(filterSessions(sessions, "")).not.toBe(sessions);
  });

  it("matches title, project and branch, ignoring case", () => {
    expect(ids("LOGIN")).toEqual(["1"]);
    expect(ids("guide")).toEqual(["2"]);
    expect(ids("feature/")).toEqual(["3"]);
  });

  it("does not match a detached HEAD, which is not shown", () => {
    expect(ids("head")).toEqual([]);
  });

  it("needs every word to match", () => {
    expect(ids("tests infra")).toEqual(["3"]);
    expect(ids("tests nowhere")).toEqual([]);
  });
});
